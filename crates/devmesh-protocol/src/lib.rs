pub mod envelope;
pub mod error;
pub mod heartbeat;
pub mod pairing;

pub use envelope::{
    ed25519_key_fingerprint, AuthHeader, E2eeHeader, Envelope, RawEnvelope, SignatureAlg,
    DEFAULT_MAX_CLOCK_SKEW_SECS, SCHEMA_VERSION_V1,
};
pub use error::ProtocolError;
pub use heartbeat::{
    AgentSummary, DeviceStatus, HeartbeatPayload, NetworkTelemetry, SystemTelemetry,
};
pub use pairing::{
    OsType, PairingClaimPayload, PairingCompletePayload, PairingInitPayload,
    PAIRING_CODE_TTL_SECONDS,
};

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;
    use rand::rngs::OsRng;
    use uuid::Uuid;

    #[test]
    fn sign_and_verify_heartbeat_envelope() {
        let signing_key = SigningKey::generate(&mut OsRng);
        let verifying_key = signing_key.verifying_key();
        let device_id = Uuid::now_v7();

        let payload = HeartbeatPayload {
            status: DeviceStatus::Online,
            uptime_sec: 120,
            system: SystemTelemetry {
                cpu_percent: 12.5,
                memory_used_mb: 8192,
                memory_total_mb: 16384,
                disk_free_gb: 250.0,
                load_avg_1m: Some(1.1),
                battery_percent: Some(95),
                on_ac_power: Some(true),
            },
            agents: AgentSummary {
                active_sessions: 1,
                detected_adapters: vec!["claude-code".to_string()],
            },
            network: NetworkTelemetry {
                lan_ip: Some("192.168.1.10".to_string()),
                quic_port: Some(47820),
                nat_type: Some("full_cone".to_string()),
                active_p2p_peers: 0,
                control_plane_rtt_ms: Some(18),
            },
        };

        let env = Envelope::new_signed(
            "device.heartbeat",
            device_id,
            "control-plane",
            1,
            None,
            payload,
            &signing_key,
        )
        .expect("signing succeeds");

        env.verify(&verifying_key).expect("verification succeeds");
        env.check_timestamp_skew(DEFAULT_MAX_CLOCK_SKEW_SECS)
            .expect("timestamp within skew");
    }

    #[test]
    fn tampered_payload_fails_verification() {
        let signing_key = SigningKey::generate(&mut OsRng);
        let verifying_key = signing_key.verifying_key();
        let mut env = Envelope::new_signed(
            "device.heartbeat",
            Uuid::now_v7(),
            "control-plane",
            1,
            None,
            serde_json::json!({ "status": "online" }),
            &signing_key,
        )
        .expect("signing succeeds");

        env.payload = Some(serde_json::json!({ "status": "offline" }));
        assert!(matches!(
            env.verify(&verifying_key),
            Err(ProtocolError::InvalidSignature)
        ));
    }
}
