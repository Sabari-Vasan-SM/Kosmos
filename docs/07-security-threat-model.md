# 07 — Security & Threat Model

**Project:** DevMesh (Project Kosmos)  
**Document Owner:** Security & UI Architecture  
**Status:** Design Baseline  
**Applies To:** Client Agent (Tauri + Rust), Control Plane (FastAPI + PostgreSQL), Dashboard (React + TypeScript), Communication Layer (WSS / WebRTC / QUIC / Relay / mDNS)

---

## 1. Security Philosophy & Trust Boundaries

DevMesh connects developer workstations, local source trees, terminal execution environments, and AI coding agents across macOS, Windows, and Linux. Because a compromised mesh node or relay could expose proprietary source code, credentials, or arbitrary code execution, security is a foundational architectural invariant rather than a bolt-on feature.

### 1.1 Core Security Principles

1. **Local-First Sovereignty:** Every machine owns its filesystem, processes, credentials, and local SQLite state. Remote peers and the Control Plane have **zero ambient authority** over a device.
2. **Fail-Closed & Default-Deny:** Newly paired devices receive minimal read-only telemetry permissions. Remote shell execution is disabled by default. Unrecognized commands, unverified peers, and unapproved path accesses fail closed.
3. **Zero-Knowledge Control Plane & Relay:** The Control Plane authenticates devices, manages workspace membership, and brokers ICE/signaling metadata. It **never** holds device private keys, **never** decrypts P2P file transfers, command I/O, or E2EE shared context payloads, and **never** receives raw environment variables or local secrets.
4. **Defense in Depth:** Transport security (TLS 1.3) is layered beneath application-level E2EE (Noise / DTLS), capability-based RBAC, path canonicalization, secret redaction, and interactive user approval for high-risk actions.
5. **Auditability Without Surveillance:** Security-relevant actions (pairing, permission grants, command approvals/executions, file transfers, revocations) produce tamper-evident, append-only audit logs without logging sensitive payload contents or secrets.

### 1.2 Trust Boundaries

| Boundary | Untrusted / External | Trusted / Enforced | Boundary Control |
| :--- | :--- | :--- | :--- |
| **TB-1: Network / Relay** | Public internet, NAT/TURN relays, LAN broadcast medium | Local Client Agent & authenticated Control Plane | TLS 1.3 (Control Plane) + Noise_XX / DTLS 1.3 E2EE (P2P & Relay) |
| **TB-2: Control Plane** | Control Plane server (honest-but-curious for payloads) | Device Ed25519 private keys & E2EE session keys | Control Plane cannot forge device signatures or decrypt E2EE payloads |
| **TB-3: Peer Device** | Other paired user/team devices | Target device OS, filesystem, shell, secrets | Per-device RBAC, command allowlists, interactive approval, workspace chroot/jail |
| **TB-4: Local AI Agent** | External AI CLI processes (Claude Code, Codex, Cursor, Gemini CLI) | Client Agent Rust core & OS Keychain | Read-only adapters by default, secret redaction on outbound streams, explicit prompt/context scoping |
| **TB-5: Dashboard UI** | Web/Tauri renderer process (React + TS) | Tauri Rust backend & OS Keychain | Tauri IPC capability allowlists, CSP, no direct filesystem/keychain access from JS |

---

## 2. Cryptographic Device Identity

Every DevMesh Client Agent generates a unique, hardware/OS-bound cryptographic identity on first initialization.

### 2.1 Key Hierarchy

1. **Device Identity Keypair (`Ed25519`):**
   - Generated locally using a CSPRNG (`rand_core::OsRng` in Rust).
   - **Device ID & Key Fingerprint:** Each device is assigned a UUIDv7 `device_id` on initialization, paired with `key_fingerprint = SHA-256(ed25519_public_key)` (hex/base32-encoded) to cryptographically bind the device identity to its public key.
   - Used exclusively for signing authentication challenges, pairing attestations, audit log entries, and ephemeral key-exchange bindings.
2. **Key Agreement Subkey (`X25519`):**
   - Static `X25519` keypair signed by the device's `Ed25519` identity key (`identity_sig = Ed25519.Sign(ed25519_priv, "devmesh-x25519-v1" || x25519_pub || created_at)`).
   - Used in Noise handshakes; ephemeral `X25519` keys are generated per session for forward secrecy.
3. **Local Database Encryption Key (Optional / Recommended `AES-256-GCM` / `SQLCipher`):**
   - Protects sensitive fields in the local SQLite database (`agent_sessions`, `shared_context_items`, `command_audit_logs`) at rest, with the 256-bit master key stored in the OS Keychain.

### 2.2 OS Keychain & Secure Storage

Private keys and session refresh tokens **must never** be written in plaintext to config files, environment variables, or unencrypted SQLite tables.

| Platform | Primary Backing Store | Protection Mechanism | Headless / Fallback Behavior |
| :--- | :--- | :--- | :--- |
| **macOS** | Keychain Services (`Security.framework`) | `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`; Secure Enclave wrapping for key-encryption-key where available | None required on desktop; headless CI/daemon uses FileVault-protected System Keychain with explicit ACL |
| **Windows** | Windows Credential Manager + DPAPI | `CryptProtectData` bound to current user SID (`CRYPTPROTECT_UI_FORBIDDEN` for background agent) | Windows Service account DPAPI scope with ACL restricted to `SYSTEM` / service SID |
| **Linux** | Secret Service API (`org.freedesktop.secrets` via GNOME Keyring / KWallet) | D-Bus session keyring locked by user login | For headless Linux servers without D-Bus: `age` / `Argon2id` + `ChaCha20-Poly1305` encrypted keystore file at `~/.config/devmesh/identity.enc` (`chmod 0600`) unlocked via passphrase or systemd `LoadCredentialEncrypted` |

### 2.3 Key Rotation & Compromise Recovery

- **Ephemeral Session Keys:** Rotated automatically every **1 hour** or **1 GiB** of transferred data, whichever occurs first.
- **Static `X25519` Subkey:** Rotated every **90 days** or on explicit user request, re-signed by the `Ed25519` identity key.
- **Identity Key Compromise:** An `Ed25519` keypair is never silently rotated. Recovery requires **explicit revocation** of the compromised `device_id` (see Section 4.3) and re-pairing a freshly generated device identity.

---

## 3. Secure Pairing Flow (PAKE + Fingerprint Verification)

Device pairing establishes mutual trust between a user's existing trusted device (or Control Plane account session) and a new device without transmitting raw secrets through the Control Plane.

### 3.1 Pairing Primitives

- **Protocol:** `SPAKE2` (Password-Authenticated Key Exchange over Ed25519/Ristretto255) paired with a short-lived **8-character alphanumeric pairing code** (40+ bits of entropy, e.g., `K9M4-P2X7`, excluding visually ambiguous characters `0/O/1/I/L`).
- **Lifetime & Rate Limiting:**
  - Pairing code TTL: **180 seconds** (3 minutes), single-use.
  - Max failed PAKE verification attempts per pairing session: **5** (immediate session invalidation + 60-second cooldown).
  - Global IP/account pairing rate limit on Control Plane: **10 pairing initiations / hour**.
- **Out-of-Band Verification:** After SPAKE2 derives a shared confirmation key `K_pair`, both devices compute a **Short Authentication String (SAS)** (`SHA-256(K_pair || devA_id || devB_id || ed25519_A || ed25519_B)` rendered as a 6-digit numeric code + 4-word/hex fingerprint). The user visually confirms both screens match before trust is committed.

### 3.2 Pairing Handshake Sequence

1. **Initiation (Device A - Trusted):** User clicks **Pair New Device**. Device A generates a random pairing code `P` and `pairing_session_id`, registers `pairing_session_id` + `devA_id` + `ed25519_A` + `expires_at` with the Control Plane (Control Plane **never** receives `P`).
2. **Code Entry / QR Scan (Device B - New):** User enters `P` on Device B (or scans QR containing `{control_plane_url, pairing_session_id, devA_fingerprint_prefix}`).
3. **SPAKE2 Exchange (Relayed via Control Plane WSS):**
   - Device B sends `SPAKE2_MSG_1` (`pake_share_B`, `devB_id`, `ed25519_B`) to `pairing_session_id`.
   - Device A responds with `SPAKE2_MSG_2` (`pake_share_A`, `key_confirmation_MAC_A`).
   - Both derive `K_pair` and verify `key_confirmation_MAC`.
4. **Fingerprint Verification:** Both devices display the 6-digit SAS + device name + OS + key fingerprint. User clicks **Approve & Trust** on Device A (and confirms on Device B).
5. **Trust Commit:** Device A signs a `DeviceTrustAttestation` (`{devB_id, ed25519_B, granted_role, scopes, issued_at}`) and persists Device B to its local trust store and Control Plane device registry. Device B persists Device A's `ed25519_A` to its local trust store.

---

## 4. Mutual Device Authentication, Sessions & Revocation

### 4.1 Mutual Device Authentication

- **Control Plane Auth:** On WebSocket connect (`wss://api.devmesh.local/v1/ws`), the Control Plane sends a 32-byte random `auth_nonce` + `server_timestamp`. The Client Agent responds with:
  - `device_id`
  - `user_access_token` (short-lived JWT/PASETO, 15-minute TTL)
  - `signature = Ed25519.Sign(ed25519_priv, "devmesh-ws-auth-v1" || device_id || auth_nonce || server_timestamp)`
  - Control Plane verifies both the user token and the device signature against the registered `ed25519_pub` and checks that `revoked_at IS NULL`.
- **Peer-to-Peer Mutual Auth:** Two devices never trust Control Plane assertions alone. Every P2P connection (direct LAN, WebRTC DataChannel, QUIC, or Relay tunnel) executes a **Noise_XX** handshake where both sides exchange static `X25519` keys bound by `Ed25519` signatures and verify the remote `ed25519_pub` against their local `trusted_peers` SQLite table.

### 4.2 Session Expiration

| Token / Session Type | Default TTL | Idle Timeout | Renewal Mechanism |
| :--- | :--- | :--- | :--- |
| **Control Plane Access Token** | 15 minutes | N/A | Refresh token bound to `device_id` + Ed25519 proof-of-possession |
| **Device Refresh Token** | 30 days | 14 days | Rotated on every use (refresh token reuse triggers immediate family revocation) |
| **WebSocket Control Session** | 24 hours | 5 min heartbeat miss | Automatic reconnect with fresh nonce challenge |
| **P2P Noise E2EE Session** | 1 hour / 1 GiB | 15 minutes | Automatic X25519 rekey or fresh Noise_IK handshake |
| **Elevated Command Approval** | Single-use (60s prompt TTL) | N/A | Explicit user re-approval per dangerous command |

### 4.3 Explicit Device Revocation

When a user revokes a device (e.g., lost laptop) via Settings or CLI:
1. **Control Plane Action:** Marks `devices.revoked_at = NOW()` and invalidates all active refresh tokens and access tokens for `device_id`.
2. **Immediate Disconnect:** Control Plane terminates the revoked device's active WebSocket connection with close code `4003 (DEVICE_REVOKED)`.
3. **Mesh-Wide Broadcast:** Control Plane pushes a signed `DEVICE_REVOKED` control event (containing `device_id`, `revoked_at`, `revocation_sig`) to all online devices in the user's/team's workspaces.
4. **Local Peer Enforcement:** Receiving peers immediately tear down any active WebRTC/QUIC/LAN sessions with `device_id`, move its key to `local_revoked_peers`, and reject all future Noise handshakes or relay frames from that `ed25519_pub`—even if the Control Plane is later unreachable.

---

## 5. Transport Security & End-to-End Encryption (E2EE)

| Channel | Transport | Encryption & Integrity | Key Exchange | What Intermediaries Can See |
| :--- | :--- | :--- | :--- | :--- |
| **Client ↔ Control Plane** | HTTPS / WSS | **TLS 1.3** (`AES-256-GCM` / `ChaCha20-Poly1305`) | ECDHE (`X25519`) + Server Cert (ACME / pinned CA) | Routing metadata (`msg_type`, `device_id`, `workspace_id`), heartbeats, RBAC policies. **Cannot** see E2EE payloads. |
| **Device ↔ Device (Direct QUIC / LAN)** | QUIC (UDP) | **Noise_XX / TLS 1.3** (`ChaCha20-Poly1305`) | Ephemeral `X25519` + `Ed25519` mutual auth | Encrypted UDP packets only (LAN observers see mDNS service type & port, not hostnames/projects). |
| **Device ↔ Device (WebRTC)** | WebRTC DataChannel (SCTP/DTLS) | **DTLS 1.3** + Application-layer **Noise** envelope | `X25519` + `Ed25519` fingerprint verification | STUN/TURN sees IP:port tuples; TURN sees opaque DTLS ciphertext only. |
| **Device ↔ Device (Relay Fallback)** | WSS / TURN Relay | **Noise_XX** inner AEAD (`ChaCha20-Poly1305`) inside TLS 1.3 | Ephemeral `X25519` end-to-end between devices | Relay sees `sender_device_id`, `target_device_id`, packet size, and timing. **Zero** plaintext access. |

### 5.1 LAN mDNS Discovery Privacy

- mDNS service `_devmesh._udp.local` TXT records advertise **only**: `v=1`, `id=<8-char device_id prefix>`, `p=<quic_port>`.
- **Prohibited in mDNS:** OS hostname, username, workspace names, active AI agent names, or IP lists of other peers.
- Connecting over LAN still requires full `Noise_XX` mutual authentication against the local `trusted_peers` table; unknown LAN devices are silently dropped after handshake failure.

---

## 6. RBAC & Per-Device Permissions

DevMesh separates **Workspace Roles** (who can manage a workspace) from **Per-Device Capability Scopes** (what a remote peer is permitted to do on a specific machine).

### 6.1 Workspace Roles

| Role | Pair/Revoke Devices | Manage Workspaces | View Agents & Telemetry | Execute Commands | Share Context |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Owner** | Yes (all) | Yes | Yes | Per device policy | Yes |
| **Admin** | Yes (non-owner) | Yes | Yes | Per device policy | Yes |
| **Developer** | Own devices only | Join / link local repos | Yes (assigned workspaces) | Per device policy | Yes (workspace-scoped) |
| **Viewer** | No | No | Read-only | **Never** | Read-only (shared items) |

### 6.2 Granular Per-Device Permission Scopes

Each device stores its own authoritative local policy in SQLite (`device_permissions`), synced in summary to the Control Plane. Remote requests must satisfy **both** the user's Workspace Role and the target device's local permission scope:

- `device:read_telemetry` — OS, CPU/RAM/disk metrics, online status *(granted by default on pairing)*.
- `agent:read_sessions` — List active AI coding agents, session status, and sanitized event summaries *(granted by default on pairing)*.
- `agent:stream_events` — Real-time normalized agent event stream (with secret redaction active).
- `agent:send_prompt` — Send a prompt or instruction to an active local agent session.
- `agent:control_lifecycle` — Start or stop an agent session on the target device.
- `command:read_only` — Run Tier 0 read-only inspection commands (`git status`, `git diff`, `ls`, `ps`).
- `command:execute_allowlisted` — Run Tier 1 workspace-scoped commands on the device's explicit allowlist.
- `command:execute_elevated` — Request Tier 2 commands (always triggers interactive approval on target device).
- `file:read` — Download files strictly within registered workspace roots.
- `file:write` — Upload files strictly within registered workspace roots (never overwrites `.git/hooks`, `.env*`, or executable system paths without explicit prompt).
- `context:read` / `context:write` — Read/write workspace-scoped Shared Context items.

---

## 7. Remote Command Center Security

The Remote Command Center is the highest-risk surface in DevMesh. It is designed around **structured command execution** rather than remote shell access.

### 7.1 No Unrestricted Remote Shell by Default

- Arbitrary interactive shells (`/bin/bash`, `zsh -c`, `powershell.exe -Command`, `cmd.exe /c`) are **disabled by default**.
- All remote commands are transmitted as structured payloads (`{program, args[], cwd, workspace_id, timeout_sec}`) and executed via `std::process::Command` (`execve` / `CreateProcessW` with `shell=false`), eliminating shell metacharacter injection (`;`, `|`, `&&`, `$(...)`, backticks).
- **Path & CWD Enforcement:** `cwd` must resolve (via `std::fs::canonicalize`) inside a registered workspace root on the target device. Symlink escapes outside the workspace root are rejected with `ERR_PATH_OUTSIDE_WORKSPACE`.

### 7.2 Three-Tier Command Classification & Allowlists

| Tier | Classification | Examples | Execution Policy |
| :--- | :--- | :--- | :--- |
| **Tier 0** | Read-Only Inspection | `git status`, `git log -n 20`, `git diff`, `ls`, `pwd`, `which` | Auto-executed if `command:read_only` is granted and args pass validation (no `-c` / `--exec` flags on `git`). |
| **Tier 1** | Allowlisted Build/Test | `cargo test`, `cargo check`, `npm test`, `pytest`, `pnpm build`, `git fetch` | Auto-executed only if the exact binary + subcommand prefix is in the target device's local `command_allowlist.toml` and `command:execute_allowlisted` is granted. |
| **Tier 2** | Dangerous / Unlisted / Mutating | `rm`, `git push`, `git reset --hard`, `docker`, `sudo`, `curl`, `pip install`, any binary not in Tier 0/1 | **Blocked unless interactive User Approval succeeds** on the target device (or a designated hardware-authenticated approver). |

### 7.3 Interactive User Approval Flow

1. Remote requester sends `COMMAND_REQUEST` (`request_id`, `program`, `args`, `cwd`, `reason`).
2. Target Client Agent evaluates Tier & RBAC. For Tier 2 (or any unlisted command), execution pauses in `PENDING_APPROVAL` state.
3. Target device displays a native OS notification + Tauri **Command Approval Modal** showing:
   - Requesting user & source device name + fingerprint badge
   - Exact `program` and `args[]` (highlighted if destructive flags like `--force`, `-rf`, `sudo` are present)
   - Resolved `cwd` and workspace name
   - Countdown timer (**60 seconds**; timeout = **Deny**)
4. User clicks **Approve Once** (never "Approve Forever" for Tier 2) or **Deny**.
5. Decision is signed by the target device, written to the immutable audit log, and only then is the process spawned with `env_clear()` + safe minimal PATH/locale variables.

### 7.4 Immutable Audit Logs

Every command request, approval decision, and execution outcome is recorded in an **append-only, hash-chained audit log** stored locally in SQLite (`command_audit_logs`) and replicated to Control Plane PostgreSQL:
- **Fields:** `audit_id`, `seq_num`, `timestamp_utc`, `actor_user_id`, `source_device_id`, `target_device_id`, `workspace_id`, `program`, `args_json`, `cwd`, `risk_tier`, `approval_status` (`auto_approved | user_approved | denied | timed_out`), `approver_user_id`, `exit_code`, `duration_ms`, `prev_entry_hash`, `entry_hash`, `device_signature`.
- **Tamper Evidence:** `entry_hash = SHA-256(prev_entry_hash || canonical_json(fields))`, signed with the target device's `Ed25519` key. Any deletion or modification breaks the hash chain on verification.

---

## 8. Secret Isolation

DevMesh treats developer machines as containing high-value credentials that **must never** leak across the mesh.

### 8.1 Prohibited Automatic Transfers

The Client Agent enforces a hard **Never-Transmit List** across Telemetry, File Transfer, Agent Log Streaming, Remote Command Output, and Shared Context:
- **Environment Variables:** `process.env` is never serialized or synced. Spawned commands receive a sanitized environment (`PATH`, `HOME`, `LANG`, `TERM`) unless a user explicitly whitelists a non-secret variable (e.g., `NODE_ENV=test`).
- **Credential Files & Directories:** `~/.ssh/`, `~/.aws/`, `~/.gnupg/`, `~/.kube/config`, `~/.npmrc`, `~/.netrc`, `~/.pypirc`, `*.pem`, `*.key`, `*.p12`, `.env`, `.env.local`, `.env.*.local`, `secrets.*`.
- **AI Agent Credentials:** `ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY`, Cursor/GitHub OAuth tokens are never read by DevMesh adapters.

### 8.2 Streaming Secret Redaction Engine

Before any agent log, command stdout/stderr chunk, or shared context item leaves the local Client Agent:
1. **Deterministic Pattern Matcher:** Scans for known prefixes and formats (`sk-ant-...`, `sk-...`, `ghp_...`, `gho_...`, `AKIA[0-9A-Z]{16}`, `AIza...`, `xoxb-...`, `-----BEGIN .* PRIVATE KEY-----`, `Authorization: Bearer ...`, `postgresql://user:pass@...`).
2. **High-Entropy Token Detector:** Flags base64/hex strings ≥ 24 chars with Shannon entropy > 4.5 inside assignment contexts (`token=`, `secret=`, `password=`, `api_key=`).
3. **Replacement:** Matched spans are replaced in-stream with `[REDACTED:<TYPE>]` before encryption and transmission. Redaction happens **on the source device** prior to leaving TB-3.

### 8.3 Explicit Authorization Override

If a user genuinely needs to transfer a `.env` or config file between two of their own devices, they must:
1. Initiate an explicit **Protected File Transfer** in the UI.
2. Acknowledge a dedicated warning banner (*"This file matches secret-isolation rules (.env). Transfer only to your own trusted device."*).
3. Authenticate locally (OS biometric / password prompt) to bypass the block for that single transfer ID.

---

## 9. Shared Context Privacy Boundaries

The Shared Context Engine stores project docs, session summaries, git metadata, and **Athena-imported** knowledge.

### 9.1 Strict Visibility Scopes

Every `shared_context_item` carries mandatory `privacy_scope` access-control metadata:
- `local_only`: Stored only in the local SQLite database. Never synced to the Control Plane or any peer device.
- `workspace_devices`: Synced (E2EE) only to devices explicitly joined to `workspace_id`, readable only by agents bound to that workspace.
- `explicit_peers`: Explicitly promoted by the user to be readable only by a named allowlist of paired peer `device_id`s.

### 9.2 Isolation Invariants

1. **No Cross-Project Leakage:** An AI agent running in `workspace_A` can **never** query or receive `workspace_devices` context from `workspace_B`, even on the same physical machine.
2. **No Auto-Broadcast of Private Sessions:** Raw AI agent conversation histories remain `local_only` by default. Only sanitized, user-approved summaries or explicitly shared notes cross device boundaries.
3. **Athena Import Safeguards:**
   - Athena imports are **pull-only and user-initiated** (user selects specific Athena collections/documents).
   - Imported items default to `local_only`.
   - Every imported item passes through the **Secret Redaction Engine** (Section 8.2) before being indexed or made eligible for `workspace_devices` sharing.

---

## 10. STRIDE Threat Matrix

| Category | Threat Scenario | Severity | Concrete Mitigations in DevMesh | Verification / Control |
| :--- | :--- | :---: | :--- | :--- |
| **S — Spoofing** | Attacker impersonates a user's trusted laptop to the Control Plane or a peer device | **Critical** | `Ed25519` hardware/keychain-backed device identity; `device_id` derived from pubkey hash; mutual `Noise_XX` + `Ed25519` challenge-response on every WSS & P2P connection; PAKE + SAS fingerprint verification during pairing. | Reject unsigned/mismatched `ed25519_pub` at WS & Noise layers; integration test for spoofed `device_id`. |
| **T — Tampering** | Malicious relay or MITM modifies remote command arguments, file chunks, or audit logs | **Critical** | TLS 1.3 on Control Plane; `ChaCha20-Poly1305` AEAD on all P2P/relay frames; SHA-256 chunk + whole-file hash verification on File Transfer; hash-chained + Ed25519-signed `command_audit_logs`. | AEAD tag failure drops frame; audit log chain verifier detects any row modification. |
| **R — Repudiation** | User or compromised peer denies approving or executing a destructive remote command | **High** | Interactive approval binds `approver_user_id`, `source_device_id`, `target_device_id`, exact `program` + `args`, and `device_signature` into immutable hash-chained `command_audit_logs`. | Audit log export & cryptographic chain verification check. |
| **I — Information Disclosure** | Control Plane, relay, or unauthorized peer reads source code, env vars, SSH keys, or private AI context | **Critical** | E2EE (`Noise_XX` / `DTLS 1.3`) for all files, command I/O, and shared context; hard Never-Transmit list for `.env`/`~/.ssh`; streaming secret redaction before leaving source device; `local_only` default for context & Athena imports; minimal mDNS TXT records. | Unit tests on redaction engine & path canonicalizer; packet inspection confirms ciphertext on relay. |
| **D — Denial of Service** | Attacker floods pairing endpoints, relay bandwidth, or remote command execution queues | **Medium** | Pairing codes expire in 180s with 5-attempt lockout & per-IP/account rate limits; signed relay tokens with bandwidth quotas; command execution timeouts & max concurrent process caps per device; bounded WebSocket frame sizes. | Load/rate-limit tests on pairing & command endpoints; WS frame size enforcement. |
| **E — Elevation of Privilege** | Remote peer escapes workspace directory via symlink (`../../etc/passwd`) or injects shell commands (`; rm -rf /`) | **Critical** | No shell interpolation (`shell=false`, structured `args[]`); `std::fs::canonicalize` containment check inside registered workspace root; default-deny per-device scopes; Tier 2 interactive approval with 60s fail-closed timeout. | Fuzz/unit tests for path traversal, symlink escape, and command injection payloads. |
