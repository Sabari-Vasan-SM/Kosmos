use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Local device identity profile persisted in `local_device_profile`.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct LocalIdentityRecord {
    pub device_id: String,
    pub user_id: Option<String>,
    pub device_name: String,
    pub ed25519_public_key: Vec<u8>,
    pub x25519_public_key: Vec<u8>,
    pub key_fingerprint: String,
    pub control_plane_url: Option<String>,
    pub paired_at: Option<String>,
}

/// Trusted paired peer device persisted in `peer_devices`.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct PeerDeviceRecord {
    pub device_id: String,
    pub name: String,
    pub os_type: String,
    pub ed25519_public_key: Vec<u8>,
    pub x25519_public_key: Vec<u8>,
    pub key_fingerprint: String,
    pub status: String,
    pub last_lan_addr: Option<String>,
    pub permissions_json: String,
    pub is_revoked: i64,
    pub last_seen_at: Option<String>,
    pub updated_at: String,
}

/// Outbound offline-resilient message queued in `sync_outbox`.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct SyncOutboxItem {
    pub local_seq: i64,
    pub msg_id: String,
    pub stream_name: String,
    pub entity_id: String,
    pub operation: String,
    pub payload_json: String,
    pub attempts: i64,
    pub next_retry_at: Option<String>,
    pub created_at: String,
}

/// Deduplication record in `processed_messages`.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ProcessedMessageRecord {
    pub msg_id: String,
    pub received_at: String,
}
