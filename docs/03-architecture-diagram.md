# 03 — Architecture Diagrams

**Product:** DevMesh (Project Kosmos)  
**Version:** 1.0.0  

This document provides visual system architecture, network topology, agent telemetry, and security-gated remote execution diagrams using Mermaid.

---

## 1. High-Level System Architecture

Illustrates the four primary architectural tiers—Dashboard, Control Plane, Client Agents, and Communication Layer—and how control metadata is separated from P2P data streams.

```mermaid
flowchart TB
    subgraph UserSurface["User Surface"]
        WebDash["DevMesh Web Dashboard (React + TS + MD3)"]
        TauriDash["DevMesh Desktop UI (Tauri WebView)"]
    end

    subgraph ControlPlane["DevMesh Control Plane (FastAPI + Python)"]
        AuthSvc["Auth & Pairing Service"]
        RegSvc["Device Registry & Workspace Metadata"]
        SigSvc["WebSocket Signaling & Event Router"]
        RelaySvc["Encrypted Relay Fallback"]
        PG[("PostgreSQL 16")]
        AuthSvc --> PG
        RegSvc --> PG
        SigSvc --> RegSvc
    end

    subgraph MachineA["Developer Machine A (macOS / Windows / Linux)"]
        AgentA["Rust Client Agent Core"]
        KeychainA["OS Keychain (Ed25519 / X25519)"]
        SQLiteA[("Local SQLite (WAL)")]
        AdaptersA["Agent Hub (Claude, Codex, Cursor, Gemini, CLI)"]
        CmdA["Remote Command Center & Policy Engine"]
        CtxA["Shared Context & Athena Importer"]
        TauriDash <-->|"Tauri IPC"| AgentA
        AgentA --> KeychainA
        AgentA --> SQLiteA
        AgentA --> AdaptersA
        AgentA --> CmdA
        AgentA --> CtxA
    end

    subgraph MachineB["Developer Machine B (Linux Workstation / Cloud VM)"]
        AgentB["Rust Client Agent Core"]
        KeychainB["OS Keychain (Ed25519 / X25519)"]
        SQLiteB[("Local SQLite (WAL)")]
        AdaptersB["Agent Hub (Claude, Codex, Cursor, Gemini, CLI)"]
        CmdB["Remote Command Center & Policy Engine"]
        AgentB --> KeychainB
        AgentB --> SQLiteB
        AgentB --> AdaptersB
        AgentB --> CmdB
    end

    WebDash <-->|"HTTPS / WSS (TLS 1.3)"| SigSvc
    AgentA <-->|"WSS (TLS 1.3 + Ed25519 Auth)"| SigSvc
    AgentB <-->|"WSS (TLS 1.3 + Ed25519 Auth)"| SigSvc
    AgentA <-->|"Direct P2P (QUIC / WebRTC E2EE)"| AgentB
    AgentA -.->|"E2EE Relay Fallback"| RelaySvc
    AgentB -.->|"E2EE Relay Fallback"| RelaySvc
```

---

## 2. Mesh & P2P / Relay Network Topology

Shows how two paired Client Agents select the optimal transport path (LAN mDNS + QUIC first, WAN WebRTC DataChannel second, Encrypted Relay third).

```mermaid
flowchart LR
    subgraph LAN["Local Area Network (Same Subnet)"]
        NodeA["Client Agent A"]
        NodeB_LAN["Client Agent B (LAN)"]
        NodeA <-->|"1. mDNS Discovery (_devmesh._udp.local)"| NodeB_LAN
        NodeA <-->|"2. Direct QUIC + E2EE"| NodeB_LAN
    end

    subgraph WAN["Internet / NAT Traversal"]
        NodeA_WAN["Client Agent A (Behind NAT)"]
        NodeC_WAN["Client Agent C (Remote NAT)"]
        STUN["STUN Server"]
        CP["Control Plane WSS Signaling"]
        TURN["TURN / WSS Encrypted Relay"]

        NodeA_WAN -->|"SDP Offer + ICE Candidates"| CP
        CP -->|"SDP Offer + ICE Candidates"| NodeC_WAN
        NodeA_WAN -.->|"NAT Binding Discovery"| STUN
        NodeC_WAN -.->|"NAT Binding Discovery"| STUN
        NodeA_WAN <-->|"3. WebRTC DataChannel (DTLS + E2EE)"| NodeC_WAN
        NodeA_WAN -.->|"4. Fallback if Symmetric NAT"| TURN
        NodeC_WAN -.->|"4. Fallback if Symmetric NAT"| TURN
    end
```

---

## 3. Agent Discovery & Real-Time Event Streaming Flow

Illustrates how the Client Agent's Agent Hub discovers local AI coding tools via capability-based adapters, persists normalized events locally, and streams them to the Dashboard.

```mermaid
sequenceDiagram
    participant AI as Local AI Agent (e.g. Claude Code / Cursor)
    participant Adapter as Rust Agent Adapter
    participant Hub as Agent Hub
    participant DB as Local SQLite
    participant CP as Control Plane (WSS)
    participant UI as DevMesh Dashboard

    Note over Hub,Adapter: Periodic Discovery & Watch Loop
    Hub->>Adapter: probe_capabilities()
    Adapter->>AI: Inspect process / CLI / socket / log path
    AI-->>Adapter: Active session detected (pid, workspace, logs)
    Adapter-->>Hub: CapabilityProfile + SessionDescriptor
    Hub->>DB: Upsert agent_sessions (local_seq)

    loop Real-Time Log & Event Stream
        AI->>Adapter: Emit log line / JSONL event / token usage
        Adapter->>Hub: NormalizedAgentEvent (type, payload, timestamp)
        Hub->>DB: Append agent_events + sync_outbox
        par Local Desktop UI
            Hub-->>UI: Tauri IPC Event (instant)
        and Remote Dashboards
            Hub->>CP: Signed WSS Frame (agent.event)
            CP-->>UI: Fan-out to authenticated user sessions
        end
    end
```

---

## 4. Remote Command Approval & Execution Sequence

Demonstrates DevMesh's zero-trust Remote Command Center: no unrestricted shell by default, local policy evaluation, interactive user approval for privileged commands, E2EE output streaming, and immutable audit logging.

```mermaid
sequenceDiagram
    participant User as Developer (Dashboard)
    participant CP as Control Plane
    participant Agent as Target Client Agent (Rust)
    participant Policy as Local Policy Engine
    participant Exec as Sandboxed Executor
    participant Audit as Audit Log (SQLite + PG)

    User->>CP: Request command ("cargo test --release" in workspace W)
    CP->>Agent: Signed command.request (msg_id, requester, cmd, workspace_id)
    Agent->>Agent: Verify signature & workspace path boundary
    Agent->>Policy: Evaluate command against device allowlist

    alt Policy = DENY (e.g. unrestricted shell or disallowed path)
        Policy-->>Agent: Decision: DENY
        Agent->>Audit: Record DENIED attempt
        Agent-->>CP: command.rejected (reason: policy_denied)
        CP-->>User: Show policy denial error
    else Policy = REQUIRE_APPROVAL
        Policy-->>Agent: Decision: REQUIRE_APPROVAL (approval_nonce)
        Agent-->>CP: command.approval_required (cmd, cwd, nonce, ttl)
        CP-->>User: Display Command Approval Prompt
        User->>CP: Approve command (signed approval_token)
        CP->>Agent: command.approval_grant (nonce, approval_token)
        Agent->>Agent: Verify approval_token & TTL
        Agent->>Exec: Spawn process (no shell interpolation, workspace cwd)
        loop Streaming Output
            Exec-->>Agent: stdout / stderr chunk
            Agent-->>User: Stream output (P2P DataChannel or WSS fallback)
        end
        Exec-->>Agent: Exit code & duration
        Agent->>Audit: Write immutable command_audit_logs entry
        Agent->>CP: Sync audit record + command.completed
        CP-->>User: Mark command completed
    else Policy = ALLOW_AUTO (safe read-only allowlist)
        Policy-->>Agent: Decision: ALLOW_AUTO
        Agent->>Exec: Spawn read-only command
        Exec-->>Agent: Output & exit code
        Agent->>Audit: Write immutable command_audit_logs entry
        Agent-->>CP: command.completed + output
        CP-->>User: Display result
    end
```
