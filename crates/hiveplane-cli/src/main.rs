use hiveplane_cli::commands;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "hivectl",
    about = "Hiveplane CLI — manage AI agents on Kubernetes"
)]
#[command(version)]
struct Cli {
    /// Kubernetes namespace (defaults to current context namespace)
    #[arg(short, long, global = true)]
    namespace: Option<String>,

    /// List resources across all namespaces
    #[arg(short = 'A', long, global = true)]
    all_namespaces: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List resources
    Get {
        /// Resource type: agents, tasks
        resource: String,
    },
    /// Show detailed info for a resource
    Describe {
        /// Resource type
        resource: String,
        /// Resource name
        name: String,
    },
    /// Create a resource from a YAML file
    Create {
        /// Path to YAML file
        #[arg(short, long)]
        file: String,
    },
    /// Delete a resource
    Delete {
        /// Resource type
        resource: String,
        /// Resource name
        name: String,
    },
    /// Stream logs from agent pods
    Logs {
        /// Agent name
        agent: String,
        /// Specific pod name (defaults to first pod)
        #[arg(long)]
        pod: Option<String>,
        /// Follow log output
        #[arg(short, long)]
        follow: bool,
    },
    /// Run a one-off task against an agent
    Run {
        /// Agent name
        agent: String,
        /// Task prompt
        #[arg(short, long)]
        prompt: String,
        /// Task timeout (e.g., "5m", "1h")
        #[arg(short, long, default_value = "10m")]
        timeout: String,
    },
    /// Re-run a past task with its original input and agent
    TaskRerun {
        /// Name of the source AgentTask to re-run
        name: String,
    },
    /// Approve a task awaiting human approval
    Approve {
        /// AgentTask name
        name: String,
        /// Approver identity (defaults to current git user email or $USER)
        #[arg(long)]
        as_: Option<String>,
    },
    /// Reject a task awaiting human approval
    Reject {
        /// AgentTask name
        name: String,
        /// Reason for rejection
        #[arg(long)]
        reason: Option<String>,
        /// Rejector identity (defaults to current git user email or $USER)
        #[arg(long)]
        as_: Option<String>,
    },
    /// Pause an agent (scales to 0 replicas)
    Pause {
        /// Agent name
        agent: String,
    },
    /// Resume a paused agent
    Resume {
        /// Agent name
        agent: String,
    },
    /// Browse and inspect task execution history
    History {
        #[command(subcommand)]
        action: HistoryAction,
    },
}

#[derive(Subcommand)]
enum HistoryAction {
    /// List past task executions for an agent
    List {
        /// Agent name
        agent: String,
    },
    /// Show full execution record for a task
    Get {
        /// AgentTask name
        task_id: String,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("hivectl=info".parse()?),
        )
        .without_time()
        .init();

    let cli = Cli::parse();
    let client = kube::Client::try_default().await?;
    let namespace = resolve_namespace(&cli).await?;

    match cli.command {
        Command::Get { resource } => {
            if cli.all_namespaces {
                commands::get::run_all_namespaces(&client, &resource).await
            } else {
                commands::get::run(&client, &namespace, &resource).await
            }
        }
        Command::Describe { resource, name } => {
            commands::describe::run(&client, &namespace, &resource, &name).await
        }
        Command::Create { file } => commands::create::run(&client, &namespace, &file).await,
        Command::Delete { resource, name } => {
            commands::delete::run(&client, &namespace, &resource, &name).await
        }
        Command::Logs { agent, pod, follow } => {
            commands::logs::run(&client, &namespace, &agent, pod.as_deref(), follow).await
        }
        Command::Run {
            agent,
            prompt,
            timeout,
        } => commands::run::run(&client, &namespace, &agent, &prompt, &timeout).await,
        Command::TaskRerun { name } => commands::task_rerun::run(&client, &namespace, &name).await,
        Command::Approve { name, as_ } => {
            let actor = as_.unwrap_or_else(resolve_actor);
            commands::approve::run(&client, &namespace, &name, &actor).await
        }
        Command::Reject { name, reason, as_ } => {
            let actor = as_.unwrap_or_else(resolve_actor);
            commands::reject::run(&client, &namespace, &name, &actor, reason.as_deref()).await
        }
        Command::Pause { agent } => commands::pause::run(&client, &namespace, &agent).await,
        Command::Resume { agent } => commands::resume::run(&client, &namespace, &agent).await,
        Command::History { action } => match action {
            HistoryAction::List { agent } => {
                commands::history_list::run(&client, &namespace, &agent).await
            }
            HistoryAction::Get { task_id } => {
                commands::history_get::run(&client, &namespace, &task_id).await
            }
        },
    }
}

/// Resolve the acting identity for approve/reject commands.
/// Prefers the `--as` flag value; falls back to `$GIT_AUTHOR_EMAIL`, then `$USER`.
fn resolve_actor() -> String {
    if let Ok(email) = std::env::var("GIT_AUTHOR_EMAIL")
        && !email.is_empty()
    {
        return email;
    }
    std::env::var("USER").unwrap_or_else(|_| "unknown".to_string())
}

async fn resolve_namespace(cli: &Cli) -> Result<String> {
    if let Some(ns) = &cli.namespace {
        return Ok(ns.clone());
    }
    // Try to get namespace from kubeconfig context
    let kubeconfig = kube::config::Kubeconfig::read().ok();
    if let Some(config) = kubeconfig
        && let Some(ctx_name) = &config.current_context
        && let Some(ctx) = config.contexts.iter().find(|c| &c.name == ctx_name)
        && let Some(ns) = ctx.context.as_ref().and_then(|c| c.namespace.as_ref())
    {
        return Ok(ns.clone());
    }
    Ok("default".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn test_cli_get_agents() {
        let cli = Cli::parse_from(["hivectl", "get", "agents"]);
        assert!(matches!(cli.command, Command::Get { resource } if resource == "agents"));
        assert!(cli.namespace.is_none());
        assert!(!cli.all_namespaces);
    }

    #[test]
    fn test_cli_get_with_namespace() {
        let cli = Cli::parse_from(["hivectl", "-n", "prod", "get", "agents"]);
        assert_eq!(cli.namespace.as_deref(), Some("prod"));
        assert!(matches!(cli.command, Command::Get { resource } if resource == "agents"));
    }

    #[test]
    fn test_cli_get_all_namespaces() {
        let cli = Cli::parse_from(["hivectl", "-A", "get", "tasks"]);
        assert!(cli.all_namespaces);
    }

    #[test]
    fn test_cli_describe() {
        let cli = Cli::parse_from(["hivectl", "describe", "agent", "my-agent"]);
        assert!(
            matches!(cli.command, Command::Describe { resource, name } if resource == "agent" && name == "my-agent")
        );
    }

    #[test]
    fn test_cli_create() {
        let cli = Cli::parse_from(["hivectl", "create", "-f", "agent.yaml"]);
        assert!(matches!(cli.command, Command::Create { file } if file == "agent.yaml"));
    }

    #[test]
    fn test_cli_delete() {
        let cli = Cli::parse_from(["hivectl", "delete", "task", "my-task"]);
        assert!(
            matches!(cli.command, Command::Delete { resource, name } if resource == "task" && name == "my-task")
        );
    }

    #[test]
    fn test_cli_logs_basic() {
        let cli = Cli::parse_from(["hivectl", "logs", "my-agent"]);
        assert!(matches!(
            cli.command,
            Command::Logs {
                agent,
                pod: None,
                follow: false,
            } if agent == "my-agent"
        ));
    }

    #[test]
    fn test_cli_logs_with_pod_and_follow() {
        let cli = Cli::parse_from(["hivectl", "logs", "my-agent", "--pod", "pod-abc", "-f"]);
        assert!(matches!(
            cli.command,
            Command::Logs {
                agent,
                pod: Some(ref p),
                follow: true,
            } if agent == "my-agent" && p == "pod-abc"
        ));
    }

    #[test]
    fn test_cli_run_basic() {
        let cli = Cli::parse_from(["hivectl", "run", "my-agent", "--prompt", "hello world"]);
        assert!(matches!(
            cli.command,
            Command::Run {
                agent,
                prompt,
                timeout,
            } if agent == "my-agent" && prompt == "hello world" && timeout == "10m"
        ));
    }

    #[test]
    fn test_cli_run_with_timeout() {
        let cli = Cli::parse_from([
            "hivectl",
            "run",
            "my-agent",
            "--prompt",
            "do stuff",
            "--timeout",
            "5m",
        ]);
        assert!(matches!(
            cli.command,
            Command::Run { timeout, .. } if timeout == "5m"
        ));
    }

    #[test]
    fn test_cli_run_with_namespace() {
        let cli = Cli::parse_from([
            "hivectl",
            "-n",
            "staging",
            "run",
            "agent-1",
            "-p",
            "test prompt",
        ]);
        assert_eq!(cli.namespace.as_deref(), Some("staging"));
        assert!(matches!(cli.command, Command::Run { agent, .. } if agent == "agent-1"));
    }

    #[test]
    fn test_cli_missing_required_args() {
        // `run` requires --prompt, this should fail
        let result = Cli::try_parse_from(["hivectl", "run", "my-agent"]);
        assert!(result.is_err());
    }

    #[test]
    fn test_cli_unknown_command() {
        let result = Cli::try_parse_from(["hivectl", "status"]);
        assert!(result.is_err());
    }

    #[test]
    fn test_cli_version_flag() {
        let result = Cli::try_parse_from(["hivectl", "--version"]);
        assert!(result.is_err()); // --version causes clap to exit with error kind
    }

    #[test]
    fn test_cli_task_rerun_basic() {
        let cli = Cli::parse_from(["hivectl", "task-rerun", "my-task"]);
        assert!(
            matches!(cli.command, Command::TaskRerun { name } if name == "my-task"),
            "expected TaskRerun {{ name: \"my-task\" }}"
        );
        assert!(cli.namespace.is_none());
    }

    #[test]
    fn test_cli_task_rerun_with_namespace() {
        let cli = Cli::parse_from(["hivectl", "-n", "prod", "task-rerun", "old-task"]);
        assert_eq!(cli.namespace.as_deref(), Some("prod"));
        assert!(
            matches!(cli.command, Command::TaskRerun { name } if name == "old-task"),
            "expected TaskRerun {{ name: \"old-task\" }}"
        );
    }

    #[test]
    fn test_cli_history_list_basic() {
        let cli = Cli::parse_from(["hivectl", "history", "list", "my-agent"]);
        match cli.command {
            Command::History {
                action: HistoryAction::List { agent },
            } => {
                assert_eq!(agent, "my-agent");
            }
            other => panic!(
                "expected History {{ action: List {{ agent: \"my-agent\" }} }}, got {:?}",
                std::mem::discriminant(&other)
            ),
        }
    }

    #[test]
    fn test_cli_history_list_with_namespace() {
        let cli = Cli::parse_from(["hivectl", "-n", "prod", "history", "list", "agent-1"]);
        assert_eq!(cli.namespace.as_deref(), Some("prod"));
        match cli.command {
            Command::History {
                action: HistoryAction::List { agent },
            } => {
                assert_eq!(agent, "agent-1");
            }
            other => panic!(
                "expected History {{ action: List {{ agent: \"agent-1\" }} }}, got {:?}",
                std::mem::discriminant(&other)
            ),
        }
    }

    #[test]
    fn test_cli_history_get_basic() {
        let cli = Cli::parse_from(["hivectl", "history", "get", "task-123"]);
        match cli.command {
            Command::History {
                action: HistoryAction::Get { task_id },
            } => {
                assert_eq!(task_id, "task-123");
            }
            other => panic!(
                "expected History {{ action: Get {{ task_id: \"task-123\" }} }}, got {:?}",
                std::mem::discriminant(&other)
            ),
        }
    }

    #[test]
    fn test_cli_history_missing_subcommand() {
        let result = Cli::try_parse_from(["hivectl", "history"]);
        assert!(
            result.is_err(),
            "Expected error when history subcommand is missing"
        );
    }
}
