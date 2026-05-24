use std::{
    env, fs,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::PathBuf,
};

const DEFAULT_BIND_HOST: IpAddr = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
const DEFAULT_BIND_PORT: u16 = 8080;
const DEFAULT_DATABASE_URL: &str = "postgres://postgres:postgres@localhost:5432/hiveplane";
const DEFAULT_SESSION_COOKIE_NAME: &str = "hiveplane_session";
const DEFAULT_SESSION_COOKIE_SECURE: bool = false;
const DEFAULT_LOCAL_DEV_SESSION_SIGNING_SECRET: &str =
    "local-dev-session-signing-secret-change-me-before-shared-use-rotate-immediately";
const DEFAULT_SESSION_INACTIVITY_TIMEOUT_SECS: i64 = 1_800;
const DEFAULT_SESSION_MAX_AGE_SECS: i64 = 604_800;
const DEFAULT_PUBLIC_API_BASE_URL: &str = "http://127.0.0.1:8080";
const DEFAULT_BOOTSTRAP_CHART_PATH: &str = "deploy/helm/hiveplane";
const DEFAULT_HEARTBEAT_GRACE_SECS: i64 = 90;
const LOCAL_DEV_ENV: &str = "HIVEPLANE_LOCAL_DEV";

const DEFAULT_IYZICO_BASE_URL: &str = "https://sandbox-api.iyzipay.com";
const DEFAULT_IYZICO_LOCALE: &str = "en";

/// Iyzico billing configuration — present only when `HIVEPLANE_IYZICO_API_KEY` is set.
#[derive(Debug, Clone)]
pub struct BillingConfig {
    pub iyzico_api_key: String,
    pub iyzico_secret_key: String,
    pub iyzico_base_url: String,
    pub iyzico_callback_url: String,
    pub iyzico_locale: String,
    pub iyzico_plan_launch: String,
    pub iyzico_plan_growth: String,
    pub iyzico_plan_scale: String,
}

/// Runtime configuration for the hosted API service.
#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub database_url: String,
    pub session_cookie_name: String,
    pub session_cookie_secure: bool,
    pub session_signing_secret: String,
    pub session_inactivity_timeout_secs: i64,
    pub session_max_age_secs: i64,
    pub public_api_base_url: String,
    pub bootstrap_chart_path: PathBuf,
    pub heartbeat_grace_secs: i64,
    /// Present when `HIVEPLANE_IYZICO_API_KEY` is configured. `None` disables all billing.
    pub billing: Option<BillingConfig>,
}

impl Config {
    /// Load configuration from environment variables with deterministic defaults.
    pub fn from_env() -> Self {
        Self::from_lookup(|key| env::var(key).ok())
    }

    fn from_lookup<F>(mut lookup: F) -> Self
    where
        F: FnMut(&str) -> Option<String>,
    {
        let is_local_dev = lookup(LOCAL_DEV_ENV)
            .map(|value| parse_bool(&value))
            .unwrap_or(cfg!(test));
        let bind_host = lookup("HIVEPLANE_API_BIND_HOST")
            .and_then(|value| value.parse::<IpAddr>().ok())
            .unwrap_or(DEFAULT_BIND_HOST);
        let bind_port = lookup("HIVEPLANE_API_BIND_PORT")
            .and_then(|value| value.parse::<u16>().ok())
            .unwrap_or(DEFAULT_BIND_PORT);

        let session_signing_secret =
            lookup_with_file_fallback(&mut lookup, "HIVEPLANE_SESSION_SIGNING_SECRET")
                .or_else(|| {
                    is_local_dev.then_some(DEFAULT_LOCAL_DEV_SESSION_SIGNING_SECRET.to_string())
                })
                .unwrap_or_else(|| {
                    panic!(
                        "HIVEPLANE_SESSION_SIGNING_SECRET is required unless {LOCAL_DEV_ENV}=true"
                    )
                });

        let iyzico_api_key = lookup_with_file_fallback(&mut lookup, "HIVEPLANE_IYZICO_API_KEY");
        let billing = iyzico_api_key.map(|api_key| BillingConfig {
            iyzico_api_key: api_key,
            iyzico_secret_key: lookup_with_file_fallback(
                &mut lookup,
                "HIVEPLANE_IYZICO_SECRET_KEY",
            )
            .unwrap_or_default(),
            iyzico_base_url: lookup("HIVEPLANE_IYZICO_BASE_URL")
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| DEFAULT_IYZICO_BASE_URL.to_string()),
            iyzico_callback_url: lookup("HIVEPLANE_IYZICO_CALLBACK_URL")
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_default(),
            iyzico_locale: lookup("HIVEPLANE_IYZICO_LOCALE")
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| DEFAULT_IYZICO_LOCALE.to_string()),
            iyzico_plan_launch: lookup("HIVEPLANE_IYZICO_PLAN_LAUNCH")
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_default(),
            iyzico_plan_growth: lookup("HIVEPLANE_IYZICO_PLAN_GROWTH")
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_default(),
            iyzico_plan_scale: lookup("HIVEPLANE_IYZICO_PLAN_SCALE")
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_default(),
        });

        Self {
            bind_addr: SocketAddr::new(bind_host, bind_port),
            database_url: lookup("DATABASE_URL")
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_DATABASE_URL.to_string()),
            session_cookie_name: lookup("HIVEPLANE_SESSION_COOKIE_NAME")
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_SESSION_COOKIE_NAME.to_string()),
            session_cookie_secure: if is_local_dev {
                lookup("HIVEPLANE_SESSION_COOKIE_SECURE")
                    .map(|value| parse_bool(&value))
                    .unwrap_or(DEFAULT_SESSION_COOKIE_SECURE)
            } else {
                true
            },
            session_signing_secret,
            session_inactivity_timeout_secs: lookup("HIVEPLANE_SESSION_INACTIVITY_TIMEOUT_SECS")
                .and_then(|value| parse_positive_i64(&value))
                .unwrap_or(DEFAULT_SESSION_INACTIVITY_TIMEOUT_SECS),
            session_max_age_secs: lookup("HIVEPLANE_SESSION_MAX_AGE_SECS")
                .and_then(|value| parse_positive_i64(&value))
                .unwrap_or(DEFAULT_SESSION_MAX_AGE_SECS),
            public_api_base_url: lookup("HIVEPLANE_PUBLIC_API_BASE_URL")
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| DEFAULT_PUBLIC_API_BASE_URL.to_string()),
            bootstrap_chart_path: lookup("HIVEPLANE_BOOTSTRAP_CHART_PATH")
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(DEFAULT_BOOTSTRAP_CHART_PATH)),
            heartbeat_grace_secs: lookup("HIVEPLANE_BOOTSTRAP_HEARTBEAT_GRACE_SECS")
                .and_then(|value| parse_positive_i64(&value))
                .unwrap_or(DEFAULT_HEARTBEAT_GRACE_SECS),
            billing,
        }
    }
}

fn parse_bool(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "y" | "on"
    )
}

fn parse_positive_i64(value: &str) -> Option<i64> {
    let parsed = value.trim().parse::<i64>().ok()?;
    (parsed > 0).then_some(parsed)
}

fn lookup_with_file_fallback<F>(lookup: &mut F, key: &str) -> Option<String>
where
    F: FnMut(&str) -> Option<String>,
{
    lookup(key).filter(|v| !v.trim().is_empty()).or_else(|| {
        let file_key = format!("{key}_FILE");
        lookup(&file_key)
            .and_then(|path| fs::read_to_string(path).ok())
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn config_defaults_are_deterministic() {
        let config = Config::from_lookup(|_| None);

        assert_eq!(
            config.bind_addr,
            SocketAddr::new(DEFAULT_BIND_HOST, DEFAULT_BIND_PORT)
        );
        assert_eq!(config.database_url, DEFAULT_DATABASE_URL);
        assert_eq!(config.session_cookie_name, DEFAULT_SESSION_COOKIE_NAME);
        assert_eq!(config.session_cookie_secure, DEFAULT_SESSION_COOKIE_SECURE);
        assert_eq!(
            config.session_signing_secret,
            DEFAULT_LOCAL_DEV_SESSION_SIGNING_SECRET
        );
        assert!(config.session_signing_secret.len() >= 64);
        assert_eq!(
            config.session_inactivity_timeout_secs,
            DEFAULT_SESSION_INACTIVITY_TIMEOUT_SECS
        );
        assert_eq!(config.session_max_age_secs, DEFAULT_SESSION_MAX_AGE_SECS);
        assert_eq!(config.public_api_base_url, DEFAULT_PUBLIC_API_BASE_URL);
        assert_eq!(
            config.bootstrap_chart_path,
            PathBuf::from(DEFAULT_BOOTSTRAP_CHART_PATH)
        );
        assert_eq!(config.heartbeat_grace_secs, DEFAULT_HEARTBEAT_GRACE_SECS);
        assert!(config.billing.is_none());
    }

    #[test]
    fn config_parses_explicit_env_values() {
        let env_values = HashMap::from([
            ("HIVEPLANE_API_BIND_HOST", "127.0.0.1"),
            ("HIVEPLANE_API_BIND_PORT", "9090"),
            ("DATABASE_URL", "postgres://db/hiveplane"),
            ("HIVEPLANE_SESSION_COOKIE_NAME", "hp_owner"),
            ("HIVEPLANE_SESSION_COOKIE_SECURE", "true"),
            ("HIVEPLANE_SESSION_SIGNING_SECRET", "super-secret"),
            ("HIVEPLANE_SESSION_INACTIVITY_TIMEOUT_SECS", "900"),
            ("HIVEPLANE_SESSION_MAX_AGE_SECS", "86400"),
            ("HIVEPLANE_PUBLIC_API_BASE_URL", "https://api.example.test"),
            ("HIVEPLANE_BOOTSTRAP_CHART_PATH", "/srv/charts/hiveplane"),
            ("HIVEPLANE_BOOTSTRAP_HEARTBEAT_GRACE_SECS", "300"),
        ]);

        let config = Config::from_lookup(|key| env_values.get(key).map(|value| value.to_string()));

        assert_eq!(
            config.bind_addr,
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 9090)
        );
        assert_eq!(config.database_url, "postgres://db/hiveplane");
        assert_eq!(config.session_cookie_name, "hp_owner");
        assert!(config.session_cookie_secure);
        assert_eq!(config.session_signing_secret, "super-secret");
        assert_eq!(config.session_inactivity_timeout_secs, 900);
        assert_eq!(config.session_max_age_secs, 86400);
        assert_eq!(config.public_api_base_url, "https://api.example.test");
        assert_eq!(
            config.bootstrap_chart_path,
            PathBuf::from("/srv/charts/hiveplane")
        );
        assert_eq!(config.heartbeat_grace_secs, 300);
    }

    #[test]
    fn config_ignores_non_positive_session_ttls() {
        let env_values = HashMap::from([
            ("HIVEPLANE_SESSION_INACTIVITY_TIMEOUT_SECS", "0"),
            ("HIVEPLANE_SESSION_MAX_AGE_SECS", "-10"),
            ("HIVEPLANE_BOOTSTRAP_HEARTBEAT_GRACE_SECS", "0"),
        ]);

        let config = Config::from_lookup(|key| env_values.get(key).map(|value| value.to_string()));

        assert_eq!(
            config.session_inactivity_timeout_secs,
            DEFAULT_SESSION_INACTIVITY_TIMEOUT_SECS
        );
        assert_eq!(config.session_max_age_secs, DEFAULT_SESSION_MAX_AGE_SECS);
        assert_eq!(config.heartbeat_grace_secs, DEFAULT_HEARTBEAT_GRACE_SECS);
    }

    #[test]
    fn billing_config_loads_when_iyzico_api_key_is_set() {
        let env_values = HashMap::from([
            ("HIVEPLANE_IYZICO_API_KEY", "sandbox-api-key"),
            ("HIVEPLANE_IYZICO_SECRET_KEY", "sandbox-secret-key"),
            (
                "HIVEPLANE_IYZICO_CALLBACK_URL",
                "https://app.example.test/billing/return",
            ),
            ("HIVEPLANE_IYZICO_PLAN_LAUNCH", "launch-ref"),
            ("HIVEPLANE_IYZICO_PLAN_GROWTH", "growth-ref"),
            ("HIVEPLANE_IYZICO_PLAN_SCALE", "scale-ref"),
        ]);
        let config = Config::from_lookup(|key| env_values.get(key).map(|v| v.to_string()));
        let billing = config.billing.expect("billing should be set");
        assert_eq!(billing.iyzico_api_key, "sandbox-api-key");
        assert_eq!(billing.iyzico_secret_key, "sandbox-secret-key");
        assert_eq!(
            billing.iyzico_callback_url,
            "https://app.example.test/billing/return"
        );
        assert_eq!(billing.iyzico_plan_launch, "launch-ref");
        assert_eq!(billing.iyzico_plan_growth, "growth-ref");
        assert_eq!(billing.iyzico_plan_scale, "scale-ref");
        assert_eq!(billing.iyzico_base_url, DEFAULT_IYZICO_BASE_URL);
        assert_eq!(billing.iyzico_locale, DEFAULT_IYZICO_LOCALE);
    }

    #[test]
    fn billing_config_absent_when_iyzico_api_key_missing() {
        let config = Config::from_lookup(|_| None);
        assert!(config.billing.is_none());
    }

    #[test]
    fn missing_session_secret_panics_outside_local_dev() {
        let panic = std::panic::catch_unwind(|| {
            Config::from_lookup(|key| match key {
                LOCAL_DEV_ENV => Some("false".to_string()),
                _ => None,
            })
        });

        assert!(panic.is_err());
    }

    #[test]
    fn non_local_dev_forces_secure_session_cookies() {
        let env_values = HashMap::from([
            (LOCAL_DEV_ENV, "false"),
            (
                "HIVEPLANE_SESSION_SIGNING_SECRET",
                "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            ),
            ("HIVEPLANE_SESSION_COOKIE_SECURE", "false"),
        ]);

        let config = Config::from_lookup(|key| env_values.get(key).map(|value| value.to_string()));

        assert!(config.session_cookie_secure);
    }

    #[test]
    fn explicit_local_dev_allows_missing_secret() {
        let env_values = HashMap::from([(LOCAL_DEV_ENV, "true")]);

        let config = Config::from_lookup(|key| env_values.get(key).map(|value| value.to_string()));

        assert_eq!(
            config.session_signing_secret,
            DEFAULT_LOCAL_DEV_SESSION_SIGNING_SECRET
        );
    }
}
