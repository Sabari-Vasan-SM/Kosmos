# DevMesh (Project Kosmos)

**"One workspace. Every machine. All your agents."**

DevMesh is an open-source, cross-platform developer workspace and orchestration layer connecting macOS, Windows, and Linux machines, dev environments, and AI coding agents (Claude Code, OpenAI Codex, Cursor, Gemini CLI, and custom CLI adapters).

## Architecture

- **Desktop / Client Agent (`desktop/`, `crates/`):** Tauri v2 + Rust local daemon with OS keychain Ed25519 identity, local SQLite storage, LAN mDNS discovery, P2P QUIC/WebRTC transport, and capability-based AI agent adapters.
- **Control Plane (`control-plane/`):** FastAPI + PostgreSQL coordination service for authentication, device registry, short-lived (180s) pairing codes, WebSocket signaling/heartbeats, and device revocation.
- **Dashboard (`frontend/`):** React + TypeScript Material Design 3 UI running inside Tauri and as a standalone web app.
- **Protocol (`protocol/`):** Canonical JSON Schemas and golden fixtures shared across Rust, TypeScript, and Python.

## Documentation

Design specifications live in [`docs/`](docs/):
- `01-prd.md` — Product Requirements Document
- `02-system-architecture.md` — System Architecture
- `03-architecture-diagram.md` — Mermaid Architecture Diagrams
- `04-database-schema.md` — PostgreSQL & SQLite Schemas
- `05-communication-protocol.md` — Device Communication Protocol
- `06-agent-adapter-spec.md` — Capability-Based Agent Adapter Spec
- `07-security-threat-model.md` — Security & Threat Model
- `08-ui-screen-structure.md` — Material Design 3 UI Screen Structure
- `09-mvp-roadmap.md` — MVP Development Roadmap
- `10-monorepo-structure.md` — Monorepo Folder Structure

## Quickstart (Control Plane)

```bash
# Local Python virtualenv & tests
make cp-venv
make cp-test

# Or with Docker Compose (Control Plane + PostgreSQL 16)
make docker-up
```

## License

This project is licensed under the MIT License — see [LICENSE](LICENSE) for details.
