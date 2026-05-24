use thiserror::Error;

#[derive(Debug, Error)]
pub enum RepoError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("conflict: {0}")]
    Conflict(&'static str),
    #[error("credential error: {0}")]
    Credential(String),
    #[error("serialization error: {0}")]
    Serialization(String),
}
