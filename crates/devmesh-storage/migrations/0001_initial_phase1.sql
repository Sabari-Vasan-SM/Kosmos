-- DevMesh Client Agent Local SQLite Schema (Phase 1)
-- Aligned with docs/04-database-schema.md

CREATE TABLE IF NOT EXISTS local_device_profile (
    device_id           TEXT PRIMARY KEY,
    user_id             TEXT,
    device_name         TEXT NOT NULL,
    ed25519_public_key  BLOB NOT NULL,
    x25519_public_key   BLOB NOT NULL,
    key_fingerprint     TEXT NOT NULL,
    control_plane_url   TEXT,
    paired_at           TEXT
);

CREATE TABLE IF NOT EXISTS peer_devices (
    device_id           TEXT PRIMARY KEY,
    name                TEXT NOT NULL,
    os_type             TEXT NOT NULL CHECK (os_type IN ('macos', 'windows', 'linux')),
    ed25519_public_key  BLOB NOT NULL UNIQUE,
    x25519_public_key   BLOB NOT NULL UNIQUE,
    key_fingerprint     TEXT NOT NULL UNIQUE,
    status              TEXT NOT NULL DEFAULT 'offline',
    last_lan_addr       TEXT,
    permissions_json    TEXT NOT NULL DEFAULT '{}',
    is_revoked          INTEGER NOT NULL DEFAULT 0 CHECK (is_revoked IN (0, 1)),
    last_seen_at        TEXT,
    updated_at          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sync_state (
    stream_name         TEXT PRIMARY KEY,
    last_local_seq      INTEGER NOT NULL DEFAULT 0,
    last_acked_seq      INTEGER NOT NULL DEFAULT 0,
    last_sync_at        TEXT
);

CREATE TABLE IF NOT EXISTS sync_outbox (
    local_seq           INTEGER PRIMARY KEY AUTOINCREMENT,
    msg_id              TEXT NOT NULL UNIQUE,
    stream_name         TEXT NOT NULL,
    entity_id           TEXT NOT NULL,
    operation           TEXT NOT NULL CHECK (operation IN ('upsert', 'delete', 'append')),
    payload_json        TEXT NOT NULL,
    attempts            INTEGER NOT NULL DEFAULT 0,
    next_retry_at       TEXT,
    created_at          TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sync_outbox_retry ON sync_outbox(next_retry_at, local_seq);

CREATE TABLE IF NOT EXISTS processed_messages (
    msg_id              TEXT PRIMARY KEY,
    received_at         TEXT NOT NULL
);
