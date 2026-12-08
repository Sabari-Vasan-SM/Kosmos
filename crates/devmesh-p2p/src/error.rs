use thiserror::Error;

/// Errors returned by `devmesh-p2p` mDNS discovery and WSS transport.
#[derive(Debug, Error)]
pub enum P2pError {
    #[error("mDNS error: {0}")]
    Mdns(String),

    #[error("websocket error: {0}")]
    WebSocket(#[from] tokio_tungstenite::tungstenite::Error),

    #[error("invalid URL: {0}")]
    InvalidUrl(#[from] url::ParseError),

    #[error("protocol error: {0}")]
    Protocol(#[from] devmesh_protocol::ProtocolError),

    #[error("authentication failed: {0}")]
    AuthFailed(String),

    #[error("connection closed")]
    Closed,
}
