use thiserror::Error;

#[derive(Error, Debug)]
pub enum HistoryError {
    #[error("init error: {0}")]
    Init(String),

    #[error("write error: {0}")]
    Write(String),

    #[error("read error: {0}")]
    Read(String),

    #[error("delete error: {0}")]
    Delete(String),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("serialization error: {0}")]
    Serialization(String),
}
