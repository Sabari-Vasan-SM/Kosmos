pub mod db;
pub mod error;
pub mod models;
pub mod repo;

pub use db::StoragePool;
pub use error::StorageError;
pub use models::{LocalIdentityRecord, PeerDeviceRecord, ProcessedMessageRecord, SyncOutboxItem};
pub use repo::{
    LocalIdentityRepo, OfflineSyncQueueRepo, PeerDevicesRepo, ProcessedMessagesRepo,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn idempotency_and_outbox_roundtrip() {
        let storage = StoragePool::open_in_memory().await.expect("open db");
        let pool = storage.inner();

        let idemp = ProcessedMessagesRepo::new(pool);
        assert!(idemp.check_and_insert("msg-1").await.unwrap());
        assert!(!idemp.check_and_insert("msg-1").await.unwrap());

        let outbox = OfflineSyncQueueRepo::new(pool);
        let seq = outbox
            .enqueue("msg-2", "heartbeat", "dev-1", "append", "{}")
            .await
            .unwrap();
        let due = outbox.list_due(10).await.unwrap();
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].local_seq, seq);

        outbox.mark_acked(seq).await.unwrap();
        assert!(outbox.list_due(10).await.unwrap().is_empty());
    }
}
