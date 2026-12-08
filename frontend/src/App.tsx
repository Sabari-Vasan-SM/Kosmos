import React from 'react';
import { BrowserRouter, Navigate, Route, Routes, useLocation } from 'react-router-dom';
import { NavigationRail } from './components/NavigationRail';
import { TopBar } from './components/TopBar';
import { DeviceDetailPage } from './features/devices/DeviceDetailPage';
import { DevicesPage } from './features/devices/DevicesPage';
import { PairDeviceModal } from './features/devices/PairDeviceModal';
import { OverviewPage } from './features/overview/OverviewPage';
import { PlaceholderPage } from './features/placeholders/PlaceholderPage';
import { SettingsPage } from './features/settings/SettingsPage';
import { MeshProvider } from './stores/meshStore';

const ROUTE_TITLES: Record<string, string> = {
  '/overview': 'Overview',
  '/devices': 'Devices',
  '/agents': 'Agents',
  '/workspaces': 'Workspaces',
  '/activity': 'Activity',
  '/settings': 'Settings',
};

const AppShell: React.FC = () => {
  const location = useLocation();
  const basePath = `/${location.pathname.split('/')[1] || 'overview'}`;
  const title = ROUTE_TITLES[basePath] ?? 'DevMesh';

  return (
    <div className="app-shell">
      <NavigationRail />
      <div className="app-main">
        <TopBar title={title} />
        <main className="app-content">
          <Routes>
            <Route path="/" element={<Navigate to="/overview" replace />} />
            <Route path="/overview" element={<OverviewPage />} />
            <Route path="/devices" element={<DevicesPage />} />
            <Route path="/devices/:deviceId" element={<DeviceDetailPage />} />
            <Route
              path="/agents"
              element={
                <PlaceholderPage
                  title="Agent Hub"
                  phase="Phase 2 — Agent Discovery"
                  description="Unified capability-based visibility across Claude Code, OpenAI Codex, Cursor, Gemini CLI, and custom CLI adapters."
                  highlights={[
                    'Auto-detect running AI coding agents across paired machines',
                    'Live normalized event streaming with streaming secret redaction',
                    'Capability-aware session controls and token/cost telemetry',
                  ]}
                />
              }
            />
            <Route
              path="/workspaces"
              element={
                <PlaceholderPage
                  title="Workspaces"
                  phase="Phase 3 & 5 — Remote Workspace & Shared Context"
                  description="Cross-device repository parity, git branch/commit status, and privacy-scoped Shared Context with Athena import."
                  highlights={[
                    'Track git branch, dirty state, and commit parity across devices',
                    'E2EE Shared Context scoped to local_only, workspace_devices, or explicit_peers',
                    'Pull-only Athena knowledge import with automatic secret scrubbing',
                  ]}
                />
              }
            />
            <Route
              path="/activity"
              element={
                <PlaceholderPage
                  title="Activity & Audit Log"
                  phase="Phase 3 — Remote Command Center"
                  description="Immutable, hash-chained audit timeline of remote commands, approvals, file transfers, and pairing events."
                  highlights={[
                    'Filterable timeline by device, workspace, actor, and event category',
                    'Cryptographic SHA-256 chain & Ed25519 signature verification badges',
                    'Tier 2 command approval history with 60s timeout enforcement',
                  ]}
                />
              }
            />
            <Route path="/settings" element={<SettingsPage />} />
          </Routes>
        </main>
      </div>
      <PairDeviceModal />
    </div>
  );
};

export const App: React.FC = () => {
  return (
    <MeshProvider>
      <BrowserRouter>
        <AppShell />
      </BrowserRouter>
    </MeshProvider>
  );
};

export default App;
