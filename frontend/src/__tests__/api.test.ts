import { describe, expect, it } from 'vitest';
import { HttpDevMeshClient, MockDevMeshClient } from '../api/client';

describe('DevMesh API Client', () => {
  it('generates a 6-digit pairing code with 180s TTL', async () => {
    const client = new MockDevMeshClient();
    const session = await client.initiatePairing();
    expect(session.code).toMatch(/^\d{6}$/);
    expect(session.ttlSeconds).toBe(180);
    expect(session.sasFingerprint).toMatch(/^[0-9A-F]{4}-[0-9A-F]{4}$/);
  });

  it('rejects malformed pairing codes when claiming', async () => {
    const client = new MockDevMeshClient();
    await expect(client.claimPairing('abc', 'Bad-Device')).rejects.toThrow(
      'Pairing code must be a 6-digit numeric code.',
    );
  });

  it('claims a valid 6-digit pairing code and revokes the device', async () => {
    const client = new MockDevMeshClient();
    const paired = await client.claimPairing('123456', 'Test-Linux-Node');
    expect(paired.name).toBe('Test-Linux-Node');
    expect(paired.status).toBe('online');

    await client.revokeDevice(paired.deviceId);
    const devices = await client.listDevices();
    const updated = devices.find((d) => d.deviceId === paired.deviceId);
    expect(updated?.status).toBe('revoked');
    expect(updated?.transport).toBe('offline');
  });

  it('falls back gracefully when Control Plane is unreachable', async () => {
    const httpClient = new HttpDevMeshClient('http://127.0.0.1:59999');
    const healthy = await httpClient.checkHealth();
    expect(healthy).toBe(false);

    const devices = await httpClient.listDevices();
    expect(devices.length).toBeGreaterThan(0);
  });
});
