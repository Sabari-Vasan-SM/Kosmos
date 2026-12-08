# DevMesh — Agent Adapter Interface Specification

**Document ID:** `DM-SPEC-06`  
**Version:** `1.0.0`  
**Status:** Production Design Specification  
**Applies To:** DevMesh Client Agent (Agent Hub), DevMesh Control Plane, DevMesh Dashboard UI, Community Adapter SDK

---

## 1. Capability-Based Architecture

AI coding agents vary widely in how they run and what they expose. A CLI agent like Claude Code or Gemini CLI can be spawned headlessly and emit structured JSON streams, whereas an IDE-integrated agent like Cursor primarily exposes local workspace state and running processes without a headless prompt API.

**Core Design Rule:** DevMesh **never** assumes every agent supports every operation. Every adapter declares an explicit **Capability Set** at registration time. The Client Agent, Control Plane, and Dashboard UI adapt dynamically to each adapter's declared capabilities:

- If `send_prompt` is `false`, the UI disables remote prompt input and displays `"Read-only / IDE-managed session"`.
- If `token_usage` or `cost_tracking` is `false`, telemetry widgets render `"Not reported by adapter"` rather than `0`.
- If `stop_session` is `false`, remote termination is blocked at both the UI and Client Agent policy layers.

### 1.1 Standard Capability Flags

| Capability Flag | Type | Description |
| :--- | :--- | :--- |
| `detect` | `bool` | Can detect whether the agent binary/app is installed and discover running instances. |
| `list_sessions` | `bool` | Can enumerate active and recent historical sessions for a workspace. |
| `start_session` | `bool` | Can programmatically launch a new agent session bound to a workspace path. |
| `stop_session` | `bool` | Can gracefully terminate (`SIGINT`/`SIGTERM`) a running session managed by or attached to DevMesh. |
| `stream_events` | `bool` | Can emit real-time normalized events (`tool.called`, `assistant.message`, `file.modified`, etc.). |
| `read_logs` | `bool` | Can read or tail historical session transcripts/logs from disk or stdout buffers. |
| `token_usage` | `bool` | Can extract input, output, and cache token counts per turn or session. |
| `cost_tracking` | `bool` | Can report or estimate USD cost based on reported model & token usage. |
| `send_prompt` | `bool` | Can inject a new user prompt/instruction into a running or resumable session. |

---

## 2. Adapter Interfaces (Rust, TypeScript, JSON-RPC)

DevMesh supports two adapter hosting models:
1. **Built-in Native Adapters** compiled into the Rust Client Agent (`claude-code`, `codex`, `cursor`, `gemini-cli`).
2. **Out-of-Process Adapters** (`generic-cli` and community plugins) communicating over **JSON-RPC 2.0** via `stdio` or Unix domain sockets / Windows named pipes.

### 2.1 Rust Trait Definition (`devmesh-agent-hub`)

```rust
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::sync::mpsc;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AdapterCapabilities {
    pub detect: bool,
    pub list_sessions: bool,
    pub start_session: bool,
    pub stop_session: bool,
    pub stream_events: bool,
    pub read_logs: bool,
    pub token_usage: bool,
    pub cost_tracking: bool,
    pub send_prompt: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdapterMetadata {
    pub adapter_id: String,          // e.g. "claude-code"
    pub display_name: String,        // e.g. "Claude Code"
    pub version: String,             // Adapter implementation version
    pub detected_cli_version: Option<String>,
    pub binary_path: Option<PathBuf>,
    pub capabilities: AdapterCapabilities,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartSessionRequest {
    pub workspace_id: String,
    pub workspace_path: PathBuf,
    pub initial_prompt: Option<String>,
    pub model: Option<String>,
    pub resume_session_id: Option<String>,
    pub extra_args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendPromptRequest {
    pub session_id: String,
    pub prompt: String,
    pub attachments: Vec<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogReadOptions {
    pub session_id: String,
    pub offset: u64,
    pub limit: usize,
}

#[async_trait]
pub trait AgentAdapter: Send + Sync {
    /// Static identifier and declared capability flags.
    fn id(&self) -> &str;
    fn capabilities(&self) -> AdapterCapabilities;

    /// Probe the host OS for installation, version, and active processes.
    async fn detect(&self) -> Result<AdapterMetadata, AdapterError>;

    /// List active and recent sessions (filtered optionally by workspace path).
    async fn list_sessions(
        &self,
        workspace_path: Option<&PathBuf>,
    ) -> Result<Vec<AgentSessionInfo>, AdapterError>;

    /// Start a new session (requires capabilities().start_session == true).
    async fn start_session(
        &self,
        req: StartSessionRequest,
    ) -> Result<AgentSessionInfo, AdapterError>;

    /// Stop an active session (requires capabilities().stop_session == true).
    async fn stop_session(&self, session_id: &str) -> Result<(), AdapterError>;

    /// Send a prompt to an existing session (requires capabilities().send_prompt == true).
    async fn send_prompt(&self, req: SendPromptRequest) -> Result<(), AdapterError>;

    /// Read historical log entries (requires capabilities().read_logs == true).
    async fn read_logs(&self, opts: LogReadOptions) -> Result<Vec<NormalizedAgentEvent>, AdapterError>;

    /// Subscribe to real-time normalized events (requires capabilities().stream_events == true).
    async fn subscribe_events(
        &self,
        tx: mpsc::Sender<NormalizedAgentEvent>,
    ) -> Result<SubscriptionHandle, AdapterError>;
}
```

### 2.2 TypeScript Types (Dashboard UI & Tauri IPC)

```typescript
export interface AdapterCapabilities {
  detect: boolean;
  list_sessions: boolean;
  start_session: boolean;
  stop_session: boolean;
  stream_events: boolean;
  read_logs: boolean;
  token_usage: boolean;
  cost_tracking: boolean;
  send_prompt: boolean;
}

export interface AdapterProfile {
  adapterId: string;
  displayName: string;
  version: string;
  detectedCliVersion: string | null;
  status: 'available' | 'unavailable' | 'degraded' | 'stopped';
  capabilities: AdapterCapabilities;
}

export type SessionStatus =
  | 'starting'
  | 'running'
  | 'waiting_approval'
  | 'idle'
  | 'completed'
  | 'failed'
  | 'stopped';

export interface AgentSession {
  sessionId: string;
  adapterId: string;
  deviceId: string;
  workspaceId: string | null;
  workspacePath: string;
  pid: number | null;
  status: SessionStatus;
  model: string | null;
  startedAt: string;
  lastActivityAt: string;
  usage: TokenUsageSummary | null;
}

export interface TokenUsageSummary {
  inputTokens: number;
  outputTokens: number;
  cacheReadTokens: number;
  cacheWriteTokens: number;
  estimatedCostUsd: number | null;
}
```

### 2.3 JSON-RPC 2.0 Out-of-Process Protocol (`stdio` / Unix Socket)

Out-of-process adapters speak newline-delimited **JSON-RPC 2.0** over `stdin`/`stdout` (`stderr` is captured for adapter diagnostics).

| Method | Direction | Purpose |
| :--- | :--- | :--- |
| `adapter.initialize` | Hub -> Adapter | Passes `devmesh_version`, `workspace_roots[]`, and `redaction_rules`. Returns `AdapterMetadata` + `AdapterCapabilities`. |
| `adapter.detect` | Hub -> Adapter | Triggers binary/process probe; returns availability and version. |
| `adapter.list_sessions` | Hub -> Adapter | Returns `AgentSessionInfo[]`. |
| `adapter.start_session` | Hub -> Adapter | Spawns session; returns `AgentSessionInfo`. |
| `adapter.stop_session` | Hub -> Adapter | Stops `session_id`; returns `{ "stopped": true }`. |
| `adapter.send_prompt` | Hub -> Adapter | Submits prompt to `session_id`; returns `{ "accepted": true }`. |
| `adapter.read_logs` | Hub -> Adapter | Returns paginated `NormalizedAgentEvent[]`. |
| `adapter.event` | Adapter -> Hub | JSON-RPC **Notification** (no `id`) pushing a `NormalizedAgentEvent` in real time. |
| `adapter.shutdown` | Hub -> Adapter | Graceful teardown signal before process exit. |

---

## 3. Normalized Event Schema

All adapter-specific outputs (JSONL transcripts, SQLite rows, CLI stdout streams) are translated into a single **Normalized Event Schema** before entering the Client Agent's SQLite store or streaming over DevMesh's communication protocol.

### 3.1 Event Types

| Event Type | Category | Description |
| :--- | :--- | :--- |
| `session.started` | Lifecycle | New agent session detected or launched. |
| `session.resumed` | Lifecycle | Existing session resumed with prior context. |
| `session.stopped` | Lifecycle | Session exited cleanly or was terminated by user. |
| `session.error` | Lifecycle | Fatal or recoverable agent runtime error. |
| `prompt.submitted` | Interaction | User or remote orchestrator submitted a prompt. |
| `assistant.message` | Interaction | Assistant text response (streaming delta or final block). |
| `tool.called` | Execution | Agent invoked a tool (e.g., `bash`, `read_file`, `edit_file`, `mcp_tool`). |
| `tool.result` | Execution | Tool execution completed (`success`, `error`, `duration_ms`, redacted summary). |
| `file.modified` | Workspace | Agent created, edited, or deleted a file within workspace. |
| `approval.requested` | Security | Agent is blocked waiting for user confirmation of an action. |
| `approval.resolved` | Security | User approved or denied the pending action. |
| `usage.reported` | Telemetry | Token counts and optional cost update for a turn or session. |

### 3.2 Canonical Event JSON Schema

```json
{
  "event_id": "0193a8b5-4444-7000-8000-000000000042",
  "seq": 128,
  "timestamp": "2026-12-08T15:02:11.450Z",
  "device_id": "7f3c9b12-4e1a-4c8f-9a21-88d1e2b3c4d5",
  "adapter_id": "claude-code",
  "session_id": "cc-98a12f34",
  "workspace_id": "ws-kosmos-core",
  "event_type": "tool.called",
  "severity": "info",
  "data": {
    "tool_name": "edit_file",
    "target_path": "crates/proto/src/envelope.rs",
    "summary": "Updated Ed25519 signature verification helper",
    "call_id": "toolu_01ABC123"
  },
  "usage": {
    "model": "claude-sonnet-4-5",
    "input_tokens": 4120,
    "output_tokens": 385,
    "cache_read_tokens": 12800,
    "cache_write_tokens": 0,
    "estimated_cost_usd": 0.0184
  },
  "raw_source": "jsonl_transcript",
  "raw_event_type": "tool_use"
}
```

> **Secret Redaction Rule:** Before constructing `data.summary` or storing any payload, the Adapter Hub runs a deterministic regex + entropy redaction pass over strings to mask API keys (`sk-ant-*`, `sk-*`, `AIza*`, `ghp_*`), bearer tokens, and private key blocks (`-----BEGIN * PRIVATE KEY-----`) with `[REDACTED]`.

---

## 4. Discovery Mechanisms

The Client Agent's **Discovery Engine** combines three complementary mechanisms to detect installed and running agents without requiring manual configuration:

### 4.1 Process Inspection (`sysinfo` / OS Native APIs)
- Polls OS process tables every **5 seconds** (adaptive to **15 seconds** when idle).
- Extracts `pid`, `exe_path`, `argv`, `cwd` (via `proc_pidinfo` on macOS, `/proc/<pid>/cwd` on Linux, PEB/WMI on Windows), and start time.
- Matches against adapter signatures (e.g., process name `claude`, `codex`, `gemini`, `Cursor`) and correlates `cwd` with registered DevMesh workspaces.

### 4.2 CLI Probing
- Runs on Client Agent startup and on manual "Rescan Agents" triggers.
- Resolves binaries via login-shell `$PATH` and platform-standard directories (`/opt/homebrew/bin`, `~/.local/bin`, `~/.npm-global/bin`, `%LOCALAPPDATA%\Programs`, `/usr/local/bin`).
- Executes `<binary> --version` with a strict **1,500 ms timeout** and empty stdin (`Stdio::null()`) so interactive prompts can never hang the probe.

### 4.3 Config, Socket & Log Watching
- Uses the Rust `notify` crate (FSEvents on macOS, inotify on Linux, ReadDirectoryChangesW on Windows) with **250 ms debounce** to watch agent state directories:
  - Claude Code: `~/.claude/projects/`
  - OpenAI Codex: `~/.codex/sessions/`
  - Gemini CLI: `~/.gemini/`
  - Cursor: OS-specific `Cursor/User/workspaceStorage/`
- Tracks file byte offsets in SQLite (`adapter_watch_offsets`) so restarts resume tailing without re-emitting historical events.

---

## 5. Adapter Lifecycle & Error Handling

### 5.1 Lifecycle State Machine

```
[unregistered] --(register)--> [probing]
                                  |
         +------------------------+------------------------+
         | (binary/app not found)                          | (detected)
         v                                                 v
   [unavailable] <----(uninstall/missing)------------ [available]
                                                           |
                                              (start watchers / attach)
                                                           v
                                                      [watching]
                                                           |
                                              (3+ crashes in 60s)
                                                           v
                                                      [degraded] --(manual retry / 5m cooldown)--> [probing]
```

### 5.2 Error Handling & Circuit Breaker

Typed `AdapterError` variants map cleanly to protocol error codes:
- `UnsupportedCapability(String)` -> HTTP `501` / Protocol `ERR_ADAPTER_UNSUPPORTED`
- `BinaryNotFound(String)` -> Transitions adapter to `unavailable`
- `SessionNotFound(String)` -> Protocol `ERR_SESSION_NOT_FOUND`
- `Timeout(Duration)` -> Retryable with backoff
- `ProcessCrashed { code, stderr_tail }` -> Logs diagnostic tail, triggers circuit breaker:
  - Out-of-process JSON-RPC adapters are automatically restarted with exponential backoff (`1s`, `4s`, `15s`).
  - After **3 crashes within 60 seconds**, the adapter enters `degraded` state and surfaces a clear diagnostic banner in the UI until retried or upgraded.

---

## 6. Concrete Adapter Profiles

### 6.1 Claude Code (`claude-code`)

- **Discovery:**
  - CLI binary: `claude` (`claude --version`)
  - Process inspection: `claude` process + `cwd` matching
  - Log watching: `~/.claude/projects/<encoded-workspace-path>/*.jsonl`
- **Capabilities:**
  - `detect`: `true`
  - `list_sessions`: `true` (active PIDs + JSONL session files)
  - `start_session`: `true` (spawns `claude -p <prompt> --output-format stream-json --verbose` or interactive PTY-managed session)
  - `stop_session`: `true` (SIGINT -> SIGTERM on DevMesh-owned PID)
  - `stream_events`: `true` (parses `stream-json` stdout and tails `.jsonl` transcripts)
  - `read_logs`: `true` (reads `.jsonl` transcript history)
  - `token_usage`: `true` (extracts `message.usage.{input_tokens, output_tokens, cache_read_input_tokens, cache_creation_input_tokens}`)
  - `cost_tracking`: `true` (uses reported `total_cost_usd` or model pricing table)
  - `send_prompt`: `true` (via `claude --resume <session_id> -p <prompt> --output-format stream-json`)

### 6.2 OpenAI Codex (`codex`)

- **Discovery:**
  - CLI binary: `codex` (`codex --version`)
  - Process inspection: `codex` process + `cwd` matching
  - Log watching: `~/.codex/sessions/**/*.jsonl` (and `~/.codex/history.jsonl` where present)
- **Capabilities:**
  - `detect`: `true`
  - `list_sessions`: `true`
  - `start_session`: `true` (spawns `codex exec --json <prompt>` or workspace-scoped run)
  - `stop_session`: `true` (DevMesh-owned PID termination)
  - `stream_events`: `true` (parses `--json` NDJSON event stream + session JSONL)
  - `read_logs`: `true`
  - `token_usage`: `true` (parses `turn.completed` / `usage` payloads when emitted)
  - `cost_tracking`: `true` (computed from model + token counts)
  - `send_prompt`: `true` (via `codex exec resume <session_id> --json <prompt>`)

### 6.3 Cursor (`cursor`)

- **Discovery:**
  - App / CLI probe: `cursor --version`, macOS `/Applications/Cursor.app`, Windows `%LOCALAPPDATA%\Programs\cursor\Cursor.exe`, Linux AppImage/binary
  - Process inspection: `Cursor` / `cursor` main & renderer processes
  - State watching: Read-only snapshot/polling of `Cursor/User/workspaceStorage/<workspace-hash>/state.vscdb` (opened with SQLite `SQLITE_OPEN_READONLY` + immutable/copy-on-read to avoid locking Cursor's WAL)
- **Capabilities:**
  - `detect`: `true`
  - `list_sessions`: `true` (maps open Cursor workspace windows + composer/chat threads from `state.vscdb`)
  - `start_session`: `false` (IDE window launch `cursor <path>` only opens the editor, not an autonomous headless agent session)
  - `stop_session`: `false` (never force-kills user's IDE)
  - `stream_events`: `true` (best-effort polling of `state.vscdb` updates every `2s` while window is active)
  - `read_logs`: `true` (extracts historical composer/chat turns from `state.vscdb`)
  - `token_usage`: `false` (not reliably exposed in local Cursor state)
  - `cost_tracking`: `false`
  - `send_prompt`: `false`

### 6.4 Gemini CLI (`gemini-cli`)

- **Discovery:**
  - CLI binary: `gemini` (`gemini --version`)
  - Process inspection: `gemini` (or `node` running `@google/gemini-cli`) + `cwd`
  - Config/Log watching: `~/.gemini/tmp/` session checkpoints and logs
- **Capabilities:**
  - `detect`: `true`
  - `list_sessions`: `true`
  - `start_session`: `true` (spawns `gemini -p <prompt> --output-format stream-json`)
  - `stop_session`: `true` (DevMesh-owned PID termination)
  - `stream_events`: `true` (parses `stream-json` NDJSON output)
  - `read_logs`: `true`
  - `token_usage`: `true` (extracts `stats.models.*.tokens` from stream-json result event)
  - `cost_tracking`: `true` (estimated from Gemini model pricing table)
  - `send_prompt`: `true` (via `--resume <session_id> -p <prompt>`)

### 6.5 Generic CLI Adapter & Custom Community Adapters

DevMesh allows any CLI tool, internal company agent, or community wrapper (e.g., Aider, Goose, OpenCode) to integrate without modifying the Client Agent binary.

#### Registration Mechanism
1. User or package manager places an adapter directory at:
   - macOS/Linux: `~/.devmesh/adapters/<adapter-id>/`
   - Windows: `%APPDATA%\DevMesh\adapters\<adapter-id>\`
2. Each directory contains an `adapter.toml` manifest. The Client Agent validates the manifest on startup (or `devmesh adapter reload`), checks signature/trust settings (community adapters require explicit user enablement), and spawns the adapter over JSON-RPC 2.0 `stdio`.

#### Example `adapter.toml` Manifest

```toml
schema_version = "1.0"
adapter_id = "aider-cli"
display_name = "Aider"
version = "0.2.0"
author = "DevMesh Community"

[runtime]
protocol = "jsonrpc-stdio"
command = "python3"
args = ["-m", "devmesh_aider_adapter"]
startup_timeout_ms = 5000
max_restarts_per_min = 3

[detect]
binary_names = ["aider"]
version_args = ["--version"]
process_patterns = ["aider"]

[capabilities]
detect = true
list_sessions = true
start_session = true
stop_session = true
stream_events = true
read_logs = true
token_usage = true
cost_tracking = true
send_prompt = true
```

#### Generic CLI Wrapper Mode (`protocol = "cli-wrapper"`)
For simple CLI agents without a custom JSON-RPC bridge, `protocol = "cli-wrapper"` lets `adapter.toml` define a command template (`start_args = ["--yes", "--message", "{prompt}"]`) and regex/NDJSON line matchers. DevMesh wraps the spawned process directly, maps `stdout`/`stderr` lines into `assistant.message` events, and automatically sets `token_usage = false` and `cost_tracking = false` unless structured usage JSON lines are matched.
