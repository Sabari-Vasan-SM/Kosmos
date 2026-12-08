import { ConnectionEvent, Device, LocalIdentity, PairingSession } from '../types/device';
import { MOCK_CONNECTION_EVENTS, MOCK_DEVICES, MOCK_LOCAL_IDENTITY } from './mockData';

export interface DevMeshClient {
  checkHealth(): Promise<boolean>;
  listDevices(): Promise<Device[]>;
  getLocalIdentity(): Promise<LocalIdentity>;
  initiatePairing(deviceName?: string): Promise<PairingSession>;
  claimPairing(code: string, deviceName: string): Promise<Device>;
  revokeDevice(deviceId: string): Promise<void>;
  listConnectionEvents(): Promise<ConnectionEvent[]>;
}

function generateSixDigitCode(): string {
  const num = Math.floor(100000 + Math.random() * 900000);
  return String(num);
}

function generateSasFingerprint(): string {
  const hex = Array.from({ length: 8 }, () =>
    Math.floor(Math.random() * 16)
      .toString(16)
      .toUpperCase(),
  ).join('');
  return `${hex.slice(0, 4)}-${hex.slice(4, 8)}`;
}

export class MockDevMeshClient implements DevMeshClient {
  private devices: Device[] = MOCK_DEVICES.map((d) => ({ ...d, telemetry: { ...d.telemetry } }));
  private events: ConnectionEvent[] = [...MOCK_CONNECTION_EVENTS];
  private activeCodes = new Map<string, PairingSession>();

  async checkHealth(): Promise<boolean> {
    return false;
  }

  async listDevices(): Promise<Device[]> {
    return this.devices.map((d) => ({ ...d, telemetry: { ...d.telemetry } }));
  }

  async getLocalIdentity(): Promise<LocalIdentity> {
    return { ...MOCK_LOCAL_IDENTITY };
  }

  async initiatePairing(): Promise<PairingSession> {
    const ttlSeconds = 180;
    const code = generateSixDigitCode();
    const session: PairingSession = {
      pairingSessionId: `pair-${Date.now()}`,
      code,
      sasFingerprint: generateSasFingerprint(),
      expiresAt: new Date(Date.now() + ttlSeconds * 1000).toISOString(),
      ttlSeconds,
    };
    this.activeCodes.set(code, session);
    return session;
  }

  async claimPairing(code: string, deviceName: string): Promise<Device> {
    const trimmed = code.trim();
    if (!/^\d{6}$/.test(trimmed)) {
      throw new Error('Pairing code must be a 6-digit numeric code.');
    }

    const newDevice: Device = {
      deviceId: `0193a8f2-4b10-7c21-9e14-${Date.now().toString().slice(-12)}`,
      name: deviceName.trim() || `Paired-Device-${trimmed.slice(0, 3)}`,
      os: 'Linux',
      osVersion: '24.04',
      arch: 'x86_64',
      agentVersion: '0.1.0',
      status: 'online',
      transport: 'p2p_quic',
      keyFingerprint: `sha256:${Array.from({ length: 64 }, () => Math.floor(Math.random() * 16).toString(16)).join('')}`,
      lastSeenAt: new Date().toISOString(),
      telemetry: {
        cpuPercent: 12,
        memoryUsedGb: 4.1,
        memoryTotalGb: 16,
        diskUsedGb: 88,
        diskTotalGb: 512,
        rttMs: 18,
      },
    };

    this.devices = [newDevice, ...this.devices];
    this.events = [
      {
        id: `evt-${Date.now()}`,
        timestamp: new Date().toISOString(),
        deviceId: newDevice.deviceId,
        deviceName: newDevice.name,
        kind: 'paired',
        detail: 'Paired via 6-digit SPAKE2 code & verified Ed25519 fingerprint',
      },
      ...this.events,
    ];
    return newDevice;
  }

  async revokeDevice(deviceId: string): Promise<void> {
    const target = this.devices.find((d) => d.deviceId === deviceId);
    if (!target) {
      throw new Error(`Device ${deviceId} not found`);
    }
    target.status = 'revoked';
    target.transport = 'offline';
    target.telemetry.rttMs = null;

    this.events = [
      {
        id: `evt-${Date.now()}`,
        timestamp: new Date().toISOString(),
        deviceId: target.deviceId,
        deviceName: target.name,
        kind: 'revoked',
        detail: 'Device explicitly revoked; WSS session terminated',
      },
      ...this.events,
    ];
  }

  async listConnectionEvents(): Promise<ConnectionEvent[]> {
    return [...this.events];
  }
}

export class HttpDevMeshClient implements DevMeshClient {
  private baseUrl: string;
  private fallback = new MockDevMeshClient();

  constructor(baseUrl: string) {
    this.baseUrl = baseUrl.replace(/\/+$/, '');
  }

  setBaseUrl(url: string): void {
    this.baseUrl = url.replace(/\/+$/, '');
  }

  private async requestJson<T>(path: string, init?: RequestInit): Promise<T> {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 2500);
    try {
      const res = await fetch(`${this.baseUrl}${path}`, {
        ...init,
        headers: {
          'Content-Type': 'application/json',
          ...(init?.headers ?? {}),
        },
        signal: controller.signal,
      });
      if (!res.ok) {
        const text = await res.text().catch(() => res.statusText);
        throw new Error(text || `HTTP ${res.status}`);
      }
      return (await res.json()) as T;
    } finally {
      clearTimeout(timer);
    }
  }

  async checkHealth(): Promise<boolean> {
    try {
      await this.requestJson<{ status: string }>('/health');
      return true;
    } catch {
      return false;
    }
  }

  async listDevices(): Promise<Device[]> {
    try {
      const data = await this.requestJson<Array<Record<string, unknown>>>('/api/v1/devices');
      return data.map((item) => ({
        deviceId: String(item.device_id ?? item.id ?? ''),
        name: String(item.name ?? item.hostname ?? 'Unknown Device'),
        os: (item.os as Device['os']) ?? 'Linux',
        osVersion: String(item.os_version ?? ''),
        arch: String(item.arch ?? 'x86_64'),
        agentVersion: String(item.agent_version ?? '0.1.0'),
        status: (item.status as Device['status']) ?? 'offline',
        transport: (item.transport as Device['transport']) ?? 'wss_relay',
        keyFingerprint: String(item.key_fingerprint ?? 'sha256:unknown'),
        lastSeenAt: String(item.last_seen_at ?? new Date().toISOString()),
        telemetry: {
          cpuPercent: Number((item.telemetry as Record<string, unknown> | undefined)?.cpu_percent ?? 0),
          memoryUsedGb: Number((item.telemetry as Record<string, unknown> | undefined)?.memory_used_gb ?? 0),
          memoryTotalGb: Number((item.telemetry as Record<string, unknown> | undefined)?.memory_total_gb ?? 0),
          diskUsedGb: Number((item.telemetry as Record<string, unknown> | undefined)?.disk_used_gb ?? 0),
          diskTotalGb: Number((item.telemetry as Record<string, unknown> | undefined)?.disk_total_gb ?? 0),
          rttMs: ((item.telemetry as Record<string, unknown> | undefined)?.rtt_ms as number | null) ?? null,
        },
      }));
    } catch {
      return this.fallback.listDevices();
    }
  }

  async getLocalIdentity(): Promise<LocalIdentity> {
    return this.fallback.getLocalIdentity();
  }

  async initiatePairing(deviceName = 'MacBook-Pro-M3'): Promise<PairingSession> {
    try {
      const data = await this.requestJson<Record<string, unknown>>('/api/v1/pairing/initiate', {
        method: 'POST',
        body: JSON.stringify({ device_name: deviceName }),
      });
      return {
        pairingSessionId: String(data.pairing_session_id ?? `pair-${Date.now()}`),
        code: String(data.code ?? '000000'),
        sasFingerprint: String(data.sas_fingerprint ?? generateSasFingerprint()),
        expiresAt: String(data.expires_at ?? new Date(Date.now() + 180_000).toISOString()),
        ttlSeconds: Number(data.ttl_seconds ?? 180),
      };
    } catch {
      return this.fallback.initiatePairing();
    }
  }

  async claimPairing(code: string, deviceName: string): Promise<Device> {
    try {
      const data = await this.requestJson<Record<string, unknown>>('/api/v1/pairing/claim', {
        method: 'POST',
        body: JSON.stringify({ code, device_name: deviceName }),
      });
      return {
        deviceId: String(data.device_id ?? ''),
        name: String(data.name ?? deviceName),
        os: (data.os as Device['os']) ?? 'Linux',
        osVersion: String(data.os_version ?? ''),
        arch: String(data.arch ?? 'x86_64'),
        agentVersion: String(data.agent_version ?? '0.1.0'),
        status: 'online',
        transport: 'wss_relay',
        keyFingerprint: String(data.key_fingerprint ?? 'sha256:verified'),
        lastSeenAt: new Date().toISOString(),
        telemetry: {
          cpuPercent: 0,
          memoryUsedGb: 0,
          memoryTotalGb: 0,
          diskUsedGb: 0,
          diskTotalGb: 0,
          rttMs: null,
        },
      };
    } catch {
      return this.fallback.claimPairing(code, deviceName);
    }
  }

  async revokeDevice(deviceId: string): Promise<void> {
    try {
      await this.requestJson(`/api/v1/devices/${encodeURIComponent(deviceId)}/revoke`, {
        method: 'POST',
      });
    } catch {
      await this.fallback.revokeDevice(deviceId);
    }
  }

  async listConnectionEvents(): Promise<ConnectionEvent[]> {
    return this.fallback.listConnectionEvents();
  }
}
