from __future__ import annotations

import hmac
import os
import uuid
from datetime import timedelta

from fastapi import APIRouter, Depends, HTTPException, status
from sqlalchemy import select
from sqlalchemy.ext.asyncio import AsyncSession

from devmesh_cp.api.devices import parse_device_keys
from devmesh_cp.auth.dependencies import get_current_user
from devmesh_cp.auth.security import (
    create_access_token,
    generate_pairing_code,
    hash_pairing_code,
)
from devmesh_cp.config import get_settings
from devmesh_cp.db.models import Device, PairingCode, User, ensure_utc, utc_now
from devmesh_cp.db.session import get_db
from devmesh_cp.schemas.pairing import (
    PairingClaimRequest,
    PairingClaimResponse,
    PairingInitiateRequest,
    PairingInitiateResponse,
)

router = APIRouter(prefix="/api/v1/pairing", tags=["pairing"])


@router.post("/initiate", response_model=PairingInitiateResponse, status_code=status.HTTP_201_CREATED)
async def initiate_pairing(
    payload: PairingInitiateRequest = PairingInitiateRequest(),
    current_user: User = Depends(get_current_user),
    db: AsyncSession = Depends(get_db),
) -> PairingInitiateResponse:
    settings = get_settings()
    if payload.issuer_device_id is not None:
        issuer_res = await db.execute(
            select(Device).where(
                Device.id == payload.issuer_device_id,
                Device.user_id == current_user.id,
                Device.revoked_at.is_(None),
            )
        )
        if issuer_res.scalar_one_or_none() is None:
            raise HTTPException(
                status_code=status.HTTP_404_NOT_FOUND,
                detail="Issuer device not found or revoked",
            )

    now = utc_now()
    ttl = settings.pairing_ttl_seconds
    expires_at = now + timedelta(seconds=ttl)
    raw_code = generate_pairing_code(8)
    salt = os.urandom(16)
    code_hash, _ = hash_pairing_code(raw_code, salt)

    pairing = PairingCode(
        user_id=current_user.id,
        issuer_device_id=payload.issuer_device_id,
        code_hash=code_hash,
        pake_salt=salt,
        status="pending",
        expires_at=expires_at,
    )
    db.add(pairing)
    await db.commit()
    await db.refresh(pairing)

    return PairingInitiateResponse(
        pairing_id=pairing.id,
        pairing_code=raw_code,
        expires_at=expires_at,
        ttl_seconds=ttl,
    )


@router.post("/claim", response_model=PairingClaimResponse, status_code=status.HTTP_201_CREATED)
async def claim_pairing(
    payload: PairingClaimRequest,
    db: AsyncSession = Depends(get_db),
) -> PairingClaimResponse:
    ed_bytes, x_bytes, fingerprint = parse_device_keys(
        payload.ed25519_public_key,
        payload.x25519_public_key,
    )

    pending_res = await db.execute(
        select(PairingCode).where(PairingCode.status == "pending")
    )
    pending_codes = list(pending_res.scalars().all())

    matched: PairingCode | None = None
    for candidate in pending_codes:
        candidate_hash, _ = hash_pairing_code(payload.pairing_code, bytes(candidate.pake_salt))
        if hmac.compare_digest(candidate_hash, candidate.code_hash):
            matched = candidate
            break

    if matched is None:
        raise HTTPException(
            status_code=status.HTTP_400_BAD_REQUEST,
            detail="Invalid or already claimed pairing code",
        )

    now = utc_now()
    expires_at = ensure_utc(matched.expires_at)
    if expires_at is not None and expires_at <= now:
        matched.status = "expired"
        await db.commit()
        raise HTTPException(
            status_code=status.HTTP_410_GONE,
            detail="Pairing code expired",
        )

    existing_dev = await db.execute(
        select(Device).where(Device.key_fingerprint == fingerprint)
    )
    if existing_dev.scalar_one_or_none() is not None:
        raise HTTPException(
            status_code=status.HTTP_409_CONFLICT,
            detail="Device public key already registered",
        )

    user_res = await db.execute(select(User).where(User.id == matched.user_id, User.is_active.is_(True)))
    user = user_res.scalar_one_or_none()
    if user is None:
        raise HTTPException(
            status_code=status.HTTP_403_FORBIDDEN,
            detail="Pairing owner account is inactive",
        )

    device = Device(
        id=payload.device_id or uuid.uuid4(),
        user_id=user.id,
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
    await db.flush()

    matched.status = "claimed"
    matched.claimed_device_id = device.id
    matched.claimed_at = now
    await db.commit()

    token, expires_in = create_access_token(user.id, user.email)
    return PairingClaimResponse(
        pairing_id=matched.id,
        device_id=device.id,
        user_id=user.id,
        key_fingerprint=fingerprint,
        access_token=token,
        expires_in=expires_in,
        claimed_at=now,
    )
