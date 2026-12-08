# DevMesh (Project Kosmos) — MVP Development Roadmap

**Version:** 1.0  
**Scope:** Phases 1–6 from initial device connectivity to multi-agent orchestration  
**Target Cadence:** 6 iterative milestones (each independently shippable and verifiable)

---

## Roadmap Overview

```text
Phase 1: Device Connectivity (Foundation)
   │
   ├──▶ Phase 2: Agent Discovery (Observability)
   │       │
   │       └──▶ Phase 3: Remote Workspace (Control & Audit)
   │               │
   │               ├──▶ Phase 4: File Transfer (P2P Data Plane)
   │               │
   │               └──▶ Phase 5: Shared Context (Knowledge & Athena)
   │                       │
   │                       └──▶ Phase 6: Advanced Orchestration (Multi-Agent)
```

---

## Phase 1: Device Connectivity

**Goal:** Establish a secure, cross-platform mesh of developer devices with cryptographic identity, pairing, heartbeat telemetry, and a minimal Material Design 3 dashboard.

### Deliverables
1. **Control Plane Core (`control-plane/`):**
   - FastAPI service with PostgreSQL schema for `users`, `devices`, `pairing_tokens`, and `device_sessions`.
   - WebSocket (`/ws`) gateway with TLS 1.3 support, Ed25519 signature verification, and connection registry.
2. **Client Agent Core (`desktop/`):**
   - Tauri + Rust daemon running on macOS, Windows, and Linux with local SQLite (`rusqlite`/`sqlx`).
   - Ed25519 keypair generation & OS keychain integration (Keychain, Windows Credential Manager, Linux Secret Service).
   - PAKE/OTP pairing flow (generate/claim 6-digit code + fingerprint verification) and explicit device revocation.
   - Heartbeat loop (CPU, RAM, disk, OS/arch, agent version) and exponential backoff auto-reconnect.
   - LAN mDNS (`_devmesh._tcp.local`) peer advertisement and discovery.
3. **Dashboard Shell (`frontend/`):**
   - React + TypeScript app with Material Design 3 neutral tokens, navigation rail (`Overview`, `Devices`, `Settings`), device list, Device Detail view, and pairing modal.
4. **Infra Baseline (`infra/`):**
   - Docker Compose for local Control Plane + PostgreSQL + Turn/Stun dev setup; GitHub Actions CI for Rust, Python, and TypeScript lint/test.

### Dependencies
- None (foundational milestone).

### Acceptance Criteria
- Two devices (e.g., macOS + Linux) pair in < 3 minutes using a short-lived pairing code and matching key fingerprints.
- Disconnecting Wi-Fi/Ethernet triggers offline mode; reconnecting restores WSS presence within 10s without duplicate device records.
- Revoking a device immediately terminates its WSS session and rejects subsequent reconnect attempts.
- Idle client agent consumes < 80 MB RSS.

### Technical Risks & Mitigations
| Risk | Impact | Mitigation |
|------|--------|------------|
| OS keychain API differences across macOS/Win/Linux (especially headless Linux without D-Bus) | High | Use `keyring` crate with encrypted file-keystore fallback (passphrase/machine-bound key) for headless Linux servers. |
| Clock skew breaking short-lived pairing tokens or signed envelopes | Medium | Enforce UTC timestamps with ±60s tolerance window and server-issued monotonic nonces for pairing. |
| Tauri system tray & background daemon behavior differences | Medium | Separate headless `devmesh-agent` binary from Tauri GUI shell so servers can run daemon-only. |

---

## Phase 2: Agent Discovery

**Goal:** Automatically discover local AI coding agents and surface their capabilities, active sessions, normalized events, and logs in the Agent Hub.

### Deliverables
1. **Capability-Based Adapter Trait (`crates/agent-adapters`):**
   - Rust trait + JSON-RPC schema defining capability flags: `detect`, `list_sessions`, `start_session`, `stop_session`, `stream_events`, `read_logs`, `token_usage`, `cost_tracking`, `send_prompt`.
   - Normalized event schema (`session_started`, `prompt_sent`, `tool_call`, `file_modified`, `output_chunk`, `session_ended`, `error`) persisted in local SQLite and streamed to Control Plane.
2. **First-Party Adapters:**
   - **Claude Code adapter:** Process/CLI detection, session/log directory watcher, event & token parsing.
   - **OpenAI Codex adapter:** CLI/process detection, stdout/log tailing, session tracking.
   - **Cursor adapter:** App/process + workspace storage inspection (`detect`, `list_sessions`, `read_logs` where available).
   - **Gemini CLI adapter:** CLI probing, session/log streaming, token usage extraction when exposed.
   - **Generic CLI adapter:** Configurable command/log-pattern adapter for custom tools.
3. **Agent Hub UI (`frontend/`):**
   - `Agents` navigation view, Agent Detail screen (provider, device, project, capability badges, live event stream, execution history, token/cost summary where supported).

### Dependencies
- Phase 1 (Device Connectivity, WSS event pipeline, local SQLite).

### Acceptance Criteria
- Client agent detects installed and running instances of Claude Code, Codex, Cursor, and Gemini CLI across macOS/Linux/Windows.
- UI renders capability-aware controls (e.g., hides "Send Prompt" or "Cost" if the adapter does not declare that capability).
- Normalized agent events appear in the Dashboard within 250 ms of local emission when online, and buffer in SQLite when offline.

### Technical Risks & Mitigations
| Risk | Impact | Mitigation |
|------|--------|------------|
| Upstream agent CLI log formats or internal DB paths change across versions | High | Isolate parsing per adapter version, degrade gracefully to process-level `detect` + `read_logs`, and add golden log-fixture tests in CI. |
| High-frequency stdout/log bursts flooding WSS and UI | Medium | Batch/coalesce `output_chunk` events (e.g., 50 ms window or 16 KB chunks) with backpressure and ring-buffer limits. |

---

## Phase 3: Remote Workspace

**Goal:** Unify project repositories across machines under Workspaces and enable policy-governed, audited Remote Command Center operations.

### Deliverables
1. **Workspace Manager:**
   - Workspace CRUD + device/path bindings in PostgreSQL & SQLite.
   - Local git inspector (`git2` / `git` CLI) reporting branch, HEAD SHA, dirty/untracked counts, and auto-linking agent sessions by `cwd`.
   - `Workspaces` screen showing cross-device branch/status parity.
2. **Remote Command Center & Security Policy Engine:**
   - Per-device permission policy (`read_only`, `allowlisted`, `approval_required`) with zero unrestricted shell by default.
   - Structured read-only endpoints: `git status`, system resources, running processes.
   - Command Approval flow: real-time approval prompt in Tauri UI (and CLI prompt for headless nodes) with command preview, `cwd`, requester identity, and TTL.
   - Real-time `stdout`/`stderr` streaming and `SIGINT`/`SIGTERM` cancellation.
   - Append-only `command_audit_logs` in SQLite synced to PostgreSQL.
3. **Activity Timeline (`frontend/`):**
   - `Activity` view displaying unified audit log of pairings, commands, approvals/denials, and session lifecycle events.

### Dependencies
- Phase 1 (device auth, WSS) and Phase 2 (session linking).

### Acceptance Criteria
- Attempting an un-allowlisted remote command without approval is rejected and logged in `command_audit_logs`.
- Approving a command streams live output to the requester and records exit code, duration, and approver `device_id`.
- Secret-bearing environment variables (e.g., `AWS_SECRET_ACCESS_KEY`, `ANTHROPIC_API_KEY`) are stripped from remote process inspection and never transmitted.

### Technical Risks & Mitigations
| Risk | Impact | Mitigation |
|------|--------|------------|
| Command injection or path traversal in allowlisted commands | Critical | Never invoke via `sh -c` for allowlisted commands; pass explicit argv arrays and canonicalize `cwd` against registered workspace roots. |
| Headless Linux server has no GUI to click "Approve" | High | Support CLI approval (`devmesh approve <req_id>`) and pre-configured signed workspace allowlists for headless nodes. |

---

## Phase 4: File Transfer

**Goal:** Enable fast, resumable, end-to-end encrypted file and directory transfers using LAN/P2P-first transport with relay fallback.

### Deliverables
1. **P2P Data Plane (`crates/p2p-transport`):**
   - WebRTC DataChannel / QUIC transport negotiation via Control Plane ICE/STUN/TURN signaling.
   - E2EE session establishment (Noise / DTLS + X25519 + ChaCha20-Poly1305) verifying Ed25519 peer identity.
   - Automatic transport selection: LAN direct -> P2P -> encrypted relay fallback.
2. **Chunked Resumable Transfer Engine:**
   - 256 KB–1 MB chunking, SHA-256 per-chunk & file checksums, `.devmesh.part` staging, and resume bitmaps in SQLite.
   - Destination path validation (restricted to bound workspace paths or `~/DevMesh/Inbox`).
3. **File Transfer UI & CLI:**
   - Drag-and-drop transfer drawer/modal in Dashboard with throughput, ETA, transport badge (`LAN`/`P2P`/`Relay`), pause/resume/cancel.

### Dependencies
- Phase 1 (pairing/keys) and Phase 3 (workspace path bindings).

### Acceptance Criteria
- 1 GB file transfer over Gigabit LAN achieves >= 70% link saturation via direct LAN/P2P without touching the relay.
- Killing the network mid-transfer and restoring it resumes from the last verified chunk with matching final SHA-256.
- Attempting to write outside authorized workspace/inbox paths is blocked.

### Technical Risks & Mitigations
| Risk | Impact | Mitigation |
|------|--------|------------|
| Symmetric NATs / corporate firewalls blocking WebRTC/QUIC UDP | High | Bundle lightweight TURN/WSS encrypted relay fallback; clearly indicate `Relay` mode and enforce rate/size limits. |
| Large directory transfers creating thousands of small-file round-trips | Medium | Stream tar/zstd archive chunks for multi-file directory transfers while preserving per-file manifest checksums. |

---

## Phase 5: Shared Context

**Goal:** Provide a privacy-isolated Shared Context Engine for docs, project memory, session summaries, and Athena imports.

### Deliverables
1. **Shared Context Store & Sync:**
   - Schema & E2EE sync for `shared_context_items` (Markdown docs, project memory, session summaries, git metadata).
   - Strict workspace & ACL scoping (device/agent allowlist; private items stay local-only).
   - Built-in secret scanner (regex + entropy checks for API keys, PEM blocks, `.env` secrets) blocking/redacting leaks before sync.
2. **Athena Importer:**
   - CLI and UI importer parsing Athena memory/doc exports into DevMesh context items with source metadata and tags.
3. **Context Management UI:**
   - Workspace Context tab to browse, tag, scope, import (Athena), and explicitly attach context to supported agent sessions.

### Dependencies
- Phase 2 (session summaries), Phase 3 (workspaces), Phase 4 (E2EE P2P sync channel).

### Acceptance Criteria
- Context items bound to `Workspace A` are cryptographically and logically inaccessible to agents/devices in `Workspace B`.
- Importing an Athena export containing a synthetic API key triggers the secret guard and blocks/redacts the secret before persistence/sync.
- Syncing a context edit between two offline devices surfaces deterministic conflict resolution on reconnect.

### Technical Risks & Mitigations
| Risk | Impact | Mitigation |
|------|--------|------------|
| Accidental secret leakage in pasted session summaries or Athena exports | Critical | Run synchronous pre-commit secret scanner on both client before encryption and UI warning banner; fail closed on high-confidence matches. |
| Divergent edits to shared Markdown context offline | Medium | Use content-addressed revisions + Lamport timestamps; preserve both versions as conflict copies rather than silently overwriting. |

---

## Phase 6: Advanced Orchestration

**Goal:** Enable coordinated multi-machine, multi-agent workflows and community extensibility.

### Deliverables
1. **Remote Agent Launching & Prompting:**
   - Full `start_session`, `stop_session`, and `send_prompt` orchestration across paired devices with explicit context injection from Phase 5.
2. **Community Adapter SDK & Registry:**
   - Documented JSON-RPC/stdio adapter SDK, manifest validator, and local plugin loader (`~/.devmesh/adapters/`).
3. **Cross-Machine Task & Workflow Templates:**
   - Declarative workflow recipes (e.g., "Run Codex tests on Linux rig -> transfer coverage artifact to MacBook -> summarize failures").
4. **Observability & Cost Dashboards:**
   - Aggregated token/cost analytics across agents, workspaces, and time ranges on the Overview screen.

### Dependencies
- Phases 1–5 complete.

### Acceptance Criteria
- User can start a Gemini CLI or Claude Code session on a remote Linux machine from their macOS Dashboard with an attached Shared Context summary and monitor live output.
- A third-party community adapter written in any language (via JSON-RPC stdio) is discovered and usable in the Agent Hub without recompiling DevMesh.
- Overview dashboard displays accurate multi-device session counts, token usage, and cost rollups.

### Technical Risks & Mitigations
| Risk | Impact | Mitigation |
|------|--------|------------|
| Runaway remote agent loops consuming excessive API tokens | High | Enforce configurable per-session timeout/budget alerts and one-click remote `stop_session` kill switch. |
| Untrusted community adapters accessing sensitive local files | High | Run external JSON-RPC adapters with minimal environment (stripped secrets) and explicit capability declarations. |
