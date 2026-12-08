"""Phase 1 initial tables: users, devices, pairing_codes, device_sessions.

Revision ID: 0001_phase1_initial
Revises:
Create Date: 2026-12-08 00:00:00.000000
"""
from __future__ import annotations

from typing import Sequence, Union

from alembic import op

revision: str = "0001_phase1_initial"
down_revision: Union[str, None] = None
branch_labels: Union[str, Sequence[str], None] = None
depends_on: Union[str, Sequence[str], None] = None


def upgrade() -> None:
    op.execute(
        """
        CREATE TABLE IF NOT EXISTS users (
            id              UUID PRIMARY KEY,
            email           TEXT NOT NULL UNIQUE,
            display_name    TEXT NOT NULL,
            auth_provider   TEXT NOT NULL CHECK (auth_provider IN ('local', 'oidc', 'github', 'google')),
            external_sub    TEXT,
            password_hash   TEXT,
            is_active       BOOLEAN NOT NULL DEFAULT TRUE,
            created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            CONSTRAINT uq_users_provider_sub UNIQUE (auth_provider, external_sub)
        );

        CREATE TABLE IF NOT EXISTS devices (
            id                  UUID PRIMARY KEY,
            user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            name                TEXT NOT NULL,
            os_type             TEXT NOT NULL CHECK (os_type IN ('macos', 'windows', 'linux')),
            os_version          TEXT NOT NULL,
            arch                TEXT NOT NULL CHECK (arch IN ('x86_64', 'aarch64')),
            agent_version       TEXT NOT NULL,
            ed25519_public_key  BYTEA NOT NULL UNIQUE CHECK (octet_length(ed25519_public_key) = 32),
            x25519_public_key   BYTEA NOT NULL UNIQUE CHECK (octet_length(x25519_public_key) = 32),
            key_fingerprint     TEXT NOT NULL UNIQUE,
            status              TEXT NOT NULL DEFAULT 'offline' CHECK (status IN ('online', 'offline', 'degraded', 'revoked')),
            capabilities        JSONB NOT NULL DEFAULT '{}'::jsonb,
            permissions         JSONB NOT NULL DEFAULT '{"allow_remote_commands": true, "allow_file_transfer": true, "allow_context_sync": true}'::jsonb,
            last_ip_hash        TEXT,
            last_seen_at        TIMESTAMPTZ,
            revoked_at          TIMESTAMPTZ,
            revocation_reason   TEXT,
            created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
        );

        CREATE INDEX IF NOT EXISTS idx_devices_user_status ON devices(user_id, status);
        CREATE INDEX IF NOT EXISTS idx_devices_last_seen ON devices(last_seen_at DESC) WHERE revoked_at IS NULL;

        CREATE TABLE IF NOT EXISTS pairing_codes (
            id                  UUID PRIMARY KEY,
            user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            issuer_device_id    UUID REFERENCES devices(id) ON DELETE SET NULL,
            code_hash           TEXT NOT NULL UNIQUE,
            pake_salt           BYTEA NOT NULL,
            status              TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'claimed', 'expired', 'revoked')),
            claimed_device_id   UUID REFERENCES devices(id) ON DELETE SET NULL,
            expires_at          TIMESTAMPTZ NOT NULL,
            claimed_at          TIMESTAMPTZ,
            created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
        );

        CREATE INDEX IF NOT EXISTS idx_pairing_codes_user_active ON pairing_codes(user_id, expires_at) WHERE status = 'pending';

        CREATE TABLE IF NOT EXISTS device_sessions (
            id                  UUID PRIMARY KEY,
            device_id           UUID NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
            user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            auth_nonce          TEXT NOT NULL,
            status              TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'closed', 'revoked')),
            remote_addr_hash    TEXT,
            connected_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            last_heartbeat_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            disconnected_at     TIMESTAMPTZ
        );

        CREATE INDEX IF NOT EXISTS idx_device_sessions_device_active ON device_sessions(device_id, status);
        """
    )


def downgrade() -> None:
    op.execute(
        """
        DROP TABLE IF EXISTS device_sessions;
        DROP TABLE IF EXISTS pairing_codes;
        DROP TABLE IF EXISTS devices;
        DROP TABLE IF EXISTS users;
        """
    )
