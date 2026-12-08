use std::path::Path;
use std::str::FromStr;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::SqlitePool;

use crate::error::StorageError;

/// Managed SQLite connection pool with WAL mode and embedded migrations.
#[derive(Debug, Clone)]
pub struct StoragePool {
    pool: SqlitePool,
}

impl StoragePool {
    /// Open (or create) a SQLite database at `db_path`, configure WAL/FK pragmas, and run migrations.
    pub async fn open(db_path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let path_str = db_path.as_ref().to_string_lossy();
        let url = if path_str == ":memory:" {
            "sqlite::memory:".to_string()
        } else {
            format!("sqlite://{path_str}")
        };
        Self::open_url(&url).await
    }

    /// Open an in-memory SQLite database (useful for tests).
    pub async fn open_in_memory() -> Result<Self, StorageError> {
        Self::open_url("sqlite::memory:").await
    }

    async fn open_url(url: &str) -> Result<Self, StorageError> {
        let opts = SqliteConnectOptions::from_str(url)?
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(std::time::Duration::from_secs(5));

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(opts)
            .await?;

        sqlx::migrate!("./migrations").run(&pool).await?;

        Ok(Self { pool })
    }

    pub fn inner(&self) -> &SqlitePool {
        &self.pool
    }
}
