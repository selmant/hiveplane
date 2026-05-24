use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use thiserror::Error;
use time::{Duration, OffsetDateTime};
use tower_sessions::cookie::Key;
use tower_sessions::service::SignedCookie;
use tower_sessions::{Expiry, Session, SessionManagerLayer};
use tower_sessions_sqlx_store::PostgresStore;
use uuid::Uuid;

use crate::config::Config;

const OWNER_SESSION_KEY: &str = "owner_session";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSettings {
    pub cookie_name: String,
    pub cookie_secure: bool,
    pub inactivity_timeout: Duration,
    pub max_age: Duration,
}

impl SessionSettings {
    pub fn from_config(config: &Config) -> Self {
        Self {
            cookie_name: config.session_cookie_name.clone(),
            cookie_secure: config.session_cookie_secure,
            inactivity_timeout: Duration::seconds(config.session_inactivity_timeout_secs),
            max_age: Duration::seconds(config.session_max_age_secs),
        }
    }
}

#[derive(Debug, Error)]
pub enum SessionStateError {
    #[error("session operation failed: {0}")]
    Session(#[from] tower_sessions::session::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OwnerSession {
    pub user_id: Uuid,
    pub company_id: Uuid,
    pub email: String,
    pub issued_at_unix: i64,
    pub expires_at_unix: i64,
}

impl OwnerSession {
    pub fn is_expired_at(&self, now: OffsetDateTime) -> bool {
        now.unix_timestamp() >= self.expires_at_unix
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerSessionSeed {
    pub user_id: Uuid,
    pub company_id: Uuid,
    pub email: String,
}

pub async fn migrate_session_store(agent: &PgPool) -> Result<(), sqlx::Error> {
    let session_store = PostgresStore::new(agent.clone());
    session_store.migrate().await
}

fn cookie_signing_key(config: &Config) -> anyhow::Result<Key> {
    Key::try_from(config.session_signing_secret.as_bytes()).map_err(|_| {
        anyhow::anyhow!(
            "HIVEPLANE_SESSION_SIGNING_SECRET must be at least 64 bytes for signed session cookies"
        )
    })
}

pub fn session_manager_layer(
    agent: &PgPool,
    config: &Config,
) -> anyhow::Result<SessionManagerLayer<PostgresStore, SignedCookie>> {
    let settings = SessionSettings::from_config(config);
    let session_store = PostgresStore::new(agent.clone());

    Ok(SessionManagerLayer::new(session_store)
        .with_name(settings.cookie_name)
        .with_secure(settings.cookie_secure)
        .with_http_only(true)
        .with_same_site(tower_sessions::cookie::SameSite::Lax)
        .with_expiry(Expiry::OnInactivity(settings.inactivity_timeout))
        .with_signed(cookie_signing_key(config)?))
}

pub async fn start_owner_session(
    session: &Session,
    config: &Config,
    seed: OwnerSessionSeed,
) -> Result<OwnerSession, SessionStateError> {
    let now = OffsetDateTime::now_utc();
    let settings = SessionSettings::from_config(config);
    let payload = OwnerSession {
        user_id: seed.user_id,
        company_id: seed.company_id,
        email: seed.email,
        issued_at_unix: now.unix_timestamp(),
        expires_at_unix: now.saturating_add(settings.max_age).unix_timestamp(),
    };

    session.flush().await?;
    session.set_expiry(Some(Expiry::OnInactivity(settings.inactivity_timeout)));
    session.insert(OWNER_SESSION_KEY, payload.clone()).await?;
    Ok(payload)
}

pub async fn current_owner_session(
    session: &Session,
) -> Result<Option<OwnerSession>, SessionStateError> {
    let payload = session.get::<OwnerSession>(OWNER_SESSION_KEY).await?;
    let Some(payload) = payload else {
        return Ok(None);
    };

    if payload.is_expired_at(OffsetDateTime::now_utc()) {
        session.flush().await?;
        return Ok(None);
    }

    Ok(Some(payload))
}

pub async fn clear_owner_session(session: &Session) -> Result<(), SessionStateError> {
    session.flush().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn build_config() -> Config {
        Config {
            bind_addr: "0.0.0.0:8080".parse().expect("bind addr should parse"),
            database_url: "postgres://postgres:postgres@localhost:5432/hiveplane".to_string(),
            session_cookie_name: "hiveplane_session".to_string(),
            session_cookie_secure: false,
            session_signing_secret:
                "dev-session-signing-secret-change-me-before-production-rotate-immediately"
                    .to_string(),
            session_inactivity_timeout_secs: 1800,
            session_max_age_secs: 604800,
            public_api_base_url: "http://127.0.0.1:8080".to_string(),
            bootstrap_chart_path: PathBuf::from("deploy/helm/hiveplane"),
            heartbeat_grace_secs: 90,
            billing: None,
        }
    }

    #[test]
    fn settings_are_derived_from_config() {
        let config = build_config();
        let settings = SessionSettings::from_config(&config);

        assert_eq!(settings.cookie_name, "hiveplane_session");
        assert!(!settings.cookie_secure);
        assert_eq!(settings.inactivity_timeout, Duration::seconds(1800));
        assert_eq!(settings.max_age, Duration::seconds(604800));
    }

    #[test]
    fn short_signing_secret_returns_error() {
        let mut config = build_config();
        config.session_signing_secret = "too-short".to_string();

        let result = cookie_signing_key(&config);
        assert!(result.is_err());
    }

    #[test]
    fn owner_session_expiry_check_uses_unix_seconds() {
        let now = OffsetDateTime::now_utc();
        let session = OwnerSession {
            user_id: Uuid::new_v4(),
            company_id: Uuid::new_v4(),
            email: "owner@example.com".to_string(),
            issued_at_unix: now.unix_timestamp() - 10,
            expires_at_unix: now.unix_timestamp() - 1,
        };

        assert!(session.is_expired_at(now));
    }
}
