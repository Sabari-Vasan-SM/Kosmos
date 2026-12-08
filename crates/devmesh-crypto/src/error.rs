use thiserror::Error;

/// Errors returned by `devmesh-crypto` identity and keystore operations.
#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("keychain error: {0}")]
    Keychain(String),

    #[error("encryption/decryption error")]
    Aead,

    #[error("invalid key material: {0}")]
    InvalidKey(String),

    #[error("identity not found")]
    NotFound,

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}
