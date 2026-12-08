use std::fs;
use std::path::{Path, PathBuf};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tracing::warn;

use crate::error::CryptoError;
use crate::identity::{DeviceIdentity, StoredIdentityBlob};

const KEYRING_SERVICE: &str = "devmesh-client-agent";

/// Abstraction for persisting and loading a device's private identity keys.
pub trait KeyStore: Send + Sync {
    fn load_identity(&self, account: &str) -> Result<DeviceIdentity, CryptoError>;
    fn save_identity(&self, account: &str, identity: &DeviceIdentity) -> Result<(), CryptoError>;
    fn delete_identity(&self, account: &str) -> Result<(), CryptoError>;
}

/// OS-native keychain implementation (macOS Keychain, Windows Credential Manager, Linux Secret Service).
pub struct OsKeyringStore {
    service: String,
}

impl Default for OsKeyringStore {
    fn default() -> Self {
        Self {
            service: KEYRING_SERVICE.to_string(),
        }
    }
}

impl KeyStore for OsKeyringStore {
    fn load_identity(&self, account: &str) -> Result<DeviceIdentity, CryptoError> {
        let entry = keyring::Entry::new(&self.service, account)
            .map_err(|e| CryptoError::Keychain(e.to_string()))?;
        let encoded = match entry.get_password() {
            Ok(val) => val,
            Err(keyring::Error::NoEntry) => return Err(CryptoError::NotFound),
            Err(e) => return Err(CryptoError::Keychain(e.to_string())),
        };
        let bytes = URL_SAFE_NO_PAD
            .decode(&encoded)
            .map_err(|e| CryptoError::InvalidKey(e.to_string()))?;
        let blob: StoredIdentityBlob = serde_json::from_slice(&bytes)?;
        Ok(DeviceIdentity::from_blob(&blob))
    }

    fn save_identity(&self, account: &str, identity: &DeviceIdentity) -> Result<(), CryptoError> {
        let entry = keyring::Entry::new(&self.service, account)
            .map_err(|e| CryptoError::Keychain(e.to_string()))?;
        let blob = identity.to_blob();
        let json = serde_json::to_vec(&blob)?;
        let encoded = URL_SAFE_NO_PAD.encode(json);
        entry
            .set_password(&encoded)
            .map_err(|e| CryptoError::Keychain(e.to_string()))
    }

    fn delete_identity(&self, account: &str) -> Result<(), CryptoError> {
        let entry = keyring::Entry::new(&self.service, account)
            .map_err(|e| CryptoError::Keychain(e.to_string()))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(CryptoError::Keychain(e.to_string())),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct EncryptedKeyFile {
    version: u8,
    nonce_b64: String,
    ciphertext_b64: String,
}

/// Encrypted file fallback keystore using ChaCha20-Poly1305 (for headless Linux / containers).
pub struct EncryptedFileKeyStore {
    dir: PathBuf,
    wrapping_key: [u8; 32],
}

impl EncryptedFileKeyStore {
    /// Create a file-backed keystore in `dir`, deriving a 256-bit wrapping key from `passphrase_or_secret`.
    pub fn new(dir: impl AsRef<Path>, passphrase_or_secret: &[u8]) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(b"devmesh-keystore-wrap-v1");
        hasher.update(passphrase_or_secret);
        let wrapping_key: [u8; 32] = hasher.finalize().into();
        Self {
            dir: dir.as_ref().to_path_buf(),
            wrapping_key,
        }
    }

    fn key_path(&self, account: &str) -> PathBuf {
        let safe_name: String = account
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        self.dir.join(format!("{safe_name}.identity.enc"))
    }
}

impl KeyStore for EncryptedFileKeyStore {
    fn load_identity(&self, account: &str) -> Result<DeviceIdentity, CryptoError> {
        let path = self.key_path(account);
        if !path.exists() {
            return Err(CryptoError::NotFound);
        }
        let raw = fs::read(&path)?;
        let record: EncryptedKeyFile = serde_json::from_slice(&raw)?;
        let nonce_bytes = URL_SAFE_NO_PAD
            .decode(&record.nonce_b64)
            .map_err(|_| CryptoError::Aead)?;
        let ciphertext = URL_SAFE_NO_PAD
            .decode(&record.ciphertext_b64)
            .map_err(|_| CryptoError::Aead)?;

        let cipher = ChaCha20Poly1305::new(Key::from_slice(&self.wrapping_key));
        let nonce = Nonce::from_slice(&nonce_bytes);
        let plaintext = cipher
            .decrypt(nonce, ciphertext.as_ref())
            .map_err(|_| CryptoError::Aead)?;
        let blob: StoredIdentityBlob = serde_json::from_slice(&plaintext)?;
        Ok(DeviceIdentity::from_blob(&blob))
    }

    fn save_identity(&self, account: &str, identity: &DeviceIdentity) -> Result<(), CryptoError> {
        fs::create_dir_all(&self.dir)?;
        let blob = identity.to_blob();
        let plaintext = serde_json::to_vec(&blob)?;

        let mut nonce_bytes = [0u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);

        let cipher = ChaCha20Poly1305::new(Key::from_slice(&self.wrapping_key));
        let ciphertext = cipher
            .encrypt(Nonce::from_slice(&nonce_bytes), plaintext.as_ref())
            .map_err(|_| CryptoError::Aead)?;

        let record = EncryptedKeyFile {
            version: 1,
            nonce_b64: URL_SAFE_NO_PAD.encode(nonce_bytes),
            ciphertext_b64: URL_SAFE_NO_PAD.encode(ciphertext),
        };

        let path = self.key_path(account);
        fs::write(&path, serde_json::to_vec_pretty(&record)?)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }

    fn delete_identity(&self, account: &str) -> Result<(), CryptoError> {
        let path = self.key_path(account);
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }
}

/// Hybrid keystore: uses OS Keychain first, falling back to `EncryptedFileKeyStore` on headless hosts.
pub struct HybridKeyStore {
    keyring: OsKeyringStore,
    fallback: EncryptedFileKeyStore,
}

impl HybridKeyStore {
    pub fn new(fallback_dir: impl AsRef<Path>, fallback_secret: &[u8]) -> Self {
        Self {
            keyring: OsKeyringStore::default(),
            fallback: EncryptedFileKeyStore::new(fallback_dir, fallback_secret),
        }
    }
}

impl KeyStore for HybridKeyStore {
    fn load_identity(&self, account: &str) -> Result<DeviceIdentity, CryptoError> {
        match self.keyring.load_identity(account) {
            Ok(id) => Ok(id),
            Err(CryptoError::Keychain(err)) => {
                warn!("OS keychain unavailable ({err}); trying encrypted file fallback");
                self.fallback.load_identity(account)
            }
            Err(CryptoError::NotFound) => self.fallback.load_identity(account),
            Err(e) => Err(e),
        }
    }

    fn save_identity(&self, account: &str, identity: &DeviceIdentity) -> Result<(), CryptoError> {
        match self.keyring.save_identity(account, identity) {
            Ok(()) => Ok(()),
            Err(CryptoError::Keychain(err)) => {
                warn!("OS keychain unavailable ({err}); saving to encrypted file fallback");
                self.fallback.save_identity(account, identity)
            }
            Err(e) => Err(e),
        }
    }

    fn delete_identity(&self, account: &str) -> Result<(), CryptoError> {
        let _ = self.keyring.delete_identity(account);
        self.fallback.delete_identity(account)
    }
}
