import React, { useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { Icon } from '../../components/Icon';
import { DeviceStatusBadge, TransportBadge } from '../../components/StatusBadge';
import { useMesh } from '../../stores/meshStore';
import { DeviceStatus } from '../../types/device';

export const DevicesPage: React.FC = () => {
  const { devices, openPairModal } = useMesh();
  const navigate = useNavigate();

  const [statusFilter, setStatusFilter] = useState<'all' | DeviceStatus>('all');
  const [osFilter, setOsFilter] = useState<'all' | 'macOS' | 'Linux' | 'Windows'>('all');
  const [query, setQuery] = useState('');

  const filteredDevices = useMemo(() => {
    const q = query.trim().toLowerCase();
    return devices.filter((d) => {
      if (statusFilter !== 'all' && d.status !== statusFilter) return false;
      if (osFilter !== 'all' && d.os !== osFilter) return false;
      if (
        q &&
        !d.name.toLowerCase().includes(q) &&
        !d.deviceId.toLowerCase().includes(q) &&
        !d.keyFingerprint.toLowerCase().includes(q)
      ) {
        return false;
      }
      return true;
    });
  }, [devices, statusFilter, osFilter, query]);

  return (
    <div>
      <div className="page-header">
        <div>
          <h2 className="page-title">Devices</h2>
          <p className="page-subtitle">
            Paired workstations, cryptographic identities, and live P2P/relay transport health.
          </p>
        </div>
        <button type="button" className="btn btn-primary" onClick={openPairModal}>
          <Icon name="plus" size={16} />
          Pair Device
        </button>
      </div>

      <div
        className="card"
        style={{
          marginBottom: 16,
          display: 'flex',
          gap: 12,
          flexWrap: 'wrap',
          alignItems: 'center',
        }}
      >
        <input
          type="search"
          className="input"
          placeholder="Search by name, device ID, or fingerprint..."
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          style={{ flex: '1 1 240px' }}
          aria-label="Search devices"
        />
        <select
          className="select"
          value={statusFilter}
          onChange={(e) => setStatusFilter(e.target.value as 'all' | DeviceStatus)}
          aria-label="Filter by status"
        >
          <option value="all">All statuses</option>
          <option value="online">Online</option>
          <option value="offline">Offline</option>
          <option value="revoked">Revoked</option>
        </select>
        <select
          className="select"
          value={osFilter}
          onChange={(e) =>
            setOsFilter(e.target.value as 'all' | 'macOS' | 'Linux' | 'Windows')
          }
          aria-label="Filter by OS"
        >
          <option value="all">All operating systems</option>
          <option value="macOS">macOS</option>
          <option value="Linux">Linux</option>
          <option value="Windows">Windows</option>
        </select>
      </div>

      <div className="card" style={{ padding: 0 }}>
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>Device</th>
                <th>OS / Arch</th>
                <th>Transport</th>
                <th>CPU / RAM</th>
                <th>Key Fingerprint</th>
                <th>Status</th>
              </tr>
            </thead>
            <tbody>
              {filteredDevices.length === 0 ? (
                <tr>
                  <td
                    colSpan={6}
                    style={{
                      textAlign: 'center',
                      padding: 32,
                      color: 'var(--md-sys-color-on-surface-variant)',
                    }}
                  >
                    No devices match the current filters.
                  </td>
                </tr>
              ) : (
                filteredDevices.map((device) => (
                  <tr
                    key={device.deviceId}
                    className="clickable"
                    onClick={() => navigate(`/devices/${device.deviceId}`)}
                  >
                    <td>
                      <div style={{ fontWeight: 600 }}>
                        {device.name}
                        {device.isLocal ? (
                          <span
                            className="badge badge-primary"
                            style={{ marginLeft: 8 }}
                          >
                            This device
                          </span>
                        ) : null}
                      </div>
                      <div
                        className="mono"
                        style={{ color: 'var(--md-sys-color-on-surface-variant)' }}
                      >
                        {device.deviceId}
                      </div>
                    </td>
                    <td>
                      {device.os} {device.osVersion} · {device.arch}
                    </td>
                    <td>
                      <TransportBadge
                        transport={device.transport}
                        rttMs={device.telemetry.rttMs}
                      />
                    </td>
                    <td>
                      {device.telemetry.cpuPercent}% · {device.telemetry.memoryUsedGb.toFixed(1)} /{' '}
                      {device.telemetry.memoryTotalGb} GB
                    </td>
                    <td className="mono">{device.keyFingerprint.slice(0, 22)}…</td>
                    <td>
                      <DeviceStatusBadge status={device.status} />
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};
