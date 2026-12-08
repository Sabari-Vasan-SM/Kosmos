# DevMesh (Project Kosmos) — Product Requirements Document (PRD)

**Tagline:** *"One workspace. Every machine. All your agents."*  
**Version:** 1.0  
**Status:** Design Baseline  
**License:** Open Source (Apache-2.0 / MIT dual-compatible core)

---

## 1. Executive Summary & Vision

Modern software engineers rarely work on a single machine with a single tool. A typical workflow spans a primary laptop (macOS), a headless Linux build server or GPU workstation, a Windows test rig, and multiple concurrent AI coding agents—such as Claude Code, OpenAI Codex, Cursor, Gemini CLI, and custom CLI runners—operating across local and remote directories.

**DevMesh** is an open-source, cross-platform developer workspace and orchestration layer that unifies a developer's machines, project environments, and AI coding agents into a single secure mesh.

**What DevMesh Is:**
- A **control and observability plane** across all developer-owned machines (macOS, Windows, Linux).
- A **capability-based orchestration layer** for discovering, monitoring, and interacting with heterogeneous AI coding agents.
- A **secure, local-first peer-to-peer mesh** for workspace state, authorized remote commands, selective context sharing, and fast file transfers.

**What DevMesh Is NOT:**
- DevMesh is **not another AI coding assistant, IDE, or LLM wrapper**. It does not compete with Claude Code, Codex, Cursor, or Gemini CLI; it connects and orchestrates them.

---

## 2. Target Personas

### 2.1 Polyglot / Multi-Machine Individual Developer ("Alex")
- **Setup:** MacBook Pro for daily driving, Ubuntu desktop with dual GPUs for ML/builds, Windows VM for cross-platform testing.
- **Pain Points:** Constantly SSHing into boxes, losing track of which machine has which branch checked out, forgetting where a Claude Code or Codex session was left running, manually `scp`-ing artifacts between hosts.
- **DevMesh Value:** Sees every machine, git branch, and active agent session in one minimal dashboard; approves a remote build or test run with one click; drags a build artifact from Linux to macOS over LAN P2P.

### 2.2 AI-Native Power User / Agent Orchestrator ("Priya")
- **Setup:** Runs 3–5 concurrent coding agents across multiple worktrees and machines (e.g., Gemini CLI refactoring backend on Linux, Cursor editing frontend on macOS, Codex writing tests).
- **Pain Points:** Fragmented terminal tabs, no unified view of session status/logs/token spend, repeating project context and architecture notes to every new agent session.
- **DevMesh Value:** Unified Agent Hub showing real-time normalized events, logs, and cost/token metrics (where exposed by the agent); Shared Context Engine with Athena import so approved project memory is available across workspaces without leaking secrets.

### 2.3 Security-Conscious Tech Lead / Small Team Maintainer ("Marcus")
- **Setup:** Manages shared staging/build servers and collaborates across a small engineering team.
- **Pain Points:** Giving remote shell access or sharing `.env` files is risky; needs auditability of what commands were run, by whom, and on which device.
- **DevMesh Value:** Cryptographic device identity (Ed25519), explicit pairing codes, per-device RBAC and command allowlists, human-in-the-loop approval for dangerous commands, immutable audit logs, and strict secret isolation.

---

## 3. Core Product Principles

1. **Local-First & Resilient:** Every client node runs a Tauri + Rust daemon with local SQLite persistence. Workspaces, local agent monitoring, and cached state remain usable offline and reconcile automatically on reconnect.
2. **Security by Architecture, Not Afterthought:** Mutual Ed25519 device authentication, TLS 1.3 to the control plane, end-to-end encryption (E2EE) for P2P data/files/context, zero unrestricted remote shell by default, and strict secret isolation (never auto-transmit `.env`, SSH keys, or API keys).
3. **Capability-Based Agent Agnosticism:** AI agents vary wildly in what they expose. DevMesh never assumes uniform APIs; adapters declare capabilities (`detect`, `list_sessions`, `start_session`, `stop_session`, `stream_events`, `read_logs`, `token_usage`, `cost_tracking`, `send_prompt`) and the UI gracefully adapts.
4. **LAN/P2P-First, Relay-Capable:** Data-heavy operations (file transfers, log streams, context sync) prefer direct LAN (mDNS) or WebRTC/QUIC P2P connections, falling back to an encrypted relay only when NAT traversal requires it.
5. **Minimal, Calm UI:** Inspired by Material Design 3—neutral surfaces, restrained accent colors, clean typography, high information density without visual clutter, glassmorphism, or gratuitous gradients.

---

## 4. Functional Requirements by Module

### Module A: Mesh Network
*Decentralized device connectivity, identity, discovery, and health monitoring.*

| ID | Requirement | Priority | Acceptance Criteria |
|----|-------------|----------|---------------------|
| **FR-A1** | **Cross-Platform Client Agent** | P0 | Native Tauri + Rust daemon runs on macOS (arm64/x64), Windows (x64/arm64), and Linux (x64/arm64, systemd/user service) with < 80 MB idle RSS. |
| **FR-A2** | **Cryptographic Device Identity** | P0 | On first launch, client generates an Ed25519 keypair stored in the OS keychain (Keychain/Credential Manager/Secret Service) and derives a stable `device_id`. |
| **FR-A3** | **Secure Device Pairing** | P0 | Devices pair via short-lived PAKE/OTP pairing codes (e.g., 6-digit / QR / CLI token) with explicit fingerprint confirmation before trust is established. |
| **FR-A4** | **Device Metadata & Telemetry** | P0 | Client reports OS, architecture, hostname, CPU/RAM/disk utilization, network interfaces, and DevMesh agent version via periodic heartbeats. |
| **FR-A5** | **Multi-Transport Connectivity** | P0 | Control Plane WebSocket (WSS) for signaling/presence; mDNS for zero-config LAN discovery; WebRTC/QUIC P2P for direct data; TURN/relay fallback for symmetric NATs. |
| **FR-A6** | **Auto-Reconnect & Offline Resilience** | P0 | Exponential backoff with jitter on disconnect; local SQLite queues unsent state/audit events and syncs idempotently on reconnect. |
| **FR-A7** | **Explicit Device Revocation** | P0 | User can revoke any paired device from any trusted node or control plane; revocation immediately invalidates session tokens and terminates active P2P/WSS channels. |

### Module B: Agent Hub
*Capability-based discovery, session tracking, and orchestration for AI coding agents.*

| ID | Requirement | Priority | Acceptance Criteria |
|----|-------------|----------|---------------------|
| **FR-B1** | **Capability-Based Adapter Registry** | P0 | Built-in adapters declare supported capability flags (`detect`, `list_sessions`, `start_session`, `stop_session`, `stream_events`, `read_logs`, `token_usage`, `cost_tracking`, `send_prompt`). Unsupported actions are cleanly disabled in UI/API. |
| **FR-B2** | **First-Party Agent Adapters** | P0 | Ship adapters for: **Claude Code**, **OpenAI Codex**, **Cursor**, **Gemini CLI**, and a **Generic CLI Adapter** (configurable via manifest/JSON-RPC). |
| **FR-B3** | **Automatic Agent Discovery** | P0 | Client agent periodically probes installed CLIs, active processes, local sockets, and known config/log paths to detect available agents and running sessions. |
| **FR-B4** | **Normalized Event & Log Streaming** | P0 | Adapter outputs are mapped to a unified event schema (`session_started`, `prompt_sent`, `tool_call`, `file_modified`, `output_chunk`, `session_ended`, `error`) and streamed in real time to authorized viewers. |
| **FR-B5** | **Token & Cost Observability** | P1 | When an adapter declares `token_usage` or `cost_tracking`, DevMesh aggregates input/output tokens and estimated cost per session, workspace, and day. |
| **FR-B6** | **Remote Session Control** | P1 | For adapters supporting `start_session`, `stop_session`, or `send_prompt`, users can launch, interrupt, or prompt an agent session on a paired device (subject to RBAC and command policy). |
| **FR-B7** | **Community Adapter Extensibility** | P2 | Developers can register custom adapters via local JSON-RPC/stdio plugin manifests without recompiling DevMesh. |

### Module C: Remote Command Center
*Policy-governed remote execution, live output, and git/system inspection.*

| ID | Requirement | Priority | Acceptance Criteria |
|----|-------------|----------|---------------------|
| **FR-C1** | **No Unrestricted Remote Shell by Default** | P0 | Arbitrary interactive shells are disabled by default. Remote execution is scoped to registered workspace commands, allowlisted binaries, or explicitly approved one-off commands. |
| **FR-C2** | **Per-Device Permission Policies** | P0 | Each device enforces local policy tiers: `read_only` (git status, system stats), `allowlisted` (e.g., `cargo test`, `npm run build`), and `approval_required` (arbitrary or destructive commands). |
| **FR-C3** | **Human-in-the-Loop Command Approval** | P0 | Commands flagged as elevated/dangerous trigger a real-time approval prompt on the target device (or designated approver) showing exact command, working directory, requester, and timeout before execution. |
| **FR-C4** | **Real-Time Output Streaming** | P0 | Approved commands stream `stdout`, `stderr`, exit code, and duration in real time over E2EE P2P or WSS with cancellation (`SIGINT`/`SIGTERM`) support. |
| **FR-C5** | **Git & System Inspection** | P0 | Read-only structured endpoints for `git status`, current branch/commit, dirty file count, running processes, and CPU/memory/disk usage. |
| **FR-C6** | **Immutable Audit Logs** | P0 | Every command request, approval/denial decision, requester `device_id`, timestamp, and exit status is written to an append-only local SQLite log and synced to Control Plane PostgreSQL. |

### Module D: Shared Context Engine
*Selective, privacy-isolated sharing of project knowledge across devices and agents.*

| ID | Requirement | Priority | Acceptance Criteria |
|----|-------------|----------|---------------------|
| **FR-D1** | **Context Item Types** | P1 | Supports structured context items: Markdown docs, project memory notes, agent session summaries, and git metadata snapshots. |
| **FR-D2** | **Athena Import** | P1 | Built-in importer ingests Athena knowledge/memory exports into DevMesh Shared Context items, preserving source attribution and tags. |
| **FR-D3** | **Strict Privacy & Scope Isolation** | P0 | Context items are explicitly scoped to a `workspace_id` and ACL (allowed devices/agents). Private context is **never** automatically exposed to unrelated workspaces, devices, or agents. |
| **FR-D4** | **Secret Stripping & Guardrails** | P0 | Context ingestion and sync run a secret-scanning filter (API keys, private keys, `.env` patterns, tokens) and block or redact matches before storage/transmission. |
| **FR-D5** | **Context Sync & Conflict Resolution** | P1 | E2EE sync across workspace-bound devices using content hashes and vector/lamport timestamps with deterministic conflict surfacing. |
| **FR-D6** | **Agent Context Injection** | P2 | Users can explicitly attach selected context items when starting or prompting an agent session (e.g., injecting a summary into Claude Code or Gemini CLI). |

### Module E: File Transfer
*Fast, resumable, peer-to-peer file and directory transfer between paired devices.*

| ID | Requirement | Priority | Acceptance Criteria |
|----|-------------|----------|---------------------|
| **FR-E1** | **LAN/P2P-First Transport** | P1 | Transfers automatically select LAN direct TCP/QUIC when on the same subnet, WebRTC/QUIC P2P across NATs, and encrypted relay only as fallback. |
| **FR-E2** | **Chunked & Resumable Transfers** | P1 | Files are split into fixed-size chunks with SHA-256 per-chunk and whole-file checksums; interrupted transfers resume from the last verified chunk. |
| **FR-E3** | **Progress, Speed & Cancellation** | P1 | UI displays transfer queue, bytes transferred, throughput (MB/s), ETA, transport mode (`LAN`, `P2P`, `Relay`), and pause/cancel controls. |
| **FR-E4** | **Drag-and-Drop & Path Scoping** | P1 | Users can drag-and-drop files in the Dashboard or trigger transfers via CLI; destination paths are restricted to authorized workspace directories or a designated DevMesh inbox unless approved. |

### Module F: Workspace Manager
*Unified project abstraction binding repositories, devices, branches, and agent sessions.*

| ID | Requirement | Priority | Acceptance Criteria |
|----|-------------|----------|---------------------|
| **FR-F1** | **Workspace Definition** | P0 | A Workspace groups a logical project (name, repo remote URL, description) with one or more `(device_id, local_path)` bindings. |
| **FR-F2** | **Live Git & Environment State** | P0 | Each device binding reports current git branch, HEAD commit SHA, dirty/untracked counts, and last-active timestamp. |
| **FR-F3** | **Session Association** | P0 | Active and historical agent sessions are automatically linked to their matching workspace by working directory path. |
| **FR-F4** | **Cross-Device Workspace View** | P1 | Users can inspect a workspace across all bound machines side-by-side (e.g., `main` on Linux build box vs. `feat/ui` on macOS laptop) and trigger sync/transfers between them. |

---

## 5. Non-Functional Requirements

| Category | Requirement | Target / Constraint |
|----------|-------------|---------------------|
| **Performance** | Control plane event dispatch latency (P95) | < 100 ms over WSS; < 25 ms over LAN P2P |
| **Performance** | File transfer throughput on Gigabit LAN | >= 70% of link saturation (~80+ MB/s) |
| **Resource Footprint** | Desktop/Client Agent idle memory (RSS) | < 80 MB RAM, < 1% CPU when idle |
| **Security** | Transport encryption | TLS 1.3 (Control Plane); Noise / DTLS + X25519 + ChaCha20-Poly1305 (P2P) |
| **Security** | Secret protection | Zero plaintext secrets in logs, DBs, or context sync; OS keychain for keys |
| **Availability** | Offline local operation | 100% of local workspace, agent monitoring, and cached context work offline |
| **Cross-Platform** | Supported OS targets | macOS 13+, Windows 10/11, Linux (Ubuntu 22.04+, Fedora, Arch) |
| **Accessibility & UI** | Design system compliance | Material Design 3 tokens, WCAG AA contrast, keyboard-navigable |

---

## 6. Out of Scope / Non-Goals (v1.x)

To keep DevMesh focused and maintainable, the following are explicitly **out of scope**:
1. **Building an LLM or Code Editor:** DevMesh will not embed a Monaco/CodeMirror IDE or ship proprietary LLM coding models.
2. **Cloud-Hosted Remote Execution VMs:** DevMesh connects *your* machines; it is not a Codespaces/Gitpod cloud VM provider.
3. **Unrestricted SSH Replacement:** DevMesh will not provide raw unlogged root shell access by default.
4. **Enterprise Multi-Tenant SaaS Billing / SSO:** v1 targets individual developers and small self-hosted teams; SAML/SCIM enterprise billing is deferred.
5. **Automatic Prompt/Context Broadcasting:** DevMesh will never silently broadcast local files or context to all agents without explicit workspace binding and user opt-in.

---

## 7. Success Metrics

| Metric | Target (6 Months Post-v1.0) | Measurement Method |
|--------|-----------------------------|--------------------|
| **Time to First Paired Mesh** | < 3 minutes from install to 2 paired devices | Onboarding telemetry (opt-in) / usability tests |
| **Agent Discovery Accuracy** | >= 95% detection rate for supported local agents | Automated integration test suite across OSes |
| **P2P Direct Connection Rate** | >= 80% of cross-device sessions establish direct LAN/P2P without relay | Connection transport metrics |
| **Reconnect Recovery Rate** | 99.5% of transient network drops recover within 10s without lost audit events | Chaos/network-drop integration tests |
| **Security Posture** | 0 unauthenticated command executions; 0 secret leaks in context sync | Security audit & automated secret-leak test suite |
| **Open Source Adoption** | 1,000+ GitHub stars, 10+ community agent adapters / contributors | GitHub repository metrics |
