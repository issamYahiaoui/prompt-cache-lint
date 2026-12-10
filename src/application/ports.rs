//! Ports the use case depends on.

use crate::domain::request::Request;

/// Requests recorded in one file, or one conversation of it, in the order they were sent.
#[derive(Debug, Clone, PartialEq)]
pub struct RequestStream {
    pub name: String,
    pub requests: Vec<Request>,
}

/// Failure to read recorded requests.
#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    #[error("cannot read {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{path}: {message}")]
    Parse { path: String, message: String },
}

/// Where recorded requests come from.
pub trait RequestSource {
    fn load(&self) -> Result<Vec<RequestStream>, SourceError>;
}
