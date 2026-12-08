use thiserror::Error;

/// Errors returned by `devmesh-protocol` serialization, signing, and validation.
#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("unsupported schema version: {0}")]
    UnsupportedSchemaVersion(String),

    #[error("invalid envelope: {0}")]
    InvalidEnvelope(String),

    #[error("signature verification failed")]
    InvalidSignature,

    #[error("invalid key material: {0}")]
    InvalidKey(String),

    #[error("timestamp skew exceeds allowed window ({skew_secs}s > {max_secs}s)")]
    TimestampSkew { skew_secs: i64, max_secs: i64 },

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}
