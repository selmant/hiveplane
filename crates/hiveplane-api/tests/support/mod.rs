use anyhow::{Context, Result};
use testcontainers::ContainerAsync;
use testcontainers::runners::AsyncRunner;
use testcontainers_modules::postgres::Postgres;
use tokio::time::{Duration, sleep};
use uuid::Uuid;

const POSTGRES_PORT: u16 = 5432;
const START_RETRY_ATTEMPTS: usize = 5;
const START_RETRY_DELAY_MS: u64 = 500;

/// Disposable Docker-backed Postgres harness for integration tests.
pub struct PostgresTestHarness {
    _container: ContainerAsync<Postgres>,
    pub database_url: String,
}

impl PostgresTestHarness {
    pub async fn start() -> Result<Self> {
        let mut attempt = 0;
        let container = loop {
            attempt += 1;
            match Postgres::default().start().await {
                Ok(container) => break container,
                Err(error) if attempt < START_RETRY_ATTEMPTS => {
                    eprintln!(
                        "Retrying postgres testcontainer start ({attempt}/{START_RETRY_ATTEMPTS}): {error}"
                    );
                    sleep(Duration::from_millis(START_RETRY_DELAY_MS)).await;
                }
                Err(error) => return Err(error).context("start postgres testcontainer"),
            }
        };

        let host_port = container
            .get_host_port_ipv4(POSTGRES_PORT)
            .await
            .context("resolve postgres host port")?;

        let admin_database_url =
            format!("postgres://postgres:postgres@127.0.0.1:{host_port}/postgres");
        let test_db_name = format!("hiveplane_api_{}", Uuid::new_v4().simple());

        let admin_db = sqlx::PgPool::connect(&admin_database_url)
            .await
            .context("connect admin postgres db")?;
        let create_db_sql = format!("CREATE DATABASE \"{test_db_name}\"");
        sqlx::query(&create_db_sql)
            .execute(&admin_db)
            .await
            .context("create disposable test database")?;
        admin_db.close().await;

        Ok(Self {
            _container: container,
            database_url: format!(
                "postgres://postgres:postgres@127.0.0.1:{host_port}/{test_db_name}"
            ),
        })
    }
}
