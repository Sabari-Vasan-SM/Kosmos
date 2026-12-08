from __future__ import annotations

from devmesh_cp.api.auth import router as auth_router
from devmesh_cp.api.devices import router as devices_router
from devmesh_cp.api.health import router as health_router
from devmesh_cp.api.pairing import router as pairing_router

__all__ = ["auth_router", "devices_router", "health_router", "pairing_router"]
