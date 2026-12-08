use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use chrono::{DateTime, Utc};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::ProtocolError;

/// Current wire protocol schema version.
pub const SCHEMA_VERSION_V1: &str = "1.0";

/// Default maximum allowed clock skew for real-time control messages (seconds).
pub const DEFAULT_MAX_CLOCK_SKEW_SECS: i64 = 300;

/// Supported signature algorithms for envelope `auth`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignatureAlg {
    Ed25519,
}

/// Cryptographic authentication metadata attached to every envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthHeader {
    pub alg: SignatureAlg,
    /// 64-char hex SHA-256 fingerprint of the sender's Ed25519 public key.
    pub key_id: String,
    /// Base64url (no padding) Ed25519 signature over the canonical signing input.
    pub sig: String,
}

/// End-to-end encrypted payload wrapper for P2P, file transfer, and shared context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct E2eeHeader {
    pub cipher: String,
    pub nonce: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ephemeral_pubkey: Option<String>,
    pub ciphertext: String,
}

/// Versioned wire envelope carrying either a plaintext `payload` or an `e2ee` blob.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Envelope<T = Value> {
    pub schema_version: String,
    pub msg_id: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<Uuid>,
    #[serde(rename = "type")]
    pub msg_type: String,
    pub timestamp: DateTime<Utc>,
    pub sender_device_id: Uuid,
    pub target_device_id: String,
    pub seq: u64,
    pub auth: AuthHeader,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub e2ee: Option<E2eeHeader>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<T>,
}

/// Untyped JSON envelope alias for routing and signature verification before payload decoding.
pub type RawEnvelope = Envelope<Value>;

impl<T: Serialize> Envelope<T> {
    /// Construct and sign a new plaintext-payload envelope using the sender's Ed25519 signing key.
    pub fn new_signed(
        msg_type: impl Into<String>,
        sender_device_id: Uuid,
        target_device_id: impl Into<String>,
        seq: u64,
        correlation_id: Option<Uuid>,
        payload: T,
        signing_key: &SigningKey,
    ) -> Result<Self, ProtocolError> {
        let verifying_key = signing_key.verifying_key();
        let key_id = ed25519_key_fingerprint(&verifying_key);

        let mut env = Self {
            schema_version: SCHEMA_VERSION_V1.to_string(),
            msg_id: Uuid::now_v7(),
            correlation_id,
            msg_type: msg_type.into(),
            timestamp: Utc::now(),
            sender_device_id,
            target_device_id: target_device_id.into(),
            seq,
            auth: AuthHeader {
                alg: SignatureAlg::Ed25519,
                key_id,
                sig: String::new(),
            },
            e2ee: None,
            payload: Some(payload),
        };

        let digest = env.canonical_signing_digest()?;
        let signature: Signature = signing_key.sign(&digest);
        env.auth.sig = URL_SAFE_NO_PAD.encode(signature.to_bytes());
        Ok(env)
    }

    /// Verify the envelope's schema version, structural invariants, and Ed25519 signature.
    pub fn verify(&self, expected_verifying_key: &VerifyingKey) -> Result<(), ProtocolError> {
        if self.schema_version != SCHEMA_VERSION_V1 {
            return Err(ProtocolError::UnsupportedSchemaVersion(
                self.schema_version.clone(),
            ));
        }

        match (&self.payload, &self.e2ee) {
            (Some(_), None) | (None, Some(_)) => {}
            _ => {
                return Err(ProtocolError::InvalidEnvelope(
                    "envelope must contain exactly one of `payload` or `e2ee`".to_string(),
                ));
            }
        }

        let expected_key_id = ed25519_key_fingerprint(expected_verifying_key);
        if self.auth.key_id != expected_key_id {
            return Err(ProtocolError::InvalidSignature);
        }

        let sig_bytes = URL_SAFE_NO_PAD
            .decode(&self.auth.sig)
            .map_err(|_| ProtocolError::InvalidSignature)?;
        let signature =
            Signature::from_slice(&sig_bytes).map_err(|_| ProtocolError::InvalidSignature)?;

        let digest = self.canonical_signing_digest()?;
        expected_verifying_key
            .verify(&digest, &signature)
            .map_err(|_| ProtocolError::InvalidSignature)
    }

    /// Verify envelope timestamp is within `max_skew_secs` of current UTC time.
    pub fn check_timestamp_skew(&self, max_skew_secs: i64) -> Result<(), ProtocolError> {
        let skew = (Utc::now() - self.timestamp).num_seconds().abs();
        if skew > max_skew_secs {
            return Err(ProtocolError::TimestampSkew {
                skew_secs: skew,
                max_secs: max_skew_secs,
            });
        }
        Ok(())
    }

    /// Compute the SHA-256 digest of the canonicalized header fields + `0x00` + payload/ciphertext digest.
    pub fn canonical_signing_digest(&self) -> Result<[u8; 32], ProtocolError> {
        #[derive(Serialize)]
        struct HeaderForSigning<'a> {
            schema_version: &'a str,
            msg_id: &'a Uuid,
            correlation_id: &'a Option<Uuid>,
            #[serde(rename = "type")]
            msg_type: &'a str,
            timestamp: &'a DateTime<Utc>,
            sender_device_id: &'a Uuid,
            target_device_id: &'a str,
            seq: u64,
        }

        let header = HeaderForSigning {
            schema_version: &self.schema_version,
            msg_id: &self.msg_id,
            correlation_id: &self.correlation_id,
            msg_type: &self.msg_type,
            timestamp: &self.timestamp,
            sender_device_id: &self.sender_device_id,
            target_device_id: &self.target_device_id,
            seq: self.seq,
        };

        let header_bytes = serde_json::to_vec(&header)?;
        let body_digest: [u8; 32] = if let Some(payload) = &self.payload {
            let canonical_val = canonicalize_json(&serde_json::to_value(payload)?);
            let payload_bytes = serde_json::to_vec(&canonical_val)?;
            Sha256::digest(&payload_bytes).into()
        } else if let Some(e2ee) = &self.e2ee {
            Sha256::digest(e2ee.ciphertext.as_bytes()).into()
        } else {
            return Err(ProtocolError::InvalidEnvelope(
                "missing payload and e2ee".to_string(),
            ));
        };

        let mut hasher = Sha256::new();
        hasher.update(&header_bytes);
        hasher.update([0u8]);
        hasher.update(body_digest);
        Ok(hasher.finalize().into())
    }
}

/// Compute lowercase 64-char hex SHA-256 fingerprint of an Ed25519 verifying key.
pub fn ed25519_key_fingerprint(key: &VerifyingKey) -> String {
    let digest = Sha256::digest(key.as_bytes());
    hex::encode(digest)
}

/// Recursively sort JSON object keys for deterministic canonical serialization.
fn canonicalize_json(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_by(|(a, _), (b, _)| a.cmp(b));
            let mut sorted = serde_json::Map::with_capacity(entries.len());
            for (k, v) in entries {
                sorted.insert(k.clone(), canonicalize_json(v));
            }
            Value::Object(sorted)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(canonicalize_json).collect()),
        other => other.clone(),
    }
}
