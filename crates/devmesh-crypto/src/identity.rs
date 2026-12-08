use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use blake2::{Blake2s256, Digest as BlakeDigest};
use devmesh_protocol::ed25519_key_fingerprint;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret as X25519StaticSecret};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::CryptoError;

const SAS_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Serializable representation of a device's private key material for secure storage.
#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct StoredIdentityBlob {
    pub ed25519_secret: [u8; 32],
    pub x25519_secret: [u8; 32],
}

/// Cryptographic identity of a DevMesh Client Agent (Ed25519 signing + X25519 key agreement).
pub struct DeviceIdentity {
    ed25519: SigningKey,
    x25519: X25519StaticSecret,
}

impl DeviceIdentity {
    /// Generate a fresh random device identity using the OS CSPRNG.
    pub fn generate() -> Self {
        let ed25519 = SigningKey::generate(&mut OsRng);
        let x25519 = X25519StaticSecret::random_from_rng(OsRng);
        Self { ed25519, x25519 }
    }

    /// Reconstruct from raw 32-byte secret seeds.
    pub fn from_blob(blob: &StoredIdentityBlob) -> Self {
        let ed25519 = SigningKey::from_bytes(&blob.ed25519_secret);
        let x25519 = X25519StaticSecret::from(blob.x25519_secret);
        Self { ed25519, x25519 }
    }

    /// Export raw 32-byte secret seeds for encrypted/keychain persistence.
    pub fn to_blob(&self) -> StoredIdentityBlob {
        StoredIdentityBlob {
            ed25519_secret: self.ed25519.to_bytes(),
            x25519_secret: self.x25519.to_bytes(),
        }
    }

    pub fn signing_key(&self) -> &SigningKey {
        &self.ed25519
    }

    pub fn verifying_key(&self) -> VerifyingKey {
        self.ed25519.verifying_key()
    }

    pub fn x25519_public_key(&self) -> X25519PublicKey {
        X25519PublicKey::from(&self.x25519)
    }

    pub fn ed25519_public_bytes(&self) -> [u8; 32] {
        self.ed25519.verifying_key().to_bytes()
    }

    pub fn x25519_public_bytes(&self) -> [u8; 32] {
        self.x25519_public_key().to_bytes()
    }

    pub fn ed25519_pubkey_b64(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.ed25519_public_bytes())
    }

    pub fn x25519_pubkey_b64(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.x25519_public_bytes())
    }

    /// Compute the canonical 64-char hex SHA-256 fingerprint of the Ed25519 public key.
    pub fn key_fingerprint(&self) -> String {
        ed25519_key_fingerprint(&self.verifying_key())
    }

    /// Sign arbitrary bytes (e.g. a Control Plane WebSocket auth challenge nonce).
    pub fn sign_bytes(&self, msg: &[u8]) -> String {
        let sig: Signature = self.ed25519.sign(msg);
        URL_SAFE_NO_PAD.encode(sig.to_bytes())
    }

    /// Compute an X25519 Diffie-Hellman shared secret with a peer's X25519 public key.
    pub fn diffie_hellman(&self, peer_x25519_pub: &[u8; 32]) -> [u8; 32] {
        let peer_pk = X25519PublicKey::from(*peer_x25519_pub);
        self.x25519.diffie_hellman(&peer_pk).to_bytes()
    }
}

/// Verify an Ed25519 base64url signature against a 32-byte public key.
pub fn verify_bytes(
    ed25519_pubkey: &[u8; 32],
    msg: &[u8],
    sig_b64: &str,
) -> Result<(), CryptoError> {
    let vk = VerifyingKey::from_bytes(ed25519_pubkey)
        .map_err(|e| CryptoError::InvalidKey(e.to_string()))?;
    let sig_bytes = URL_SAFE_NO_PAD
        .decode(sig_b64)
        .map_err(|e| CryptoError::InvalidKey(e.to_string()))?;
    let sig = Signature::from_slice(&sig_bytes).map_err(|e| CryptoError::InvalidKey(e.to_string()))?;
    vk.verify(msg, &sig)
        .map_err(|e| CryptoError::InvalidKey(e.to_string()))
}

/// Derive a 6-character Crockford Base32 Short Authentication String (SAS) for pairing confirmation.
pub fn derive_sas_code(
    shared_secret: &[u8; 32],
    initiator_ed25519: &[u8; 32],
    joiner_ed25519: &[u8; 32],
) -> String {
    let mut hasher = Blake2s256::new();
    hasher.update(b"devmesh-sas-v1");
    hasher.update(shared_secret);
    hasher.update(initiator_ed25519);
    hasher.update(joiner_ed25519);
    let digest = hasher.finalize();

    digest[..6]
        .iter()
        .map(|b| SAS_ALPHABET[(b & 0x1F) as usize] as char)
        .collect()
}
