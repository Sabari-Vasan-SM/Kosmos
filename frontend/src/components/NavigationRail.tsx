import React from 'react';
import { NavLink } from 'react-router-dom';
import { useMesh } from '../stores/meshStore';
import { Icon, IconName } from './Icon';

interface NavItem {
  to: string;
  label: string;
  icon: IconName;
}

const NAV_ITEMS: NavItem[] = [
  { to: '/overview', label: 'Overview', icon: 'overview' },
  { to: '/devices', label: 'Devices', icon: 'devices' },
  { to: '/agents', label: 'Agents', icon: 'agents' },
  { to: '/workspaces', label: 'Workspaces', icon: 'workspaces' },
  { to: '/activity', label: 'Activity', icon: 'activity' },
  { to: '/settings', label: 'Settings', icon: 'settings' },
];

export const NavigationRail: React.FC = () => {
  const { localIdentity } = useMesh();

  return (
    <aside className="nav-rail" aria-label="Main navigation">
      <div className="nav-brand">
        <div className="nav-brand-mark">D</div>
        <div className="nav-brand-text">
          <div className="nav-brand-title">DevMesh</div>
          <div className="nav-brand-sub">Project Kosmos</div>
        </div>
      </div>

      <nav className="nav-list">
        {NAV_ITEMS.map((item) => (
          <NavLink
            key={item.to}
            to={item.to}
            className={({ isActive }) => `nav-item${isActive ? ' active' : ''}`}
          >
            <Icon name={item.icon} size={18} />
            <span className="nav-item-label">{item.label}</span>
          </NavLink>
        ))}
      </nav>

      {localIdentity && (
        <div className="nav-footer">
          <div style={{ fontWeight: 600, color: 'var(--md-sys-color-on-surface)' }}>
            {localIdentity.deviceName}
          </div>
          <div className="mono" style={{ marginTop: 2 }}>
            {localIdentity.deviceId.slice(0, 13)}…
          </div>
        </div>
      )}
    </aside>
  );
};
