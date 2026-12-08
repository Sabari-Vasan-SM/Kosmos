# 08 — UI Screen Structure & Design System

**Project:** DevMesh (Project Kosmos)  
**Document Owner:** Security & UI Architecture  
**Status:** Design Baseline  
**Target Surfaces:** Tauri Desktop App (macOS, Windows, Linux) & Web Dashboard (React + TypeScript)

---

## 1. Visual Philosophy & Material Design 3 Tokens

DevMesh adopts a **minimal, high-clarity Material Design 3 (MD3)** visual language tailored for developer workflows. Information density is balanced with generous whitespace, crisp typography, and tonal surface hierarchy.

**Explicit Visual Constraints:**
- **No glassmorphism** (no `backdrop-filter: blur()` overlays over busy backgrounds).
- **No excessive gradients** or decorative neon glows.
- **Tonal elevation over drop shadows:** Hierarchy is communicated through subtle neutral surface steps (`surface-container-low` → `surface-container` → `surface-container-high`) and `1px` `outline-variant` borders.
- **Restrained accent:** A single desaturated steel-blue primary accent (`#2F6B8E` light / `#7FB5D9` dark) reserved for primary actions, active navigation indicators, and focus rings.

### 1.1 Color Tokens (Light & Dark Themes)

| MD3 Token | Light Mode Hex | Dark Mode Hex (Default) | Usage |
| :--- | :--- | :--- | :--- |
| `--md-sys-color-background` | `#F8F9FA` | `#111316` | App canvas background |
| `--md-sys-color-surface` | `#F8F9FA` | `#111316` | Primary page surface |
| `--md-sys-color-surface-container-lowest` | `#FFFFFF` | `#0C0E10` | Code blocks, terminal/log panes |
| `--md-sys-color-surface-container-low` | `#F1F3F5` | `#171A1E` | Navigation rail, sidebars |
| `--md-sys-color-surface-container` | `#EAECEF` | `#1D2126` | Cards, list containers |
| `--md-sys-color-surface-container-high` | `#E2E5E9` | `#252A31` | Modals, drawers, hover states |
| `--md-sys-color-on-surface` | `#191C1E` | `#E3E6EA` | Primary text |
| `--md-sys-color-on-surface-variant` | `#525860` | `#9BA3AE` | Secondary metadata, timestamps |
| `--md-sys-color-outline` | `#747C86` | `#69727D` | Focused input borders |
| `--md-sys-color-outline-variant` | `#D5D9DF` | `#2D333B` | Hairline card & table dividers |
| `--md-sys-color-primary` | `#2F6B8E` | `#7FB5D9` | Primary CTA buttons, active rail pill |
| `--md-sys-color-on-primary` | `#FFFFFF` | `#0B2536` | Text/icon on primary fill |
| `--md-sys-color-primary-container` | `#D6E9F5` | `#1C3D52` | Active nav pill fill, selected chips |
| `--md-sys-color-success` | `#2A7B4C` | `#5DC288` | Online, P2P Direct, Verified |
| `--md-sys-color-warning` | `#A66A15` | `#E5A84B` | Relay fallback, Pending Approval |
| `--md-sys-color-error` | `#BA1A1A` | `#F28B82` | Denied, Revoked, Offline error |

### 1.2 Typography Scale

- **UI Sans Font:** `'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif`
- **Monospace Font:** `'JetBrains Mono', 'SF Mono', 'Fira Code', monospace` (used for `device_id`s, fingerprints, git SHAs, command strings, and event logs).

| Role | Size / Line Height | Weight | Tracking | Usage |
| :--- | :--- | :--- | :--- | :--- |
| `headline-medium` | `24px / 32px` | 600 | `-0.01em` | Page titles (`Devices`, `Agent Detail`) |
| `title-medium` | `16px / 24px` | 600 | `0em` | Card headers, modal titles |
| `title-small` | `14px / 20px` | 600 | `0.01em` | Section subheaders, table headers |
| `body-medium` | `14px / 20px` | 400 | `0em` | Primary descriptions, list rows |
| `body-small` | `12px / 16px` | 400 | `0.01em` | Metadata, helper text |
| `label-medium` | `12px / 16px` | 500 | `0.02em` | Status chips, capability badges, nav labels |
| `mono-small` | `12px / 18px` | 400 | `0em` | Terminal output, SHA-256 fingerprints, commands |

### 1.3 Spacing, Radius & Elevation

- **Base Grid:** `4px` unit (`4, 8, 12, 16, 20, 24, 32, 48`).
- **Card Padding:** `16px` compact / `20px` standard; Grid gap: `16px`.
- **Border Radius:** `8px` (buttons, inputs, chips), `12px` (cards, panels), `16px` (modals, bottom sheets), `9999px` (nav pills, status dots).
- **Elevation:** Flat tonal fills + `1px solid var(--md-sys-color-outline-variant)`. Only floating Command Approval modals and dropdown menus use a subtle `0 4px 16px rgba(0,0,0,0.24)` scrim-backed shadow.

---

## 2. Responsive Layout & Main Navigation

### 2.1 Primary Navigation Structure

The top-level navigation contains **exactly six destinations**:

| # | Route | Label | Icon (Material Symbols) | Purpose |
| :--- | :--- | :--- | :--- | :--- |
| 1 | `/overview` | **Overview** | `dashboard` | Mesh health, active agents, pending approvals, recent activity |
| 2 | `/devices` | **Devices** | `devices` | Paired machines, live telemetry, P2P status, Device Detail |
| 3 | `/agents` | **Agents** | `smart_toy` | Unified Agent Hub across all machines, Agent Detail |
| 4 | `/workspaces` | **Workspaces** | `workspaces` | Projects, git state, device bindings, Shared Context & Athena |
| 5 | `/activity` | **Activity** | `timeline` | Chronological audit log, command history, file transfers |
| 6 | `/settings` | **Settings** | `settings` | Pairing, device revocation, allowlists, secret isolation, theme |

### 2.2 Breakpoints & Shell Geometry

- **Expanded Desktop (`>= 1200px`):**
  - Left persistent **Navigation Drawer (`224px` wide)** with the 6 primary items, active workspace quick-filter, and local device status footer (showing local `device_id` + online indicator).
  - Top App Bar (`56px` high): Page breadcrumb, global quick-search (`Cmd/Ctrl+K`), **Pending Approvals badge** (opens Command Approval queue), **File Transfers badge** (toggles File Transfer Drawer), and local user indicator.
  - Content canvas: Max width `1440px`, 12-column responsive CSS grid.
- **Compact / Tablet (`600px – 1199px`):**
  - Left **Navigation Rail (`72px` wide)** with icons + concise labels.
  - 2-column card grid; detail screens stack secondary inspector panels below primary content.
- **Narrow / Mobile (`< 600px`):**
  - **Bottom Navigation Bar (`64px` high)** displaying Overview, Devices, Agents, Workspaces, plus a **More** overflow sheet for Activity and Settings.
  - Single-column stacked cards; drawers render as full-height bottom sheets.

---

## 3. Screen-by-Screen Breakdown

### 3.1 Overview (`/overview`)

High-signal operational summary designed to answer *"What is my mesh doing right now?"* in under 3 seconds.

- **Pending Approvals Banner (Conditional):** Appears at the top in `--md-sys-color-warning` tonal container whenever any Tier 2 remote command awaits approval, with an inline **Review Request** CTA.
- **KPI / Status Strip (4-column row):**
  1. **Mesh Devices:** `X Online / Y Paired` (with breakdown of Direct P2P vs. Relay connections).
  2. **Active Agent Sessions:** Count of currently running/thinking AI agents across all machines.
  3. **Workspaces Synced:** Count of active workspaces + Shared Context sync health.
  4. **Active File Transfers:** Count & aggregate throughput (or `Idle`).
- **Active Agent Sessions Widget:** Compact table/list of live agents (Provider icon, Agent name, Device badge, Workspace/Branch, current status chip `Running | Waiting | Idle`, last event timestamp). Clicking any row navigates directly to **Agent Detail**.
- **Connected Devices Widget:** Cards for online machines showing OS icon, hostname, transport badge (`LAN`, `P2P QUIC`, `Relay`), CPU/RAM sparkline, and quick **Send File** / **Inspect** actions.
- **Recent Activity Feed:** Last 10 events across the mesh (commands, transfers, agent completions) with a **View all in Activity →** link.

### 3.2 Devices (`/devices` & `/devices/:deviceId`)

#### Devices List View (`/devices`)
- Filter bar: Status (`All`, `Online`, `Offline`, `Revoked`), OS (`macOS`, `Windows`, `Linux`), Transport (`LAN`, `P2P`, `Relay`).
- Primary CTA: **+ Pair Device** (launches Pairing Flow modal).
- Device rows/cards display: Device Name, OS & Arch (`macOS 15.2 arm64`), Connection Badge (`P2P Direct · 12ms`), Active Agents count, Last Seen, and `device_id` (monospace).

#### Device Detail Screen (`/devices/:deviceId`)
Two-column layout (8-col primary, 4-col sidebar on desktop) with six dedicated sections:
1. **Device Info Header:**
   - Device name, OS version, CPU architecture, Client Agent version, `device_id`, and **Ed25519 Key Fingerprint** (copyable monospace + "Verified" badge).
   - Quick actions: **Send File**, **Edit Permissions**, **Revoke Device** (destructive action).
2. **Connection Status Card:**
   - Transport mode (`LAN mDNS`, `WebRTC P2P`, `QUIC Direct`, `WSS Relay`, or `Offline`), RTT latency (`ms`), E2EE cipher suite (`Noise_XX / ChaCha20-Poly1305`), session uptime, and NAT type.
3. **OS & System Resources:**
   - Live CPU utilization %, Memory used / total (`GB`), Disk free / total, and Battery/Power state (if laptop). Polled via heartbeat/telemetry stream.
4. **Active Agent Sessions (on this device):**
   - Filtered list of AI coding agents detected on this machine (e.g., Claude Code in `kosmos`, Cursor in `api-service`), status chip, and link to Agent Detail.
5. **Running Processes & Workspace Commands:**
   - Read-only view of allowlisted/DevMesh-tracked processes (PID, command, workspace, CPU/RAM, uptime) and a **Run Allowlisted Command** panel (structured command picker from Tier 0/1 allowlist, e.g., `git status`, `cargo test` — never a raw shell input by default).
6. **Per-Device Permissions Matrix:**
   - Interactive toggle list for this device's local policy scopes (`device:read_telemetry`, `agent:read_sessions`, `agent:stream_events`, `agent:send_prompt`, `agent:control_lifecycle`, `command:read_only`, `command:execute_allowlisted`, `command:execute_elevated`, `file:read`, `file:write`, `context:read`, `context:write`).
   - Changes require local confirmation on the target device (or Owner/Admin signed policy update).

### 3.3 Agents (`/agents` & `/agents/:sessionId`)

#### Agents Hub List (`/agents`)
- Filter by Provider (`Claude Code`, `OpenAI Codex`, `Cursor`, `Gemini CLI`, `Generic CLI`), Device, Workspace, or Status (`Running`, `Waiting for Input`, `Idle`, `Stopped`).
- Displays adapter capability pills (e.g., `Stream`, `Prompt`, `Tokens`) so the user immediately knows what each adapter supports without assuming uniform capabilities.

#### Agent Detail Screen (`/agents/:sessionId`)
1. **Header & Identity:**
   - Agent Name & Provider Badge (e.g., `Claude Code · v1.x`), Session Status pill (`Running`, `Waiting`, `Completed`, `Error`), Connected Device link (`/devices/:id`), and Workspace/Project + Git branch (`main @ a1b2c3d`).
   - Controls (enabled only if adapter capability + device permission allow): **Send Prompt**, **Pause/Stop Session**.
2. **Capability & Telemetry Summary Strip:**
   - Shows supported adapter capabilities (`stream_events`, `token_usage`, `cost_tracking`, `send_prompt`).
   - Displays **Token Usage** (input/output tokens) and **Estimated Cost** *only* when `token_usage` / `cost_tracking` capabilities are exposed by the adapter (otherwise shows `Not exposed by adapter`).
3. **Recent Events (Live Normalized Stream):**
   - Chronological stream of normalized adapter events (`tool_call`, `file_edit`, `command_run`, `assistant_message`, `error`), with secret-redacted `[REDACTED:...]` badges where applicable, search/filter by event type, and auto-scroll toggle.
4. **Execution History:**
   - Tabbed or collapsible table of past prompts, tool invocations, exit codes, and durations for this session, plus link to full `Activity` audit entries.

### 3.4 Workspaces (`/workspaces` & `/workspaces/:workspaceId`)

- **Workspace List:** Cards showing workspace name, repository remote/path, linked devices count, active agents count, and last git commit summary.
- **Workspace Detail:**
  - **Linked Devices & Git State:** Table of each device's local checkout path, current branch, dirty/clean working tree status, and ahead/behind count.
  - **Shared Context Panel:**
    - Lists `shared_context_items` (Project Memory, Session Summaries, Architecture Docs, Athena Imports).
    - Each item displays its **Privacy Scope Badge** (`Local Only`, `Workspace Devices`, `Explicit Peers`) and a quick scope selector.
    - **Import from Athena** button: Opens an explicit selection modal to pick Athena collections/notes, previews secret-redaction results, and imports as `Local Only` by default.

### 3.5 Activity (`/activity`)

- Unified, filterable chronological timeline across all 6 modules:
  - Filters: Date range, Device, Workspace, Category (`Command`, `Agent`, `File Transfer`, `Security / Pairing`, `Context`).
- Each timeline item shows timestamp, actor/source device, target device, summary, status badge, and expandable detail drawer.
- **Audit Integrity Indicator:** For command executions, displays the hash-chain status (`Chain Verified · SHA-256`) and Ed25519 signature verification badge.

### 3.6 Settings (`/settings`)

Organized into clean left-subnav tabs:
1. **General & Appearance:** Theme (`Dark` / `Light` / `System`), accent/density preferences, local device display name.
2. **Device Pairing & Trust Store:** **Pair New Device** wizard, list of trusted peer `device_id`s + Ed25519 fingerprints, and **Revoke Device** controls.
3. **Security & Command Allowlists:**
   - Toggle default-deny / Tier 0 / Tier 1 / Tier 2 rules.
   - Manage `command_allowlist` entries (program + allowed subcommand prefixes + workspace scope).
   - Configure **Secret Isolation** ignore patterns (`.env*`, `*.pem`, `~/.ssh`, etc.).
4. **Network & Relay:** LAN mDNS discovery toggle, QUIC/WebRTC port preferences, self-hosted Control Plane URL, and custom TURN/Relay endpoints.
5. **Adapters & Integrations:** Enable/disable local AI agent adapters (`Claude Code`, `Codex`, `Cursor`, `Gemini CLI`, `Generic CLI`) and configure Athena local connection path/token.

---

## 4. Cross-Cutting Overlays & Modals

### 4.1 File Transfer Drawer / Modal

Accessible globally from the Top App Bar (`File Transfers` icon) or **Send File** buttons on Device/Workspace screens.
- **Dropzone & Picker:** Drag-and-drop files or folders (scoped to workspace or explicit target folder), select Source Device → Target Device + Target Workspace Path.
- **Secret Isolation Guard:** If any selected file matches the Never-Transmit list (e.g., `.env`, `id_rsa`, `*.key`), it is **blocked by default** with an inline warning. Sending it requires clicking **Override as Protected Transfer** and completing local OS authentication.
- **Active Transfers List:** Shows filename, size, transport badge (`LAN Direct`, `P2P WebRTC`, `Relay`), speed (`MB/s`), progress bar, SHA-256 verification status, and **Pause / Resume / Cancel** buttons.

### 4.2 Command Approval Prompt (High-Priority Modal)

Triggered on the target device when a remote peer requests a **Tier 2** (dangerous/unlisted) command, or an unlisted path operation.
- **Visual Design:** Solid `--md-sys-color-surface-container-high` surface with a `2px` `--md-sys-color-warning` top accent bar and dark scrim (no blur).
- **Displayed Fields (Mandatory):**
  1. **Requester:** User name + Source Device name + `device_id` prefix.
  2. **Target Workspace & CWD:** Canonicalized path (e.g., `/Users/dev/Kosmos`).
  3. **Exact Command:** Monospace code block showing `program` and `args[]` (destructive flags such as `--force`, `-rf`, `sudo` highlighted in `--md-sys-color-error`).
  4. **Reason / Context:** Optional requester note or triggering agent session link.
  5. **Countdown Timer:** `60s` progress bar; auto-denies at `0s`.
- **Actions:** **Deny** (secondary/default focus) and **Approve Once** (primary/warning action).

---

## 5. Key User Flows

### Flow 1: Pairing a New Device (PAKE + Fingerprint Verification)
1. On **Device A** (existing trusted machine), user opens **Settings → Device Pairing** (or **Devices → + Pair Device**) and clicks **Generate Pairing Code**.
2. UI displays an 8-character code (`K9M4-P2X7`), a QR code, and a `180s` countdown timer.
3. On **Device B** (newly installed Tauri app), user selects **Pair with Existing Device** and enters `K9M4-P2X7` (or scans QR).
4. Both screens transition to **Verify Fingerprint**, displaying the derived **6-digit SAS** + device name + OS + Ed25519 fingerprint prefix.
5. User confirms the codes match and clicks **Approve & Trust** on Device A (and confirms on Device B).
6. Device B appears in **Devices** with default read-only scopes (`device:read_telemetry`, `agent:read_sessions`).

### Flow 2: Approving or Denying a Remote Tier 2 Command
1. From **Device A**, user (or an authorized workflow) triggers a Tier 2 command on **Device B** (e.g., `git push origin feat/auth`).
2. Device A UI shows status `Awaiting Approval on Device B (58s)`.
3. Device B pops an OS notification + **Command Approval Modal** with exact command, `cwd`, and requester info.
4. User on Device B clicks **Approve Once** (or **Deny**).
5. Device B executes the command, streams sanitized stdout/stderr back to Device A, and writes a signed, hash-chained entry to **Activity**.

### Flow 3: Monitoring an Agent Session & Sending a Follow-Up
1. User opens **Agents** (or **Overview → Active Agent Sessions**) and clicks a running `Claude Code` session on their remote Linux workstation.
2. **Agent Detail** opens, streaming live normalized events (`file_edit`, `tool_call`, `assistant_message`) over E2EE P2P/WSS.
3. If `agent:send_prompt` is granted on that device and supported by the adapter, user types a follow-up prompt in the bottom composer and submits.
4. Token usage and execution history update inline as events arrive.

### Flow 4: Transferring Files with Resume & Secret Guard
1. User drags a build artifact or patch folder into **File Transfer Drawer**, targeting `MacBook-Pro → Linux-BuildBox (/workspace/kosmos/patches)`.
2. Client Agent checks the Never-Transmit list; if a `.env` file was accidentally included in the folder, it is skipped with an inline alert.
3. Transfer starts over **LAN Direct** / **P2P WebRTC** with chunked progress. If Wi-Fi drops mid-transfer, the item enters `Paused (Recoverable)` and automatically resumes from the last verified chunk offset on reconnect.

### Flow 5: Importing Athena Knowledge into Scoped Shared Context
1. User navigates to **Workspaces → Kosmos → Shared Context** and clicks **Import from Athena**.
2. Modal lists available Athena collections; user selects the relevant architecture notes and clicks **Import**.
3. Client Agent runs the **Secret Redaction Engine**, imports items as `Local Only`, and displays them in the Shared Context list.
4. User explicitly promotes selected sanitized items to `Workspace Devices` so agents on paired devices in the `Kosmos` workspace can reference them.

### Flow 6: Revoking a Lost or Compromised Device
1. User opens **Settings → Device Pairing & Trust Store** (or **Devices → [Target Device]**) and clicks **Revoke Device**.
2. Confirmation modal explains that revocation is permanent and immediately terminates all active sessions.
3. User confirms; Control Plane marks the device revoked, closes its WebSocket, broadcasts `DEVICE_REVOKED` to all mesh peers, and the device's status chip updates to `Revoked` across the UI.
