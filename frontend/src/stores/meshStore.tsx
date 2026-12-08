import React, { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { HttpDevMeshClient } from '../api/client';
import { ConnectionEvent, Device, LocalIdentity, PairingSession } from '../types/device';

export type ThemeMode = 'dark' | 'light';
export type BackendMode = 'live' | 'mock';

interface MeshContextValue {
  devices: Device[];
  localIdentity: LocalIdentity | null;
  connectionEvents: ConnectionEvent[];
  controlPlaneUrl: string;
  backendMode: BackendMode;
  themeMode: ThemeMode;
  isLoading: boolean;
  error: string | null;
  isPairModalOpen: boolean;
  openPairModal: () => void;
  closePairModal: () => void;
  refreshAll: () => Promise<void>;
  initiatePairing: () => Promise<PairingSession>;
  claimPairing: (code: string, deviceName: string) => Promise<Device>;
  revokeDevice: (deviceId: string) => Promise<void>;
  setControlPlaneUrl: (url: string) => Promise<boolean>;
  toggleTheme: () => void;
}

const DEFAULT_CONTROL_PLANE_URL = 'http://127.0.0.1:8000';

const MeshContext = createContext<MeshContextValue | null>(null);

export const MeshProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [controlPlaneUrl, setControlPlaneUrlState] = useState<string>(DEFAULT_CONTROL_PLANE_URL);
  const [backendMode, setBackendMode] = useState<BackendMode>('mock');
  const [themeMode, setThemeMode] = useState<ThemeMode>('dark');
  const [devices, setDevices] = useState<Device[]>([]);
  const [localIdentity, setLocalIdentity] = useState<LocalIdentity | null>(null);
  const [connectionEvents, setConnectionEvents] = useState<ConnectionEvent[]>([]);
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [error, setError] = useState<string | null>(null);
  const [isPairModalOpen, setIsPairModalOpen] = useState<boolean>(false);

  const clientRef = useRef<HttpDevMeshClient>(new HttpDevMeshClient(DEFAULT_CONTROL_PLANE_URL));

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', themeMode);
  }, [themeMode]);

  const refreshAll = useCallback(async () => {
    setIsLoading(true);
    setError(null);
    try {
      const client = clientRef.current;
      const [healthy, fetchedDevices, identity, events] = await Promise.all([
        client.checkHealth(),
        client.listDevices(),
        client.getLocalIdentity(),
        client.listConnectionEvents(),
      ]);
      setBackendMode(healthy ? 'live' : 'mock');
      setDevices(fetchedDevices);
      setLocalIdentity(identity);
      setConnectionEvents(events);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to load mesh state');
    } finally {
      setIsLoading(false);
    }
  }, []);

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  const initiatePairing = useCallback(async () => {
    return clientRef.current.initiatePairing(localIdentity?.deviceName);
  }, [localIdentity]);

  const claimPairing = useCallback(
    async (code: string, deviceName: string) => {
      const device = await clientRef.current.claimPairing(code, deviceName);
      await refreshAll();
      return device;
    },
    [refreshAll],
  );

  const revokeDevice = useCallback(
    async (deviceId: string) => {
      await clientRef.current.revokeDevice(deviceId);
      await refreshAll();
    },
    [refreshAll],
  );

  const setControlPlaneUrl = useCallback(
    async (url: string) => {
      const normalized = url.trim() || DEFAULT_CONTROL_PLANE_URL;
      setControlPlaneUrlState(normalized);
      clientRef.current.setBaseUrl(normalized);
      const healthy = await clientRef.current.checkHealth();
      setBackendMode(healthy ? 'live' : 'mock');
      await refreshAll();
      return healthy;
    },
    [refreshAll],
  );

  const toggleTheme = useCallback(() => {
    setThemeMode((prev) => (prev === 'dark' ? 'light' : 'dark'));
  }, []);

  const value = useMemo<MeshContextValue>(
    () => ({
      devices,
      localIdentity,
      connectionEvents,
      controlPlaneUrl,
      backendMode,
      themeMode,
      isLoading,
      error,
      isPairModalOpen,
      openPairModal: () => setIsPairModalOpen(true),
      closePairModal: () => setIsPairModalOpen(false),
      refreshAll,
      initiatePairing,
      claimPairing,
      revokeDevice,
      setControlPlaneUrl,
      toggleTheme,
    }),
    [
      devices,
      localIdentity,
      connectionEvents,
      controlPlaneUrl,
      backendMode,
      themeMode,
      isLoading,
      error,
      isPairModalOpen,
      refreshAll,
      initiatePairing,
      claimPairing,
      revokeDevice,
      setControlPlaneUrl,
      toggleTheme,
    ],
  );

  return <MeshContext.Provider value={value}>{children}</MeshContext.Provider>;
};

export function useMesh(): MeshContextValue {
  const ctx = useContext(MeshContext);
  if (!ctx) {
    throw new Error('useMesh must be used inside MeshProvider');
  }
  return ctx;
}
