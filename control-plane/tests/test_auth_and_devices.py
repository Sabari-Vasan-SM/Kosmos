from __future__ import annotations

import pytest
from httpx import AsyncClient


@pytest.mark.asyncio
async def test_health_endpoint(client: AsyncClient) -> None:
    resp = await client.get("/health")
    assert resp.status_code == 200
    body = resp.json()
    assert body["status"] == "ok"
    assert body["service"] == "devmesh-control-plane"


@pytest.mark.asyncio
async def test_register_and_login_flow(client: AsyncClient) -> None:
    reg = await client.post(
        "/api/v1/auth/register",
        json={
            "email": "dev@kosmos.local",
            "display_name": "Dev User",
            "password": "strong-password-123",
        },
    )
    assert reg.status_code == 201
    reg_body = reg.json()
    assert reg_body["access_token"]
    assert reg_body["user"]["email"] == "dev@kosmos.local"

    # Duplicate email rejected
    dup = await client.post(
        "/api/v1/auth/register",
        json={
            "email": "dev@kosmos.local",
            "display_name": "Dev User 2",
            "password": "strong-password-123",
        },
    )
    assert dup.status_code == 409

    # Valid login
    login_ok = await client.post(
        "/api/v1/auth/login",
        json={"email": "dev@kosmos.local", "password": "strong-password-123"},
    )
    assert login_ok.status_code == 200
    assert login_ok.json()["access_token"]

    # Invalid password
    login_bad = await client.post(
        "/api/v1/auth/login",
        json={"email": "dev@kosmos.local", "password": "wrong-password"},
    )
    assert login_bad.status_code == 401


@pytest.mark.asyncio
async def test_device_register_list_and_revoke(client: AsyncClient, make_keypair) -> None:
    reg = await client.post(
        "/api/v1/auth/register",
        json={
            "email": "alice@kosmos.local",
            "display_name": "Alice",
            "password": "strong-password-123",
        },
    )
    token = reg.json()["access_token"]
    headers = {"Authorization": f"Bearer {token}"}

    _, keys = make_keypair()
    dev_resp = await client.post(
        "/api/v1/devices/register",
        headers=headers,
        json={
            "name": "macbook-pro",
            "os_type": "macos",
            "os_version": "15.2",
            "arch": "aarch64",
            "agent_version": "0.1.0",
            **keys,
            "capabilities": {"quic": True, "webrtc": True},
        },
    )
    assert dev_resp.status_code == 201
    device = dev_resp.json()
    device_id = device["id"]
    assert device["status"] == "offline"
    assert len(device["key_fingerprint"]) == 64

    # List devices
    list_resp = await client.get("/api/v1/devices", headers=headers)
    assert list_resp.status_code == 200
    assert list_resp.json()["total"] == 1

    # Revoke device
    rev_resp = await client.post(
        f"/api/v1/devices/{device_id}/revoke",
        headers=headers,
        json={"reason": "laptop_lost"},
    )
    assert rev_resp.status_code == 200
    rev_body = rev_resp.json()
    assert rev_body["status"] == "revoked"
    assert rev_body["revocation_reason"] == "laptop_lost"
    assert rev_body["revoked_at"] is not None
