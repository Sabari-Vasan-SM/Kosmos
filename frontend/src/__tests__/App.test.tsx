import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { App } from '../App';

describe('DevMesh Dashboard App', () => {
  beforeEach(() => {
    window.history.pushState({}, '', '/overview');
  });

  it('renders Overview with device summary and navigates across all 6 routes', async () => {
    render(<App />);

    expect(await screen.findByText('Mesh Overview')).toBeInTheDocument();
    expect(screen.getByText('Connected Devices')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('link', { name: 'Devices' }));
    expect(await screen.findByText('Linux-BuildBox-01')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('link', { name: 'Agents' }));
    expect(await screen.findByText('Agent Hub')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('link', { name: 'Workspaces' }));
    expect(await screen.findByRole('heading', { name: 'Workspaces', level: 2 })).toBeInTheDocument();

    fireEvent.click(screen.getByRole('link', { name: 'Activity' }));
    expect(await screen.findByText('Activity & Audit Log')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('link', { name: 'Settings' }));
    expect(await screen.findByText('Local Device Identity')).toBeInTheDocument();
  });

  it('opens Device Detail and supports revoking a remote device', async () => {
    render(<App />);

    fireEvent.click(screen.getByRole('link', { name: 'Devices' }));
    const row = await screen.findByText('Linux-BuildBox-01');
    fireEvent.click(row);

    expect(await screen.findByText('OS & System Resources')).toBeInTheDocument();
    expect(screen.getByText('Cryptographic Identity')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Revoke Device' }));
    expect(screen.getByRole('alertdialog')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Confirm Revoke' }));

    await waitFor(() => {
      expect(screen.getByText('Revoked')).toBeInTheDocument();
    });
  });

  it('opens Pair Device modal and generates a 6-digit code with 180s countdown', async () => {
    render(<App />);

    fireEvent.click(screen.getByRole('button', { name: 'Pair Device' }));
    const codeBox = await screen.findByTestId('pairing-code');

    await waitFor(() => {
      expect(codeBox.textContent).toMatch(/^\d{6}$/);
    });

    const countdown = screen.getByTestId('pairing-countdown');
    expect(countdown.textContent).toMatch(/Expires in 180s|Expires in 17\ds/);
  });
});
