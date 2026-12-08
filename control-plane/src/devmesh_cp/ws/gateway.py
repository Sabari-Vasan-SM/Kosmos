from __future__ import annotations

import secrets
import time
import uuid
from typing import Any, Dict, Optional

from fastapi import APIRouter, WebSocket, WebSocketDisconnect
from sqlalchemy import select

from devmesh_cp.auth.security import verify_ed25519_signature
from devmesh_cp.db.models import Device, DeviceSession, utc_now
from devmesh_cp.db.session import get_session_factory
from devmesh_cp.ws.manager import (
    WS_CLOSE_AUTH_FAILED,
    WS_CLOSE_DEVICE_REVOKED,
    WS_CLOSE_DEVICE_UNKNOWN,
    connection_registry,
)

router = APIRouter()


async def _handle_device_ws(websocket: WebSocket) -> None:
    await websocket.accept()
    auth_nonce = secrets.token_urlsafe(32)
    server_timestamp = int(time.time())

    await websocket.send_json(
        {
            "type": "auth.challenge",
            "auth_nonce": auth_nonce,
            "server_timestamp": server_timestamp,
        }
    )

    try:
        auth_msg: Dict[str, Any] = await websocket.receive_json()
    except WebSocketDisconnect:
        return
    except Exception:
        await websocket.close(code=WS_CLOSE_AUTH_FAILED, reason="INVALID_AUTH_FRAME")
        return

    if auth_msg.get("type") != "auth.response":
        await websocket.close(code=WS_CLOSE_AUTH_FAILED, reason="EXPECTED_AUTH_RESPONSE")
        return

    try:
        device_id = uuid.UUID(str(auth_msg.get("device_id", "")))
    except ValueError:
        await websocket.close(code=WS_CLOSE_DEVICE_UNKNOWN, reason="INVALID_DEVICE_ID")
        return

    signature_b64 = str(auth_msg.get("signature", ""))
    if not signature_b64:
        await websocket.close(code=WS_CLOSE_AUTH_FAILED, reason="MISSING_SIGNATURE")
        return

    session_factory = get_session_factory()
    device_session_id: Optional[uuid.UUID] = None
    user_id: Optional[uuid.UUID] = None

    async with session_factory() as db:
        result = await db.execute(select(Device).where(Device.id == device_id))
        device = result.scalar_one_or_none()
        if device is None:
            await websocket.close(code=WS_CLOSE_DEVICE_UNKNOWN, reason="DEVICE_UNKNOWN")
            return

        if device.revoked_at is not None or device.status == "revoked":
            await websocket.close(code=WS_CLOSE_DEVICE_REVOKED, reason="DEVICE_REVOKED")
            return

        signing_input = f"devmesh-ws-auth-v1{device_id}{auth_nonce}{server_timestamp}".encode("utf-8")
        if not verify_ed25519_signature(bytes(device.ed25519_public_key), signing_input, signature_b64):
            await websocket.close(code=WS_CLOSE_AUTH_FAILED, reason="INVALID_SIGNATURE")
            return

        now = utc_now()
        device.status = "online"
        device.last_seen_at = now
        user_id = device.user_id

        dev_session = DeviceSession(
            device_id=device.id,
            user_id=device.user_id,
            auth_nonce=auth_nonce,
            status="active",
            connected_at=now,
            last_heartbeat_at=now,
        )
        db.add(dev_session)
        await db.commit()
        device_session_id = dev_session.id

    await connection_registry.register(device_id, user_id, websocket)
    await websocket.send_json(
        {
            "type": "auth.ok",
            "device_id": str(device_id),
            "session_id": str(device_session_id),
        }
    )

    await connection_registry.broadcast_to_user(
        user_id,
        {
            "type": "device.status",
            "device_id": str(device_id),
            "status": "online",
        },
        exclude_device_id=device_id,
    )

    try:
        while True:
            msg: Dict[str, Any] = await websocket.receive_json()
            msg_type = msg.get("type")

            if msg_type == "device.heartbeat":
                payload = msg.get("payload") or {}
                now = utc_now()
                async with session_factory() as db:
                    dev_res = await db.execute(select(Device).where(Device.id == device_id))
                    dev = dev_res.scalar_one_or_none()
                    if dev is None or dev.revoked_at is not None or dev.status == "revoked":
                        await websocket.close(code=WS_CLOSE_DEVICE_REVOKED, reason="DEVICE_REVOKED")
                        break

                    dev.last_seen_at = now
                    dev.status = str(payload.get("status", "online"))
                    if dev.status not in ("online", "degraded"):
                        dev.status = "online"
                    if isinstance(payload.get("capabilities"), dict):
                        dev.capabilities = payload["capabilities"]

                    if device_session_id is not None:
                        sess_res = await db.execute(
                            select(DeviceSession).where(DeviceSession.id == device_session_id)
                        )
                        sess = sess_res.scalar_one_or_none()
                        if sess is not None and sess.status == "active":
                            sess.last_heartbeat_at = now

                    await db.commit()

                await websocket.send_json(
                    {
                        "type": "device.heartbeat.ack",
                        "device_id": str(device_id),
                        "timestamp": now.isoformat(),
                    }
                )

            elif msg_type == "ping":
                await websocket.send_json(
                    {
                        "type": "pong",
                        "timestamp": utc_now().isoformat(),
                    }
                )

            elif msg_type in ("signal.offer", "signal.answer", "signal.ice"):
                target_raw = msg.get("target_device_id")
                if target_raw:
                    try:
                        target_id = uuid.UUID(str(target_raw))
                    except ValueError:
                        continue
                    async with session_factory() as db:
                        target_res = await db.execute(
                            select(Device).where(
                                Device.id == target_id,
                                Device.user_id == user_id,
                                Device.revoked_at.is_(None),
                            )
                        )
                        if target_res.scalar_one_or_none() is not None:
                            await connection_registry.send_to_device(
                                target_id,
                                {
                                    "type": msg_type,
                                    "sender_device_id": str(device_id),
                                    "target_device_id": str(target_id),
                                    "payload": msg.get("payload") or {},
                                },
                            )
    except WebSocketDisconnect:
        pass
    finally:
        await connection_registry.unregister(device_id, websocket)
        now = utc_now()
        async with session_factory() as db:
            if device_session_id is not None:
                sess_res = await db.execute(
                    select(DeviceSession).where(DeviceSession.id == device_session_id)
                )
                sess = sess_res.scalar_one_or_none()
                if sess is not None and sess.status == "active":
                    sess.status = "closed"
                    sess.disconnected_at = now

            dev_res = await db.execute(select(Device).where(Device.id == device_id))
            dev = dev_res.scalar_one_or_none()
            if dev is not None and dev.revoked_at is None and dev.status != "revoked":
                dev.status = "offline"
                dev.last_seen_at = now
            await db.commit()


@router.websocket("/ws")
async def websocket_endpoint(websocket: WebSocket) -> None:
    await _handle_device_ws(websocket)


@router.websocket("/api/v1/ws")
async def websocket_v1_endpoint(websocket: WebSocket) -> None:
    await _handle_device_ws(websocket)
