import React, { useEffect, useState } from 'react';
import { Icon } from '../../components/Icon';
import { useMesh } from '../../stores/meshStore';
import { PairingSession } from '../../types/device';

export const PairDeviceModal: React.FC = () => {
  const { isPairModalOpen, closePairModal, initiatePairing, claimPairing } = useMesh();

  const [mode, setMode] = useState<'generate' | 'claim'>('generate');
  const [session, setSession] = useState<PairingSession | null>(null);
  const [secondsLeft, setSecondsLeft] = useState<number>(180);
  const [claimCode, setClaimCode] = useState('');
  const [claimName, setClaimName] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [successMsg, setSuccessMsg] = useState<string | null>(null);
  const [isBusy, setIsBusy] = useState(false);

  const generateCode = async () => {
    setIsBusy(true);
    setError(null);
    try {
      const next = await initiatePairing();
      setSession(next);
      setSecondsLeft(next.ttlSeconds || 180);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to initiate pairing');
    } finally {
      setIsBusy(false);
    }
  };

  useEffect(() => {
    if (isPairModalOpen && mode === 'generate' && !session) {
      void generateCode();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isPairModalOpen, mode]);

  useEffect(() => {
    if (!isPairModalOpen || !session || secondsLeft <= 0) return;
    const timer = setInterval(() => {
      setSecondsLeft((prev) => (prev > 0 ? prev - 1 : 0));
    }, 1000);
    return () => clearInterval(timer);
  }, [isPairModalOpen, session, secondsLeft]);

  if (!isPairModalOpen) return null;

  const handleClaim = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setSuccessMsg(null);
    setIsBusy(true);
    try {
      const device = await claimPairing(claimCode, claimName || 'New-Workstation');
      setSuccessMsg(`Paired ${device.name} (${device.deviceId.slice(0, 13)}…)`);
      setClaimCode('');
      setClaimName('');
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to claim pairing code');
    } finally {
      setIsBusy(false);
    }
  };

  const handleClose = () => {
    setSession(null);
    setError(null);
    setSuccessMsg(null);
    closePairModal();
  };

  return (
    <div className="modal-scrim" role="dialog" aria-modal="true" aria-label="Pair New Device">
      <div className="modal-card">
        <div className="card-header" style={{ marginBottom: 16 }}>
          <h2 className="card-title" style={{ fontSize: 18 }}>
            Pair New Device
          </h2>
          <button
            type="button"
            className="btn-icon"
            onClick={handleClose}
            aria-label="Close pairing modal"
          >
            <Icon name="close" size={16} />
          </button>
        </div>

        <div style={{ display: 'flex', gap: 8, marginBottom: 20 }}>
          <button
            type="button"
            className={`btn ${mode === 'generate' ? 'btn-primary' : 'btn-outlined'}`}
            style={{ flex: 1 }}
            onClick={() => {
              setMode('generate');
              setError(null);
              setSuccessMsg(null);
            }}
          >
            Generate Code
          </button>
          <button
            type="button"
            className={`btn ${mode === 'claim' ? 'btn-primary' : 'btn-outlined'}`}
            style={{ flex: 1 }}
            onClick={() => {
              setMode('claim');
              setError(null);
              setSuccessMsg(null);
            }}
          >
            Enter Code
          </button>
        </div>

        {mode === 'generate' ? (
          <div>
            <p style={{ margin: '0 0 14px', color: 'var(--md-sys-color-on-surface-variant)', fontSize: 13 }}>
              Enter this single-use 6-digit SPAKE2 pairing code on your new device, then verify the
              fingerprint matches.
            </p>

            <div className="pairing-code-box" data-testid="pairing-code">
              {session ? session.code : '------'}
            </div>

            <div
              style={{
                display: 'flex',
                justifyContent: 'space-between',
                alignItems: 'center',
                marginTop: 12,
                fontSize: 13,
              }}
            >
              <span style={{ color: 'var(--md-sys-color-on-surface-variant)' }}>
                SAS Fingerprint:{' '}
                <strong className="mono" style={{ color: 'var(--md-sys-color-on-surface)' }}>
                  {session?.sasFingerprint ?? '----'}
                </strong>
              </span>
              <span
                data-testid="pairing-countdown"
                className={secondsLeft > 30 ? 'badge badge-primary' : 'badge badge-warning'}
              >
                {secondsLeft > 0 ? `Expires in ${secondsLeft}s` : 'Expired'}
              </span>
            </div>

            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8, marginTop: 20 }}>
              <button
                type="button"
                className="btn btn-outlined"
                disabled={isBusy}
                onClick={() => void generateCode()}
              >
                Regenerate Code
              </button>
              <button type="button" className="btn btn-primary" onClick={handleClose}>
                Done
              </button>
            </div>
          </div>
        ) : (
          <form onSubmit={(e) => void handleClaim(e)}>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <label style={{ display: 'flex', flexDirection: 'column', gap: 6, fontSize: 13 }}>
                <span>6-Digit Pairing Code</span>
                <input
                  type="text"
                  className="input mono"
                  placeholder="e.g. 482910"
                  maxLength={6}
                  value={claimCode}
                  onChange={(e) => setClaimCode(e.target.value)}
                  required
                />
              </label>

              <label style={{ display: 'flex', flexDirection: 'column', gap: 6, fontSize: 13 }}>
                <span>Device Display Name</span>
                <input
                  type="text"
                  className="input"
                  placeholder="e.g. Studio-Linux-Box"
                  value={claimName}
                  onChange={(e) => setClaimName(e.target.value)}
                />
              </label>

              {error && (
                <div className="badge badge-error" style={{ padding: '6px 12px', borderRadius: 8 }}>
                  {error}
                </div>
              )}

              {successMsg && (
                <div
                  className="badge badge-success"
                  style={{ padding: '6px 12px', borderRadius: 8 }}
                >
                  {successMsg}
                </div>
              )}

              <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8, marginTop: 8 }}>
                <button type="button" className="btn btn-outlined" onClick={handleClose}>
                  Cancel
                </button>
                <button type="submit" className="btn btn-primary" disabled={isBusy}>
                  {isBusy ? 'Pairing...' : 'Verify & Pair'}
                </button>
              </div>
            </div>
          </form>
        )}
      </div>
    </div>
  );
};
