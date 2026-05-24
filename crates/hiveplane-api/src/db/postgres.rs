use std::time::Duration;

use hiveplane_core::types::runtime_report::RbacPreflightReport;
use serde_json::Value;
use sqlx::{PgPool, postgres::PgPoolOptions};
use thiserror::Error;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    auth::{password, session},
    bootstrap::{ConnectorHeartbeatPayload, ConnectorRegistrationPayload},
    db::{
        models::{
            AuditEvent, AuditEventRecord, AuthenticatedCluster, ClusterConnection, ClusterInstall,
            ClusterInstallInput, Company, CompanyQuotaPausedAgent, CompanyQuotaPolicy,
            CompanyQuotaPolicyInput, CompanyQuotaPolicyRecord, CreateCompanyWithOwner,
            DesiredResourceRecord, DesiredResourceSyncUpdate, LlmSecretRef, ModelProfile,
            NewAuditEvent, NewLlmSecretRef, NewModelProfile, OwnerClusterStatus, OwnerContext,
            QuotaSnapshot, QuotaSnapshotInput, QuotaSnapshotRecord, TaskExecutionSummary,
            TaskExecutionSummaryInput, TaskExecutionSummaryRecord, User,
        },
        repo::RepoError,
    },
    resources::types::{
        DesiredResource, DesiredResourceInput, ManagedResourceIdentity, ManagedResourceKind,
    },
};

const DEFAULT_MAX_CONNECTIONS: u32 = 10;
const DEFAULT_ACQUIRE_TIMEOUT_SECS: u64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolBootstrapConfig {
    pub max_connections: u32,
    pub acquire_timeout_secs: u64,
}

impl Default for PoolBootstrapConfig {
    fn default() -> Self {
        Self {
            max_connections: DEFAULT_MAX_CONNECTIONS,
            acquire_timeout_secs: DEFAULT_ACQUIRE_TIMEOUT_SECS,
        }
    }
}

impl PoolBootstrapConfig {
    pub fn with_overrides(max_connections: Option<u32>, acquire_timeout_secs: Option<u64>) -> Self {
        Self {
            max_connections: normalize_max_connections(max_connections),
            acquire_timeout_secs: normalize_acquire_timeout_secs(acquire_timeout_secs),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PostgresRepository {
    agent: PgPool,
}

impl PostgresRepository {
    pub fn new(agent: PgPool) -> Self {
        Self { agent }
    }

    pub fn connect_lazy(database_url: &str) -> Result<Self, sqlx::Error> {
        let agent = agent_options(PoolBootstrapConfig::default()).connect_lazy(database_url)?;
        Ok(Self::new(agent))
    }

    pub fn agent(&self) -> &PgPool {
        &self.agent
    }
}

#[derive(Debug, Error)]
pub enum PostgresBootstrapError {
    #[error("database bootstrap failed: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("database migration failed: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
}

pub async fn connect(database_url: &str) -> Result<PgPool, sqlx::Error> {
    agent_options(PoolBootstrapConfig::default())
        .connect(database_url)
        .await
}

pub async fn migrate(agent: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!().run(agent).await
}

pub async fn connect_and_migrate(
    database_url: &str,
) -> Result<PostgresRepository, PostgresBootstrapError> {
    let agent = connect(database_url).await?;
    migrate(&agent).await?;
    session::migrate_session_store(&agent).await?;
    Ok(PostgresRepository::new(agent))
}

impl PostgresRepository {
    pub async fn create_company_with_owner(
        &self,
        new_owner: CreateCompanyWithOwner,
    ) -> Result<OwnerContext, RepoError> {
        let now = OffsetDateTime::now_utc();
        let company_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();

        let mut tx = self.agent.begin().await.map_err(map_repo_error)?;

        let company = sqlx::query_as::<_, Company>(
            r#"
            INSERT INTO companies (id, display_name, slug, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5)
            RETURNING id, display_name, slug, created_at, updated_at
            "#,
        )
        .bind(company_id)
        .bind(new_owner.company.display_name)
        .bind(new_owner.company.slug)
        .bind(now)
        .bind(now)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_repo_error)?;

        let user = sqlx::query_as::<_, User>(
            r#"
            INSERT INTO users (id, company_id, email_normalized, password_hash, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING id, company_id, email_normalized, password_hash, created_at, updated_at
            "#,
        )
        .bind(user_id)
        .bind(company_id)
        .bind(new_owner.owner.email_normalized)
        .bind(new_owner.owner.password_hash)
        .bind(now)
        .bind(now)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_repo_error)?;

        tx.commit().await.map_err(map_repo_error)?;

        Ok(OwnerContext { company, user })
    }

    pub async fn list_llm_secret_refs(
        &self,
        company_id: Uuid,
    ) -> Result<Vec<LlmSecretRef>, RepoError> {
        sqlx::query_as::<_, LlmSecretRef>(
            r#"
            SELECT id, company_id, name, provider, namespace, secret_name, description, created_at, updated_at
            FROM llm_secret_refs
            WHERE company_id = $1
            ORDER BY provider ASC, name ASC
            "#,
        )
        .bind(company_id)
        .fetch_all(&self.agent)
        .await
        .map_err(map_repo_error)
    }

    pub async fn llm_secret_ref_by_name(
        &self,
        company_id: Uuid,
        name: &str,
    ) -> Result<Option<LlmSecretRef>, RepoError> {
        sqlx::query_as::<_, LlmSecretRef>(
            r#"
            SELECT id, company_id, name, provider, namespace, secret_name, description, created_at, updated_at
            FROM llm_secret_refs
            WHERE company_id = $1 AND name = $2
            "#,
        )
        .bind(company_id)
        .bind(name)
        .fetch_optional(&self.agent)
        .await
        .map_err(map_repo_error)
    }

    pub async fn upsert_llm_secret_ref(
        &self,
        company_id: Uuid,
        input: NewLlmSecretRef,
    ) -> Result<LlmSecretRef, RepoError> {
        let now = OffsetDateTime::now_utc();
        sqlx::query_as::<_, LlmSecretRef>(
            r#"
            INSERT INTO llm_secret_refs
                (id, company_id, name, provider, namespace, secret_name, description, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8)
            ON CONFLICT (company_id, name)
            DO UPDATE SET
                provider = EXCLUDED.provider,
                namespace = EXCLUDED.namespace,
                secret_name = EXCLUDED.secret_name,
                description = EXCLUDED.description,
                updated_at = EXCLUDED.updated_at
            RETURNING id, company_id, name, provider, namespace, secret_name, description, created_at, updated_at
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(company_id)
        .bind(input.name)
        .bind(input.provider)
        .bind(input.namespace)
        .bind(input.secret_name)
        .bind(input.description)
        .bind(now)
        .fetch_one(&self.agent)
        .await
        .map_err(map_repo_error)
    }

    pub async fn delete_llm_secret_ref(
        &self,
        company_id: Uuid,
        name: &str,
    ) -> Result<bool, RepoError> {
        let result = sqlx::query("DELETE FROM llm_secret_refs WHERE company_id = $1 AND name = $2")
            .bind(company_id)
            .bind(name)
            .execute(&self.agent)
            .await
            .map_err(map_repo_error)?;

        Ok(result.rows_affected() == 1)
    }

    pub async fn list_model_profiles(
        &self,
        company_id: Uuid,
    ) -> Result<Vec<ModelProfile>, RepoError> {
        sqlx::query_as::<_, ModelProfile>(
            r#"
            SELECT id, company_id, name, provider, model_name, default_secret_ref, description, created_at, updated_at
            FROM model_profiles
            WHERE company_id = $1
            ORDER BY provider ASC, name ASC
            "#,
        )
        .bind(company_id)
        .fetch_all(&self.agent)
        .await
        .map_err(map_repo_error)
    }

    pub async fn model_profile_by_name(
        &self,
        company_id: Uuid,
        name: &str,
    ) -> Result<Option<ModelProfile>, RepoError> {
        sqlx::query_as::<_, ModelProfile>(
            r#"
            SELECT id, company_id, name, provider, model_name, default_secret_ref, description, created_at, updated_at
            FROM model_profiles
            WHERE company_id = $1 AND name = $2
            "#,
        )
        .bind(company_id)
        .bind(name)
        .fetch_optional(&self.agent)
        .await
        .map_err(map_repo_error)
    }

    pub async fn upsert_model_profile(
        &self,
        company_id: Uuid,
        input: NewModelProfile,
    ) -> Result<ModelProfile, RepoError> {
        let now = OffsetDateTime::now_utc();
        sqlx::query_as::<_, ModelProfile>(
            r#"
            INSERT INTO model_profiles
                (id, company_id, name, provider, model_name, default_secret_ref, description, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8)
            ON CONFLICT (company_id, name)
            DO UPDATE SET
                provider = EXCLUDED.provider,
                model_name = EXCLUDED.model_name,
                default_secret_ref = EXCLUDED.default_secret_ref,
                description = EXCLUDED.description,
                updated_at = EXCLUDED.updated_at
            RETURNING id, company_id, name, provider, model_name, default_secret_ref, description, created_at, updated_at
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(company_id)
        .bind(input.name)
        .bind(input.provider)
        .bind(input.model_name)
        .bind(input.default_secret_ref)
        .bind(input.description)
        .bind(now)
        .fetch_one(&self.agent)
        .await
        .map_err(map_repo_error)
    }

    pub async fn delete_model_profile(
        &self,
        company_id: Uuid,
        name: &str,
    ) -> Result<bool, RepoError> {
        let result = sqlx::query("DELETE FROM model_profiles WHERE company_id = $1 AND name = $2")
            .bind(company_id)
            .bind(name)
            .execute(&self.agent)
            .await
            .map_err(map_repo_error)?;

        Ok(result.rows_affected() == 1)
    }

    pub async fn company_quota_policy(
        &self,
        company_id: Uuid,
    ) -> Result<Option<CompanyQuotaPolicy>, RepoError> {
        sqlx::query_as::<_, CompanyQuotaPolicyRecord>(
            r#"
            SELECT
                company_id,
                budget_config_json,
                current_tokens,
                current_cost_microdollars,
                current_cost_usd::float8 AS current_cost_usd,
                budget_status,
                enforcement_action,
                enforcement_reason,
                captured_at,
                created_at,
                updated_at
            FROM company_quota_policies
            WHERE company_id = $1
            "#,
        )
        .bind(company_id)
        .fetch_optional(&self.agent)
        .await
        .map(|record| record.map(CompanyQuotaPolicyRecord::into_company_quota_policy))
        .map_err(map_repo_error)
    }

    pub async fn upsert_company_quota_policy(
        &self,
        company_id: Uuid,
        input: CompanyQuotaPolicyInput,
    ) -> Result<CompanyQuotaPolicy, RepoError> {
        let now = OffsetDateTime::now_utc();
        let budget_json = input
            .budget
            .map(serde_json::to_value)
            .transpose()
            .map_err(|error| RepoError::Credential(error.to_string()))?;
        sqlx::query_as::<_, CompanyQuotaPolicyRecord>(
            r#"
            INSERT INTO company_quota_policies
                (company_id, budget_config_json, current_tokens, current_cost_microdollars,
                 current_cost_usd, budget_status, enforcement_action, enforcement_reason,
                 captured_at, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $10)
            ON CONFLICT (company_id)
            DO UPDATE SET
                budget_config_json = EXCLUDED.budget_config_json,
                current_tokens = EXCLUDED.current_tokens,
                current_cost_microdollars = EXCLUDED.current_cost_microdollars,
                current_cost_usd = EXCLUDED.current_cost_usd,
                budget_status = EXCLUDED.budget_status,
                enforcement_action = EXCLUDED.enforcement_action,
                enforcement_reason = EXCLUDED.enforcement_reason,
                captured_at = EXCLUDED.captured_at,
                updated_at = EXCLUDED.updated_at
            RETURNING
                company_id,
                budget_config_json,
                current_tokens,
                current_cost_microdollars,
                current_cost_usd::float8 AS current_cost_usd,
                budget_status,
                enforcement_action,
                enforcement_reason,
                captured_at,
                created_at,
                updated_at
            "#,
        )
        .bind(company_id)
        .bind(budget_json)
        .bind(input.current_tokens)
        .bind(input.current_cost_microdollars)
        .bind(input.current_cost_usd)
        .bind(input.budget_status)
        .bind(input.enforcement_action)
        .bind(input.enforcement_reason)
        .bind(input.captured_at)
        .bind(now)
        .fetch_one(&self.agent)
        .await
        .map(CompanyQuotaPolicyRecord::into_company_quota_policy)
        .map_err(map_repo_error)
    }

    pub async fn list_company_quota_paused_agents(
        &self,
        company_id: Uuid,
    ) -> Result<Vec<CompanyQuotaPausedAgent>, RepoError> {
        sqlx::query_as::<_, CompanyQuotaPausedAgent>(
            r#"
            SELECT company_id, namespace, agent_name, paused_at
            FROM company_quota_paused_agents
            WHERE company_id = $1
            ORDER BY paused_at ASC, namespace ASC, agent_name ASC
            "#,
        )
        .bind(company_id)
        .fetch_all(&self.agent)
        .await
        .map_err(map_repo_error)
    }

    pub async fn add_company_quota_paused_agent(
        &self,
        company_id: Uuid,
        namespace: &str,
        agent_name: &str,
    ) -> Result<bool, RepoError> {
        let result = sqlx::query(
            r#"
            INSERT INTO company_quota_paused_agents (company_id, namespace, agent_name, paused_at)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT DO NOTHING
            "#,
        )
        .bind(company_id)
        .bind(namespace)
        .bind(agent_name)
        .bind(OffsetDateTime::now_utc())
        .execute(&self.agent)
        .await
        .map_err(map_repo_error)?;

        Ok(result.rows_affected() == 1)
    }

    pub async fn remove_company_quota_paused_agent(
        &self,
        company_id: Uuid,
        namespace: &str,
        agent_name: &str,
    ) -> Result<bool, RepoError> {
        let result = sqlx::query(
            "DELETE FROM company_quota_paused_agents WHERE company_id = $1 AND namespace = $2 AND agent_name = $3",
        )
        .bind(company_id)
        .bind(namespace)
        .bind(agent_name)
        .execute(&self.agent)
        .await
        .map_err(map_repo_error)?;

        Ok(result.rows_affected() == 1)
    }

    pub async fn find_user_by_email(
        &self,
        normalized_email: &str,
    ) -> Result<Option<User>, RepoError> {
        sqlx::query_as::<_, User>(
            r#"
            SELECT id, company_id, email_normalized, password_hash, created_at, updated_at
            FROM users
            WHERE email_normalized = $1
            "#,
        )
        .bind(normalized_email)
        .fetch_optional(&self.agent)
        .await
        .map_err(map_repo_error)
    }

    pub async fn current_company(&self, company_id: Uuid) -> Result<Option<Company>, RepoError> {
        sqlx::query_as::<_, Company>(
            r#"
            SELECT id, display_name, slug, created_at, updated_at
            FROM companies
            WHERE id = $1
            "#,
        )
        .bind(company_id)
        .fetch_optional(&self.agent)
        .await
        .map_err(map_repo_error)
    }

    pub async fn company_by_id(
        &self,
        owner_company_id: Uuid,
        requested_company_id: Uuid,
    ) -> Result<Option<Company>, RepoError> {
        sqlx::query_as::<_, Company>(
            r#"
            SELECT id, display_name, slug, created_at, updated_at
            FROM companies
            WHERE id = $1 AND id = $2
            "#,
        )
        .bind(owner_company_id)
        .bind(requested_company_id)
        .fetch_optional(&self.agent)
        .await
        .map_err(map_repo_error)
    }

    pub async fn find_owner_context(
        &self,
        user_id: Uuid,
        company_id: Uuid,
    ) -> Result<Option<OwnerContext>, RepoError> {
        let user = sqlx::query_as::<_, User>(
            r#"
            SELECT id, company_id, email_normalized, password_hash, created_at, updated_at
            FROM users
            WHERE id = $1 AND company_id = $2
            "#,
        )
        .bind(user_id)
        .bind(company_id)
        .fetch_optional(&self.agent)
        .await
        .map_err(map_repo_error)?;

        let Some(user) = user else {
            return Ok(None);
        };

        let company = sqlx::query_as::<_, Company>(
            r#"
            SELECT id, display_name, slug, created_at, updated_at
            FROM companies
            WHERE id = $1
            "#,
        )
        .bind(company_id)
        .fetch_optional(&self.agent)
        .await
        .map_err(map_repo_error)?;

        Ok(company.map(|company| OwnerContext { company, user }))
    }

    pub async fn first_user_for_company(
        &self,
        company_id: Uuid,
    ) -> Result<Option<User>, RepoError> {
        sqlx::query_as::<_, User>(
            r#"
            SELECT id, company_id, email_normalized, password_hash, created_at, updated_at
            FROM users
            WHERE company_id = $1
            ORDER BY created_at ASC, id ASC
            LIMIT 1
            "#,
        )
        .bind(company_id)
        .fetch_optional(&self.agent)
        .await
        .map_err(map_repo_error)
    }
}

impl PostgresRepository {
    pub async fn create_or_rotate_cluster_install(
        &self,
        company_id: Uuid,
        install: ClusterInstallInput,
        raw_bootstrap_credential: &str,
    ) -> Result<ClusterInstall, RepoError> {
        let now = OffsetDateTime::now_utc();
        let bootstrap_credential_hash = password::hash_password(raw_bootstrap_credential)
            .map_err(|err| RepoError::Credential(err.to_string()))?;
        let placeholder_credential = format!("hp-cluster-placeholder-{}", Uuid::new_v4().simple());
        let credential_hash = password::hash_password(&placeholder_credential)
            .map_err(|err| RepoError::Credential(err.to_string()))?;

        sqlx::query_as::<_, ClusterInstall>(
            r#"
            INSERT INTO clusters (
                cluster_id,
                company_id,
                cluster_name,
                namespace,
                helm_release_name,
                credential_hash,
                bootstrap_credential_hash,
                created_at,
                updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            ON CONFLICT (company_id)
            DO UPDATE SET
                cluster_name = EXCLUDED.cluster_name,
                namespace = EXCLUDED.namespace,
                helm_release_name = EXCLUDED.helm_release_name,
                bootstrap_credential_hash = EXCLUDED.bootstrap_credential_hash,
                updated_at = EXCLUDED.updated_at
            RETURNING
                cluster_id,
                company_id,
                cluster_name,
                namespace,
                helm_release_name,
                credential_hash,
                bootstrap_credential_hash,
                registered_at,
                last_heartbeat_at,
                kubernetes_version,
                operator_version,
                created_at,
                updated_at
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(company_id)
        .bind(install.cluster_name)
        .bind(install.namespace)
        .bind(install.helm_release_name)
        .bind(credential_hash)
        .bind(bootstrap_credential_hash)
        .bind(now)
        .bind(now)
        .fetch_one(&self.agent)
        .await
        .map_err(map_repo_error)
    }

    pub async fn create_or_update_cluster_install_metadata(
        &self,
        company_id: Uuid,
        install: ClusterInstallInput,
    ) -> Result<ClusterInstall, RepoError> {
        let now = OffsetDateTime::now_utc();
        let placeholder_credential = format!("hp-bootstrap-{}", Uuid::new_v4().simple());
        let credential_hash = password::hash_password(&placeholder_credential)
            .map_err(|err| RepoError::Credential(err.to_string()))?;

        sqlx::query_as::<_, ClusterInstall>(
            r#"
            INSERT INTO clusters (
                cluster_id,
                company_id,
                cluster_name,
                namespace,
                helm_release_name,
                credential_hash,
                bootstrap_credential_hash,
                created_at,
                updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, NULL, $7, $8)
            ON CONFLICT (company_id)
            DO UPDATE SET
                cluster_name = EXCLUDED.cluster_name,
                namespace = EXCLUDED.namespace,
                helm_release_name = EXCLUDED.helm_release_name,
                updated_at = EXCLUDED.updated_at
            RETURNING
                cluster_id,
                company_id,
                cluster_name,
                namespace,
                helm_release_name,
                credential_hash,
                bootstrap_credential_hash,
                registered_at,
                last_heartbeat_at,
                kubernetes_version,
                operator_version,
                created_at,
                updated_at
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(company_id)
        .bind(install.cluster_name)
        .bind(install.namespace)
        .bind(install.helm_release_name)
        .bind(credential_hash)
        .bind(now)
        .bind(now)
        .fetch_one(&self.agent)
        .await
        .map_err(map_repo_error)
    }

    pub async fn owner_cluster_status(
        &self,
        company_id: Uuid,
    ) -> Result<Option<OwnerClusterStatus>, RepoError> {
        sqlx::query_as::<_, ClusterInstall>(
            r#"
            SELECT
                cluster_id,
                company_id,
                cluster_name,
                namespace,
                helm_release_name,
                credential_hash,
                bootstrap_credential_hash,
                registered_at,
                last_heartbeat_at,
                kubernetes_version,
                operator_version,
                created_at,
                updated_at
            FROM clusters
            WHERE company_id = $1
            "#,
        )
        .bind(company_id)
        .fetch_optional(&self.agent)
        .await
        .map(|cluster| cluster.map(|cluster| cluster.owner_status()))
        .map_err(map_repo_error)
    }

    pub async fn authenticate_cluster_credential(
        &self,
        cluster_id: Uuid,
        raw_credential: &str,
    ) -> Result<Option<AuthenticatedCluster>, RepoError> {
        let cluster = sqlx::query_as::<_, ClusterInstall>(
            r#"
            SELECT
                cluster_id,
                company_id,
                cluster_name,
                namespace,
                helm_release_name,
                credential_hash,
                bootstrap_credential_hash,
                registered_at,
                last_heartbeat_at,
                kubernetes_version,
                operator_version,
                created_at,
                updated_at
            FROM clusters
            WHERE cluster_id = $1
            "#,
        )
        .bind(cluster_id)
        .fetch_optional(&self.agent)
        .await
        .map_err(map_repo_error)?;

        let Some(cluster) = cluster else {
            return Ok(None);
        };

        let verified = password::verify_password(raw_credential, &cluster.credential_hash)
            .map_err(|err| RepoError::Credential(err.to_string()))?;
        if !verified {
            return Ok(None);
        }

        Ok(Some(cluster.authenticated_cluster()))
    }

    pub async fn authenticate_bootstrap_cluster_credential(
        &self,
        cluster_id: Uuid,
        raw_credential: &str,
    ) -> Result<Option<AuthenticatedCluster>, RepoError> {
        let cluster = sqlx::query_as::<_, ClusterInstall>(
            r#"
            SELECT
                cluster_id,
                company_id,
                cluster_name,
                namespace,
                helm_release_name,
                credential_hash,
                bootstrap_credential_hash,
                registered_at,
                last_heartbeat_at,
                kubernetes_version,
                operator_version,
                created_at,
                updated_at
            FROM clusters
            WHERE cluster_id = $1
            "#,
        )
        .bind(cluster_id)
        .fetch_optional(&self.agent)
        .await
        .map_err(map_repo_error)?;

        let Some(cluster) = cluster else {
            return Ok(None);
        };

        let Some(bootstrap_credential_hash) = cluster.bootstrap_credential_hash.as_deref() else {
            return Ok(None);
        };

        let verified = password::verify_password(raw_credential, bootstrap_credential_hash)
            .map_err(|err| RepoError::Credential(err.to_string()))?;
        if !verified {
            return Ok(None);
        }

        Ok(Some(cluster.authenticated_cluster()))
    }

    pub async fn record_cluster_registration(
        &self,
        cluster_id: Uuid,
        cluster_name: String,
        registration: ConnectorRegistrationPayload,
        raw_cluster_credential: Option<&str>,
    ) -> Result<Option<ClusterConnection>, RepoError> {
        let now = OffsetDateTime::now_utc();
        let next_credential_hash = raw_cluster_credential
            .map(password::hash_password)
            .transpose()
            .map_err(|err| RepoError::Credential(err.to_string()))?;

        sqlx::query_as::<_, ClusterInstall>(
            r#"
            UPDATE clusters
            SET
                cluster_name = $2,
                namespace = $3,
                helm_release_name = $4,
                registered_at = COALESCE(registered_at, $5),
                last_heartbeat_at = $5,
                kubernetes_version = $6,
                operator_version = $7,
                credential_hash = COALESCE($8, credential_hash),
                bootstrap_credential_hash = CASE
                    WHEN $8 IS NULL THEN bootstrap_credential_hash
                    ELSE NULL
                END,
                updated_at = $5
            WHERE cluster_id = $1
            RETURNING
                cluster_id,
                company_id,
                cluster_name,
                namespace,
                helm_release_name,
                credential_hash,
                bootstrap_credential_hash,
                registered_at,
                last_heartbeat_at,
                kubernetes_version,
                operator_version,
                created_at,
                updated_at
            "#,
        )
        .bind(cluster_id)
        .bind(cluster_name)
        .bind(registration.namespace)
        .bind(registration.helm_release_name)
        .bind(now)
        .bind(registration.kubernetes_version)
        .bind(registration.operator_version)
        .bind(next_credential_hash)
        .fetch_optional(&self.agent)
        .await
        .map(|cluster| cluster.map(|cluster| cluster.connection()))
        .map_err(map_repo_error)
    }

    pub async fn record_cluster_heartbeat(
        &self,
        cluster_id: Uuid,
        heartbeat: ConnectorHeartbeatPayload,
    ) -> Result<Option<ClusterConnection>, RepoError> {
        let now = OffsetDateTime::now_utc();

        sqlx::query_as::<_, ClusterInstall>(
            r#"
            UPDATE clusters
            SET
                last_heartbeat_at = $2,
                kubernetes_version = COALESCE($3, kubernetes_version),
                operator_version = COALESCE($4, operator_version),
                updated_at = $2
            WHERE cluster_id = $1
            RETURNING
                cluster_id,
                company_id,
                cluster_name,
                namespace,
                helm_release_name,
                credential_hash,
                bootstrap_credential_hash,
                registered_at,
                last_heartbeat_at,
                kubernetes_version,
                operator_version,
                created_at,
                updated_at
            "#,
        )
        .bind(cluster_id)
        .bind(now)
        .bind(heartbeat.kubernetes_version)
        .bind(heartbeat.operator_version)
        .fetch_optional(&self.agent)
        .await
        .map(|cluster| cluster.map(|cluster| cluster.connection()))
        .map_err(map_repo_error)
    }

    pub async fn record_cluster_rbac_preflight_report(
        &self,
        cluster_id: Uuid,
        report: &RbacPreflightReport,
    ) -> Result<bool, RepoError> {
        let report_json = serde_json::to_value(report)
            .map_err(|error| RepoError::Serialization(error.to_string()))?;
        let now = OffsetDateTime::now_utc();

        let result = sqlx::query(
            r#"
            INSERT INTO cluster_rbac_preflight_reports (
                cluster_id,
                company_id,
                report_json,
                reported_at,
                created_at,
                updated_at
            )
            SELECT
                c.cluster_id,
                c.company_id,
                $2,
                $3,
                $4,
                $4
            FROM clusters c
            WHERE c.cluster_id = $1
            ON CONFLICT (cluster_id)
            DO UPDATE SET
                report_json = EXCLUDED.report_json,
                reported_at = EXCLUDED.reported_at,
                updated_at = EXCLUDED.updated_at
            "#,
        )
        .bind(cluster_id)
        .bind(report_json)
        .bind(report.reported_at)
        .bind(now)
        .execute(&self.agent)
        .await
        .map_err(map_repo_error)?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn owner_rbac_preflight_report(
        &self,
        company_id: Uuid,
    ) -> Result<Option<RbacPreflightReport>, RepoError> {
        let record = sqlx::query_scalar::<_, Value>(
            r#"
            SELECT report_json
            FROM cluster_rbac_preflight_reports
            WHERE company_id = $1
            ORDER BY reported_at DESC
            LIMIT 1
            "#,
        )
        .bind(company_id)
        .fetch_optional(&self.agent)
        .await
        .map_err(map_repo_error)?;

        record
            .map(|value| {
                serde_json::from_value::<RbacPreflightReport>(value)
                    .map_err(|error| RepoError::Serialization(error.to_string()))
            })
            .transpose()
    }
}

impl PostgresRepository {
    pub async fn list_desired_resources(
        &self,
        company_id: Uuid,
        kind: Option<ManagedResourceKind>,
    ) -> Result<Vec<DesiredResource>, RepoError> {
        let records = sqlx::query_as::<_, DesiredResourceRecord>(
            r#"
            SELECT
                company_id,
                kind,
                namespace,
                name,
                spec_json,
                annotations_json,
                desired_revision,
                sync_state,
                last_synced_revision,
                last_synced_at,
                last_sync_error,
                deleted_at,
                created_at,
                updated_at
            FROM desired_resources
            WHERE company_id = $1
              AND deleted_at IS NULL
              AND ($2::text IS NULL OR kind = $2)
            ORDER BY kind, namespace, name
            "#,
        )
        .bind(company_id)
        .bind(kind.map(ManagedResourceKind::as_str))
        .fetch_all(&self.agent)
        .await
        .map_err(map_repo_error)?;

        Ok(records
            .into_iter()
            .map(DesiredResourceRecord::into_desired_resource)
            .collect())
    }

    pub async fn desired_resource_by_identity(
        &self,
        company_id: Uuid,
        identity: &ManagedResourceIdentity,
    ) -> Result<Option<DesiredResource>, RepoError> {
        sqlx::query_as::<_, DesiredResourceRecord>(
            r#"
            SELECT
                company_id,
                kind,
                namespace,
                name,
                spec_json,
                annotations_json,
                desired_revision,
                sync_state,
                last_synced_revision,
                last_synced_at,
                last_sync_error,
                deleted_at,
                created_at,
                updated_at
            FROM desired_resources
            WHERE company_id = $1
              AND kind = $2
              AND namespace = $3
              AND name = $4
              AND deleted_at IS NULL
            "#,
        )
        .bind(company_id)
        .bind(identity.kind.as_str())
        .bind(&identity.namespace)
        .bind(&identity.name)
        .fetch_optional(&self.agent)
        .await
        .map(|record| record.map(DesiredResourceRecord::into_desired_resource))
        .map_err(map_repo_error)
    }

    pub async fn upsert_desired_resource(
        &self,
        company_id: Uuid,
        resource: DesiredResourceInput,
    ) -> Result<DesiredResource, RepoError> {
        let now = OffsetDateTime::now_utc();
        let identity = resource.identity;

        sqlx::query_as::<_, DesiredResourceRecord>(
            r#"
            INSERT INTO desired_resources (
                company_id,
                kind,
                namespace,
                name,
                spec_json,
                annotations_json,
                sync_state,
                created_at,
                updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, 'pending', $7, $7)
            ON CONFLICT (company_id, kind, namespace, name)
            DO UPDATE SET
                spec_json = EXCLUDED.spec_json,
                annotations_json = EXCLUDED.annotations_json,
                desired_revision = nextval('desired_resource_revision_seq'),
                sync_state = 'pending',
                last_synced_revision = NULL,
                last_synced_at = NULL,
                last_sync_error = NULL,
                deleted_at = NULL,
                updated_at = EXCLUDED.updated_at
            RETURNING
                company_id,
                kind,
                namespace,
                name,
                spec_json,
                annotations_json,
                desired_revision,
                sync_state,
                last_synced_revision,
                last_synced_at,
                last_sync_error,
                deleted_at,
                created_at,
                updated_at
            "#,
        )
        .bind(company_id)
        .bind(identity.kind.as_str())
        .bind(identity.namespace)
        .bind(identity.name)
        .bind(resource.spec)
        .bind(
            serde_json::to_value(resource.annotations)
                .map_err(|error| RepoError::Serialization(error.to_string()))?,
        )
        .bind(now)
        .fetch_one(&self.agent)
        .await
        .map(DesiredResourceRecord::into_desired_resource)
        .map_err(map_repo_error)
    }

    pub async fn mark_desired_resource_deleted(
        &self,
        company_id: Uuid,
        identity: &ManagedResourceIdentity,
    ) -> Result<Option<DesiredResource>, RepoError> {
        let now = OffsetDateTime::now_utc();

        sqlx::query_as::<_, DesiredResourceRecord>(
            r#"
            UPDATE desired_resources
            SET
                desired_revision = nextval('desired_resource_revision_seq'),
                sync_state = 'pending',
                last_synced_revision = NULL,
                last_synced_at = NULL,
                last_sync_error = NULL,
                deleted_at = $5,
                updated_at = $5
            WHERE company_id = $1
              AND kind = $2
              AND namespace = $3
              AND name = $4
              AND deleted_at IS NULL
            RETURNING
                company_id,
                kind,
                namespace,
                name,
                spec_json,
                annotations_json,
                desired_revision,
                sync_state,
                last_synced_revision,
                last_synced_at,
                last_sync_error,
                deleted_at,
                created_at,
                updated_at
            "#,
        )
        .bind(company_id)
        .bind(identity.kind.as_str())
        .bind(&identity.namespace)
        .bind(&identity.name)
        .bind(now)
        .fetch_optional(&self.agent)
        .await
        .map(|record| record.map(DesiredResourceRecord::into_desired_resource))
        .map_err(map_repo_error)
    }

    pub async fn list_desired_resource_changes(
        &self,
        company_id: Uuid,
        after_revision: Option<i64>,
        limit: usize,
    ) -> Result<Vec<DesiredResource>, RepoError> {
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let records = sqlx::query_as::<_, DesiredResourceRecord>(
            r#"
            SELECT
                company_id,
                kind,
                namespace,
                name,
                spec_json,
                annotations_json,
                desired_revision,
                sync_state,
                last_synced_revision,
                last_synced_at,
                last_sync_error,
                deleted_at,
                created_at,
                updated_at
            FROM desired_resources
            WHERE company_id = $1
              AND desired_revision > COALESCE($2, 0)
            ORDER BY desired_revision ASC, kind, namespace, name
            LIMIT $3
            "#,
        )
        .bind(company_id)
        .bind(after_revision)
        .bind(limit)
        .fetch_all(&self.agent)
        .await
        .map_err(map_repo_error)?;

        Ok(records
            .into_iter()
            .map(DesiredResourceRecord::into_desired_resource)
            .collect())
    }

    pub async fn record_desired_resource_sync(
        &self,
        company_id: Uuid,
        sync: DesiredResourceSyncUpdate,
    ) -> Result<Option<DesiredResource>, RepoError> {
        sqlx::query_as::<_, DesiredResourceRecord>(
            r#"
            UPDATE desired_resources
            SET
                sync_state = $5,
                last_synced_revision = $6,
                last_synced_at = $7,
                last_sync_error = $8,
                updated_at = $7
            WHERE company_id = $1
              AND kind = $2
              AND namespace = $3
              AND name = $4
              AND desired_revision = $6
            RETURNING
                company_id,
                kind,
                namespace,
                name,
                spec_json,
                annotations_json,
                desired_revision,
                sync_state,
                last_synced_revision,
                last_synced_at,
                last_sync_error,
                deleted_at,
                created_at,
                updated_at
            "#,
        )
        .bind(company_id)
        .bind(sync.identity.kind.as_str())
        .bind(&sync.identity.namespace)
        .bind(&sync.identity.name)
        .bind(sync.sync_state.as_str())
        .bind(sync.desired_revision)
        .bind(sync.last_synced_at)
        .bind(sync.last_sync_error)
        .fetch_optional(&self.agent)
        .await
        .map(|record| record.map(DesiredResourceRecord::into_desired_resource))
        .map_err(map_repo_error)
    }
}

impl PostgresRepository {
    pub async fn upsert_quota_snapshots(
        &self,
        company_id: Uuid,
        snapshots: Vec<QuotaSnapshotInput>,
    ) -> Result<Vec<QuotaSnapshot>, RepoError> {
        if snapshots.is_empty() {
            return Ok(Vec::new());
        }

        let now = OffsetDateTime::now_utc();
        let mut tx = self.agent.begin().await.map_err(map_repo_error)?;
        let mut records = Vec::with_capacity(snapshots.len());

        for snapshot in snapshots {
            let record = sqlx::query_as::<_, QuotaSnapshotRecord>(
                r#"
                INSERT INTO quota_snapshots (
                    company_id,
                    agent_namespace,
                    agent_name,
                    budget_config_json,
                    current_tokens,
                    current_cost_microdollars,
                    current_cost_usd,
                    budget_status,
                    enforcement_action,
                    enforcement_reason,
                    source_kind,
                    source_ref,
                    captured_at,
                    created_at,
                    updated_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $14)
                ON CONFLICT (company_id, agent_namespace, agent_name)
                DO UPDATE SET
                    budget_config_json = EXCLUDED.budget_config_json,
                    current_tokens = EXCLUDED.current_tokens,
                    current_cost_microdollars = EXCLUDED.current_cost_microdollars,
                    current_cost_usd = EXCLUDED.current_cost_usd,
                    budget_status = EXCLUDED.budget_status,
                    enforcement_action = EXCLUDED.enforcement_action,
                    enforcement_reason = EXCLUDED.enforcement_reason,
                    source_kind = EXCLUDED.source_kind,
                    source_ref = EXCLUDED.source_ref,
                    captured_at = EXCLUDED.captured_at,
                    updated_at = EXCLUDED.updated_at
                RETURNING
                    company_id,
                    agent_namespace,
                    agent_name,
                    budget_config_json,
                    current_tokens,
                    current_cost_microdollars,
                    current_cost_usd,
                    budget_status,
                    enforcement_action,
                    enforcement_reason,
                    source_kind,
                    source_ref,
                    captured_at,
                    created_at,
                    updated_at
                "#,
            )
            .bind(company_id)
            .bind(snapshot.agent_namespace)
            .bind(snapshot.agent_name)
            .bind(snapshot.budget_config_json)
            .bind(snapshot.current_tokens)
            .bind(snapshot.current_cost_microdollars)
            .bind(snapshot.current_cost_usd)
            .bind(snapshot.budget_status)
            .bind(snapshot.enforcement_action)
            .bind(snapshot.enforcement_reason)
            .bind(snapshot.source_kind)
            .bind(snapshot.source_ref)
            .bind(snapshot.captured_at)
            .bind(now)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_repo_error)?;

            records.push(record);
        }

        tx.commit().await.map_err(map_repo_error)?;

        Ok(records
            .into_iter()
            .map(QuotaSnapshotRecord::into_quota_snapshot)
            .collect())
    }

    pub async fn latest_quota_snapshot_for_agent(
        &self,
        company_id: Uuid,
        agent_namespace: &str,
        agent_name: &str,
    ) -> Result<Option<QuotaSnapshot>, RepoError> {
        sqlx::query_as::<_, QuotaSnapshotRecord>(
            r#"
            SELECT
                company_id,
                agent_namespace,
                agent_name,
                budget_config_json,
                current_tokens,
                current_cost_microdollars,
                current_cost_usd,
                budget_status,
                enforcement_action,
                enforcement_reason,
                source_kind,
                source_ref,
                captured_at,
                created_at,
                updated_at
            FROM quota_snapshots
            WHERE company_id = $1
              AND agent_namespace = $2
              AND agent_name = $3
            ORDER BY captured_at DESC
            LIMIT 1
            "#,
        )
        .bind(company_id)
        .bind(agent_namespace)
        .bind(agent_name)
        .fetch_optional(&self.agent)
        .await
        .map(|record| record.map(QuotaSnapshotRecord::into_quota_snapshot))
        .map_err(map_repo_error)
    }

    pub async fn list_latest_quota_snapshots_for_company(
        &self,
        company_id: Uuid,
    ) -> Result<Vec<QuotaSnapshot>, RepoError> {
        let records = sqlx::query_as::<_, QuotaSnapshotRecord>(
            r#"
            SELECT
                company_id,
                agent_namespace,
                agent_name,
                budget_config_json,
                current_tokens,
                current_cost_microdollars,
                current_cost_usd,
                budget_status,
                enforcement_action,
                enforcement_reason,
                source_kind,
                source_ref,
                captured_at,
                created_at,
                updated_at
            FROM quota_snapshots
            WHERE company_id = $1
            ORDER BY agent_namespace ASC, agent_name ASC
            "#,
        )
        .bind(company_id)
        .fetch_all(&self.agent)
        .await
        .map_err(map_repo_error)?;

        Ok(records
            .into_iter()
            .map(QuotaSnapshotRecord::into_quota_snapshot)
            .collect())
    }

    pub async fn upsert_task_execution_summaries(
        &self,
        company_id: Uuid,
        summaries: Vec<TaskExecutionSummaryInput>,
    ) -> Result<Vec<TaskExecutionSummary>, RepoError> {
        if summaries.is_empty() {
            return Ok(Vec::new());
        }

        let now = OffsetDateTime::now_utc();
        let mut tx = self.agent.begin().await.map_err(map_repo_error)?;
        let mut records = Vec::with_capacity(summaries.len());

        for summary in summaries {
            let record = sqlx::query_as::<_, TaskExecutionSummaryRecord>(
                r#"
                INSERT INTO task_execution_summaries (
                    company_id,
                    task_namespace,
                    agent_name,
                    task_name,
                    history_ref,
                    attempt,
                    approval_decision_id,
                    last_run_cost_usd,
                    last_run_duration_secs,
                    run_count,
                    recovery_mode,
                    recovery_summary,
                    budget_tokens_used,
                    budget_cost_used_usd,
                    budget_action,
                    summary_timestamp,
                    captured_at,
                    created_at,
                    updated_at
                )
                VALUES (
                    $1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
                    $11, $12, $13, $14, $15, $16, $17, $18, $18
                )
                ON CONFLICT (company_id, history_ref)
                DO UPDATE SET
                    task_namespace = EXCLUDED.task_namespace,
                    agent_name = EXCLUDED.agent_name,
                    task_name = EXCLUDED.task_name,
                    attempt = EXCLUDED.attempt,
                    approval_decision_id = EXCLUDED.approval_decision_id,
                    last_run_cost_usd = EXCLUDED.last_run_cost_usd,
                    last_run_duration_secs = EXCLUDED.last_run_duration_secs,
                    run_count = EXCLUDED.run_count,
                    recovery_mode = EXCLUDED.recovery_mode,
                    recovery_summary = EXCLUDED.recovery_summary,
                    budget_tokens_used = EXCLUDED.budget_tokens_used,
                    budget_cost_used_usd = EXCLUDED.budget_cost_used_usd,
                    budget_action = EXCLUDED.budget_action,
                    summary_timestamp = EXCLUDED.summary_timestamp,
                    captured_at = EXCLUDED.captured_at,
                    updated_at = EXCLUDED.updated_at
                RETURNING
                    company_id,
                    task_namespace,
                    agent_name,
                    task_name,
                    history_ref,
                    attempt,
                    approval_decision_id,
                    last_run_cost_usd,
                    last_run_duration_secs,
                    run_count,
                    recovery_mode,
                    recovery_summary,
                    budget_tokens_used,
                    budget_cost_used_usd,
                    budget_action,
                    summary_timestamp,
                    captured_at,
                    created_at,
                    updated_at
                "#,
            )
            .bind(company_id)
            .bind(summary.task_namespace)
            .bind(summary.agent_name)
            .bind(summary.task_name)
            .bind(summary.history_ref)
            .bind(summary.attempt)
            .bind(summary.approval_decision_id)
            .bind(summary.last_run_cost_usd)
            .bind(summary.last_run_duration_secs)
            .bind(summary.run_count)
            .bind(summary.recovery_mode)
            .bind(summary.recovery_summary)
            .bind(summary.budget_tokens_used)
            .bind(summary.budget_cost_used_usd)
            .bind(summary.budget_action)
            .bind(summary.summary_timestamp)
            .bind(summary.captured_at)
            .bind(now)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_repo_error)?;

            records.push(record);
        }

        tx.commit().await.map_err(map_repo_error)?;

        Ok(records
            .into_iter()
            .map(TaskExecutionSummaryRecord::into_task_execution_summary)
            .collect())
    }

    pub async fn list_recent_task_execution_summaries(
        &self,
        company_id: Uuid,
        limit: usize,
    ) -> Result<Vec<TaskExecutionSummary>, RepoError> {
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let records = sqlx::query_as::<_, TaskExecutionSummaryRecord>(
            r#"
            SELECT
                company_id,
                task_namespace,
                agent_name,
                task_name,
                history_ref,
                attempt,
                approval_decision_id,
                last_run_cost_usd,
                last_run_duration_secs,
                run_count,
                recovery_mode,
                recovery_summary,
                budget_tokens_used,
                budget_cost_used_usd,
                budget_action,
                summary_timestamp,
                captured_at,
                created_at,
                updated_at
            FROM task_execution_summaries
            WHERE company_id = $1
            ORDER BY summary_timestamp DESC, captured_at DESC
            LIMIT $2
            "#,
        )
        .bind(company_id)
        .bind(limit)
        .fetch_all(&self.agent)
        .await
        .map_err(map_repo_error)?;

        Ok(records
            .into_iter()
            .map(TaskExecutionSummaryRecord::into_task_execution_summary)
            .collect())
    }

    pub async fn list_task_execution_summaries_for_task(
        &self,
        company_id: Uuid,
        task_namespace: &str,
        task_name: &str,
        limit: usize,
    ) -> Result<Vec<TaskExecutionSummary>, RepoError> {
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let records = sqlx::query_as::<_, TaskExecutionSummaryRecord>(
            r#"
            SELECT
                company_id,
                task_namespace,
                agent_name,
                task_name,
                history_ref,
                attempt,
                approval_decision_id,
                last_run_cost_usd,
                last_run_duration_secs,
                run_count,
                recovery_mode,
                recovery_summary,
                budget_tokens_used,
                budget_cost_used_usd,
                budget_action,
                summary_timestamp,
                captured_at,
                created_at,
                updated_at
            FROM task_execution_summaries
            WHERE company_id = $1
              AND task_namespace = $2
              AND task_name = $3
            ORDER BY summary_timestamp DESC, captured_at DESC
            LIMIT $4
            "#,
        )
        .bind(company_id)
        .bind(task_namespace)
        .bind(task_name)
        .bind(limit)
        .fetch_all(&self.agent)
        .await
        .map_err(map_repo_error)?;

        Ok(records
            .into_iter()
            .map(TaskExecutionSummaryRecord::into_task_execution_summary)
            .collect())
    }

    pub async fn append_audit_event(
        &self,
        company_id: Uuid,
        event: NewAuditEvent,
    ) -> Result<AuditEvent, RepoError> {
        let now = OffsetDateTime::now_utc();
        sqlx::query_as::<_, AuditEventRecord>(
            r#"
            INSERT INTO audit_events (
                company_id,
                actor_type,
                actor_id,
                event_type,
                outcome,
                target_kind,
                target_namespace,
                target_name,
                payload_json,
                occurred_at,
                created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            RETURNING
                id,
                company_id,
                actor_type,
                actor_id,
                event_type,
                outcome,
                target_kind,
                target_namespace,
                target_name,
                payload_json,
                occurred_at,
                created_at
            "#,
        )
        .bind(company_id)
        .bind(event.actor_type)
        .bind(event.actor_id)
        .bind(event.event_type)
        .bind(event.outcome)
        .bind(event.target_kind)
        .bind(event.target_namespace)
        .bind(event.target_name)
        .bind(event.payload_json)
        .bind(event.occurred_at)
        .bind(now)
        .fetch_one(&self.agent)
        .await
        .map(AuditEventRecord::into_audit_event)
        .map_err(map_repo_error)
    }

    pub async fn record_task_decision_with_audit(
        &self,
        decision: crate::db::models::NewTaskDecision,
        audit_company_id: Uuid,
        audit_event: NewAuditEvent,
    ) -> Result<i64, RepoError> {
        let mut tx = self.agent.begin().await.map_err(map_repo_error)?;

        let revision: i64 = sqlx::query_scalar(
            r#"
            SELECT nextval('task_decisions_revision_seq')
            "#,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(map_repo_error)?;

        sqlx::query(
            r#"
            INSERT INTO task_decisions
                (id, company_id, cluster_id, revision, kind, namespace, name,
                 action, actor_user_id, actor_email, reason)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
        )
        .bind(decision.id)
        .bind(decision.company_id)
        .bind(decision.cluster_id)
        .bind(revision)
        .bind(&decision.kind)
        .bind(&decision.namespace)
        .bind(&decision.name)
        .bind(decision.action.as_str())
        .bind(decision.actor_user_id)
        .bind(&decision.actor_email)
        .bind(&decision.reason)
        .execute(&mut *tx)
        .await
        .map_err(map_repo_error)?;

        let now = OffsetDateTime::now_utc();
        sqlx::query_as::<_, AuditEventRecord>(
            r#"
            INSERT INTO audit_events (
                company_id,
                actor_type,
                actor_id,
                event_type,
                outcome,
                target_kind,
                target_namespace,
                target_name,
                payload_json,
                occurred_at,
                created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            RETURNING
                id,
                company_id,
                actor_type,
                actor_id,
                event_type,
                outcome,
                target_kind,
                target_namespace,
                target_name,
                payload_json,
                occurred_at,
                created_at
            "#,
        )
        .bind(audit_company_id)
        .bind(audit_event.actor_type)
        .bind(audit_event.actor_id)
        .bind(audit_event.event_type)
        .bind(audit_event.outcome)
        .bind(audit_event.target_kind)
        .bind(audit_event.target_namespace)
        .bind(audit_event.target_name)
        .bind(audit_event.payload_json)
        .bind(audit_event.occurred_at)
        .bind(now)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_repo_error)?;

        tx.commit().await.map_err(map_repo_error)?;
        Ok(revision)
    }

    pub async fn list_recent_audit_events(
        &self,
        company_id: Uuid,
        event_type: Option<&str>,
        actor_type: Option<&str>,
        target_kind: Option<&str>,
        limit: usize,
    ) -> Result<Vec<AuditEvent>, RepoError> {
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let records = sqlx::query_as::<_, AuditEventRecord>(
            r#"
            SELECT
                id,
                company_id,
                actor_type,
                actor_id,
                event_type,
                outcome,
                target_kind,
                target_namespace,
                target_name,
                payload_json,
                occurred_at,
                created_at
            FROM audit_events
            WHERE company_id = $1
              AND ($2::TEXT IS NULL OR event_type = $2)
              AND ($3::TEXT IS NULL OR actor_type = $3)
              AND ($4::TEXT IS NULL OR target_kind = $4)
            ORDER BY occurred_at DESC, id DESC
            LIMIT $5
            "#,
        )
        .bind(company_id)
        .bind(event_type)
        .bind(actor_type)
        .bind(target_kind)
        .bind(limit)
        .fetch_all(&self.agent)
        .await
        .map_err(map_repo_error)?;

        Ok(records
            .into_iter()
            .map(AuditEventRecord::into_audit_event)
            .collect())
    }

    /// Record a new task decision and assign it the next per-cluster revision.
    pub async fn record_task_decision(
        &self,
        decision: crate::db::models::NewTaskDecision,
    ) -> Result<i64, RepoError> {
        let revision: i64 = sqlx::query_scalar(
            r#"
            SELECT nextval('task_decisions_revision_seq')
            "#,
        )
        .fetch_one(&self.agent)
        .await
        .map_err(map_repo_error)?;

        sqlx::query(
            r#"
            INSERT INTO task_decisions
                (id, company_id, cluster_id, revision, kind, namespace, name,
                 action, actor_user_id, actor_email, reason)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
        )
        .bind(decision.id)
        .bind(decision.company_id)
        .bind(decision.cluster_id)
        .bind(revision)
        .bind(&decision.kind)
        .bind(&decision.namespace)
        .bind(&decision.name)
        .bind(decision.action.as_str())
        .bind(decision.actor_user_id)
        .bind(&decision.actor_email)
        .bind(&decision.reason)
        .execute(&self.agent)
        .await
        .map_err(map_repo_error)?;

        Ok(revision)
    }

    /// Return unapplied decisions for a cluster with revision > after_revision, ordered ascending.
    pub async fn list_unapplied_decisions(
        &self,
        cluster_id: Uuid,
        after_revision: i64,
        limit: i64,
    ) -> Result<Vec<crate::db::models::TaskDecision>, RepoError> {
        struct Row {
            id: Uuid,
            revision: i64,
            kind: String,
            namespace: String,
            name: String,
            action: String,
            actor_email: String,
            reason: Option<String>,
            created_at: OffsetDateTime,
        }

        impl sqlx::FromRow<'_, sqlx::postgres::PgRow> for Row {
            fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
                use sqlx::Row as _;
                Ok(Self {
                    id: row.try_get("id")?,
                    revision: row.try_get("revision")?,
                    kind: row.try_get("kind")?,
                    namespace: row.try_get("namespace")?,
                    name: row.try_get("name")?,
                    action: row.try_get("action")?,
                    actor_email: row.try_get("actor_email")?,
                    reason: row.try_get("reason")?,
                    created_at: row.try_get("created_at")?,
                })
            }
        }

        let rows = sqlx::query_as::<_, Row>(
            r#"
            SELECT id, revision, kind, namespace, name, action, actor_email, reason, created_at
            FROM task_decisions
            WHERE cluster_id = $1
              AND revision > $2
              AND applied_at IS NULL
            ORDER BY revision ASC
            LIMIT $3
            "#,
        )
        .bind(cluster_id)
        .bind(after_revision)
        .bind(limit)
        .fetch_all(&self.agent)
        .await
        .map_err(map_repo_error)?;

        rows.into_iter()
            .map(|row| {
                let action = row
                    .action
                    .parse::<crate::db::types::TaskDecisionAction>()
                    .map_err(RepoError::Credential)?;
                Ok(crate::db::models::TaskDecision {
                    id: row.id,
                    revision: row.revision,
                    kind: row.kind,
                    namespace: row.namespace,
                    name: row.name,
                    action,
                    actor_email: row.actor_email,
                    reason: row.reason,
                    created_at: row.created_at,
                })
            })
            .collect()
    }

    /// Mark a decision as applied (or failed) by the connector.
    pub async fn mark_decision_applied(
        &self,
        cluster_id: Uuid,
        decision_id: Uuid,
        apply_error: Option<String>,
    ) -> Result<(), RepoError> {
        let result = sqlx::query(
            r#"
            UPDATE task_decisions
            SET applied_at = now(), apply_error = $3
            WHERE cluster_id = $1 AND id = $2
            "#,
        )
        .bind(cluster_id)
        .bind(decision_id)
        .bind(apply_error)
        .execute(&self.agent)
        .await
        .map_err(map_repo_error)?;
        if result.rows_affected() != 1 {
            return Err(RepoError::Conflict(
                "task decision was not found for cluster",
            ));
        }
        Ok(())
    }

    /// List all tasks currently awaiting approval for a company, newest first.
    pub async fn list_pending_approvals_for_company(
        &self,
        company_id: Uuid,
    ) -> Result<Vec<crate::db::models::PendingTaskApprovalRow>, RepoError> {
        sqlx::query_as::<_, crate::db::models::PendingTaskApprovalRow>(
            r#"
            SELECT
                p.id,
                p.cluster_id,
                p.namespace,
                p.name,
                p.agent_ref,
                p.prompt_initiator,
                p.approvers,
                p.timeout,
                p.prompt_preview,
                p.requested_at,
                p.reported_at
            FROM pending_task_approvals p
            WHERE p.company_id = $1
            ORDER BY p.requested_at DESC
            LIMIT 200
            "#,
        )
        .bind(company_id)
        .fetch_all(&self.agent)
        .await
        .map_err(map_repo_error)
    }

    /// Atomically replace the set of pending task approvals for a cluster.
    ///
    /// Deletes all existing rows for `cluster_id`, then inserts the new set.
    /// Running this every report tick means stale rows (task transitioned out of
    /// `AwaitingApproval`) are dropped automatically on the next report.
    pub async fn replace_pending_approvals(
        &self,
        company_id: Uuid,
        cluster_id: Uuid,
        items: Vec<crate::db::models::PendingTaskApprovalInput>,
    ) -> Result<(), RepoError> {
        let mut tx = self.agent.begin().await.map_err(map_repo_error)?;

        sqlx::query("DELETE FROM pending_task_approvals WHERE company_id = $1 AND cluster_id = $2")
            .bind(company_id)
            .bind(cluster_id)
            .execute(&mut *tx)
            .await
            .map_err(map_repo_error)?;

        for item in items {
            let id = Uuid::new_v4();
            sqlx::query(
                r#"
                INSERT INTO pending_task_approvals
                    (id, company_id, cluster_id, namespace, name, agent_ref, prompt_initiator,
                     approvers, timeout, prompt_preview, requested_at)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
                ON CONFLICT (company_id, cluster_id, namespace, name) DO NOTHING
                "#,
            )
            .bind(id)
            .bind(company_id)
            .bind(cluster_id)
            .bind(&item.namespace)
            .bind(&item.name)
            .bind(&item.agent_ref)
            .bind(&item.prompt_initiator)
            .bind(&item.approvers)
            .bind(&item.timeout)
            .bind(&item.prompt_preview)
            .bind(item.requested_at)
            .execute(&mut *tx)
            .await
            .map_err(map_repo_error)?;
        }

        tx.commit().await.map_err(map_repo_error)?;
        Ok(())
    }
}

fn agent_options(config: PoolBootstrapConfig) -> PgPoolOptions {
    PgPoolOptions::new()
        .max_connections(config.max_connections)
        .acquire_timeout(Duration::from_secs(config.acquire_timeout_secs))
}

fn normalize_max_connections(value: Option<u32>) -> u32 {
    match value {
        Some(0) | None => DEFAULT_MAX_CONNECTIONS,
        Some(value) => value,
    }
}

fn normalize_acquire_timeout_secs(value: Option<u64>) -> u64 {
    match value {
        Some(0) | None => DEFAULT_ACQUIRE_TIMEOUT_SECS,
        Some(value) => value,
    }
}

fn map_repo_error(err: sqlx::Error) -> RepoError {
    if let sqlx::Error::Database(db_err) = &err
        && db_err.code().as_deref() == Some("23505")
    {
        return RepoError::Conflict("unique constraint violated");
    }

    RepoError::Sqlx(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_bootstrap_config_defaults_are_stable() {
        assert_eq!(
            PoolBootstrapConfig::default().max_connections,
            DEFAULT_MAX_CONNECTIONS
        );
        assert_eq!(
            PoolBootstrapConfig::default().acquire_timeout_secs,
            DEFAULT_ACQUIRE_TIMEOUT_SECS
        );
    }

    #[test]
    fn agent_bootstrap_config_rejects_zero_overrides() {
        let config = PoolBootstrapConfig::with_overrides(Some(0), Some(0));
        assert_eq!(config, PoolBootstrapConfig::default());
    }

    #[test]
    fn agent_bootstrap_config_accepts_explicit_overrides() {
        let config = PoolBootstrapConfig::with_overrides(Some(20), Some(30));
        assert_eq!(config.max_connections, 20);
        assert_eq!(config.acquire_timeout_secs, 30);
    }
}
