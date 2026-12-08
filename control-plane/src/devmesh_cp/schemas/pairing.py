from __future__ import annotations

import uuid
from datetime import datetime
from typing import Any, Dict, Literal, Optional

from pydantic import BaseModel, Field


class PairingInitiateRequest(BaseModel):
    issuer_device_id: Optional[uuid.UUID] = None


class PairingInitiateResponse(BaseModel):
    pairing_id: uuid.UUID
    pairing_code: str
    expires_at: datetime
    ttl_seconds: int = 180


class PairingClaimRequest(BaseModel):
    pairing_code: str = Field(min_length=6, max_length=32)
    device_id: Optional[uuid.UUID] = None
    name: str = Field(min_length=1, max_length=128)
    os_type: Literal["macos", "windows", "linux"]
    os_version: str = Field(min_length=1, max_length=64)
    arch: Literal["x86_64", "aarch64"]
    agent_version: str = Field(min_length=1, max_length=32)
    ed25519_public_key: str = Field(description="Base64url-encoded 32-byte Ed25519 public key")
    x25519_public_key: str = Field(description="Base64url-encoded 32-byte X25519 public key")
    capabilities: Dict[str, Any] = Field(default_factory=dict)


class PairingClaimResponse(BaseModel):
    pairing_id: uuid.UUID
    device_id: uuid.UUID
    user_id: uuid.UUID
    key_fingerprint: str
    access_token: str
    token_type: str = "bearer"
    expires_in: int
    claimed_at: datetime
