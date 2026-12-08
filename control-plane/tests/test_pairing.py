from __future__ import annotations

import uuid
from datetime import timedelta

import pytest
from httpx import AsyncClient
from sqlalchemy import select

import devmesh_cp.db.session as db_session
from devmesh_cp.db.models import PairingCode, utc_now


@pytest.mark.asyncio
async def test_pairing_initiate_and_claim(client: AsyncClient, make_keypair) -> None:
    reg = await client.post(
        "/api/v1/auth/register",
        json={
            "email": "pair@kosmos.local",
            "display_name": "Pair User",
            "password": "strong-password-123",
        },
    )
    token = reg.json()["access_token"]
    headers = {"Authorization": f"Bearer {token}"}

    init_resp = await client.post("/api/v1/pairing/initiate", headers=headers, json={})
    assert init_resp.status_code == 201
    init_body = init_resp.json()
    assert init_body["ttl_seconds"] == 180
    pairing_code = init_body["pairing_code"]

    _, keys = make_keypair()
    claim_resp = await client.post(
        "/api/v1/pairing/claim",
        json={
            "pairing_code": pairing_code,
            "name": "linux-gpu-box",
            "os_type": "linux",
            "os_version": "24.04",
            "arch": "x86_64",
            "agent_version": "0.1.0",
            **keys,
        },
    )
    assert claim_resp.status_code == 201
    claim_body = claim_resp.json()
    assert claim_body["access_token"]
    assert len(claim_body["key_fingerprint"]) == 64

    # Single-use: second claim must fail
    _, keys2 = make_keypair()
    replay_resp = await client.post(
        "/api/v1/pairing/claim",
        json={
            "pairing_code": pairing_code,
            "name": "rogue-box",
            "os_type": "linux",
            "os_version": "24.04",
            "arch": "x86_64",
            "agent_version": "0.1.0",
            **keys2,
        },
    )
    assert replay_resp.status_code == 400


@pytest.mark.asyncio
async def test_pairing_code_expires_after_180s(client: AsyncClient, make_keypair) -> None:
    reg = await client.post(
        "/api/v1/auth/register",
        json={
            "email": "ttl@kosmos.local",
            "display_name": "TTL User",
            "password": "strong-password-123",
        },
    )
    token = reg.json()["access_token"]
    headers = {"Authorization": f"Bearer {token}"}

    init_resp = await client.post("/api/v1/pairing/initiate", headers=headers, json={})
    assert init_resp.status_code == 201
    pairing_id = uuid.UUID(init_resp.json()["pairing_id"])
    pairing_code = init_resp.json()["pairing_code"]

    # Fast-forward expiry past 180s in DB
    factory = db_session.get_session_factory()
    async with factory() as db:
        res = await db.execute(select(PairingCode).where(PairingCode.id == pairing_id))
        pc = res.scalar_one()
        pc.expires_at = utc_now() - timedelta(seconds=1)
        await db.commit()

    _, keys = make_keypair()
    claim_resp = await client.post(
        "/api/v1/pairing/claim",
        json={
            "pairing_code": pairing_code,
            "name": "late-box",
            "os_type": "linux",
            "os_version": "24.04",
            "arch": "x86_64",
            "agent_version": "0.1.0",
            **keys,
        },
    )
    assert claim_resp.status_code == 410
    assert "expired" in claim_resp.json()["detail"].lower()
