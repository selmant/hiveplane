use std::future::Future;

use anyhow::Result;

pub mod approve;
pub mod create;
pub mod delete;
pub mod describe;
pub mod get;
pub mod history_get;
pub mod history_list;
pub mod history_store;
pub mod logs;
pub mod pause;
pub mod reject;
pub mod resume;
pub mod run;
pub mod task_rerun;

pub const VALID_RESOURCE_TYPES: &str = "agents, tasks";

/// Resolve a resource type string (plural, singular, or shortname) to a canonical name.
pub fn resolve_resource_type(input: &str) -> Option<&'static str> {
    match input.to_lowercase().as_str() {
        "agent" | "agents" | "ag" => Some("agents"),
        "task" | "tasks" | "agenttask" | "agenttasks" | "at" => Some("tasks"),
        _ => None,
    }
}

pub fn canonical_resource_type_with_error<E>(
    resource: &str,
    unknown_resource_error: E,
) -> Result<&'static str>
where
    E: FnOnce(&str) -> anyhow::Error,
{
    let Some(resource_type) = resolve_resource_type(resource) else {
        return Err(unknown_resource_error(resource));
    };

    Ok(resource_type)
}

pub async fn dispatch_resource_type<T, AgentFn, TaskFn, AgentFut, TaskFut, ErrFn>(
    resource: &str,
    unknown_resource_error: ErrFn,
    agent_fn: AgentFn,
    task_fn: TaskFn,
) -> Result<T>
where
    AgentFn: FnOnce() -> AgentFut,
    TaskFn: FnOnce() -> TaskFut,
    AgentFut: Future<Output = Result<T>>,
    TaskFut: Future<Output = Result<T>>,
    ErrFn: FnOnce(&str) -> anyhow::Error,
{
    match canonical_resource_type_with_error(resource, unknown_resource_error)? {
        "agents" => agent_fn().await,
        "tasks" => task_fn().await,
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- resolve_resource_type ---

    #[test]
    fn test_resolve_agent_singular() {
        assert_eq!(resolve_resource_type("agent"), Some("agents"));
    }

    #[test]
    fn test_resolve_agent_plural() {
        assert_eq!(resolve_resource_type("agents"), Some("agents"));
    }

    #[test]
    fn test_resolve_agent_shortname() {
        assert_eq!(resolve_resource_type("ag"), Some("agents"));
    }

    #[test]
    fn test_resolve_agent_crd_name() {
        assert_eq!(resolve_resource_type("Agent"), Some("agents"));
    }

    #[test]
    fn test_resolve_task_singular() {
        assert_eq!(resolve_resource_type("task"), Some("tasks"));
    }

    #[test]
    fn test_resolve_task_shortname() {
        assert_eq!(resolve_resource_type("at"), Some("tasks"));
    }

    #[test]
    fn test_resolve_task_crd_name() {
        assert_eq!(resolve_resource_type("agenttask"), Some("tasks"));
    }

    #[test]
    fn test_resolve_unknown_type() {
        assert_eq!(resolve_resource_type("pods"), None);
    }

    #[test]
    fn test_resolve_empty_string() {
        assert_eq!(resolve_resource_type(""), None);
    }

    #[test]
    fn test_resolve_case_insensitive() {
        assert_eq!(resolve_resource_type("AGENTS"), Some("agents"));
        assert_eq!(resolve_resource_type("Ag"), Some("agents"));
        assert_eq!(resolve_resource_type("AgentTask"), Some("tasks"));
        assert_eq!(resolve_resource_type("TASKS"), Some("tasks"));
    }

    #[test]
    fn test_resolve_random_string() {
        assert_eq!(resolve_resource_type("foobar"), None);
        assert_eq!(resolve_resource_type("deployment"), None);
        assert_eq!(resolve_resource_type("service"), None);
    }

    // --- canonical_resource_type_with_error ---

    #[test]
    fn test_canonical_resource_type_with_error_known_type() {
        assert_eq!(
            canonical_resource_type_with_error("AgentTask", |_| anyhow::anyhow!("bad input"))
                .unwrap(),
            "tasks"
        );
    }

    #[test]
    fn test_canonical_resource_type_with_error_unknown_type() {
        let err =
            canonical_resource_type_with_error("pods", |resource| anyhow::anyhow!("{resource}"))
                .unwrap_err();
        assert_eq!(err.to_string(), "pods");
    }
}
