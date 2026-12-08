use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use devmesh_crypto::DeviceIdentity;
use devmesh_protocol::{Envelope, RawEnvelope};
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::backoff::ExponentialBackoff;
use crate::error::P2pError;

/// Configuration for the Control Plane WebSocket client.
#[derive(Debug, Clone)]
pub struct WsClientConfig {
    pub ws_url: String,
    pub device_id: Uuid,
    pub bearer_token: String,
}

/// Events emitted by the WebSocket client to the Client Agent runtime.
#[derive(Debug, Clone)]
pub enum WsConnectionEvent {
    Connected,
    Disconnected(String),
    EnvelopeReceived(RawEnvelope),
}

/// Control Plane WebSocket client with Ed25519 challenge-response auth and exponential backoff reconnect.
pub struct ControlPlaneWsClient {
    config: WsClientConfig,
    identity: Arc<DeviceIdentity>,
    seq: AtomicU64,
    backoff: ExponentialBackoff,
}

impl ControlPlaneWsClient {
    pub fn new(config: WsClientConfig, identity: Arc<DeviceIdentity>) -> Self {
        Self {
            config,
            identity,
            seq: AtomicU64::new(1),
            backoff: ExponentialBackoff::default(),
        }
    }

    /// Run the persistent WSS connection loop until `shutdown_rx` signals `true`.
    pub async fn run_loop(
        &self,
        mut outbound_rx: mpsc::Receiver<RawEnvelope>,
        events_tx: mpsc::Sender<WsConnectionEvent>,
        mut shutdown_rx: watch::Receiver<bool>,
    ) {
        let mut attempt: u32 = 0;

        loop {
            if *shutdown_rx.borrow() {
                break;
            }

            match self
                .connect_and_serve(&mut outbound_rx, &events_tx, &mut shutdown_rx)
                .await
            {
                Ok(()) => {
                    info!("WSS client stopped cleanly");
                    break;
                }
                Err(err) => {
                    let _ = events_tx
                        .send(WsConnectionEvent::Disconnected(err.to_string()))
                        .await;
                    let delay = self.backoff.next_delay(attempt);
                    warn!(attempt, delay_ms = delay.as_millis(), error = %err, "WSS disconnected; reconnecting");
                    attempt = attempt.saturating_add(1);

                    tokio::select! {
                        _ = tokio::time::sleep(delay) => {}
                        _ = shutdown_rx.changed() => {
                            if *shutdown_rx.borrow() {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    async fn connect_and_serve(
        &self,
        outbound_rx: &mut mpsc::Receiver<RawEnvelope>,
        events_tx: &mpsc::Sender<WsConnectionEvent>,
        shutdown_rx: &mut watch::Receiver<bool>,
    ) -> Result<(), P2pError> {
        let mut req = self.config.ws_url.as_str().into_client_request()?;
        req.headers_mut().insert(
            "Authorization",
            format!("Bearer {}", self.config.bearer_token)
                .parse()
                .map_err(|_| P2pError::AuthFailed("invalid bearer token header".into()))?,
        );
        req.headers_mut().insert(
            "X-DevMesh-Device-ID",
            self.config
                .device_id
                .to_string()
                .parse()
                .map_err(|_| P2pError::AuthFailed("invalid device_id header".into()))?,
        );

        let (ws_stream, _) = connect_async(req).await?;
        let (mut write, mut read) = ws_stream.split();
        let _ = events_tx.send(WsConnectionEvent::Connected).await;
        debug!(url = %self.config.ws_url, "connected to Control Plane WSS");

        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        let _ = write.close().await;
                        return Ok(());
                    }
                }
                maybe_out = outbound_rx.recv() => {
                    match maybe_out {
                        Some(env) => {
                            let text = serde_json::to_string(&env)?;
                            write.send(Message::Text(text.into())).await?;
                        }
                        None => {
                            let _ = write.close().await;
                            return Ok(());
                        }
                    }
                }
                maybe_in = read.next() => {
                    match maybe_in {
                        Some(Ok(Message::Text(txt))) => {
                            let env: RawEnvelope = serde_json::from_str(&txt)?;
                            if env.msg_type == "auth.challenge" {
                                if let Some(nonce) = env.payload.as_ref().and_then(|p| p.get("nonce")).and_then(|v| v.as_str()) {
                                    let sig = self.identity.sign_bytes(nonce.as_bytes());
                                    let seq = self.seq.fetch_add(1, Ordering::Relaxed);
                                    let reply = Envelope::new_signed(
                                        "auth.verify",
                                        self.config.device_id,
                                        "control-plane",
                                        seq,
                                        Some(env.msg_id),
                                        json!({
                                            "nonce": nonce,
                                            "signature": sig,
                                            "key_fingerprint": self.identity.key_fingerprint(),
                                        }),
                                        self.identity.signing_key(),
                                    )?;
                                    let reply_txt = serde_json::to_string(&reply)?;
                                    write.send(Message::Text(reply_txt.into())).await?;
                                    continue;
                                }
                            }
                            let _ = events_tx.send(WsConnectionEvent::EnvelopeReceived(env)).await;
                        }
                        Some(Ok(Message::Ping(data))) => {
                            write.send(Message::Pong(data)).await?;
                        }
                        Some(Ok(Message::Close(_))) | None => {
                            return Err(P2pError::Closed);
                        }
                        Some(Ok(_)) => {}
                        Some(Err(e)) => return Err(P2pError::WebSocket(e)),
                    }
                }
            }
        }
    }
}
