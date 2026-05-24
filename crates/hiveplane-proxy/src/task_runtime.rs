use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use hiveplane_core::types::task::AgentTask;
use k8s_openapi::api::core::v1::Pod;
use kube::Api;
use kube::api::{Patch, PatchParams};
use tokio::sync::Mutex;

use crate::{
    config::Config,
    recovery::{self, RecoveryContext},
};

pub type AssignmentFuture = Pin<Box<dyn Future<Output = Option<TaskAssignment>> + Send>>;
pub type AssignmentResolver = dyn Fn() -> AssignmentFuture + Send + Sync;
pub type RecoveryFuture = Pin<Box<dyn Future<Output = Option<RecoveryContext>> + Send>>;
pub type RecoveryLoader = dyn Fn(String, Option<String>) -> RecoveryFuture + Send + Sync;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskAssignment {
    pub task_name: String,
    pub attempt: u32,
    pub input_configmap: String,
    pub namespace: Option<String>,
    pub agent_name: Option<String>,
    pub history_prefix: Option<String>,
}

impl TaskAssignment {
    pub fn new(
        task_name: impl Into<String>,
        attempt: u32,
        input_configmap: impl Into<String>,
        namespace: Option<String>,
        agent_name: Option<String>,
    ) -> Self {
        let task_name = task_name.into();
        let history_prefix = match (namespace.as_deref(), agent_name.as_deref()) {
            (Some(namespace), Some(agent_name)) => {
                Some(format!("{}/{}/{}/", namespace, agent_name, task_name))
            }
            _ => None,
        };

        Self {
            task_name,
            attempt,
            input_configmap: input_configmap.into(),
            namespace,
            agent_name,
            history_prefix,
        }
    }

    fn key(&self) -> String {
        format!(
            "{}:{}:{}",
            self.task_name, self.attempt, self.input_configmap
        )
    }
}

#[derive(Clone)]
pub struct ActiveTaskContext {
    pub assignment: TaskAssignment,
    pub recovery_context: Option<Arc<RecoveryContext>>,
    pub recovery_applied: Arc<AtomicBool>,
}

struct ActiveTaskSession {
    key: String,
    context: ActiveTaskContext,
}

pub struct TaskRuntime {
    resolver: Arc<AssignmentResolver>,
    recovery_loader: Arc<RecoveryLoader>,
    active_session: Mutex<Option<ActiveTaskSession>>,
    /// Kubernetes namespace this proxy sidecar runs in. Used for task metrics patching.
    namespace: Option<String>,
}

impl TaskRuntime {
    pub fn from_config(config: Config) -> anyhow::Result<Self> {
        let namespace = config.namespace.clone();
        let resolver_config = config.clone();
        let mut runtime = Self::with_resolvers(
            Arc::new(move || {
                let config = resolver_config.clone();
                Box::pin(async move { resolve_task_assignment(&config).await })
            }),
            Arc::new(move |configmap_name, namespace| {
                Box::pin(async move {
                    recovery::load_recovery_context_from_configmap(
                        Some(configmap_name.as_str()),
                        namespace.as_deref(),
                    )
                    .await
                })
            }),
        );
        runtime.namespace = namespace;
        Ok(runtime)
    }

    pub fn with_resolver(resolver: Arc<AssignmentResolver>) -> Self {
        Self::with_resolvers(
            resolver,
            Arc::new(move |configmap_name, namespace| {
                Box::pin(async move {
                    recovery::load_recovery_context_from_configmap(
                        Some(configmap_name.as_str()),
                        namespace.as_deref(),
                    )
                    .await
                })
            }),
        )
    }

    pub fn with_resolvers(
        resolver: Arc<AssignmentResolver>,
        recovery_loader: Arc<RecoveryLoader>,
    ) -> Self {
        Self {
            resolver,
            recovery_loader,
            active_session: Mutex::new(None),
            namespace: None,
        }
    }

    /// Patch `AgentTask.status` with the latest run metrics (cost, duration, run_count).
    ///
    /// Called after every LLM flush so the operator can read metrics without accessing
    /// the history store (S3 / local). Best-effort: logs a warning on failure.
    pub async fn patch_task_status_metrics(
        &self,
        task_name: &str,
        namespace: &str,
        cost_usd: f64,
        duration_secs: f64,
        run_count: u32,
    ) {
        let client = match kube::Client::try_default().await {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(
                    error = %e,
                    "task_runtime: kube client unavailable, skipping task metrics patch"
                );
                return;
            }
        };

        let patch = serde_json::json!({
            "status": {
                "lastRunCost": cost_usd,
                "lastRunDurationSecs": duration_secs,
                "runCount": run_count,
            }
        });

        let tasks: Api<AgentTask> = Api::namespaced(client, namespace);
        if let Err(e) = tasks
            .patch_status(
                task_name,
                &PatchParams::apply("hiveplane-proxy"),
                &Patch::Merge(&patch),
            )
            .await
        {
            tracing::warn!(
                error = %e,
                task = %task_name,
                "task_runtime: failed to patch task metrics into AgentTask status"
            );
        }
    }

    pub async fn ensure_current_task(&self) -> Option<ActiveTaskContext> {
        let assignment = (self.resolver)().await;
        let mut guard = self.active_session.lock().await;

        match assignment {
            Some(assignment) => {
                let key = assignment.key();
                if let Some(active) = guard.as_ref()
                    && active.key == key
                {
                    return Some(active.context.clone());
                }

                // Previous session dropped. History capture is currently deferred
                // pending a ctrl stream contract that can carry task content.
                let _ = guard.take();

                let context = self.build_context(assignment).await;
                *guard = Some(ActiveTaskSession {
                    key,
                    context: context.clone(),
                });
                Some(context)
            }
            None => {
                // Drop previous session.
                let _ = guard.take();
                None
            }
        }
    }

    pub async fn current_context(&self) -> Option<ActiveTaskContext> {
        self.active_session
            .lock()
            .await
            .as_ref()
            .map(|session| session.context.clone())
    }

    /// History capture is currently deferred pending a ctrl-side event protocol.
    /// This remains a no-op for shutdown compatibility until that exists.
    pub async fn finalize_active_record(&self) {}

    async fn build_context(&self, assignment: TaskAssignment) -> ActiveTaskContext {
        let recovery_context = (self.recovery_loader)(
            assignment.input_configmap.clone(),
            assignment.namespace.clone(),
        )
        .await
        .map(Arc::new);

        ActiveTaskContext {
            assignment,
            recovery_context,
            recovery_applied: Arc::new(AtomicBool::new(false)),
        }
    }
}

async fn resolve_task_assignment(config: &Config) -> Option<TaskAssignment> {
    resolve_kubernetes_assignment(config)
        .await
        .or_else(|| resolve_env_assignment(config))
}

async fn resolve_kubernetes_assignment(config: &Config) -> Option<TaskAssignment> {
    let namespace = config.namespace.clone()?;
    let pod_name = config.hostname.clone()?;

    let client = kube::Client::try_default().await.ok()?;
    let pods: Api<Pod> = Api::namespaced(client, &namespace);
    let pod = pods.get(&pod_name).await.ok()?;
    let annotations = pod.metadata.annotations.as_ref()?;
    let task_name = annotations.get("hiveplane.dev/assigned-task")?.clone();
    let input_configmap = annotations
        .get("hiveplane.dev/task-input-configmap")
        .cloned()
        .unwrap_or_else(|| input_configmap_name(&task_name));
    let attempt = match annotations
        .get("hiveplane.dev/task-attempt")
        .and_then(|value| value.parse().ok())
    {
        Some(attempt) => attempt,
        None => {
            recovery::load_task_attempt_from_configmap(
                Some(input_configmap.as_str()),
                Some(namespace.as_str()),
            )
            .await?
        }
    };

    Some(TaskAssignment::new(
        task_name,
        attempt,
        input_configmap,
        Some(namespace),
        config.agent_name.clone(),
    ))
}

fn resolve_env_assignment(config: &Config) -> Option<TaskAssignment> {
    let task_name = config.task_name.clone()?;
    Some(TaskAssignment::new(
        task_name.clone(),
        config.task_attempt,
        input_configmap_name(&task_name),
        config.namespace.clone(),
        config.agent_name.clone(),
    ))
}

fn input_configmap_name(task_name: &str) -> String {
    format!("agenttask-{}-input", task_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_assignment_key_includes_task_attempt_and_configmap() {
        let assignment = TaskAssignment::new(
            "task-a",
            2,
            "agenttask-task-a-input",
            Some("default".to_string()),
            Some("agent-a".to_string()),
        );

        assert_eq!(assignment.key(), "task-a:2:agenttask-task-a-input");
        assert_eq!(
            assignment.history_prefix.as_deref(),
            Some("default/agent-a/task-a/")
        );
    }

    #[test]
    fn test_env_assignment_uses_task_env_fallback() {
        let config = Config {
            task_name: Some("env-task".to_string()),
            task_attempt: 4,
            namespace: Some("default".to_string()),
            agent_name: Some("agent-a".to_string()),
            ..Config::default()
        };

        let assignment = resolve_env_assignment(&config).expect("env assignment");
        assert_eq!(assignment.task_name, "env-task");
        assert_eq!(assignment.attempt, 4);
        assert_eq!(assignment.input_configmap, "agenttask-env-task-input");
        assert_eq!(
            assignment.history_prefix.as_deref(),
            Some("default/agent-a/env-task/")
        );
    }
}
