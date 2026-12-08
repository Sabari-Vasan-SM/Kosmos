import React from 'react';
import { useNavigate } from 'react-router-dom';
import { DeviceStatusBadge, TransportBadge } from '../../components/StatusBadge';
import { useMesh } from '../../stores/meshStore';

export const OverviewPage: React.FC = () => {
  const { devices, connectionEvents, openPairModal } = useMesh();
  const navigate = useNavigate();

  const onlineDevices = devices.filter((d) => d.status === 'online');
  const offlineDevices = devices.filter((d) => d.status === 'offline');
  const directP2pCount = onlineDevices.filter(
    (d) => d.transport === 'lan_mdns' || d.transport === 'p2p_quic' || d.transport === 'webrtc',
  ).length;

  return (
    <div>
      <div className="page-header">
        <div>
          <h2 className="page-title">Mesh Overview</h2>
          <p className="page-subtitle">
            Real-time device connectivity, resource telemetry, and cryptographic trust status.
          </p>
        </div>
        <button type="button" className="btn btn-outlined" onClick={openPairModal}>
          Pair New Machine
        </button>
      </div>

      <section className="kpi-grid" aria-label="Mesh summary metrics">
        <div className="card">
          <div className="kpi-label">Connected Devices</div>
          <div className="kpi-value">
            {onlineDevices.length} / {devices.length}
          </div>
          <div className="kpi-meta">{offlineDevices.length} offline</div>
        </div>

        <div className="card">
          <div className="kpi-label">Direct P2P / LAN</div>
          <div className="kpi-value">{directP2pCount}</div>
          <div className="kpi-meta">
            {onlineDevices.length - directP2pCount} via E2EE relay
          </div>
        </div>

        <div className="card">
          <div className="kpi-label">Active Agent Sessions</div>
          <div className="kpi-value">0</div>
          <div className="kpi-meta">Agent Hub unlocks in Phase 2</div>
        </div>

        <div className="card">
          <div className="kpi-label">Security Posture</div>
          <div className="kpi-value">Ed25519</div>
          <div className="kpi-meta">E2EE Noise + 180s PAKE pairing</div>
        </div>
      </section>

      <div className="grid-2">
        <section className="card">
          <div className="card-header">
            <h3 className="card-title">Device Health</h3>
            <button
              type="button"
              className="btn btn-outlined"
              onClick={() => navigate('/devices')}
            >
              View all
            </button>
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            {devices.map((device) => {
              const memPct =
                device.telemetry.memoryTotalGb > 0
                  ? Math.round((device.telemetry.memoryUsedGb / device.telemetry.memoryTotalGb) * 100)
                  : 0;
              return (
                <div
                  key={device.deviceId}
                  className="card-low"
                  style={{ cursor: 'pointer' }}
                  onClick={() => navigate(`/devices/${device.deviceId}`)}
                >
                  <div
                    style={{
                      display: 'flex',
                      justifyContent: 'space-between',
                      alignItems: 'center',
                      gap: 8,
                      marginBottom: 8,
                    }}
                  >
                    <div>
                      <strong>{device.name}</strong>
                      <span
                        style={{
                          marginLeft: 8,
                          fontSize: 12,
                          color: 'var(--md-sys-color-on-surface-variant)',
                        }}
                      >
                        {device.os} {device.arch}
                      </span>
                    </div>
                    <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
                      <TransportBadge
                        transport={device.transport}
                        rttMs={device.telemetry.rttMs}
                      />
                      <DeviceStatusBadge status={device.status} />
                    </div>
                  </div>
                  <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 12 }}>
                    <div>
                      <div
                        style={{
                          display: 'flex',
                          justifyContent: 'space-between',
                          fontSize: 12,
                          color: 'var(--md-sys-color-on-surface-variant)',
                          marginBottom: 4,
                        }}
                      >
                        <span>CPU</span>
                        <span>{device.telemetry.cpuPercent}%</span>
                      </div>
                      <div className="meter-track">
                        <div
                          className="meter-fill"
                          style={{ width: `${device.telemetry.cpuPercent}%` }}
                        />
                      </div>
                    </div>
                    <div>
                      <div
                        style={{
                          display: 'flex',
                          justifyContent: 'space-between',
                          fontSize: 12,
                          color: 'var(--md-sys-color-on-surface-variant)',
                          marginBottom: 4,
                        }}
                      >
                        <span>Memory</span>
                        <span>{memPct}%</span>
                      </div>
                      <div className="meter-track">
                        <div className="meter-fill" style={{ width: `${memPct}%` }} />
                      </div>
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        </section>

        <section className="card">
          <div className="card-header">
            <h3 className="card-title">Recent Connection Events</h3>
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            {connectionEvents.map((evt) => (
              <div
                key={evt.id}
                className="card-low"
                style={{ display: 'flex', flexDirection: 'column', gap: 4 }}
              >
                <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8 }}>
                  <strong>{evt.deviceName}</strong>
                  <span
                    style={{
                      fontSize: 12,
                      color: 'var(--md-sys-color-on-surface-variant)',
                    }}
                  >
                    {new Date(evt.timestamp).toLocaleTimeString()}
                  </span>
                </div>
                <div style={{ fontSize: 13, color: 'var(--md-sys-color-on-surface-variant)' }}>
                  {evt.detail}
                </div>
              </div>
            ))}
          </div>
        </section>
      </div>
    </div>
  );
};
