pub mod error;
pub mod identity;
pub mod keychain;

pub use error::CryptoError;
pub use identity::{derive_sas_code, verify_bytes, DeviceIdentity, StoredIdentityBlob};
pub use keychain::{EncryptedFileKeyStore, HybridKeyStore, KeyStore, OsKeyringStore};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_file_keystore_roundtrip() {
        let temp_dir = std::env::temp_dir().join(format!("devmesh-crypto-test-{}", std::process::id()));
        let store = EncryptedFileKeyStore::new(&temp_dir, b"test-machine-secret");
        let id = DeviceIdentity::generate();
        let fp = id.key_fingerprint();

        store.save_identity("default", &id).expect("save succeeds");
        let loaded = store.load_identity("default").expect("load succeeds");
        assert_eq!(loaded.key_fingerprint(), fp);

        store.delete_identity("default").expect("delete succeeds");
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn sas_code_is_deterministic_and_6_chars() {
        let a = DeviceIdentity::generate();
        let b = DeviceIdentity::generate();
        let shared_a = a.diffie_hellman(&b.x25519_public_bytes());
        let shared_b = b.diffie_hellman(&a.x25519_public_bytes());
        assert_eq!(shared_a, shared_b);

        let sas1 = derive_sas_code(&shared_a, &a.ed25519_public_bytes(), &b.ed25519_public_bytes());
        let sas2 = derive_sas_code(&shared_b, &a.ed25519_public_bytes(), &b.ed25519_public_bytes());
        assert_eq!(sas1, sas2);
        assert_eq!(sas1.len(), 6);
    }
}
