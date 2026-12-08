import React, { useState } from 'react';
import { Icon } from '../../components/Icon';
import { useMesh } from '../../stores/meshStore';

export const SettingsPage: React.FC = () => {
  const {
    localIdentity,
    controlPlaneUrl,
    backendMode,
    themeMode,
    setControlPlaneUrl,
    toggleTheme,
    openPairModal,
  } = useMesh();

  const [urlInput, setUrlInput] = useState(controlPlaneUrl);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [isSaving, setIsSaving] = useState(false);

  const handleSaveUrl = async (e: React.FormEvent) => {
    e.preventDefault();
    setIsSaving(true);
    setStatusMessage(null);
    try {
      const ok = await setControlPlaneUrl(urlInput);
      setStatusMessage(
        ok
          ? 'Connected to Control Plane successfully.'
          : 'Saved URL. Control Plane is currently unreachable; using offline demo fallback.',
      );
    } finally {
      setIsSaving(false);
    }
  };

  return (
    <div>
      <div className="page-header">
        <div>
          <h2 className="page-title">Settings</h2>
          <p className="page-subtitle">
            Local cryptographic identity, Control Plane endpoint, and appearance preferences.
          </p>
        </div>
      </div>

      <div className="grid-2">
        <section className="card">
          <div className="card-header">
            <h3 className="card-title">Local Device Identity</h3>
            <span className="badge badge-success">
              <Icon name="shield" size={12} />
              OS Keychain Protected
            </span>
          </div>

          {localIdentity ? (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <div>
                <div style={{ fontSize: 12, color: 'var(--md-sys-color-on-surface-variant)' }}>
                  Device Name
                </div>
                <div style={{ fontWeight: 600 }}>{localIdentity.deviceName}</div>
              </div>
              <div>
                <div style={{ fontSize: 12, color: 'var(--md-sys-color-on-surface-variant)' }}>
                  Device ID (UUIDv7)
                </div>
                <div className="mono">{localIdentity.deviceId}</div>
              </div>
              <div>
                <div style={{ fontSize: 12, color: 'var(--md-sys-color-on-surface-variant)' }}>
                  Ed25519 Key Fingerprint (SHA-256)
                </div>
                <div className="mono" style={{ wordBreak: 'break-all' }}>
                  {localIdentity.keyFingerprint}
                </div>
              </div>
              <div>
                <div style={{ fontSize: 12, color: 'var(--md-sys-color-on-surface-variant)' }}>
                  Platform
                </div>
                <div>
                  {localIdentity.os} ({localIdentity.arch})
                </div>
              </div>
            </div>
          ) : (
            <p className="page-subtitle">Loading local device identity…</p>
          )}

          <div style={{ marginTop: 16 }}>
            <button type="button" className="btn btn-outlined" onClick={openPairModal}>
              Open Pairing Wizard
            </button>
          </div>
        </section>

        <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
          <section className="card">
            <div className="card-header">
              <h3 className="card-title">Control Plane Connection</h3>
              <span
                className={backendMode === 'live' ? 'badge badge-success' : 'badge badge-neutral'}
              >
                {backendMode === 'live' ? 'Connected' : 'Offline Fallback'}
              </span>
            </div>

            <form onSubmit={(e) => void handleSaveUrl(e)}>
              <label style={{ display: 'flex', flexDirection: 'column', gap: 6, fontSize: 13 }}>
                <span>Control Plane Base URL</span>
                <input
                  type="url"
                  className="input mono"
                  value={urlInput}
                  onChange={(e) => setUrlInput(e.target.value)}
                  placeholder="http://127.0.0.1:8000"
                  required
                />
              </label>

              {statusMessage && (
                <p
                  style={{
                    marginTop: 10,
                    marginBottom: 0,
                    fontSize: 12,
                    color: 'var(--md-sys-color-on-surface-variant)',
                  }}
                >
                  {statusMessage}
                </p>
              )}

              <div style={{ marginTop: 14 }}>
                <button type="submit" className="btn btn-primary" disabled={isSaving}>
                  {isSaving ? 'Testing...' : 'Save & Test Connection'}
                </button>
              </div>
            </form>
          </section>

          <section className="card">
            <div className="card-header">
              <h3 className="card-title">Appearance</h3>
            </div>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <div>
                <div style={{ fontWeight: 500 }}>Material Design 3 Theme</div>
                <div style={{ fontSize: 12, color: 'var(--md-sys-color-on-surface-variant)' }}>
                  Current: {themeMode === 'dark' ? 'Dark (Default)' : 'Light'}
                </div>
              </div>
              <button type="button" className="btn btn-outlined" onClick={toggleTheme}>
                Switch to {themeMode === 'dark' ? 'Light' : 'Dark'}
              </button>
            </div>
          </section>
        </div>
      </div>
    </div>
  );
};
