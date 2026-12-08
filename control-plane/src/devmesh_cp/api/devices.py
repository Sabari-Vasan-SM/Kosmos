from __future__ import annotations

import uuid
from typing import Tuple

from fastapi import APIRouter, Depends, HTTPException, status
from sqlalchemy import select, update
from sqlalchemy.ext.asyncio import AsyncSession

from devmesh_cp.auth.dependencies import get_current_user
from devmesh_cp.auth.security import compute_key_fingerprint, decode_b64url
from devmesh_cp.db.models import Device, DeviceSession, User, utc_now
from devmesh_cp.db.session import get_db
from devmesh_cp.schemas.devices import (
    DeviceListResponse,
    DeviceRegisterRequest,
    DeviceResponse,
    DeviceRevokeRequest,
)
from devmesh_cp.ws.manager import connection_registry

router = APIRouter(prefix="/api/v1/devices", tags=["devices"])


def parse_device_keys(ed25519_b64: str, x25519_b64: str) -> Tuple[bytes, bytes, str]:
    try:
        ed_bytes = decode_b64url(ed25519_b64)
        x_bytes = decode_b64url(x25519_b64)
    except Exception as exc:
        raise HTTPException(
            status_code=status.HTTP_422_UNPROCESSABLE_ENTITY,
            detail="Invalid base64url public key encoding",
        ) from exc

    if len(ed_bytes) != 32 or len(x_bytes) != 32:
        raise HTTPException(
            status_code=status.HTTP_422_UNPROCESSABLE_ENTITY,
            detail="Ed25519 and X25519 public keys must be exactly 32 bytes",
        )

    fingerprint = compute_key_fingerprint(ed_bytes)
    return ed_bytes, x_bytes, fingerprint


@router.get("", response_model=DeviceListResponse)
async def list_devices(
    current_user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> DeviceListResponse:
    result = await db.execute(
        select(Device)
        .where(Device.user_id == current_user.id)
        .order_by(Device.created_at.desc())
    )
    devices = list(result.scalars().all())
    return DeviceListResponse(
        devices=[DeviceResponse.model_validate(d) for d in devices],
        total=len(devices),
    )


@router.post("/register", response_model=DeviceResponse, status_code=status.HTTP_201_CREATED)
async def register_device(
    payload: DeviceRegisterRequest,
    current_user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> DeviceResponse:
    ed_bytes, x_bytes, fingerprint = parse_device_keys(
        payload.ed25519_public_key,
        payload.x25519_public_key,
    )

    existing = await db.execute(
        select(Device).where(Device.key_fingerprint == fingerprint)
    )
    if existing.scalar_one_or_none() is not None:
        raise HTTPException(
            status_code=status.HTTP_409_CONFLICT,
            detail="Device public key already registered",
        )

    device = Device(
        id=payload.id or uuid.uuid4(),
        user_id=current_user.id,
        name=payload.name.strip(),
        os_type=payload.os_type,
        os_version=payload.os_version,
        arch=payload.arch,
        agent_version=payload.agent_version,
        ed25519_public_key=ed_bytes,
        x25519_public_key=x_bytes,
        key_fingerprint=fingerprint,
        status="offline",
        capabilities=payload.capabilities,
    )
    db.add(device)
    await db.commit()
    await db.refresh(device)
    return DeviceResponse.model_validate(device)


@router.get("/{device_id}", response_model=DeviceResponse)
async def get_device(
    device_id: uuid.UUID,
    current_user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> DeviceResponse:
    result = await db.execute(
        select(Device).where(Device.id == device_id, Device.user_id == current_user.id)
    )
    device = result.scalar_one_or_none()
    if device is None:
        raise HTTPException(status_code=status.HTTP_404_NOT_FOUND, detail="Device not found")
    return DeviceResponse.model_validate(device)


@router.post("/{device_id}/revoke", response_model=DeviceResponse)
async def revoke_device(
    device_id: uuid.UUID,
    payload: DeviceRevokeRequest = DeviceRevokeRequest(),
    current_user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> DeviceResponse:
    result = await db.execute(
        select(Device).where(Device.id == device_id, Device.user_id == current_user.id)
    )
    device = result.scalar_one_or_none()
    if device is None:
        raise HTTPException(status_code=status.HTTP_404_NOT_FOUND, detail="Device not found")

    if device.revoked_at is None:
        now = utc_now()
        device.status = "revoked"
        device.revoked_at = now
        device.revocation_reason = payload.reason or "user_revoked"
        await db.execute(
            update(DeviceSession)
            .where(DeviceSession.device_id == device.id, DeviceSession.status == "active")
            .values(status="revoked", disconnected_at=now)
        )
        await db.commit()
        await db.refresh(device)

    await connection_registry.disconnect_revoked(
        device_id=device.id,
        user_id=current_user.id,
        reason=device.revocation_reason or "user_revoked",
    )
    return DeviceResponse.model_validate(device)
