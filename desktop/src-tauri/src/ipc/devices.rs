use std::sync::Arc;

use chrono::Utc;
use devmesh_crypto::DeviceIdentity;
use devmesh_protocol::{
    OsType, PairingClaimPayload, PairingInitPayload, SystemTelemetry, PAIRING_CODE_TTL_SECONDS,
};
use devmesh_storage::{LocalIdentityRecord, PeerDeviceRecord, PeerDevicesRepo, StoragePool};
use serde::{Deserialize, Serialize};
use sysinfo::{Disks, System};
use tauri::State;
use uuid::Uuid;

/// Shared desktop runtime state managed by Tauri.
pub struct DesktopState {
    pub identity: Arc<DeviceIdentity>,
    pub profile: LocalIdentityRecord,
    pub storage: StoragePool,
    pub http_client: reqwest::Client,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalDeviceStatusDto {
    pub device_id: String,
    pub device_name: String,
    pub os_type: OsType,
    pub key_fingerprint: String,
    pub control_plane_url: String,
    pub system: SystemTelemetry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerDeviceDto {
    pub device_id: String,
    pub name: String,
    pub os_type: String,
    pub key_fingerprint: String,
    pub status: String,
    pub last_lan_addr: Option<String>,
    pub is_revoked: bool,
    pub last_seen_at: Option<String>,
}

impl From<PeerDeviceRecord> for PeerDeviceDto {
    fn from(r: PeerDeviceRecord) -> Self {
        Self {
            device_id: r.device_id,
            name: r.name,
            os_type: r.os_type,
            key_fingerprint: r.key_fingerprint,
            status: r.status,
            last_lan_addr: r.last_lan_addr,
            is_revoked: r.is_revoked != 0,
            last_seen_at: r.last_seen_at,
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

#[tauri::command]
pub async fn get_local_device_status(
    state: State<'_, DesktopState>,
) -> Result<LocalDeviceStatusDto, String> {
    Ok(LocalDeviceStatusDto {
        device_id: state.profile.device_id.clone(),
        device_name: state.profile.device_name.clone(),
        os_type: current_os_type(),
        key_fingerprint: state.profile.key_fingerprint.clone(),
        control_plane_url: state.profile.control_plane_url.clone(),
        system: collect_system_telemetry(),
    })
}

#[tauri::command]
pub async fn list_paired_devices(
    state: State<'_, DesktopState>,
) -> Result<Vec<PeerDeviceDto>, String> {
    let repo = PeerDevicesRepo::new(state.storage.inner());
    let peers = repo.list_active().await.map_err(|e| e.to_string())?;
    Ok(peers.into_iter().map(PeerDeviceDto::from).collect())
}

#[tauri::command]
pub async fn initiate_pairing(
    state: State<'_, DesktopState>,
    bearer_token: String,
) -> Result<serde_json::Value, String> {
    let device_id = Uuid::parse_str(&state.profile.device_id).map_err(|e| e.to_string())?;
    let payload = PairingInitPayload {
        pairing_id: Uuid::now_v7(),
        initiator_device_id: device_id,
        device_name: state.profile.device_name.clone(),
        os_type: current_os_type(),
        ed25519_pubkey: state.identity.ed25519_pubkey_b64(),
        x25519_pubkey: state.identity.x25519_pubkey_b64(),
        key_fingerprint: state.identity.key_fingerprint(),
        ttl_seconds: PAIRING_CODE_TTL_SECONDS,
    };

    let base = state.profile.control_plane_url.trim_end_matches('/');
    let resp = state
        .http_client
        .post(format!("{base}/api/v1/pairing/initiate"))
        .bearer_auth(bearer_token)
        .json(&payload)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;

    resp.json::<serde_json::Value>()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn claim_pairing(
    state: State<'_, DesktopState>,
    bearer_token: String,
    pairing_code: String,
) -> Result<serde_json::Value, String> {
    let device_id = Uuid::parse_str(&state.profile.device_id).map_err(|e| e.to_string())?;
    let payload = PairingClaimPayload {
        pairing_code,
        joiner_device_id: device_id,
        device_name: state.profile.device_name.clone(),
        os_type: current_os_type(),
        ed25519_pubkey: state.identity.ed25519_pubkey_b64(),
        x25519_pubkey: state.identity.x25519_pubkey_b64(),
        key_fingerprint: state.identity.key_fingerprint(),
    };

    let base = state.profile.control_plane_url.trim_end_matches('/');
    let resp = state
        .http_client
        .post(format!("{base}/api/v1/pairing/claim"))
        .bearer_auth(bearer_token)
        .json(&payload)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;

    resp.json::<serde_json::Value>()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn revoke_device(
    state: State<'_, DesktopState>,
    bearer_token: String,
    target_device_id: String,
) -> Result<(), String> {
    let base = state.profile.control_plane_url.trim_end_matches('/');
    state
        .http_client
        .post(format!("{base}/api/v1/devices/{target_device_id}/revoke"))
        .bearer_auth(bearer_token)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;

    let repo = PeerDevicesRepo::new(state.storage.inner());
    if let Some(mut peer) = repo.get(&target_device_id).await.map_err(|e| e.to_string())? {
        peer.is_revoked = 1;
        peer.status = "revoked".to_string();
        peer.updated_at = Utc::now().to_rfc3339();
        repo.upsert(&peer).await.map_err(|e| e.to_string())?;
    }
    Ok(())
}
