from __future__ import annotations

import base64
import hashlib
import hmac
import os
import secrets
import uuid
from datetime import datetime, timedelta, timezone
from typing import Any, Dict, Tuple

import jwt
from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

from devmesh_cp.config import get_settings

# Crockford Base32 alphabet excluding visually ambiguous characters (0/O/1/I/L)
PAIRING_ALPHABET = "23456789ABCDEFGHJKMNPQRSTUVWXYZ"


def encode_b64url(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode("ascii")


def decode_b64url(data: str) -> bytes:
    padding = "=" * (-len(data) % 4)
    return base64.urlsafe_b64decode(data + padding)


def compute_key_fingerprint(ed25519_public_key: bytes) -> str:
    return hashlib.sha256(ed25519_public_key).hexdigest()


def verify_ed25519_signature(public_key_bytes: bytes, message: bytes, signature_b64: str) -> bool:
    try:
        if len(public_key_bytes) != 32:
            return False
        sig_bytes = decode_b64url(signature_b64)
        pub = Ed25519PublicKey.from_public_bytes(public_key_bytes)
        pub.verify(sig_bytes, message)
        return True
    except (InvalidSignature, ValueError, Exception):
        return False


def hash_password(password: str) -> str:
    salt = os.urandom(16)
    dk = hashlib.pbkdf2_hmac("sha256", password.encode("utf-8"), salt, 210_000)
    return f"pbkdf2_sha256$210000${encode_b64url(salt)}${encode_b64url(dk)}"


def verify_password(password: str, stored_hash: str) -> bool:
    try:
        scheme, iters_str, salt_b64, dk_b64 = stored_hash.split("$", 3)
        if scheme != "pbkdf2_sha256":
            return False
        salt = decode_b64url(salt_b64)
        expected = decode_b64url(dk_b64)
        actual = hashlib.pbkdf2_hmac("sha256", password.encode("utf-8"), salt, int(iters_str))
        return hmac.compare_digest(actual, expected)
    except Exception:
        return False


def generate_pairing_code(length: int = 8) -> str:
    chars = [secrets.choice(PAIRING_ALPHABET) for _ in range(length)]
    raw = "".join(chars)
    if length == 8:
        return f"{raw[:4]}-{raw[4:]}"
    return raw


def normalize_pairing_code(code: str) -> str:
    return code.strip().upper().replace("-", "").replace(" ", "")


def hash_pairing_code(code: str, salt: bytes) -> Tuple[str, bytes]:
    normalized = normalize_pairing_code(code)
    digest = hashlib.sha256(salt + normalized.encode("utf-8")).hexdigest()
    return digest, salt


def create_access_token(user_id: uuid.UUID, email: str) -> Tuple[str, int]:
    settings = get_settings()
    now = datetime.now(timezone.utc)
    exp = now + timedelta(seconds=settings.access_token_ttl_seconds)
    payload: Dict[str, Any] = {
        "sub": str(user_id),
        "email": email,
        "iat": int(now.timestamp()),
        "exp": int(exp.timestamp()),
        "type": "access",
    }
    token = jwt.encode(payload, settings.jwt_secret, algorithm=settings.jwt_algorithm)
    return token, settings.access_token_ttl_seconds


def decode_access_token(token: str) -> Dict[str, Any]:
    settings = get_settings()
    return jwt.decode(token, settings.jwt_secret, algorithms=[settings.jwt_algorithm])
