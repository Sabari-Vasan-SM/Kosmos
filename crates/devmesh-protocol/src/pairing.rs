use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Short-lived pairing code TTL in seconds (aligned across Control Plane, Client Agent, and Security Model).
pub const PAIRING_CODE_TTL_SECONDS: u64 = 180;

/// Supported operating systems for DevMesh Client Agents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OsType {
    Macos,
    Windows,
    Linux,
}

/// Payload for `device.pair.init` sent by the initiating device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingInitPayload {
    pub pairing_id: Uuid,
    pub initiator_device_id: Uuid,
    pub device_name: String,
    pub os_type: OsType,
    pub ed25519_pubkey: String,
    pub x25519_pubkey: String,
    pub key_fingerprint: String,
    pub ttl_seconds: u64,
}

/// Payload for `device.pair.claim` sent by the joining device with the 180s pairing code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingClaimPayload {
    pub pairing_code: String,
    pub joiner_device_id: Uuid,
    pub device_name: String,
    pub os_type: OsType,
    pub ed25519_pubkey: String,
    pub x25519_pubkey: String,
    pub key_fingerprint: String,
}

/// Payload for `device.pair.complete` confirming mutual trust & SAS verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingCompletePayload {
    pub pairing_id: Uuid,
    pub peer_device_id: Uuid,
    pub sas_code: String,
    pub trust_signature: String,
}
