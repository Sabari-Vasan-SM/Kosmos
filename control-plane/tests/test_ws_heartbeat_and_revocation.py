from __future__ import annotations

from fastapi.testclient import TestClient
from starlette.websockets import WebSocketDisconnect

from devmesh_cp.auth.security import encode_b64url


def _register_user_and_device(sync_client: TestClient, make_keypair, email: str):
    reg = sync_client.post(
        "/api/v1/auth/register",
        json={
            "email": email,
            "display_name": "WS Tester",
            "password": "strong-password-123",
        },
    )
    assert reg.status_code == 201
    token = reg.json()["access_token"]
    headers = {"Authorization": f"Bearer {token}"}

    ed_priv, keys = make_keypair()
    dev = sync_client.post(
        "/api/v1/devices/register",
        headers=headers,
        json={
            "name": "ws-macbook",
            "os_type": "macos",
            "os_version": "15.2",
            "arch": "aarch64",
            "agent_version": "0.1.0",
            **keys,
        },
    )
    assert dev.status_code == 201
    return headers, dev.json()["id"], ed_priv


def test_ws_ed25519_auth_heartbeat_and_revocation(sync_client: TestClient, make_keypair) -> None:
    headers, device_id, ed_priv = _register_user_and_device(
        sync_client, make_keypair, "ws1@kosmos.local"
    )

    with sync_client.websocket_connect("/ws") as ws:
        challenge = ws.receive_json()
        assert challenge["type"] == "auth.challenge"
        nonce = challenge["auth_nonce"]
        ts = challenge["server_timestamp"]

        signing_input = f"devmesh-ws-auth-v1{device_id}{nonce}{ts}".encode("utf-8")
        sig = encode_b64url(ed_priv.sign(signing_input))

        ws.send_json(
            {
                "type": "auth.response",
                "device_id": device_id,
                "signature": sig,
            }
        )
        ok = ws.receive_json()
        assert ok["type"] == "auth.ok"
        assert ok["device_id"] == device_id

        # Device should now be online
        dev_get = sync_client.get(f"/api/v1/devices/{device_id}", headers=headers)
        assert dev_get.status_code == 200
        assert dev_get.json()["status"] == "online"

        # Send heartbeat
        ws.send_json(
            {
                "type": "device.heartbeat",
                "payload": {
                    "status": "online",
                    "capabilities": {"quic": True, "adapters": ["claude-code"]},
                },
            }
        )
        hb_ack = ws.receive_json()
        assert hb_ack["type"] == "device.heartbeat.ack"

        # Revoke device via REST -> must immediately notify and close WS with 4003
        rev = sync_client.post(
            f"/api/v1/devices/{device_id}/revoke",
            headers=headers,
            json={"reason": "compromised_key"},
        )
        assert rev.status_code == 200
        assert rev.json()["status"] == "revoked"

        rev_msg = ws.receive_json()
        assert rev_msg["type"] == "device.revoked"
        assert rev_msg["device_id"] == device_id

        try:
            ws.receive_json()
            assert False, "Expected WebSocketDisconnect after revocation"
        except WebSocketDisconnect as exc:
            assert exc.code == 4003

    # Reconnecting after revocation must be rejected with 4003
    with sync_client.websocket_connect("/ws") as ws2:
        challenge2 = ws2.receive_json()
        signing_input2 = (
            f"devmesh-ws-auth-v1{device_id}{challenge2['auth_nonce']}{challenge2['server_timestamp']}"
        ).encode("utf-8")
        sig2 = encode_b64url(ed_priv.sign(signing_input2))
        ws2.send_json(
            {
                "type": "auth.response",
                "device_id": device_id,
                "signature": sig2,
            }
        )
        try:
            ws2.receive_json()
            assert False, "Expected WebSocketDisconnect for revoked device"
        except WebSocketDisconnect as exc:
            assert exc.code == 4003


def test_ws_rejects_invalid_signature(sync_client: TestClient, make_keypair) -> None:
    _, device_id, _ = _register_user_and_device(
        sync_client, make_keypair, "ws2@kosmos.local"
    )
    wrong_priv, _ = make_keypair()

    with sync_client.websocket_connect("/ws") as ws:
        challenge = ws.receive_json()
        signing_input = (
            f"devmesh-ws-auth-v1{device_id}{challenge['auth_nonce']}{challenge['server_timestamp']}"
        ).encode("utf-8")
        bad_sig = encode_b64url(wrong_priv.sign(signing_input))
        ws.send_json(
            {
                "type": "auth.response",
                "device_id": device_id,
                "signature": bad_sig,
            }
        )
        try:
            ws.receive_json()
            assert False, "Expected WebSocketDisconnect on invalid signature"
        except WebSocketDisconnect as exc:
            assert exc.code == 4002
