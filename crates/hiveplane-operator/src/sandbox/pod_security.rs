use hiveplane_core::types::agent::AgentSecurityContext;
use k8s_openapi::api::core::v1::{
    Capabilities, EmptyDirVolumeSource, PodSecurityContext, SeccompProfile, SecurityContext,
    Volume, VolumeMount,
};

const SCRATCH_VOL_TMP: &str = "scratch-tmp";
const SCRATCH_VOL_VAR_CACHE: &str = "scratch-var-cache";
const SCRATCH_VOL_HISTORY: &str = "scratch-history";

/// Build the pod-level `PodSecurityContext` applied to every agent pod.
///
/// Defaults to `RuntimeDefault` seccomp unless the agent opts in to a
/// localhost profile via `securityContext.seccompProfileLocalhostPath`.
pub fn build_pod_security_context(ctx: Option<&AgentSecurityContext>) -> PodSecurityContext {
    let seccomp = match ctx.and_then(|c| c.seccomp_profile_localhost_path.as_deref()) {
        Some(path) => SeccompProfile {
            type_: "Localhost".to_string(),
            localhost_profile: Some(path.to_string()),
        },
        None => SeccompProfile {
            type_: "RuntimeDefault".to_string(),
            localhost_profile: None,
        },
    };

    PodSecurityContext {
        run_as_non_root: Some(true),
        seccomp_profile: Some(seccomp),
        ..Default::default()
    }
}

/// Build the container-level `SecurityContext` applied to every agent and
/// proxy container: read-only rootfs, no privilege escalation, drop all caps.
pub fn build_container_security_context() -> SecurityContext {
    SecurityContext {
        read_only_root_filesystem: Some(true),
        allow_privilege_escalation: Some(false),
        run_as_non_root: Some(true),
        capabilities: Some(Capabilities {
            drop: Some(vec!["ALL".to_string()]),
            add: None,
        }),
        ..Default::default()
    }
}

/// Build the emptyDir scratch volumes and their mounts for agent and proxy
/// containers. Required because `readOnlyRootFilesystem=true` blocks writes
/// to any path not backed by an explicit volume — Python images need `/tmp`
/// for pip and runtime temp files; Rust/Node images may also write there.
/// The proxy defaults local history to `/history`, so it also needs a writable
/// scratch path unless the Agent routes history to S3.
///
/// Returns `(volumes_for_podspec, mounts_for_each_container)`.
pub fn scratch_volumes() -> (Vec<Volume>, Vec<VolumeMount>) {
    let volumes = vec![
        Volume {
            name: SCRATCH_VOL_TMP.to_string(),
            empty_dir: Some(EmptyDirVolumeSource {
                ..Default::default()
            }),
            ..Default::default()
        },
        Volume {
            name: SCRATCH_VOL_VAR_CACHE.to_string(),
            empty_dir: Some(EmptyDirVolumeSource {
                ..Default::default()
            }),
            ..Default::default()
        },
        Volume {
            name: SCRATCH_VOL_HISTORY.to_string(),
            empty_dir: Some(EmptyDirVolumeSource {
                ..Default::default()
            }),
            ..Default::default()
        },
    ];

    let mounts = vec![
        VolumeMount {
            name: SCRATCH_VOL_TMP.to_string(),
            mount_path: "/tmp".to_string(),
            ..Default::default()
        },
        VolumeMount {
            name: SCRATCH_VOL_VAR_CACHE.to_string(),
            mount_path: "/var/cache".to_string(),
            ..Default::default()
        },
        VolumeMount {
            name: SCRATCH_VOL_HISTORY.to_string(),
            mount_path: "/history".to_string(),
            ..Default::default()
        },
    ];

    (volumes, mounts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn container_security_context_strict_defaults() {
        let ctx = build_container_security_context();
        assert_eq!(ctx.read_only_root_filesystem, Some(true));
        assert_eq!(ctx.allow_privilege_escalation, Some(false));
        assert_eq!(ctx.run_as_non_root, Some(true));
        let caps = ctx.capabilities.expect("capabilities must be set");
        assert_eq!(caps.drop, Some(vec!["ALL".to_string()]));
        assert!(caps.add.is_none());
    }

    #[test]
    fn pod_security_context_runtime_default_when_no_ctx() {
        let ctx = build_pod_security_context(None);
        assert_eq!(ctx.run_as_non_root, Some(true));
        let seccomp = ctx.seccomp_profile.expect("seccomp must be set");
        assert_eq!(seccomp.type_, "RuntimeDefault");
        assert!(seccomp.localhost_profile.is_none());
    }

    #[test]
    fn pod_security_context_localhost_when_path_set() {
        let agent_ctx = AgentSecurityContext {
            seccomp_profile_localhost_path: Some("profiles/my-agent.json".to_string()),
            ..Default::default()
        };
        let ctx = build_pod_security_context(Some(&agent_ctx));
        let seccomp = ctx.seccomp_profile.expect("seccomp must be set");
        assert_eq!(seccomp.type_, "Localhost");
        assert_eq!(
            seccomp.localhost_profile.as_deref(),
            Some("profiles/my-agent.json")
        );
    }

    #[test]
    fn scratch_volumes_have_tmp_var_cache_and_history() {
        let (vols, mounts) = scratch_volumes();
        assert_eq!(vols.len(), 3);
        assert_eq!(mounts.len(), 3);
        assert!(mounts.iter().any(|m| m.mount_path == "/tmp"));
        assert!(mounts.iter().any(|m| m.mount_path == "/var/cache"));
        assert!(mounts.iter().any(|m| m.mount_path == "/history"));
        // Each volume must have an empty_dir source
        for v in &vols {
            assert!(v.empty_dir.is_some());
        }
    }
}
