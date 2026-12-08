use chrono::Utc;
use sqlx::SqlitePool;

use crate::error::StorageError;
use crate::models::{LocalIdentityRecord, PeerDeviceRecord, SyncOutboxItem};

/// Repository for the local device's identity profile (`local_device_profile`).
pub struct LocalIdentityRepo<'a> {
    pool: &'a SqlitePool,
}

impl<'a> LocalIdentityRepo<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn get(&self) -> Result<Option<LocalIdentityRecord>, StorageError> {
        let row = sqlx::query_as::<_, LocalIdentityRecord>(
            "SELECT device_id, user_id, device_name, ed25519_public_key, x25519_public_key, key_fingerprint, control_plane_url, paired_at FROM local_device_profile LIMIT 1",
        )
        .fetch_optional(self.pool)
        .await?;
        Ok(row)
    }

    pub async fn upsert(&self, record: &LocalIdentityRecord) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            INSERT INTO local_device_profile (
                device_id, user_id, device_name, ed25519_public_key, x25519_public_key,
                key_fingerprint, control_plane_url, paired_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(device_id) DO UPDATE SET
                user_id = excluded.user_id,
                device_name = excluded.device_name,
                ed25519_public_key = excluded.ed25519_public_key,
                x25519_public_key = excluded.x25519_public_key,
                key_fingerprint = excluded.key_fingerprint,
                control_plane_url = excluded.control_plane_url,
                paired_at = excluded.paired_at
            "#,
        )
        .bind(&record.device_id)
        .bind(&record.user_id)
        .bind(&record.device_name)
        .bind(&record.ed25519_public_key)
        .bind(&record.x25519_public_key)
        .bind(&record.key_fingerprint)
        .bind(&record.control_plane_url)
        .bind(&record.paired_at)
        .execute(self.pool)
        .await?;
        Ok(())
    }
}

/// Repository for trusted paired peer devices (`peer_devices`).
pub struct PeerDevicesRepo<'a> {
    pool: &'a SqlitePool,
}

impl<'a> PeerDevicesRepo<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn upsert(&self, peer: &PeerDeviceRecord) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            INSERT INTO peer_devices (
                device_id, name, os_type, ed25519_public_key, x25519_public_key,
                key_fingerprint, status, last_lan_addr, permissions_json,
                is_revoked, last_seen_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(device_id) DO UPDATE SET
                name = excluded.name,
                os_type = excluded.os_type,
                ed25519_public_key = excluded.ed25519_public_key,
                x25519_public_key = excluded.x25519_public_key,
                key_fingerprint = excluded.key_fingerprint,
                status = excluded.status,
                last_lan_addr = excluded.last_lan_addr,
                permissions_json = excluded.permissions_json,
                is_revoked = excluded.is_revoked,
                last_seen_at = excluded.last_seen_at,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(&peer.device_id)
        .bind(&peer.name)
        .bind(&peer.os_type)
        .bind(&peer.ed25519_public_key)
        .bind(&peer.x25519_public_key)
        .bind(&peer.key_fingerprint)
        .bind(&peer.status)
        .bind(&peer.last_lan_addr)
        .bind(&peer.permissions_json)
        .bind(peer.is_revoked)
        .bind(&peer.last_seen_at)
        .bind(&peer.updated_at)
        .execute(self.pool)
        .await?;
        Ok(())
    }

    pub async fn get(&self, device_id: &str) -> Result<Option<PeerDeviceRecord>, StorageError> {
        let row = sqlx::query_as::<_, PeerDeviceRecord>(
            "SELECT * FROM peer_devices WHERE device_id = ?1",
        )
        .bind(device_id)
        .fetch_optional(self.pool)
        .await?;
        Ok(row)
    }

    pub async fn list_active(&self) -> Result<Vec<PeerDeviceRecord>, StorageError> {
        let rows = sqlx::query_as::<_, PeerDeviceRecord>(
            "SELECT * FROM peer_devices WHERE is_revoked = 0 ORDER BY name ASC",
        )
        .fetch_all(self.pool)
        .await?;
        Ok(rows)
    }

    pub async fn mark_revoked(&self, device_id: &str) -> Result<(), StorageError> {
        let now = Utc::now().to_rfc3339();
        let res = sqlx::query(
            "UPDATE peer_devices SET is_revoked = 1, status = 'offline', updated_at = ?1 WHERE device_id = ?2",
        )
        .bind(now)
        .bind(device_id)
        .execute(self.pool)
        .await?;

        if res.rows_affected() == 0 {
            return Err(StorageError::NotFound(device_id.to_string()));
        }
        Ok(())
    }
}

/// Idempotency cache repository backed by `processed_messages`.
pub struct ProcessedMessagesRepo<'a> {
    pool: &'a SqlitePool,
}

impl<'a> ProcessedMessagesRepo<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    /// Returns `true` if `msg_id` is new and was recorded; `false` if it was already processed.
    pub async fn check_and_insert(&self, msg_id: &str) -> Result<bool, StorageError> {
        let now = Utc::now().to_rfc3339();
        let res = sqlx::query(
            "INSERT OR IGNORE INTO processed_messages (msg_id, received_at) VALUES (?1, ?2)",
        )
        .bind(msg_id)
        .bind(now)
        .execute(self.pool)
        .await?;
        Ok(res.rows_affected() == 1)
    }

    /// Delete entries older than `cutoff_rfc3339` (e.g., 24-hour TTL).
    pub async fn prune_older_than(&self, cutoff_rfc3339: &str) -> Result<u64, StorageError> {
        let res = sqlx::query("DELETE FROM processed_messages WHERE received_at < ?1")
            .bind(cutoff_rfc3339)
            .execute(self.pool)
            .await?;
        Ok(res.rows_affected())
    }
}

/// Offline-first durable outbox queue backed by `sync_outbox`.
pub struct OfflineSyncQueueRepo<'a> {
    pool: &'a SqlitePool,
}

impl<'a> OfflineSyncQueueRepo<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn enqueue(
        &self,
        msg_id: &str,
        stream_name: &str,
        entity_id: &str,
        operation: &str,
        payload_json: &str,
    ) -> Result<i64, StorageError> {
        let now = Utc::now().to_rfc3339();
        let res = sqlx::query(
            r#"
            INSERT INTO sync_outbox (
                msg_id, stream_name, entity_id, operation, payload_json, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
        )
        .bind(msg_id)
        .bind(stream_name)
        .bind(entity_id)
        .bind(operation)
        .bind(payload_json)
        .bind(now)
        .execute(self.pool)
        .await?;
        Ok(res.last_insert_rowid())
    }

    pub async fn list_due(&self, limit: i64) -> Result<Vec<SyncOutboxItem>, StorageError> {
        let now = Utc::now().to_rfc3339();
        let rows = sqlx::query_as::<_, SyncOutboxItem>(
            r#"
            SELECT * FROM sync_outbox
            WHERE next_retry_at IS NULL OR next_retry_at <= ?1
            ORDER BY local_seq ASC
            LIMIT ?2
            "#,
        )
        .bind(now)
        .bind(limit)
        .fetch_all(self.pool)
        .await?;
        Ok(rows)
    }

    pub async fn mark_acked(&self, local_seq: i64) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM sync_outbox WHERE local_seq = ?1")
            .bind(local_seq)
            .execute(self.pool)
            .await?;
        Ok(())
    }

    pub async fn record_retry(
        &self,
        local_seq: i64,
        next_retry_at_rfc3339: &str,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE sync_outbox SET attempts = attempts + 1, next_retry_at = ?1 WHERE local_seq = ?2",
        )
        .bind(next_retry_at_rfc3339)
        .bind(local_seq)
        .execute(self.pool)
        .await?;
        Ok(())
    }
}
