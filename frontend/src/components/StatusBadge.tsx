import React from 'react';
import { DeviceStatus, TransportMode } from '../types/device';

export const DeviceStatusBadge: React.FC<{ status: DeviceStatus }> = ({ status }) => {
  const map: Record<DeviceStatus, { label: string; cls: string }> = {
    online: { label: 'Online', cls: 'badge badge-success' },
    offline: { label: 'Offline', cls: 'badge badge-neutral' },
    revoked: { label: 'Revoked', cls: 'badge badge-error' },
  };
  const { label, cls } = map[status];
  return (
    <span className={cls}>
      <span className="dot" />
      {label}
    </span>
  );
};

export const TransportBadge: React.FC<{ transport: TransportMode; rttMs?: number | null }> = ({
  transport,
  rttMs,
}) => {
  const labels: Record<TransportMode, { text: string; cls: string }> = {
    lan_mdns: { text: 'LAN mDNS', cls: 'badge badge-success' },
    p2p_quic: { text: 'P2P QUIC', cls: 'badge badge-primary' },
    webrtc: { text: 'WebRTC P2P', cls: 'badge badge-primary' },
    wss_relay: { text: 'WSS Relay', cls: 'badge badge-warning' },
    offline: { text: 'Disconnected', cls: 'badge badge-neutral' },
  };
  const { text, cls } = labels[transport];
  return (
    <span className={cls}>
      {text}
      {rttMs !== null && rttMs !== undefined ? ` · ${rttMs}ms` : ''}
    </span>
  );
};
