#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Internal server error")]
    Internal,

    #[error("Resource not found")]
    NotFound,

    #[error("Not implemented")]
    NotImplemented,
}
