export type DeviceStatus = 'online' | 'offline' | 'revoked';

export type TransportMode = 'lan_mdns' | 'p2p_quic' | 'webrtc' | 'wss_relay' | 'offline';

export interface DeviceTelemetry {
  cpuPercent: number;
  memoryUsedGb: number;
  memoryTotalGb: number;
  diskUsedGb: number;
  diskTotalGb: number;
  rttMs: number | null;
}

export interface Device {
  deviceId: string;
  name: string;
  os: 'macOS' | 'Linux' | 'Windows';
  osVersion: string;
  arch: string;
  agentVersion: string;
  status: DeviceStatus;
  transport: TransportMode;
  keyFingerprint: string;
  lastSeenAt: string;
  isLocal?: boolean;
  telemetry: DeviceTelemetry;
}

export interface LocalIdentity {
  deviceId: string;
  deviceName: string;
  os: string;
  arch: string;
  keyFingerprint: string;
  ed25519PublicKey: string;
}

export interface PairingSession {
  pairingSessionId: string;
  code: string;
  sasFingerprint: string;
  expiresAt: string;
  ttlSeconds: number;
}

export interface ConnectionEvent {
  id: string;
  timestamp: string;
  deviceId: string;
  deviceName: string;
  kind: 'connected' | 'disconnected' | 'paired' | 'revoked' | 'heartbeat_timeout';
  detail: string;
}
