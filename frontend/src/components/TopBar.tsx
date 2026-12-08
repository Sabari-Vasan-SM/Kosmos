import React from 'react';
import { useMesh } from '../stores/meshStore';
import { Icon } from './Icon';

export const TopBar: React.FC<{ title: string }> = ({ title }) => {
  const { backendMode, themeMode, toggleTheme, openPairModal, refreshAll } = useMesh();

  return (
    <header className="top-bar">
      <div className="top-bar-left">
        <h1 className="top-bar-title">{title}</h1>
        <span
          className={backendMode === 'live' ? 'badge badge-success' : 'badge badge-neutral'}
          title={
            backendMode === 'live'
              ? 'Connected to DevMesh Control Plane'
              : 'Control Plane unreachable — using local offline demo state'
          }
        >
          <span className="dot" />
          {backendMode === 'live' ? 'Control Plane Live' : 'Offline / Demo Mode'}
        </span>
      </div>

      <div className="top-bar-actions">
        <button
          type="button"
          className="btn-icon"
          onClick={() => void refreshAll()}
          aria-label="Refresh mesh state"
          title="Refresh"
        >
          <Icon name="refresh" size={16} />
        </button>
        <button
          type="button"
          className="btn-icon"
          onClick={toggleTheme}
          aria-label="Toggle color theme"
          title={`Switch to ${themeMode === 'dark' ? 'light' : 'dark'} mode`}
        >
          <Icon name={themeMode === 'dark' ? 'sun' : 'moon'} size={16} />
        </button>
        <button type="button" className="btn btn-primary" onClick={openPairModal}>
          <Icon name="plus" size={16} />
          Pair Device
        </button>
      </div>
    </header>
  );
};
