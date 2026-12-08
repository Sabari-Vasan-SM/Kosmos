# 02 — System Architecture Document

**Product:** DevMesh (Project Kosmos) — *"One workspace. Every machine. All your agents."*  
**Version:** 1.0.0  
**Status:** Design Specification  

---

## 1. Architectural Overview & Design Philosophy

DevMesh is a distributed, local-first developer workspace and AI coding agent orchestration layer. It connects a developer's personal and remote machines (macOS, Windows, Linux) into a unified, authenticated mesh without replacing their existing editors, shells, or AI coding assistants.

### 1.1 Core Design Principles

1. **Local-First & Offline-Resilient:** Every machine runs a self-contained **Client Agent** backed by a local SQLite database. Local agent discovery, local workspace indexing, local command execution, and cached state continue functioning when the Control Plane is unreachable or the machine is offline.
2. **Control Plane as Coordinator, Not Bottleneck:** The **Control Plane** (FastAPI + PostgreSQL) manages user accounts, device registry, pairing rendezvous, NAT traversal signaling (ICE/SDP), and high-level workspace metadata. Bulk data—file transfers, live terminal/command output streams, and high-frequency agent logs—flow directly peer-to-peer (P2P) over LAN (mDNS + QUIC) or WAN (WebRTC DataChannels), falling back to an encrypted relay only when direct traversal fails.
3. **Zero-Trust Device Mesh:** Every device has an Ed25519 cryptographic identity stored in the OS keychain. The Control Plane never holds plaintext private keys, cannot decrypt end-to-end encrypted (E2EE) P2P payloads or shared context blobs, and cannot execute arbitrary commands on a device.
4. **Explicit Capability & Least-Privilege Execution:** AI coding agents are integrated via capability-based adapters (`detect`, `list_sessions`, `start_session`, `stop_session`, `stream_events`, `read_logs`, `token_usage`, `cost_tracking`, `send_prompt`). Remote commands are governed by explicit per-device allowlists, interactive approval gates for privileged/destructive operations, and immutable audit logs—never an unrestricted remote shell by default.
5. **Privacy-Preserving Context:** The Shared Context Engine (including Athena memory/knowledge imports, project docs, session summaries, and git metadata) enforces strict workspace- and device-scoped visibility boundaries. Environment variables, SSH keys, and API tokens are never indexed or transmitted.

---

## 2. Architectural Challenges & Solutions

| Challenge | Impact | Architectural Solution |
| :--- | :--- | :--- |
| **NAT Traversal & Asymmetric Networks** | Developer laptops sit behind home/corporate NATs and CGNAT; direct inbound TCP/UDP often fails. | Multi-tier transport stack: (1) mDNS + direct QUIC on LAN, (2) ICE/STUN + WebRTC DataChannels for hole-punched WAN P2P, (3) E2EE TURN/WebSocket relay fallback. |
| **Heterogeneous AI Agent Ecosystems** | Claude Code, OpenAI Codex, Cursor, Gemini CLI, and custom CLI tools expose wildly different interfaces (files, sockets, stdout, SQLite, MCP). | Capability-based **Agent Adapter** trait in the Rust Client Agent. Each adapter declares supported capabilities and normalizes telemetry into a unified event schema. |
| **Split-Brain & Offline State Divergence** | Devices go offline, sleep, or switch networks mid-session, causing stale device status or missed context updates. | Hybrid Logical Clocks / monotonic per-device sequence numbers (`sync_cursor`), idempotent `msg_id` deduplication, local SQLite outbox queue, and delta sync on reconnect. |
| **Remote Execution Blast Radius** | A compromised Control Plane or stolen dashboard session could execute destructive commands across all paired machines. | Local-side policy enforcement in the Rust Client Agent: signed command requests, command classification (safe/read-only vs. approval-required), explicit local user/peer approval tokens, and append-only audit logs. |
| **Secret & Context Leakage** | Indexing project directories or agent logs risks exfiltrating `.env` files, API keys, or private workspace context to unrelated devices. | Pre-index secret-scrubbing filters (`.env`, `~/.ssh`, token regexes), explicit opt-in sharing rules per workspace/device, and E2EE payloads for shared context items. |
| **Cross-Platform Process & Keychain Differences** | macOS, Windows, and Linux differ in process trees, filesystem watchers, and credential stores. | Rust Client Agent abstracts platform specifics behind traits: `keyring` (Keychain / Credential Manager / Secret Service), `notify` (FSEvents / ReadDirectoryChangesW / inotify), and `sysinfo`. |

---

## 3. High-Level Component Architecture

DevMesh consists of four primary architectural tiers:

1. **DevMesh Desktop / Client Agent (Tauri 2 + Rust)** — Runs on every developer machine.
2. **DevMesh Control Plane (FastAPI + Python + PostgreSQL)** — Cloud or self-hosted coordination service.
3. **DevMesh Dashboard (React + TypeScript)** — Material Design 3 UI embedded in Tauri and served as a web app.
4. **DevMesh Communication Layer** — Hybrid WSS + mDNS + WebRTC/QUIC P2P + Encrypted Relay transport fabric.

```
+-----------------------------------------------------------------------+
|                        DevMesh Dashboard                              |
|        React 18 + TypeScript + Material Design 3 (Web & Tauri)        |
+-----------------------------------+-----------------------------------+
                                    | HTTPS / WSS (Web) or Tauri IPC (Desktop)
+-----------------------------------v-----------------------------------+
|                   DevMesh Control Plane (FastAPI)                     |
|  Auth/Pairing | Device Registry | Signaling | Workspace/Audit Metadata|
|                         PostgreSQL 16                                 |
+-------------------+-------------------------------+-------------------+
                    | WSS (TLS 1.3 + Ed25519 Auth)  |
        +-----------v-----------+       +-----------v-----------+
        | Client Agent (Node A) |       | Client Agent (Node B) |
        |  Tauri 2 + Rust Core  |<----->|  Tauri 2 + Rust Core  |
        |  SQLite | Adapters    |  P2P  |  SQLite | Adapters    |
        +-----------------------+ (QUIC/WebRTC + E2EE) +--------+
```

---

## 4. Component Responsibilities & Service Boundaries

### 4.1 DevMesh Desktop / Client Agent (Tauri 2 + Rust)

The Client Agent is the authoritative runtime on each developer machine. It runs as a background daemon/tray service (with optional headless CLI mode for Linux servers/containers) and hosts the Tauri desktop shell.

**Core Internal Modules:**

1. **Identity & Security Module (`identity`)**
   - Generates and stores the device's Ed25519 identity keypair and X25519 key-agreement keypair in the OS keychain (`Keychain` on macOS, `Credential Manager` on Windows, `libsecret`/Keyring on Linux).
   - Signs outbound Control Plane frames and P2P handshake challenges.
   - Verifies peer device signatures against the local trusted-devices table.
2. **Mesh & Transport Engine (`mesh`)**
   - Maintains a persistent outbound WSS connection to the Control Plane with exponential backoff + jitter.
   - Runs mDNS (`_devmesh._udp.local`) listener/broadcaster for zero-config LAN discovery.
   - Manages QUIC (LAN/direct) and WebRTC DataChannel (WAN P2P) connections, plus automatic fallback to the Control Plane / TURN encrypted relay.
   - Emits heartbeats (CPU, RAM, disk, load average, active network interfaces, online adapters) every 15s (configurable).
3. **Agent Hub (`agent_hub`)**
   - Loads built-in and community-registered **Agent Adapters** (Claude Code, OpenAI Codex, Cursor, Gemini CLI, Generic CLI).
   - Periodically discovers running/installed agents via process inspection, CLI probing, and log/socket/config file watching.
   - Normalizes agent lifecycle events, stdout/stderr logs, session status, and token/cost metrics into the DevMesh event stream.
   - Enforces capability checks before forwarding `start_session`, `stop_session`, or `send_prompt` requests.
4. **Remote Command Center (`command_center`)**
   - Executes authorized local operations (`git status`, `git diff`, test runners, build scripts, or allowlisted commands).
   - Evaluates every incoming remote command against the local **Policy Engine**:
     - `ALLOW_AUTO`: Read-only, pre-allowlisted inspection commands (e.g., `git status`, `uname`, `ps`).
     - `REQUIRE_APPROVAL`: Mutating or custom commands; pauses execution, pushes an approval prompt to the user's Dashboard/Desktop notification, and awaits a signed `approval_token` before spawning the process.
     - `DENY`: Unrestricted shell invocations (`bash -c`, `sh -i`, `rm -rf /`, etc.) or disallowed paths.
   - Streams PTY/stdout/stderr chunks back to the requester and writes an immutable entry to local `command_audit_logs` (synced to Control Plane).
5. **Workspace Manager (`workspace_mgr`)**
   - Tracks registered local project directories, git remotes, active branch, HEAD commit, and dirty state via `git2` / CLI + filesystem watchers.
   - Links local project paths to logical DevMesh Workspaces so the same repository on a MacBook and a Linux GPU box is correlated under one workspace.
6. **Shared Context Engine (`context_engine`)**
   - Indexes workspace documentation, session summaries, git metadata, and **Athena** knowledge imports (structured markdown/JSON memory bundles).
   - Applies secret-scrubbing rules (ignoring `.env*`, `*.pem`, `*.key`, `~/.ssh`, and high-entropy token patterns) before persisting or sharing.
   - Enforces explicit sharing scopes (`local_only`, `workspace_devices`, `explicit_peers`).
7. **File Transfer Engine (`file_transfer`)**
   - Implements chunked (256 KiB–1 MiB), SHA-256 verified, resumable file transfers over P2P DataChannels/QUIC (with relay fallback).
   - Enforces workspace root sandboxing (prevents path traversal outside authorized workspace directories).
8. **Local Storage & Sync Outbox (`storage`)**
   - Embedded SQLite database (WAL mode) storing device trust records, workspaces, agent sessions, buffered events, command audit logs, transfer checkpoints, shared context items, and sync cursors.
9. **Local API & Tauri IPC (`local_api`)**
   - Exposes Tauri commands to the embedded React UI and an optional localhost-bound HTTP/WS API (`127.0.0.1:47200`, authenticated via ephemeral local bearer token) for CLI/headful integration.

### 4.2 DevMesh Control Plane (FastAPI + Python + PostgreSQL)

The Control Plane is a stateless-compute, PostgreSQL-backed coordination service that can run in the cloud or be self-hosted via Docker.

**Service Boundaries & Modules:**

1. **Auth & Account Service**
   - Handles user authentication (OAuth2/OIDC or email+password/passkey for self-hosted), JWT issuance for Dashboard web sessions, and session revocation.
2. **Device Registry & Pairing Service**
   - Issues short-lived pairing codes (PAKE/OTP tokens with 180-second TTL) for onboarding new devices.
   - Stores device public keys (`ed25519_pub`, `x25519_pub`), OS/architecture metadata, capabilities, online status, and revocation state.
   - **Boundary:** Never stores device private keys and never acts as a CA that can forge device signatures.
3. **Signaling & Connection Broker**
   - Maintains active WebSocket connections from online Client Agents and Dashboard clients.
   - Relays WebRTC SDP offers/answers and ICE candidates between authenticated peer devices.
   - Provides an optional, rate-limited **Encrypted Relay** channel for devices behind symmetric NATs when TURN/P2P fails; the Control Plane sees only E2EE ciphertext envelopes.
4. **Workspace & Session Metadata Service**
   - Stores logical workspaces, device-to-workspace bindings, agent session summaries, command audit log replicas, and shared context metadata/sync watermarks.
5. **Event Router**
   - Fans out real-time device status updates, agent session events, and approval requests from Client Agents to connected Dashboard sessions belonging to the same user/organization.

### 4.3 DevMesh Dashboard (React + TypeScript)

The Dashboard is a single React + TypeScript codebase following **Material Design 3** principles (neutral surface hierarchy, restrained accent color, clean typography, zero gratuitous glassmorphism).

- **Dual Hosting:** Runs natively inside the Tauri WebView (communicating with the local Rust Client Agent via Tauri IPC and optionally with the Control Plane) and as a standalone web app (communicating with the Control Plane over HTTPS/WSS, and directly with local/LAN Client Agents when permitted).
- **Six Primary Views:** Overview, Devices, Agents, Workspaces, Activity, and Settings (plus Command Approval modal and File Transfer drawer).

### 4.4 DevMesh Communication Layer

A layered transport fabric that decouples **control signaling** from **high-throughput data**:

| Layer | Protocol | Purpose | Encryption |
| :--- | :--- | :--- | :--- |
| **Control & Signaling** | WebSocket over TLS 1.3 (`wss://`) | Device registration, heartbeats, SDP/ICE signaling, command approval routing, metadata sync. | TLS 1.3 + Ed25519 per-message device signatures. |
| **LAN Discovery** | mDNS / DNS-SD (`_devmesh._udp.local`) | Zero-config discovery of paired devices on the same subnet. | Announces device ID hash & listening port; verified via Ed25519 challenge on connect. |
| **LAN Direct Data** | QUIC (`quinn`) | Low-latency file transfers, log streaming, terminal I/O on local networks. | TLS 1.3 mutual auth (Ed25519/X25519) + application E2EE. |
| **WAN P2P Data** | WebRTC DataChannels (ICE/STUN) | Direct NAT-traversed P2P streams across the internet. | DTLS 1.3 + Noise/X25519+ChaCha20-Poly1305 E2EE. |
| **Relay Fallback** | TURN / Control Plane WSS Relay | Guaranteed connectivity when symmetric NAT or strict firewalls block P2P. | End-to-End Encrypted (ChaCha20-Poly1305); relay sees only routing headers + ciphertext. |

---

## 5. Data & Control Flow

### 5.1 Control Flow vs. Data Flow Separation

- **Control Flow (Always via Control Plane or Local IPC):**
  - Device pairing, key exchange, and revocation.
  - WebRTC SDP/ICE signaling.
  - Remote command request metadata & user approval decisions.
  - Workspace registration and sync cursor negotiation.
- **Data Flow (P2P-First, Relay Fallback):**
  - High-volume agent stdout/event streams.
  - Remote command PTY/output streams.
  - Chunked file transfers.
  - E2EE Shared Context payloads (Athena bundles, session summaries, docs).

### 5.2 Typical End-to-End Flows

1. **Agent Telemetry Flow:** Local AI agent writes to log/socket -> Rust Agent Adapter parses & normalizes event -> Stored in local SQLite (`agent_events`) -> Pushed over local IPC to Desktop UI and over WSS/P2P to Control Plane / remote Dashboards.
2. **Remote Command Flow:** Dashboard user requests `cargo test` on remote Linux workstation -> Control Plane routes signed `command.request` to Linux Client Agent -> Linux Policy Engine classifies command -> If approval needed, prompts user -> On signed approval, executes in sandboxed workspace directory -> Streams stdout/stderr over P2P (or WSS fallback) -> Logs immutable audit record in both SQLite and PostgreSQL.
3. **File Transfer Flow:** User drags a build artifact or dataset from MacBook to Linux workstation -> MacBook Client Agent checks for LAN QUIC or WAN WebRTC P2P path (negotiating via Control Plane if not yet open) -> Streams 512 KiB E2EE chunks with SHA-256 verification -> Linux Client Agent writes to `.part` file, verifies hash, atomically renames into target workspace, and records transfer completion.

---

## 6. Offline & Reconnect Resilience

DevMesh is designed so that network interruptions never lose work or break local workflows:

1. **Local SQLite Outbox (`sync_state` & `sync_outbox`):**
   - Mutations generated while offline (new workspace bindings, command audit logs, agent session summaries, shared context updates) are committed to local SQLite first and appended to `sync_outbox` with a monotonically increasing `local_seq`.
2. **Idempotent Delivery:**
   - Every protocol envelope carries a UUIDv7 `msg_id` and `sender_device_id`. Both the Control Plane and peer Client Agents track recently processed `msg_id`s to safely ignore duplicates on retry.
3. **Reconnection Backoff:**
   - Control Plane WSS uses truncated exponential backoff with full jitter: `delay = min(60s, 1s * 2^attempt) * random(0.5, 1.0)`.
   - P2P connections run ICE restarts on network interface changes (e.g., laptop waking from sleep or switching Wi-Fi to hotspot).
4. **Delta Sync on Reconnect:**
   - Upon reconnecting, the Client Agent exchanges its `last_acked_seq` per entity stream (`workspaces`, `agent_sessions`, `command_audit_logs`, `shared_context_items`) with the Control Plane and flushes pending outbox records in order.
5. **Conflict Resolution:**
   - **Append-only streams** (`agent_events`, `command_audit_logs`, `file_transfers`): Conflict-free by design; merged by `(device_id, seq)` / `msg_id`.
   - **Mutable metadata** (`workspaces`, `shared_context_items`): Resolved via Last-Write-Wins (LWW) using HLC/UTC timestamps + `version` integer, with `content_hash` comparison to detect true divergence.

---

## 7. Local-First Design & Storage Strategy

| Aspect | Local Client Agent (SQLite) | Control Plane (PostgreSQL) |
| :--- | :--- | :--- |
| **Source of Truth For** | Local filesystem paths, running processes, raw agent logs, local command execution, private/local-only context, device private keys (keychain). | User accounts, global device registry, pairing codes, cross-device workspace links, audit log archive, active connection routing. |
| **Retention** | High-frequency `agent_events` pruned/rolled up locally (e.g., 7–30 days configurable); audit logs retained indefinitely or per policy. | Stores session summaries, metadata, and audit logs; does **not** store raw high-volume agent stdout or private files. |
| **Performance** | SQLite in `WAL` mode with `synchronous=NORMAL`, prepared statements, and indexed queries for sub-millisecond UI responsiveness. | PostgreSQL 16 with `JSONB` for flexible adapter capabilities/metadata, composite indexes, and time-range partitioning for audit/event tables. |

---

## 8. P2P vs. Relay Trade-Offs

| Dimension | LAN Direct (mDNS + QUIC) | WAN P2P (WebRTC DataChannels) | Encrypted Relay (TURN / WSS Relay) |
| :--- | :--- | :--- | :--- |
| **Latency** | Sub-millisecond (~0.5–2 ms) | Low (direct ISP path, ~15–60 ms) | Higher (hairpinned through relay, ~40–150 ms) |
| **Throughput** | Saturates gigabit/Wi-Fi 6E | High (limited by uplink/downlink) | Bandwidth-capped & metered on hosted relays |
| **Firewall/NAT Traversal** | Works on flat LANs; blocked by AP isolation | Succeeds on ~80–85% of NATs via STUN/ICE | 100% connectivity (runs over HTTPS/443) |
| **Control Plane Cost** | Zero | Negligible (signaling only) | Significant (egress bandwidth + relay compute) |
| **Security** | E2EE + LAN-only | E2EE (DTLS + application layer) | E2EE (relay cannot inspect payload) |

**Routing Decision Algorithm:**
1. Check if peer is discovered on LAN via mDNS and reachable via direct QUIC probe (< 150 ms timeout). If yes, **use LAN QUIC**.
2. Otherwise, initiate ICE/STUN negotiation via Control Plane WSS to establish a **WebRTC DataChannel**.
3. If ICE fails within 5 seconds (e.g., symmetric NAT or corporate UDP block), seamlessly promote the **Encrypted Relay** path while continuing background ICE re-probes on network changes.

---

## 9. Technology Stack Rationale

| Layer | Choice | Rationale |
| :--- | :--- | :--- |
| **Desktop & Agent Runtime** | **Tauri 2 + Rust** | Minimal memory footprint (~30–50 MB vs. Electron's 200+ MB), native OS integration, memory-safe async I/O (`tokio`), native crates for QUIC (`quinn`), WebRTC (`webrtc`), crypto (`ed25519-dalek`, `chacha20poly1305`), and SQLite (`sqlx`/`rusqlite`). |
| **Frontend UI** | **React 18 + TypeScript + Material Design 3** | Mature ecosystem, strict type safety shared with protocol schemas, single codebase for Tauri WebView and standalone web dashboard, clean/accessible MD3 component ergonomics. |
| **Control Plane Backend** | **FastAPI (Python 3.12+)** | Rapid development of REST + WebSocket APIs, native Pydantic v2 schema validation, strong async support (`uvicorn` + `asyncpg`), easy self-hosting via Docker. |
| **Control Plane Database** | **PostgreSQL 16** | Battle-tested ACID guarantees, `JSONB` for extensible agent capabilities and metadata, `UUID` native support, strong indexing and partitioning. |
| **Local Storage** | **SQLite 3 (WAL mode)** | Zero-admin embedded database, single-file portability, concurrent read/write in WAL mode, fast local full-text/indexed queries. |
| **Packaging & CI/CD** | **Docker + GitHub Actions** | Reproducible self-hosted Control Plane deployments (Compose/containers) and automated cross-platform Tauri builds (macOS Universal, Windows MSI/NSIS, Linux AppImage/deb). |
