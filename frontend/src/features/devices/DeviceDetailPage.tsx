import React, { useState } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import { Icon } from '../../components/Icon';
import { DeviceStatusBadge, TransportBadge } from '../../components/StatusBadge';
import { useMesh } from '../../stores/meshStore';

export const DeviceDetailPage: React.FC = () => {
  const { deviceId } = useParams<{ deviceId: string }>();
  const navigate = useNavigate();
  const { devices, revokeDevice } = useMesh();

  const [confirmRevoke, setConfirmRevoke] = useState(false);
  const [isRevoking, setIsRevoking] = useState(false);
  const [copied, setCopied] = useState(false);

  const device = devices.find((d) => d.deviceId === deviceId);

  if (!device) {
    return (
      <div className="card">
        <h2 className="page-title">Device Not Found</h2>
        <p className="page-subtitle">No paired device matches ID {deviceId}.</p>
        <button
          type="button"
          className="btn btn-outlined"
          style={{ marginTop: 16 }}
          onClick={() => navigate('/devices')}
        >
          Back to Devices
        </button>
      </div>
    );
  }

  const memPct =
    device.telemetry.memoryTotalGb > 0
      ? Math.round((device.telemetry.memoryUsedGb / device.telemetry.memoryTotalGb) * 100)
      : 0;
  const diskPct =
    device.telemetry.diskTotalGb > 0
      ? Math.round((device.telemetry.diskUsedGb / device.telemetry.diskTotalGb) * 100)
      : 0;

  const handleCopyFingerprint = async () => {
    try {
      await navigator.clipboard?.writeText(device.keyFingerprint);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      setCopied(false);
    }
  };

  const handleRevoke = async () => {
    setIsRevoking(true);
    try {
      await revokeDevice(device.deviceId);
      setConfirmRevoke(false);
    } finally {
      setIsRevoking(false);
    }
  };

  return (
    <div>
      <div style={{ marginBottom: 16 }}>
        <button
          type="button"
          className="btn btn-outlined"
          onClick={() => navigate('/devices')}
        >
          <Icon name="back" size={16} />
          Devices
        </button>
      </div>

      <div className="page-header">
        <div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 12, flexWrap: 'wrap' }}>
            <h2 className="page-title">{device.name}</h2>
            <DeviceStatusBadge status={device.status} />
            <TransportBadge
              transport={device.transport}
              rttMs={device.telemetry.rttMs}
            />
          </div>
          <p className="page-subtitle mono">{device.deviceId}</p>
        </div>

        {device.status !== 'revoked' && !device.isLocal && (
          <button
            type="button"
            className="btn btn-danger"
            onClick={() => setConfirmRevoke(true)}
          >
            Revoke Device
          </button>
        )}
      </div>

      {confirmRevoke && (
        <div
          className="card"
          role="alertdialog"
          aria-label="Confirm device revocation"
          style={{
            marginBottom: 16,
            borderColor: 'var(--md-sys-color-error)',
            backgroundColor: 'var(--md-sys-color-error-container)',
          }}
        >
          <div style={{ fontWeight: 600, color: 'var(--md-sys-color-error)', marginBottom: 6 }}>
            Permanently revoke {device.name}?
          </div>
          <p style={{ margin: '0 0 12px', fontSize: 13 }}>
            This immediately terminates its WebSocket session, invalidates refresh tokens, and
            blocks its Ed25519 key across all mesh peers.
          </p>
          <div style={{ display: 'flex', gap: 8 }}>
            <button
              type="button"
              className="btn btn-danger"
              disabled={isRevoking}
              onClick={() => void handleRevoke()}
            >
              {isRevoking ? 'Revoking...' : 'Confirm Revoke'}
            </button>
            <button
              type="button"
              className="btn btn-outlined"
              onClick={() => setConfirmRevoke(false)}
            >
              Cancel
            </button>
          </div>
        </div>
      )}

      <div className="detail-grid">
        <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
          <section className="card">
            <div className="card-header">
              <h3 className="card-title">OS & System Resources</h3>
              <span style={{ fontSize: 12, color: 'var(--md-sys-color-on-surface-variant)' }}>
                {device.os} {device.osVersion} ({device.arch})
              </span>
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
              <div>
                <div style={{ display: 'flex', justifyContent: 'space-between', marginBottom: 4 }}>
                  <span>CPU Utilization</span>
                  <span className="mono">{device.telemetry.cpuPercent}%</span>
                </div>
                <div className="meter-track">
                  <div className="meter-fill" style={{ width: `${device.telemetry.cpuPercent}%` }} />
                </div>
              </div>

              <div>
                <div style={{ display: 'flex', justifyContent: 'space-between', marginBottom: 4 }}>
                  <span>Memory</span>
                  <span className="mono">
                    {device.telemetry.memoryUsedGb.toFixed(1)} / {device.telemetry.memoryTotalGb} GB (
                    {memPct}%)
                  </span>
                </div>
                <div className="meter-track">
                  <div className="meter-fill" style={{ width: `${memPct}%` }} />
                </div>
              </div>

              <div>
                <div style={{ display: 'flex', justifyContent: 'space-between', marginBottom: 4 }}>
                  <span>Disk Storage</span>
                  <span className="mono">
                    {device.telemetry.diskUsedGb} / {device.telemetry.diskTotalGb} GB ({diskPct}%)
                  </span>
                </div>
                <div className="meter-track">
                  <div className="meter-fill" style={{ width: `${diskPct}%` }} />
                </div>
              </div>
            </div>
          </section>

          <section className="card">
            <div className="card-header">
              <h3 className="card-title">Cryptographic Identity</h3>
              <span className="badge badge-success">
                <Icon name="shield" size={12} />
                Ed25519 Verified
              </span>
            </div>
            <div style={{ fontSize: 12, color: 'var(--md-sys-color-on-surface-variant)', marginBottom: 6 }}>
              SHA-256 Key Fingerprint
            </div>
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                gap: 8,
                padding: 10,
                borderRadius: 8,
                backgroundColor: 'var(--md-sys-color-surface-container-lowest)',
                border: '1px solid var(--md-sys-color-outline-variant)',
              }}
            >
              <code className="mono" style={{ wordBreak: 'break-all' }}>
                {device.keyFingerprint}
              </code>
              <button
                type="button"
                className="btn btn-outlined"
                onClick={() => void handleCopyFingerprint()}
              >
                <Icon name="copy" size={14} />
                {copied ? 'Copied' : 'Copy'}
              </button>
            </div>
          </section>
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
          <section className="card">
            <div className="card-header">
              <h3 className="card-title">Connection & Agent</h3>
            </div>
            <dl style={{ margin: 0, display: 'grid', gridTemplateColumns: '1fr auto', rowGap: 10 }}>
              <dt style={{ color: 'var(--md-sys-color-on-surface-variant)' }}>Agent Version</dt>
              <dd style={{ margin: 0 }} className="mono">
                v{device.agentVersion}
              </dd>

              <dt style={{ color: 'var(--md-sys-color-on-surface-variant)' }}>E2EE Cipher</dt>
              <dd style={{ margin: 0 }} className="mono">
                Noise_XX / ChaCha20
              </dd>

              <dt style={{ color: 'var(--md-sys-color-on-surface-variant)' }}>Last Heartbeat</dt>
              <dd style={{ margin: 0 }}>{new Date(device.lastSeenAt).toLocaleString()}</dd>
            </dl>
          </section>

          <section className="card">
            <div className="card-header">
              <h3 className="card-title">Default Permissions</h3>
            </div>
            <ul
              style={{
                margin: 0,
                paddingLeft: 18,
                color: 'var(--md-sys-color-on-surface-variant)',
                fontSize: 13,
                display: 'flex',
                flexDirection: 'column',
                gap: 6,
              }}
            >
              <li>
                <code className="mono">device:read_telemetry</code> (Granted)
              </li>
              <li>
                <code className="mono">agent:read_sessions</code> (Phase 2)
              </li>
              <li>
                <code className="mono">command:execute</code> (Disabled by default)
              </li>
            </ul>
          </section>
        </div>
      </div>
    </div>
  );
};
