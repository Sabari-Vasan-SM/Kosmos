from __future__ import annotations

from pathlib import Path
from typing import AsyncGenerator, Callable, Dict, Tuple

import pytest
import pytest_asyncio
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat
from fastapi.testclient import TestClient
from httpx import ASGITransport, AsyncClient

import devmesh_cp.db.session as db_session
from devmesh_cp.auth.security import encode_b64url
from devmesh_cp.config import get_settings
from devmesh_cp.main import create_app


@pytest_asyncio.fixture
async def test_app(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    db_file = tmp_path / "test_cp.db"
    monkeypatch.setenv("DEVMESH_DATABASE_URL", f"sqlite+aiosqlite:///{db_file}")
    monkeypatch.setenv("DEVMESH_JWT_SECRET", "test-secret-key-at-least-32-bytes-long")
    monkeypatch.setenv("DEVMESH_PAIRING_TTL_SECONDS", "180")
    get_settings.cache_clear()

    if db_session._engine is not None:
        await db_session._engine.dispose()
    db_session._engine = None
    db_session._session_factory = None

    app = create_app()
    await db_session.init_db()
    yield app

    if db_session._engine is not None:
        await db_session._engine.dispose()
    db_session._engine = None
    db_session._session_factory = None
    get_settings.cache_clear()


@pytest_asyncio.fixture
async def client(test_app) -> AsyncGenerator[AsyncClient, None]:
    transport = ASGITransport(app=test_app)
    async with AsyncClient(transport=transport, base_url="http://testserver") as ac:
        yield ac


@pytest.fixture
def sync_client(test_app) -> TestClient:
    with TestClient(test_app) as tc:
        yield tc


@pytest.fixture
def make_keypair() -> Callable[[], Tuple[Ed25519PrivateKey, Dict[str, str]]]:
    def _factory() -> Tuple[Ed25519PrivateKey, Dict[str, str]]:
        ed_priv = Ed25519PrivateKey.generate()
        ed_pub = ed_priv.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw)
        x_priv = X25519PrivateKey.generate()
        x_pub = x_priv.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw)
        return ed_priv, {
            "ed25519_public_key": encode_b64url(ed_pub),
            "x25519_public_key": encode_b64url(x_pub),
        }

    return _factory
