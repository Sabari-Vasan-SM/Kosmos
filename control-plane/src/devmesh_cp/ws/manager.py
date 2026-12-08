from __future__ import annotations

import asyncio
import uuid
from typing import Any, Dict, Optional, Set

from fastapi import WebSocket


WS_CLOSE_DEVICE_UNKNOWN = 4001
WS_CLOSE_AUTH_FAILED = 4002
WS_CLOSE_DEVICE_REVOKED = 4003


class ConnectionRegistry:
    """Tracks active Control Plane WebSocket connections by device_id and user_id."""

    def __init__(self) -> None:
        self._devices: Dict[uuid.UUID, WebSocket] = {}
        self._device_users: Dict[uuid.UUID, uuid.UUID] = {}
        self._user_devices: Dict[uuid.UUID, Set[uuid.UUID]] = {}
        self._lock = asyncio.Lock()

    async def register(self, device_id: uuid.UUID, user_id: uuid.UUID, websocket: WebSocket) -> None:
        old_ws: Optional[WebSocket] = None
        async with self._lock:
            old_ws = self._devices.get(device_id)
            self._devices[device_id] = websocket
            self._device_users[device_id] = user_id
            self._user_devices.setdefault(user_id, set()).add(device_id)
        if old_ws is not None and old_ws is not websocket:
            try:
                await old_ws.close(code=1000, reason="superseded_by_new_connection")
            except Exception:
                pass

    async def unregister(self, device_id: uuid.UUID, websocket: Optional[WebSocket] = None) -> None:
        async with self._lock:
            current = self._devices.get(device_id)
            if current is None:
                return
            if websocket is not None and current is not websocket:
                return
            self._devices.pop(device_id, None)
            user_id = self._device_users.pop(device_id, None)
            if user_id is not None and user_id in self._user_devices:
                self._user_devices[user_id].discard(device_id)
                if not self._user_devices[user_id]:
                    self._user_devices.pop(user_id, None)

    async def is_connected(self, device_id: uuid.UUID) -> bool:
        async with self._lock:
            return device_id in self._devices

    async def send_to_device(self, device_id: uuid.UUID, payload: Dict[str, Any]) -> bool:
        async with self._lock:
            ws = self._devices.get(device_id)
        if ws is None:
            return False
        try:
            await ws.send_json(payload)
            return True
        except Exception:
            await self.unregister(device_id, ws)
            return False

    async def broadcast_to_user(
        self,
        user_id: uuid.UUID,
        payload: Dict[str, Any],
        exclude_device_id: Optional[uuid.UUID] = None,
    ) -> None:
        async with self._lock:
            targets = [
                (did, self._devices[did])
                for did in self._user_devices.get(user_id, set())
                if did != exclude_device_id and did in self._devices
            ]
        for did, ws in targets:
            try:
                await ws.send_json(payload)
            except Exception:
                await self.unregister(did, ws)

    async def disconnect_revoked(
        self,
        device_id: uuid.UUID,
        user_id: uuid.UUID,
        reason: str = "device_revoked",
    ) -> bool:
        async with self._lock:
            ws = self._devices.pop(device_id, None)
            self._device_users.pop(device_id, None)
            if user_id in self._user_devices:
                self._user_devices[user_id].discard(device_id)
                if not self._user_devices[user_id]:
                    self._user_devices.pop(user_id, None)

        closed = False
        if ws is not None:
            try:
                await ws.send_json(
                    {
                        "type": "device.revoked",
                        "device_id": str(device_id),
                        "reason": reason,
                    }
                )
            except Exception:
                pass
            try:
                await ws.close(code=WS_CLOSE_DEVICE_REVOKED, reason="DEVICE_REVOKED")
            except Exception:
                pass
            closed = True

        await self.broadcast_to_user(
            user_id,
            {
                "type": "device.revoked",
                "device_id": str(device_id),
                "reason": reason,
            },
            exclude_device_id=device_id,
        )
        return closed


connection_registry = ConnectionRegistry()
