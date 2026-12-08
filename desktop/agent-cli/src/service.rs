use std::path::PathBuf;

use chrono::Utc;
use devmesh_crypto::{DeviceIdentity, HybridKeyStore, KeyStore};
use devmesh_p2p::{
    ControlPlaneWsClient, MdnsAnnouncement, MdnsDiscoveryService, WsClientConfig,
    WsConnectionEvent,
};
use devmesh_protocol::{
    AgentSummary, DeviceStatus, Envelope, HeartbeatPayload, NetworkTelemetry, OsType,
    PairingClaimPayload, PairingInitPayload, RawEnvelope, SystemTelemetry,
    PAIRING_CODE_TTL_SECONDS,
};
use devmesh_storage::{
    LocalIdentityRecord, LocalIdentityRepo, OfflineSyncQueueRepo, PeerDevicesRepo, StoragePool,
};
use sha2::{Digest, Sha256};
use sysinfo::{Disks, System};
use thiserror::Error;
use tokio::sync::{mpsc, watch};
use tracing::{error, info, warn};
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum AgentError {
    #[error("crypto error: {0}")]
    Crypto(#[from] devmesh_crypto::CryptoError),
    #[error("storage error: {0}")]
    Storage(#[from] devmesh_storage::StorageError),
    #[error("protocol error: {0}")]
    Protocol(#[from] devmesh_protocol::ProtocolError),
    #[error("p2p error: {0}")]
    P2p(#[from] devmesh_p2p::P2pError),
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

#[derive(Debug, Clone)]
pub struct AgentConfig {
    pub data_dir: PathBuf,
    pub control_plane_url: String,
    pub device_name: String,
    pub quic_port: u16,
    pub heartbeat_interval_secs: u64,
}

impl Default for AgentConfig {
    fn default() -> Self {
        let data_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("devmesh");
        let hostname = System::host_name().unwrap_or_else(|| "devmesh-node".to_string());
        Self {
            data_dir,
            control_plane_url: "http://127.0.0.1:8000".to_string(),
            device_name: hostname,
            quic_port: 47820,
            heartbeat_interval_secs: 15,
        }
    }
}

pub fn current_os_type() -> OsType {
    if cfg!(target_os = "macos") {
        OsType::Macos
    } else if cfg!(target_os = "windows") {
        OsType::Windows
    } else {
        OsType::Linux
    }
}

pub fn collect_system_telemetry() -> SystemTelemetry {
    let mut sys = System::new_all();
    sys.refresh_all();

    let cpu_percent = sys.global_cpu_usage();
    let memory_used_mb = sys.used_memory() / (1024 * 1024);
    let memory_total_mb = sys.total_memory() / (1024 * 1024);

    let disks = Disks::new_with_refreshed_list();
    let disk_free_bytes: u64 = disks.iter().map(|d| d.available_space()).sum();
    let disk_free_gb = (disk_free_bytes as f64) / (1024.0 * 1024.0 * 1024.0);

    let load = System::load_average();
    SystemTelemetry {
        cpu_percent,
        memory_used_mb,
        memory_total_mb,
        disk_free_gb,
        load_avg_1m: Some(load.one),
        battery_percent: None,
        on_ac_power: None,
    }
}

/// Initialize or load local identity and SQLite storage.
pub async fn init_identity_and_storage(
    cfg: &AgentConfig,
) -> Result<(DeviceIdentity, LocalIdentityRecord, StoragePool), AgentError> {
    std::fs::create_dir_all(&cfg.data_dir)?;
    let db_path = cfg.data_dir.join("devmesh.db");
    let storage = StoragePool::open(&db_path).await?;

    let fallback_secret = derive_machine_fallback_secret(&cfg.device_name);
    let keystore = HybridKeyStore::new(cfg.data_dir.join("keystore"), &fallback_secret);

    let identity = match keystore.load_identity("default") {
        Ok(id) => id,
        Err(_) => {
            let fresh = DeviceIdentity::generate();
            keystore.save_identity("default", &fresh)?;
            fresh
        }
    };

    let repo = LocalIdentityRepo::new(storage.inner());
    let record = match repo.get().await? {
        Some(existing) => existing,
        None => {
            let new_rec = LocalIdentityRecord {
                device_id: Uuid::now_v7().to_string(),
                user_id: None,
                device_name: cfg.device_name.clone(),
                ed25519_public_key: identity.ed25519_pubkey_b64(),
                x25519_public_key: identity.x25519_pubkey_b64(),
                key_fingerprint: identity.key_fingerprint(),
                control_plane_url: cfg.control_plane_url.clone(),
                paired_at: None,
            };
            repo.upsert(&new_rec).await?;
            new_rec
        }
    };

    Ok((identity, record, storage))
}

fn derive_machine_fallback_secret(device_name: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"devmesh-local-keystore-v1:");
    hasher.update(device_name.as_bytes());
    hasher.finalize().into()
}

fn to_ws_url(http_url: &str) -> String {
    let trimmed = http_url.trim_end_matches('/');
    if let Some(rest) = trimmed.strip_prefix("https://") {
        format!("wss://{rest}/v1/ws")
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        format!("ws://{rest}/v1/ws")
    } else {
        format!("{trimmed}/v1/ws")
    }
}

/// Run the headless DevMesh daemon: mDNS discovery, WSS connection, and heartbeat loop.
pub async fn run_daemon(
    cfg: AgentConfig,
    bearer_token: String,
    shutdown_rx: watch::Receiver<bool>,
) -> Result<(), AgentError> {
    let (identity, profile, storage) = init_identity_and_storage(&cfg).await?;
    let identity = std::sync::Arc::new(identity);
    let device_id = Uuid::parse_str(&profile.device_id)
        .map_err(|e| AgentError::Other(format!("invalid local device_id: {e}")))?;

    info!(
        device_id = %device_id,
        fingerprint = %profile.key_fingerprint,
        control_plane = %cfg.control_plane_url,
        "Starting DevMesh Client Agent"
    );

    // Start LAN mDNS advertisement and peer browsing.
    let mut mdns = MdnsDiscoveryService::new()?;
    let fp_prefix: String = profile.key_fingerprint.chars().take(16).collect();
    let mesh_hash = hex::encode(Sha256::digest(
        profile.user_id.as_deref().unwrap_or("unpaired").as_bytes(),
    ));
    mdns.advertise(&MdnsAnnouncement {
        device_id,
        hostname: cfg.device_name.clone(),
        key_fingerprint_prefix: fp_prefix,
        quic_port: cfg.quic_port,
        mesh_hash,
    })?;
    let mut lan_peers_rx = mdns.browse(device_id)?;

    let (outbound_tx, outbound_rx) = mpsc::channel::<RawEnvelope>(128);
    let (ws_events_tx, mut ws_events_rx) = mpsc::channel::<WsConnectionEvent>(128);

    let ws_client = std::sync::Arc::new(ControlPlaneWsClient::new(
        WsClientConfig {
            ws_url: to_ws_url(&cfg.control_plane_url),
            device_id,
            bearer_token,
        },
        std::sync::Arc::clone(&identity),
    ));

    let ws_shutdown = shutdown_rx.clone();
    let ws_task = tokio::spawn({
        let client = ws_client.clone();
        async move {
            client.run_loop(outbound_rx, ws_events_tx, ws_shutdown).await;
        }
    });

    // Heartbeat + outbox flush loop.
    let mut hb_interval =
        tokio::time::interval(std::time::Duration::from_secs(cfg.heartbeat_interval_secs));
    let mut seq: u64 = 1;
    let mut is_connected = false;
    let mut loop_shutdown = shutdown_rx.clone();

    loop {
        tokio::select! {
            _ = hb_interval.tick() => {
                let payload = HeartbeatPayload {
                    status: DeviceStatus::Online,
                    uptime_sec: System::uptime(),
                    system: collect_system_telemetry(),
                    agents: AgentSummary {
                        active_sessions: 0,
                        detected_adapters: vec![],
                    },
                    network: NetworkTelemetry {
                        lan_ip: None,
                        quic_port: Some(cfg.quic_port),
                        nat_type: None,
                        active_p2p_peers: 0,
                        control_plane_rtt_ms: None,
                    },
                };

                let env = Envelope::new_signed(
                    "device.heartbeat",
                    device_id,
                    "control-plane",
                    seq,
                    None,
                    payload,
                    identity.signing_key(),
                )?;
                seq = seq.saturating_add(1);

                let raw: RawEnvelope = serde_json::from_value(serde_json::to_value(&env)
                    .map_err(|e| AgentError::Other(e.to_string()))?)
                    .map_err(|e| AgentError::Other(e.to_string()))?;

                if is_connected {
                    if let Err(e) = outbound_tx.send(raw).await {
                        warn!("Failed to enqueue heartbeat on WSS channel: {e}");
                    }
                } else {
                    let outbox = OfflineSyncQueueRepo::new(storage.inner());
                    let body = serde_json::to_string(&raw).unwrap_or_default();
                    let _ = outbox.enqueue(&raw.msg_id.to_string(), "heartbeat", &device_id.to_string(), "append", &body).await;
                }
            }
            Some(evt) = ws_events_rx.recv() => {
                match evt {
                    WsConnectionEvent::Connected => {
                        is_connected = true;
                        info!("Connected to Control Plane WSS");
                        let outbox = OfflineSyncQueueRepo::new(storage.inner());
                        if let Ok(due) = outbox.list_due(50).await {
                            for item in due {
                                if let Ok(raw) = serde_json::from_str::<RawEnvelope>(&item.payload_json) {
                                    if outbound_tx.send(raw).await.is_ok() {
                                        let _ = outbox.mark_acked(item.local_seq).await;
                                    }
                                }
                            }
                        }
                    }
                    WsConnectionEvent::Disconnected(reason) => {
                        is_connected = false;
                        warn!("Control Plane WSS disconnected: {reason}");
                    }
                    WsConnectionEvent::EnvelopeReceived(raw) => {
                        info!(msg_type = %raw.msg_type, sender = %raw.sender_device_id, "Received envelope");
                    }
                }
            }
            Some(peer) = lan_peers_rx.recv() => {
                let peers_repo = PeerDevicesRepo::new(storage.inner());
                if let Ok(Some(mut existing)) = peers_repo.get(&peer.device_id).await {
                    if let Some(addr) = peer.addresses.first() {
                        existing.last_lan_addr = Some(format!("{addr}:{}", peer.quic_port));
                        existing.updated_at = Utc::now().to_rfc3339();
                        let _ = peers_repo.upsert(&existing).await;
                    }
                }
            }
            _ = loop_shutdown.changed() => {
                if *loop_shutdown.borrow() {
                    info!("Shutdown signal received; stopping agent");
                    break;
                }
            }
        }
    }

    let _ = mdns.shutdown();
    if let Err(e) = ws_task.await {
        error!("WSS task join error: {e}");
    }
    Ok(())
}

/// Print local device identity and paired peers from SQLite.
pub async fn print_status(cfg: &AgentConfig) -> Result<(), AgentError> {
    let (_, profile, storage) = init_identity_and_storage(cfg).await?;
    let peers = PeerDevicesRepo::new(storage.inner()).list_active().await?;
    let telemetry = collect_system_telemetry();

    println!("DevMesh Local Device Status");
    println!("  Device ID:     {}", profile.device_id);
    println!("  Name:          {}", profile.device_name);
    println!("  OS:            {:?}", current_os_type());
    println!("  Fingerprint:   {}", profile.key_fingerprint);
    println!("  Control Plane: {}", profile.control_plane_url);
    println!(
        "  Resources:     CPU {:.1}% | RAM {}/{} MB | Disk Free {:.1} GB",
        telemetry.cpu_percent,
        telemetry.memory_used_mb,
        telemetry.memory_total_mb,
        telemetry.disk_free_gb
    );
    println!("  Paired Peers:  {}", peers.len());
    for p in peers {
        println!(
            "    - {} ({}) [{}] fp={}",
            p.name,
            p.device_id,
            p.status,
            &p.key_fingerprint.chars().take(12).collect::<String>()
        );
    }
    Ok(())
}

/// Initiate or claim a 180s pairing code against the Control Plane REST API.
pub async fn pair_device(
    cfg: &AgentConfig,
    bearer_token: &str,
    claim_code: Option<String>,
) -> Result<(), AgentError> {
    let (identity, profile, _storage) = init_identity_and_storage(cfg).await?;
    let device_id = Uuid::parse_str(&profile.device_id)
        .map_err(|e| AgentError::Other(format!("invalid device_id: {e}")))?;

    let client = reqwest::Client::new();
    let base = cfg.control_plane_url.trim_end_matches('/');

    match claim_code {
        None => {
            let body = PairingInitPayload {
                pairing_id: Uuid::now_v7(),
                initiator_device_id: device_id,
                device_name: profile.device_name,
                os_type: current_os_type(),
                ed25519_pubkey: identity.ed25519_pubkey_b64(),
                x25519_pubkey: identity.x25519_pubkey_b64(),
                key_fingerprint: identity.key_fingerprint(),
                ttl_seconds: PAIRING_CODE_TTL_SECONDS,
            };
            let resp = client
                .post(format!("{base}/api/v1/pairing/initiate"))
                .bearer_auth(bearer_token)
                .json(&body)
                .send()
                .await?
                .error_for_status()?;
            let json: serde_json::Value = resp.json().await?;
            println!("Pairing initiated (valid for {PAIRING_CODE_TTL_SECONDS}s): {json}");
        }
        Some(code) => {
            let body = PairingClaimPayload {
                pairing_code: code,
                joiner_device_id: device_id,
                device_name: profile.device_name,
                os_type: current_os_type(),
                ed25519_pubkey: identity.ed25519_pubkey_b64(),
                x25519_pubkey: identity.x25519_pubkey_b64(),
                key_fingerprint: identity.key_fingerprint(),
            };
            let resp = client
                .post(format!("{base}/api/v1/pairing/claim"))
                .bearer_auth(bearer_token)
                .json(&body)
                .send()
                .await?
                .error_for_status()?;
            let json: serde_json::Value = resp.json().await?;
            println!("Pairing claimed: {json}");
        }
    }
    Ok(())
}

/// Revoke a paired device via the Control Plane REST API and mark it revoked locally.
pub async fn revoke_device(
    cfg: &AgentConfig,
    bearer_token: &str,
    target_device_id: &str,
) -> Result<(), AgentError> {
    let (_, _, storage) = init_identity_and_storage(cfg).await?;
    let client = reqwest::Client::new();
    let base = cfg.control_plane_url.trim_end_matches('/');

    client
        .post(format!("{base}/api/v1/devices/{target_device_id}/revoke"))
        .bearer_auth(bearer_token)
        .send()
        .await?
        .error_for_status()?;

    let peers_repo = PeerDevicesRepo::new(storage.inner());
    if let Some(mut peer) = peers_repo.get(target_device_id).await? {
        peer.is_revoked = 1;
        peer.status = "revoked".to_string();
        peer.updated_at = Utc::now().to_rfc3339();
        peers_repo.upsert(&peer).await?;
    }

    println!("Device {target_device_id} revoked.");
    Ok(())
}
