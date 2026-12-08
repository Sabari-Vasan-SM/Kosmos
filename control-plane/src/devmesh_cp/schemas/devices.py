from __future__ import annotations

import uuid
from datetime import datetime
from typing import Any, Dict, List, Literal, Optional

from pydantic import BaseModel, Field


class DeviceRegisterRequest(BaseModel):
    id: Optional[uuid.UUID] = None
    name: str = Field(min_length=1, max_length=128)
    os_type: Literal["macos", "windows", "linux"]
    os_version: str = Field(min_length=1, max_length=64)
    arch: Literal["x86_64", "aarch64"]
    agent_version: str = Field(min_length=1, max_length=32)
    ed25519_public_key: str = Field(description="Base64url-encoded 32-byte Ed25519 public key")
    x25519_public_key: str = Field(description="Base64url-encoded 32-byte X25519 public key")
    capabilities: Dict[str, Any] = Field(default_factory=dict)


class DeviceRevokeRequest(BaseModel):
    reason: Optional[str] = Field(default="user_revoked", max_length=256)


class DeviceResponse(BaseModel):
    id: uuid.UUID
    user_id: uuid.UUID
    name: str
    os_type: str
    os_version: str
    arch: str
    agent_version: str
    key_fingerprint: str
    status: str
    capabilities: Dict[str, Any]
    permissions: Dict[str, Any]
    last_seen_at: Optional[datetime] = None
    revoked_at: Optional[datetime] = None
    revocation_reason: Optional[str] = None
    created_at: datetime
    updated_at: datetime

    model_config = {"from_attributes": True}


class DeviceListResponse(BaseModel):
    devices: List[DeviceResponse]
    total: int
