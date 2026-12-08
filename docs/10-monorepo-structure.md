# DevMesh (Project Kosmos) — Monorepo Folder Structure

**Version:** 1.0  
**Scope:** Complete repository layout, workspace tooling, and package boundary definitions

---

## 1. Repository Layout

```text
kosmos/
├── .github/
│   ├── workflows/
│   │   ├── ci-rust.yml                  # Cargo fmt, clippy, unit/integration tests (macOS, Win, Linux)
│   │   ├── ci-frontend.yml              # TypeScript typecheck, ESLint, Vitest, Vite build
│   │   ├── ci-control-plane.yml         # Ruff, mypy, pytest against ephemeral PostgreSQL
│   │   ├── ci-protocol-codegen.yml      # Verify JSON Schema -> Rust/TS/Pydantic types are in sync
│   │   └── release-desktop.yml          # Cross-platform Tauri bundle & headless agent binary releases
│   └── PULL_REQUEST_TEMPLATE.md
├── Cargo.toml                           # Root Rust workspace manifest (desktop + shared crates)
├── package.json                         # Root pnpm workspace manifest (frontend + shared TS packages)
├── pnpm-workspace.yaml
├── Makefile                             # Unified developer shortcuts (dev, test, codegen, lint, docker-up)
├── README.md
├── LICENSE
│
├── protocol/                            # Single source of truth for wire contracts & schemas
│   ├── schemas/
│   │   ├── envelope.schema.json         # Versioned message envelope (msg_id, type, sender, sig)
│   │   ├── pairing.schema.json          # PAKE/OTP handshake & device identity payloads
│   │   ├── heartbeat.schema.json        # Device telemetry & health metrics
│   │   ├── agent-adapter.schema.json    # Capability flags, JSON-RPC methods, normalized events
│   │   ├── command.schema.json          # Remote command request, approval, stdout/stderr, audit
│   │   ├── file-transfer.schema.json    # Chunk manifest, resume bitmap, transfer status
│   │   └── context.schema.json          # Shared context item, ACL scope, Athena import format
│   ├── codegen/
│   │   ├── generate.py                  # Generates Rust, TypeScript, and Pydantic models from JSON Schema
│   │   └── check_sync.sh
│   └── examples/                        # Golden JSON fixtures used by cross-language contract tests
│
├── crates/                              # Shared Rust crates (used by Tauri desktop & headless CLI/daemon)
│   ├── devmesh-protocol/                # Generated & hand-written Rust wire types + Ed25519 envelope signing
│   ├── devmesh-crypto/                  # Ed25519 identity, OS keychain abstraction, Noise/X25519/ChaCha20 E2EE
│   ├── devmesh-storage/                 # Local SQLite (sqlx) migrations, repositories, offline sync queue
│   ├── devmesh-p2p/                     # mDNS LAN discovery, WebRTC/QUIC P2P transport, relay fallback, chunking
│   ├── devmesh-adapters/                # Capability-based Agent Adapter trait, registry & built-in adapters
│   │   └── src/
│   │       ├── traits.rs                # AgentAdapter trait + CapabilitySet bitflags/struct
│   │       ├── registry.rs              # Discovery loop & community JSON-RPC/stdio adapter loader
│   │       ├── claude_code.rs           # Claude Code adapter
│   │       ├── codex.rs                 # OpenAI Codex adapter
│   │       ├── cursor.rs                # Cursor adapter
│   │       ├── gemini_cli.rs            # Gemini CLI adapter
│   │       └── generic_cli.rs           # Configurable generic CLI adapter
│   ├── devmesh-policy/                  # Command allowlists, path canonicalization, approval state machine, secret scanner
│   └── devmesh-git/                     # Local git branch, HEAD, status, and workspace matching
│
├── desktop/                             # Tauri v2 Desktop App + Headless Client Agent
│   ├── src-tauri/
│   │   ├── Cargo.toml
│   │   ├── tauri.conf.json              # Window config, tray, CSP, bundle identifiers
│   │   ├── capabilities/                # Tauri v2 least-privilege IPC capability definitions
│   │   └── src/
│   │       ├── main.rs                  # GUI entry point
│   │       ├── lib.rs                   # Tauri setup, system tray, command approval native notifications
│   │       ├── ipc/                     # Tauri invoke handlers bridging React UI <-> Rust core
│   │       └── local_api.rs             # Localhost UNIX socket / loopback HTTP+WS API for CLI & adapters
│   └── agent-cli/                       # Headless daemon & CLI binary (`devmesh-agent` / `devmesh`)
│       ├── Cargo.toml
│       └── src/
│           ├── main.rs                  # Subcommands: start, pair, approve, status, transfer, import-athena
│           └── service.rs               # systemd / launchd / Windows Service lifecycle wrapper
│
├── frontend/                            # React + TypeScript Dashboard (shared by Tauri WebView & Web UI)
│   ├── package.json
│   ├── tsconfig.json
│   ├── vite.config.ts
│   ├── index.html
│   └── src/
│       ├── main.tsx
│       ├── App.tsx
│       ├── theme/                       # Material Design 3 tokens (neutral surfaces, restrained accent, typography)
│       ├── api/                         # Typed Tauri IPC + Control Plane REST/WSS client
│       ├── stores/                      # State management (devices, agents, workspaces, transfers, approvals)
│       ├── components/                  # Reusable MD3 UI primitives (NavigationRail, StatusBadge, LogViewer)
│       ├── features/
│       │   ├── overview/                # Overview dashboard widgets
│       │   ├── devices/                 # Devices list, Device Detail, Pairing modal
│       │   ├── agents/                  # Agent Hub list, Agent Detail, capability-aware controls
│       │   ├── workspaces/              # Workspace list, cross-device git parity, Shared Context & Athena import
│       │   ├── commands/                # Command Approval prompt, Remote Command runner
│       │   ├── transfers/               # File Transfer drawer/modal, drag-and-drop dropzone
│       │   ├── activity/                # Unified audit & event timeline
│       │   └── settings/                # Device identity, permissions/allowlists, revocation
│       └── types/                       # Generated TypeScript types from `protocol/schemas/`
│
├── control-plane/                       # FastAPI (Python 3.12+) Control Plane Backend
│   ├── pyproject.toml                   # Poetry/uv dependencies (fastapi, sqlalchemy, asyncpg, alembic, cryptography)
│   ├── alembic.ini
│   ├── migrations/                      # Alembic PostgreSQL migrations
│   │   └── versions/
│   ├── src/
│   │   └── devmesh_cp/
│   │       ├── main.py                  # FastAPI app factory, lifespan, CORS, TLS/health endpoints
│   │       ├── config.py                # Pydantic settings (DB URL, ICE/STUN/TURN config, token TTLs)
│   │       ├── db/                      # Async SQLAlchemy models & session management
│   │       ├── schemas/                 # Generated & API Pydantic v2 schemas
│   │       ├── auth/                    # Ed25519 signature verification, pairing code PAKE/OTP, JWT/session revocation
│   │       ├── ws/                      # WebSocket gateway, connection registry, heartbeat & event router
│   │       ├── relay/                   # Encrypted relay fallback & WebRTC/QUIC ICE signaling broker
│   │       └── api/                     # REST endpoints (devices, workspaces, agents, audit logs, context metadata)
│   └── tests/
│       ├── unit/
│       └── integration/
│
├── infra/                               # Containerization, local dev stack, and deployment manifests
│   ├── docker/
│   │   ├── Dockerfile.control-plane     # Multi-stage Python FastAPI image
│   │   ├── Dockerfile.relay             # Lightweight TURN/relay container (coturn / custom)
│   │   └── Dockerfile.agent-linux       # Headless Linux `devmesh-agent` container for testing
│   ├── compose.dev.yml                  # Control Plane + PostgreSQL + coturn for local development
│   └── systemd/
│       └── devmesh-agent.service        # Reference systemd unit for headless Linux servers
│
└── docs/                                # Architecture, specs, and design documentation
    ├── 01-prd.md
    ├── 02-system-architecture.md
    ├── 03-architecture-diagram.md
    ├── 04-database-schema.md
    ├── 05-communication-protocol.md
    ├── 06-agent-adapter-spec.md
    ├── 07-security-threat-model.md
    ├── 08-ui-screen-structure.md
    ├── 09-mvp-roadmap.md
    └── 10-monorepo-structure.md
```

---

## 2. Package Boundaries & Ownership Rules

| Package / Directory | Language / Runtime | Responsibility | Allowed Dependencies | Forbidden Dependencies |
|---------------------|--------------------|----------------|----------------------|------------------------|
| **`protocol/`** | JSON Schema + Python codegen | Canonical wire envelopes, adapter schemas, and contract fixtures | None (leaf package) | Any runtime code in `crates/`, `frontend/`, or `control-plane/` |
| **`crates/devmesh-protocol`** | Rust | Typed wire structs, serialization, envelope signing/verification | `protocol/` (generated) | UI, SQLite, network I/O |
| **`crates/devmesh-crypto`** | Rust | Ed25519 keys, OS keychain, Noise/X25519/ChaCha20-Poly1305 | `devmesh-protocol` | Network transport, Tauri |
| **`crates/devmesh-storage`** | Rust | Local SQLite schema, migrations, offline queue, audit persistence | `devmesh-protocol`, `devmesh-crypto` | Tauri, `devmesh-p2p` |
| **`crates/devmesh-p2p`** | Rust | mDNS, WebRTC/QUIC P2P, relay fallback, chunked file transfer | `devmesh-protocol`, `devmesh-crypto` | `devmesh-adapters`, Tauri |
| **`crates/devmesh-adapters`** | Rust | Capability-based agent discovery, normalized event streaming, built-in & JSON-RPC adapters | `devmesh-protocol`, `devmesh-policy` | Direct DB writes, UI |
| **`crates/devmesh-policy`** | Rust | Command allowlists, path validation, approval state, secret scanner | `devmesh-protocol` | Network I/O, UI |
| **`desktop/src-tauri`** | Rust + Tauri v2 | Desktop shell, tray, native approval prompts, IPC bridge | All `crates/*` | `control-plane/` internals |
| **`desktop/agent-cli`** | Rust | Headless background daemon & CLI for servers and terminal workflows | All `crates/*` | Tauri / GUI dependencies |
| **`frontend/`** | React + TypeScript | Material Design 3 Dashboard (runs inside Tauri WebView or standalone web) | `protocol/` (generated TS types) | Direct filesystem/OS access (must go via Tauri IPC or Control Plane API) |
| **`control-plane/`** | Python + FastAPI | Auth/pairing, PostgreSQL persistence, WSS event routing, ICE signaling, relay coordination | `protocol/` (generated Pydantic), PostgreSQL | Executing user code or reading client local files |
| **`infra/`** | Docker + YAML | Local dev orchestration, CI/CD, Linux service units | Built artifacts from `control-plane/` & `desktop/` | Application business logic |

---

## 3. Cross-Stack Contract & Build Workflow

1. **Schema-First Changes:** Any change to a WebSocket message, P2P frame, or Agent Adapter event starts in `protocol/schemas/*.schema.json`.
2. **Codegen Sync:** Running `make codegen` regenerates `crates/devmesh-protocol/src/generated/`, `frontend/src/types/generated/`, and `control-plane/src/devmesh_cp/schemas/generated/`. CI (`ci-protocol-codegen.yml`) fails if generated files are stale.
3. **Dual Client Targets:** Both `desktop/src-tauri` (GUI) and `desktop/agent-cli` (headless) share the exact same `crates/devmesh-*` core libraries, guaranteeing identical security policies, adapter behavior, and P2P protocol handling on laptops and headless Linux servers.
4. **Frontend Portability:** `frontend/src/api/` abstracts transport behind a clean interface so the exact same React + TypeScript UI runs inside the Tauri desktop app (via Tauri IPC) or in a browser (via Control Plane REST/WSS).
