from __future__ import annotations

from devmesh_cp.schemas.auth import AuthResponse, LoginRequest, RegisterRequest, UserResponse
from devmesh_cp.schemas.devices import (
    DeviceListResponse,
    DeviceRegisterRequest,
    DeviceResponse,
    DeviceRevokeRequest,
)
from devmesh_cp.schemas.pairing import (
    PairingClaimRequest,
    PairingClaimResponse,
    PairingInitiateRequest,
    PairingInitiateResponse,
)

__all__ = [
    "AuthResponse",
    "DeviceListResponse",
    "DeviceRegisterRequest",
    "DeviceResponse",
    "DeviceRevokeRequest",
    "LoginRequest",
    "PairingClaimRequest",
    "PairingClaimResponse",
    "PairingInitiateRequest",
    "PairingInitiateResponse",
    "RegisterRequest",
    "UserResponse",
]
