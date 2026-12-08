use serde::{Deserialize, Serialize};

/// Device online/presence status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceStatus {
    Online,
    Degraded,
    Offline,
}

/// Host resource telemetry included in `device.heartbeat`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemTelemetry {
    pub cpu_percent: f32,
    pub memory_used_mb: u64,
    pub memory_total_mb: u64,
    pub disk_free_gb: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub load_avg_1m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_percent: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on_ac_power: Option<bool>,
}

/// Agent Hub summary included in `device.heartbeat`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentSummary {
    pub active_sessions: u32,
    pub detected_adapters: Vec<String>,
}

/// Network & P2P telemetry included in `device.heartbeat`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkTelemetry {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lan_ip: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quic_port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nat_type: Option<String>,
    pub active_p2p_peers: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control_plane_rtt_ms: Option<u32>,
}

/// Canonical payload for `device.heartbeat` messages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeartbeatPayload {
    pub status: DeviceStatus,
    pub uptime_sec: u64,
    pub system: SystemTelemetry,
    pub agents: AgentSummary,
    pub network: NetworkTelemetry,
}
