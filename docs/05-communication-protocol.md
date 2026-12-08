# DevMesh — Device Communication Protocol Specification

**Document ID:** `DM-SPEC-05`  
**Version:** `1.0.0`  
**Status:** Production Design Specification  
**Applies To:** DevMesh Control Plane (FastAPI/WSS), DevMesh Client Agent (Tauri/Rust), DevMesh P2P & Relay Transport

---

## 1. Overview & Design Principles

DevMesh connects heterogeneous developer machines (macOS, Windows, Linux) and local AI coding agents across LANs, NATs, and cloud networks. The communication protocol is built on five core principles:

1. **Transport Agnosticism:** Every protocol message uses a uniform, versioned envelope regardless of whether it traverses Control Plane WSS, LAN direct QUIC, WAN WebRTC DataChannels, or a TURN relay.
2. **End-to-End Encryption (E2EE) by Default for User Data:** Control Plane servers route signaling and presence metadata over TLS 1.3, but peer-to-peer streams, remote command payloads, file transfers, and shared context items are encrypted end-to-end between trusted devices (`X25519` + `ChaCha20-Poly1305` / Noise).
3. **Local-First & Offline Resilient:** Client Agents persist outbound mutations in a local SQLite outbox (`sync_outbox`) and reconcile state via monotonic sequence numbers and Hybrid Logical Clocks (HLC) upon reconnection.
4. **Strict Idempotency:** Every message carries a time-ordered `UUIDv7` `msg_id`. Receivers maintain a deduplication window so retries never execute a remote command twice or corrupt file transfers.
5. **Least-Privilege Command Execution:** No unrestricted remote shell is exposed. Remote commands are structured `argv` requests bound to a workspace, evaluated against local allowlists and user approval policies.

---

## 2. Transport Layers & Connection Topology

DevMesh uses a tiered transport hierarchy. Devices always attempt to upgrade to the lowest-latency, highest-bandwidth path available without interrupting active sessions.

### 2.1 Transport Priority & Selection

| Priority | Transport | Encryption | Use Case | Typical RTT |
| :--- | :--- | :--- | :--- | :--- |
| **1 (Best)** | **LAN Direct QUIC** (`quinn`, ALPN `devmesh/1`) | TLS 1.3 (mTLS with Ed25519 raw pubkeys) + Noise E2EE | Same-subnet file transfers, high-frequency agent logs, low-latency commands | `< 2 ms` |
| **2** | **WAN Direct P2P** (QUIC over UDP hole-punching or WebRTC DataChannels) | DTLS 1.3 / TLS 1.3 + Noise E2EE | Cross-network device-to-device streaming & file sync | `15–80 ms` |
| **3** | **TURN / DevMesh Relay Fallback** | E2EE inner envelope (relay sees only routing header) | Symmetric NATs, strict corporate firewalls blocking UDP | `40–150 ms` |
| **4 (Always-On)** | **Control Plane WSS** (`wss://api.devmesh.dev/v1/ws`) | TLS 1.3 + Ed25519 message signatures | Signaling, presence, heartbeats, small control messages, offline queueing | `30–120 ms` |

### 2.2 Control Plane WebSocket (`WSS`)

- **Endpoint:** `wss://<control-plane-host>/v1/ws`
- **Subprotocol:** `devmesh.v1+json` (or `devmesh.v1+msgpack` for negotiated binary frames).
- **Authentication:**
  - Initial HTTP Upgrade includes `Authorization: Bearer <short-lived-jwt>` and `X-DevMesh-Device-ID: <uuidv4>`.
  - Immediately upon upgrade, the Control Plane issues a `256-bit` random nonce (`auth.challenge`), and the Client Agent responds within 5 seconds with `auth.verify` containing an Ed25519 signature over `(nonce || device_id || timestamp)`.
- **Keepalive:** WebSocket `PING`/`PONG` frames every `20s` at the transport layer, independent of application-level `device.heartbeat` messages.

### 2.3 LAN mDNS Discovery

Devices on the same local network discover each other without internet connectivity using mDNS / DNS-SD:

- **Service Type:** `_devmesh._udp.local.` (UDP multicast `224.0.0.251:5353` / `ff02::fb:5353`)
- **Instance Name:** `<short-hostname>-<device_id_prefix8>._devmesh._udp.local.`
- **Port:** Dynamically bound QUIC UDP port (default preference: `47820`).
- **TXT Record Fields:**
  - `v=1` — Protocol major version
  - `id=<uuid>` — Sender `device_id`
  - `fp=<base32-sha256-pubkey-first16>` — Truncated Ed25519 public key fingerprint
  - `qport=<uint16>` — QUIC listener port
  - `mesh=<mesh_id_hash>` — Blinded SHA-256 hash of `user_id` / `org_id` + daily salt so strangers cannot enumerate user identities, while paired devices recognize their own mesh.
- **Trust Verification:** mDNS announcements are **untrusted hints**. A Client Agent only connects to a discovered LAN IP if `id` is in its local `peer_devices` table and the subsequent QUIC mTLS handshake proves possession of the matching Ed25519 private key.

### 2.4 P2P WebRTC / QUIC Negotiation (ICE / STUN / TURN)

When two paired devices need a direct channel (for file transfer, context sync, or low-latency command/agent streaming):

1. **Trigger:** Either device sends `p2p.offer` via Control Plane WSS to `target_device_id`.
2. **Candidate Gathering:** Both peers gather:
   - **Host candidates** (LAN IPv4/IPv6 + QUIC port)
   - **Server Reflexive (`srflx`) candidates** via STUN (`stun:stun.devmesh.dev:3478`)
   - **Relay (`relay`) candidates** via TURN (`turns:turn.devmesh.dev:5349` over TLS/TCP for restrictive firewalls)
3. **Signaling Exchange:**
   - `p2p.offer` -> SDP / QUIC-ICE parameters + ephemeral X25519 public key + `session_id`.
   - `p2p.answer` -> Accepted parameters + responder's ephemeral X25519 public key.
   - `p2p.ice_candidate` -> Trickle ICE candidates (`candidate`, `sdp_mid`, `sdp_mline_index`).
4. **Channel Establishment & Multiplexing:**
   - Over WebRTC, DevMesh opens three SCTP DataChannels:
     - `ctrl` (ordered, reliable) — commands, acks, context sync
     - `stream` (ordered, reliable) — agent event streams, command stdout/stderr
     - `bulk` (ordered, reliable, backpressure-managed) — chunked file transfers
   - Over Direct QUIC, DevMesh maps these to native QUIC bidirectional streams with stream-type prefixes (`0x01` ctrl, `0x02` stream, `0x03` bulk), eliminating head-of-line blocking between control messages and large file transfers.
5. **Path Migration:** If a LAN mDNS path becomes available while a TURN relay session is active, the initiator probes the LAN QUIC endpoint; once authenticated, it sends `p2p.path_switch` and drains in-flight frames before closing the relay channel.

---

## 3. Message Envelope Format

All control, signaling, telemetry, and structured event messages conform to the **DevMesh Envelope v1.0**.

### 3.1 Envelope Fields

| Field | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `schema_version` | `string` | Yes | Semantic protocol version. Current: `"1.0"`. |
| `msg_id` | `string (UUIDv7)` | Yes | Globally unique, time-ordered message ID for idempotency and tracing. |
| `correlation_id` | `string (UUIDv7)` | No | Links responses, acks, or stream frames to the originating request `msg_id`. |
| `type` | `string` | Yes | Namespaced message type (e.g., `device.heartbeat`, `cmd.request`, `agent.event`). |
| `timestamp` | `string (RFC 3339)` | Yes | UTC timestamp with millisecond precision (`2026-12-08T14:59:25.123Z`). |
| `sender_device_id` | `string (UUID)` | Yes | Originating device ID (or `"00000000-0000-0000-0000-000000000000"` for Control Plane). |
| `target_device_id` | `string (UUID)` | Yes | Destination device ID, `"control-plane"`, or `"mesh:broadcast"`. |
| `seq` | `uint64` | Yes | Monotonically increasing sequence number per `(sender_device_id, channel)`. |
| `auth` | `object` | Yes | Cryptographic authentication metadata (`alg`, `key_id`, `sig`). |
| `e2ee` | `object` | No | Present when `payload` is end-to-end encrypted (`cipher`, `nonce`, `ephemeral_pubkey`, `ciphertext`). |
| `payload` | `object` | Conditional | Plaintext JSON payload (present when `e2ee` is absent). |

### 3.2 JSON Schema (Draft 2020-12)

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://schemas.devmesh.dev/protocol/v1/envelope.json",
  "title": "DevMeshEnvelope",
  "type": "object",
  "additionalProperties": false,
  "required": [
    "schema_version",
    "msg_id",
    "type",
    "timestamp",
    "sender_device_id",
    "target_device_id",
    "seq",
    "auth"
  ],
  "properties": {
    "schema_version": {
      "type": "string",
      "pattern": "^[0-9]+\\.[0-9]+$"
    },
    "msg_id": {
      "type": "string",
      "format": "uuid"
    },
    "correlation_id": {
      "type": "string",
      "format": "uuid"
    },
    "type": {
      "type": "string",
      "pattern": "^[a-z0-9]+(\\.[a-z0-9_]+)+$"
    },
    "timestamp": {
      "type": "string",
      "format": "date-time"
    },
    "sender_device_id": {
      "type": "string",
      "format": "uuid"
    },
    "target_device_id": {
      "type": "string",
      "minLength": 1
    },
    "seq": {
      "type": "integer",
      "minimum": 0
    },
    "auth": {
      "type": "object",
      "additionalProperties": false,
      "required": ["alg", "key_id", "sig"],
      "properties": {
        "alg": {
          "type": "string",
          "enum": ["Ed25519"]
        },
        "key_id": {
          "type": "string",
          "description": "SHA-256 fingerprint (hex, 64 chars) of sender Ed25519 public key"
        },
        "sig": {
          "type": "string",
          "description": "Base64url-encoded (no padding) Ed25519 signature"
        }
      }
    },
    "e2ee": {
      "type": "object",
      "additionalProperties": false,
      "required": ["cipher", "nonce", "ciphertext"],
      "properties": {
        "cipher": {
          "type": "string",
          "enum": ["X25519-ChaCha20-Poly1305", "Noise_XX_25519_ChaChaPoly_BLAKE2s"]
        },
        "nonce": {
          "type": "string",
          "description": "Base64url-encoded 96-bit or 192-bit nonce"
        },
        "ephemeral_pubkey": {
          "type": "string",
          "description": "Optional Base64url-encoded X25519 ephemeral key for one-shot sealed payloads"
        },
        "ciphertext": {
          "type": "string",
          "description": "Base64url-encoded AEAD ciphertext + 16-byte Poly1305 tag"
        }
      }
    },
    "payload": {
      "type": "object"
    }
  },
  "oneOf": [
    { "required": ["payload"], "not": { "required": ["e2ee"] } },
    { "required": ["e2ee"], "not": { "required": ["payload"] } }
  ]
}
```

### 3.3 Canonical Signing & Verification

To compute `auth.sig`:
1. Construct the canonical signing input string using `JCS` (RFC 8785) over the object containing `{schema_version, msg_id, correlation_id, type, timestamp, sender_device_id, target_device_id, seq}` concatenated with `0x00` and the SHA-256 digest of the canonicalized `payload` (or `e2ee.ciphertext` bytes if encrypted).
2. Sign the SHA-256 digest of that input with the sender's Ed25519 private key.
3. Receivers MUST reject any message whose:
   - `auth.sig` fails verification against the pinned `Ed25519` public key for `sender_device_id`, OR
   - `timestamp` skews more than `±300s` from synchronized UTC (for non-queued real-time control messages).

### 3.4 Binary Stream Framing (QUIC / DataChannel Bulk)

For high-throughput file chunks and raw PTY/log streams over QUIC/DataChannels, DevMesh wraps frames in a compact 24-byte binary header (big-endian) before AEAD encryption:

```
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|  Magic (0x444D)               |  Version (1)  |  FrameType    |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                        Stream / Transfer ID (bytes 0..3)      |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                        Stream / Transfer ID (bytes 4..7)      |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                        Sequence / Chunk Index (uint32)        |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                        Payload Length (uint32)                |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                        CRC32C of Header (uint32)              |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```
`FrameType`: `0x01` = JSON Envelope, `0x02` = File Chunk, `0x03` = File Ack, `0x04` = Command Output Chunk, `0x05` = Keepalive.

---

## 4. Device Registration & Pairing Handshake

### 4.1 First-Boot Device Registration

1. The Client Agent generates an `Ed25519` identity keypair and an `X25519` static keypair, storing private keys in the OS Keychain (macOS Keychain, Windows DPAPI/Credential Manager, Linux Secret Service / `libsecret`).
2. The Client Agent authenticates the user via OAuth2/OIDC (PKCE) against the Control Plane and calls `POST /v1/devices/register`:
   ```json
   {
     "device_id": "7f3c9b12-4e1a-4c8f-9a21-88d1e2b3c4d5",
     "device_name": "macbook-pro-m3",
     "os": "macos",
     "os_version": "15.2",
     "arch": "arm64",
     "agent_version": "0.1.0",
     "ed25519_pubkey": "<base64url>",
     "x25519_pubkey": "<base64url>"
   }
   ```
3. The Control Plane returns a `challenge_nonce`. The Client Agent signs it and submits `POST /v1/devices/register/confirm` to receive its device certificate and initial JWT.

### 4.2 Device-to-Device Pairing Handshake (PAKE + Fingerprint)

Before two devices can exchange E2EE payloads, run remote commands, or transfer files, they complete a mutual pairing handshake:

```
Device A (Initiator)            Control Plane (WSS)            Device B (Joiner)
       |                                 |                              |
       |-- device.pair.init ------------>|                              |
       |   (pairing_id, code_commitment, |                              |
       |    A_pubkey, ttl=180s)          |                              |
       |                                 |<-- device.pair.join ---------|
       |                                 |    (pairing_code, B_pubkey)  |
       |<-- device.pair.challenge -------|                              |
       |    (B_pubkey, SPAKE2_msg_B)     |                              |
       |-- device.pair.verify ---------->|-- device.pair.verify ------->|
       |   (SPAKE2_msg_A, SAS_hash)      |                              |
       |                                 |   [User confirms 6-char SAS  |
       |                                 |    fingerprint on both UIs]  |
       |<-- device.pair.complete --------|<-- device.pair.confirm ------|
       |   (mutual trust_signature)      |    (trust_signature_B)       |
```

- **Short-Lived Pairing Code:** 8-character Crockford Base32 code (e.g., `K7M9-P2XQ`), valid for **180 seconds**, single-use, rate-limited to 5 attempts per pairing session.
- **SPAKE2 Key Confirmation:** Prevents man-in-the-middle attacks by the Control Plane during key exchange.
- **SAS Verification:** Both devices derive a 6-character Short Authentication String (`SAS`) from `BLAKE2s(session_key || A_ed25519 || B_ed25519)` for optional visual confirmation.
- **Result:** Both devices store each other's `ed25519_pubkey` and `x25519_pubkey` in their local SQLite `peer_devices` table and the Control Plane records the `device_links` relationship.

---

## 5. Heartbeat & Health Telemetry

Connected Client Agents emit `device.heartbeat` every **15 seconds** (or **60 seconds** when on battery with no active agent sessions).

```json
{
  "type": "device.heartbeat",
  "payload": {
    "status": "online",
    "uptime_sec": 84210,
    "system": {
      "cpu_percent": 18.4,
      "memory_used_mb": 14320,
      "memory_total_mb": 32768,
      "disk_free_gb": 142.6,
      "load_avg_1m": 1.85,
      "battery_percent": 82,
      "on_ac_power": true
    },
    "agents": {
      "active_sessions": 2,
      "detected_adapters": ["claude-code", "codex", "cursor", "gemini-cli"]
    },
    "network": {
      "lan_ip": "192.168.1.42",
      "quic_port": 47820,
      "nat_type": "port_restricted_cone",
      "active_p2p_peers": 1,
      "control_plane_rtt_ms": 28
    }
  }
}
```

### Presence State Machine (Control Plane)

- **`online`**: Heartbeat received within last `35s`.
- **`degraded`**: No heartbeat for `35s–65s` (UI shows amber indicator; P2P preferred).
- **`offline`**: No heartbeat for `> 65s` OR clean WebSocket close (`1000`/`1001`). Control Plane broadcasts `device.presence` update to paired devices.

---

## 6. Real-Time Event Streaming (Agent Hub)

Agent events (session starts, tool calls, file edits, token usage, completion, errors) flow from the Client Agent's Adapter Hub to subscribers (Dashboard UI, other paired devices, Control Plane audit/state store).

### 6.1 Subscription & Snapshot

1. Subscriber sends `agent.subscribe`:
   ```json
   {
     "type": "agent.subscribe",
     "payload": {
       "filter": {
         "device_ids": ["7f3c9b12-..."],
         "workspace_ids": ["*"],
         "event_types": ["session.*", "tool.*", "usage.*", "error"]
       },
       "since_seq": 1042
     }
   }
   ```
2. Target Client Agent responds with `agent.session.snapshot` containing active sessions, followed by any missed events since `since_seq` from its local SQLite `agent_events` buffer.

### 6.2 Event Batching & Watermark Acks

- High-frequency events (e.g., streaming output tokens or rapid file-watcher updates) are coalesced into `agent.event.batch` (maximum **50 events** or **100 ms** flush window, whichever comes first).
- Critical state transitions (`session.started`, `session.stopped`, `approval.requested`, `session.error`) flush immediately without waiting for the 100 ms window.
- Subscribers periodically send `agent.event.ack` (`{ "last_acked_seq": 1095 }`) so the Client Agent can safely advance its replication watermark.

---

## 7. Remote Command Request, Approval & Output Streaming

DevMesh **never** exposes an unrestricted remote shell (`bash -c "..."` is disabled by default). Every remote command is a structured, auditable, workspace-scoped execution request.

### 7.1 Protocol Flow

```
Requester (UI / Peer)             Control Plane / P2P             Target Client Agent
        |                                  |                               |
        |-- cmd.request ------------------>|------------------------------>|
        |   (command_id, workspace_id,     |                               | [1. Validate signature
        |    argv, cwd, timeout_sec)       |                               |  2. Check policy/allowlist]
        |                                  |                               |
        |<-- cmd.approval.required --------|<------------------------------| (If policy == requires_approval)
        |    (risk_level, matched_rule)    |                               |
        |                                  |   [Local OS Prompt / UI       |
        |                                  |    Approval by User]          |
        |-- cmd.approval.decision -------->|------------------------------>|
        |   (decision: "approve_once",     |                               |
        |    approver_sig)                 |                               | [Spawn process via argv,
        |<-- cmd.status (running, pid) ----|<------------------------------|  no shell interpolation]
        |<-- cmd.output (stdout/stderr) ---|<------------------------------| (Streamed chunks)
        |<-- cmd.status (completed, rc=0) -|<------------------------------|
```

### 7.2 Message Payloads

1. **`cmd.request`**:
   ```json
   {
     "type": "cmd.request",
     "payload": {
       "command_id": "0193a8b2-1111-7000-8000-000000000001",
       "workspace_id": "ws-kosmos-core",
       "argv": ["cargo", "test", "--package", "devmesh-proto"],
       "cwd_relative": ".",
       "env_allowlist": { "RUST_LOG": "info" },
       "timeout_sec": 300,
       "reason": "Verify protocol crate unit tests after sync"
     }
   }
   ```
   - **Security Guard:** `cwd_relative` MUST resolve inside the registered `workspace_id` root (symlink/path-traversal escaping is rejected with `ERR_PATH_ESCAPE`). `env_allowlist` is filtered against a local secret denylist (`AWS_*`, `GITHUB_TOKEN`, `OPENAI_API_KEY`, `SSH_AUTH_SOCK`, etc.).

2. **`cmd.approval.required`**:
   Sent when the command is not pre-approved in the workspace allowlist:
   ```json
   {
     "type": "cmd.approval.required",
     "payload": {
       "command_id": "0193a8b2-1111-7000-8000-000000000001",
       "risk_classification": "moderate",
       "reason": "Command 'cargo' is not in workspace auto-allowlist",
       "expires_at": "2026-12-08T15:04:25.000Z"
     }
   }
   ```
   Unapproved commands automatically expire and transition to `denied` after **60 seconds**.

3. **`cmd.approval.decision`**:
   `decision`: `"approve_once"` | `"approve_session"` | `"approve_workspace_allowlist"` | `"deny"`. Must carry the approver's Ed25519 signature over `(command_id || decision || argv_sha256)`.

4. **`cmd.output`**:
   ```json
   {
     "type": "cmd.output",
     "payload": {
       "command_id": "0193a8b2-1111-7000-8000-000000000001",
       "stream": "stdout",
       "chunk_seq": 14,
       "data_b64": "dGVzdCByZXN1bHQ6IG9rLiA0MiBwYXNzZWQ7IDAgZmFpbGVkOw==",
       "eof": false
     }
   }
   ```

5. **`cmd.cancel`**:
   Sends `SIGTERM` (or `GenerateConsoleCtrlEvent` / Job Object termination on Windows) to the process group, followed by `SIGKILL` after a 5-second grace period.

---

## 8. Chunked Resumable File Transfer Protocol

File transfers run preferentially over P2P QUIC/WebRTC `bulk` streams with E2EE (`ChaCha20-Poly1305`), falling back to relay only when P2P is unavailable.

### 8.1 Transfer Lifecycle

1. **`file.offer`**:
   ```json
   {
     "type": "file.offer",
     "payload": {
       "transfer_id": "0193a8b2-2222-7000-8000-000000000002",
       "workspace_id": "ws-kosmos-core",
       "relative_path": "artifacts/build-linux-x64.tar.zst",
       "total_bytes": 52428800,
       "chunk_size": 262144,
       "total_chunks": 200,
       "sha256_file": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
       "compression": "none",
       "overwrite_policy": "prompt_if_newer"
     }
   }
   ```
   - Default `chunk_size`: `256 KiB` (`262,144` bytes); configurable up to `4 MiB` on LAN QUIC.

2. **`file.accept`** (supports resume):
   ```json
   {
     "type": "file.accept",
     "payload": {
       "transfer_id": "0193a8b2-2222-7000-8000-000000000002",
       "resume_from_chunk": 0,
       "missing_chunks": [],
       "window_size": 16
     }
   }
   ```
   If the receiver already has a `.devmesh.part` staging file for `transfer_id` with matching `sha256_file`, it populates `missing_chunks` (or `resume_from_chunk`) so only unreceived chunks are transmitted.

3. **`file.chunk`** (Binary Frame `0x02` or JSON fallback):
   - Contains `transfer_id`, `chunk_index`, `offset`, `chunk_sha256`, and AEAD-encrypted chunk bytes.
   - Sliding window flow control: sender maintains at most `window_size` (default `16`, adaptive up to `64` on LAN) unacknowledged chunks in flight.

4. **`file.ack`**:
   ```json
   {
     "type": "file.ack",
     "payload": {
       "transfer_id": "0193a8b2-2222-7000-8000-000000000002",
       "acked_chunks": [0, 1, 2, 3],
       "cumulative_chunk": 3,
       "bytes_received": 1048576
     }
   }
   ```

5. **`file.complete` & `file.verify`**:
   - Sender sends `file.complete` after all chunks are acked.
   - Receiver computes the SHA-256 of the reassembled `.devmesh.part` file. If it matches `sha256_file`, it atomically renames the file to the destination path and replies with `file.verify` (`status: "verified"`). Otherwise, it responds with `status: "corrupt"` and requests retransmission of failed chunks.

---

## 9. Shared Context Sync Protocol

The Shared Context Engine synchronizes developer notes, architectural decisions, code snippets, agent handoff summaries, and Athena-imported memory artifacts across devices while enforcing strict privacy boundaries.

### 9.1 Privacy Scope Enforcement

Every `shared_context_item` has a mandatory `privacy_scope`:
- **`local_only`**: Stays strictly on the originating device's SQLite database. **Never** transmitted over the network.
- **`workspace_devices`**: Replicated only to paired devices that have the matching `workspace_id` registered and authorized.
- **`explicit_peers`**: Replicated only to explicitly authorized paired peer devices belonging to the user/organization.

### 9.2 Conflict Resolution & Sync Flow

DevMesh uses **Hybrid Logical Clocks (HLC)** `(wall_ms, logical_counter, device_id)` for deterministic Last-Writer-Wins (LWW) conflict resolution on item fields, plus tombstones for deletes (retained for 30 days).

1. **`context.sync.hello`**:
   Sent upon connection or workspace open:
   ```json
   {
     "type": "context.sync.hello",
     "payload": {
       "workspace_id": "ws-kosmos-core",
       "hlc_watermark": "1765205965123:0004:7f3c9b12",
       "item_digest_count": 48
     }
   }
   ```
2. **`context.sync.diff`**:
   Peer compares watermarks and sends only items modified after the remote `hlc_watermark`.
3. **`context.item.upsert`** (E2EE payload):
   ```json
   {
     "type": "context.item.upsert",
     "payload": {
       "item_id": "ctx-0193a8b2-9999",
       "workspace_id": "ws-kosmos-core",
       "privacy_scope": "workspace_devices",
       "kind": "session_summary",
       "source_agent": "claude-code",
       "hlc": "1765205999000:0001:7f3c9b12",
       "content_sha256": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
       "title": "Auth middleware refactor summary",
       "body_markdown": "...",
       "tags": ["auth", "middleware"],
       "deleted": false
     }
   }
   ```
4. **`context.sync.ack`**:
   Confirms persistence into local SQLite and updates the peer's `hlc_watermark`.

---

## 10. Reconnection, Backoff, Ordering & Idempotency

### 10.1 Reconnection & Exponential Backoff

When a Control Plane WSS or P2P connection drops unexpectedly:
1. Client Agent enters `reconnecting` state and pauses non-critical telemetry.
2. Reconnect delay uses **Full Jitter Exponential Backoff**:
   $$\text{delay\_ms} = \text{random}\left(0,\ \min\left(60000,\ 500 \times 2^{\min(\text{attempt},\ 8)}\right)\right)$$
   - Attempt 0: `0–500 ms`
   - Attempt 1: `0–1,000 ms`
   - Attempt 3: `0–4,000 ms`
   - Attempt 7+: `0–60,000 ms`
3. Network interface change events (OS Wi-Fi/VPN switch) immediately reset `attempt = 0` and trigger an immediate reconnect probe.

### 10.2 Ordering & Outbox Durability

- **Outbound Queue:** State-changing messages (`cmd.approval.decision`, `agent.event`, `context.item.upsert`, `file.offer`) are written to SQLite `sync_outbox` with a monotonic `seq` before transmission.
- **Drain on Reconnect:** Upon re-establishing the session, the sender replays unacknowledged `sync_outbox` entries in `seq` order, preserving causal ordering.

### 10.3 Idempotency & Deduplication

- Every receiver maintains a `processed_messages` table (SQLite on Client Agent, PostgreSQL/Redis on Control Plane) keyed by `(sender_device_id, msg_id)` with a **24-hour TTL**.
- If a duplicate `msg_id` arrives:
  - For **queries / commands** (`cmd.request`), the receiver does **not** re-execute; it returns the cached `cmd.status` or `ack` with `"duplicate": true`.
  - For **context / events** (`context.item.upsert`, `agent.event`), the receiver drops the duplicate and re-sends the `ack`.

### 10.4 Standard Protocol Error Codes

| Error Code | Category | Retryable | Description |
| :--- | :--- | :--- | :--- |
| `ERR_AUTH_INVALID_SIG` | Auth | No | Ed25519 signature verification failed |
| `ERR_AUTH_TOKEN_EXPIRED` | Auth | Yes (re-auth) | JWT expired; refresh token required |
| `ERR_DEVICE_REVOKED` | Auth | No | Device has been explicitly revoked by user |
| `ERR_CMD_POLICY_DENIED` | Security | No | Command blocked by workspace policy or denylist |
| `ERR_CMD_APPROVAL_TIMEOUT` | Security | No | User did not approve command within 60s |
| `ERR_PATH_ESCAPE` | Security | No | Requested path escapes registered workspace root |
| `ERR_RATE_LIMITED` | Transport | Yes (backoff) | Sender exceeded message/bandwidth quota |
| `ERR_CHECKSUM_MISMATCH` | Transfer | Yes | Chunk or file SHA-256 verification failed |
| `ERR_SCHEMA_UNSUPPORTED` | Protocol | No | `schema_version` not supported by receiver |
