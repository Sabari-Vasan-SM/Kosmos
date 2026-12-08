from __future__ import annotations

from functools import lru_cache
from typing import List

from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    model_config = SettingsConfigDict(
        env_prefix="DEVMESH_",
        env_file=".env",
        extra="ignore",
    )

    app_name: str = "DevMesh Control Plane"
    environment: str = "development"
    database_url: str = "sqlite+aiosqlite:///./devmesh_cp.db"
    jwt_secret: str = "devmesh-dev-secret-change-in-production-32bytes"
    jwt_algorithm: str = "HS256"
    access_token_ttl_seconds: int = 900  # 15 minutes
    pairing_ttl_seconds: int = 180  # 3 minutes per security spec
    ws_auth_skew_seconds: int = 300
    cors_origins: List[str] = [
        "http://localhost:5173",
        "http://127.0.0.1:5173",
        "tauri://localhost",
    ]


@lru_cache(maxsize=1)
def get_settings() -> Settings:
    return Settings()
