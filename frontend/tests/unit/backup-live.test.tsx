// The daily cloud copy on screen as it changes (plan 104, PRD FR-20.3, FR-20.6), in the Urdu and the
// English app, against a fake backend whose events the test sends: a `backup_state_changed` event turns
// red into green with no reload and the bell asks again; a catch-up says why a save waits, and says so
// when it could not make the copy; the backup screen shows a waiting copy with its tries, why, and "try
// again" (a damaged file has no button), and warns when two copies are kept for a day or the
// computer's clock is behind; the old-backup line says why it is stuck.

import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as backupApi from '../../src/features/backup/api';
import * as dashboardApi from '../../src/features/dashboard/api';
import { wordsOfItem } from '../../src/features/dashboard/attention';
import { destinationOfKind } from '../../src/features/dashboard/destinations';
import { LANGUAGES } from '../../src/i18n';
import { LIST_ALL, STATUS_AFTER, fakeBackup } from '../helpers/backup';
import { fakeDashboard } from '../helpers/dashboard';
import {
  healthyBackend,
  leaveAppWindow,
  renderApp,
  resetClientState,
  sessionUser,
  signedIn,
} from '../helpers/app';
import { message, visible } from '../helpers/render';

const events = vi.hoisted(() => new Map<string, Set<(payload: unknown) => void>>());

vi.mock('../../src/shared/api/events', () => ({
  emitEvent: () => Promise.resolve(),
  listenEvent: (name: string, handler: (payload: unknown) => void) => {
    const heard = events.get(name) ?? new Set();
    heard.add(handler);
    events.set(name, heard);
    return Promise.resolve(() => {
      heard.delete(handler);
    });
  },
}));
vi.mock('../../src/app/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/backup/api');
vi.mock('../../src/features/dashboard/api');

/** The backend sends an event to every listener of it. */
function send(name: string, payload: unknown): void {
  act(() => {
    for (const handler of events.get(name) ?? []) handler(payload);
  });
}

const FAILED = {
  ...STATUS_AFTER,
  cloud_level: 'red',
  cloud_state: 'failed',
  cloud_failure: { code: 'ERR_BACKUP_CLOUD_FAILED', reason: 'refused' },
} as const;

const WAITING_ROW = {
  kind: 'cloud',
  name: 'mandi-20261010T160000000Z_20261010.mbk',
  created_at: '2026-10-10T16:00:00.000Z',
  size_bytes: 3_400_000,
  encrypted: true,
  status: 'waiting',
  shop_day: '2026-10-10',
  shop: 'this',
  attempts: 3,
  last_reason: 'offline',
  last_code: 'ERR_BACKUP_CLOUD_FAILED',
} as const;

beforeEach(() => {
  vi.resetAllMocks();
  healthyBackend();
  events.clear();
});

afterEach(() => {
  leaveAppWindow();
});

describe.each(LANGUAGES)('the daily cloud copy as it changes (%s)', (language) => {
  const m = (id: string, vars: Record<string, string | number> = {}) => message(language, id, vars);
  const bar = () => document.querySelector<HTMLElement>('footer [data-cloud-state]');
  const catchUp = () => document.querySelector<HTMLElement>('[data-catch-up]');

  beforeEach(() => {
    resetClientState(language);
    signedIn(sessionUser({ language }));
    fakeDashboard();
  });

  it('an event turns red into green with no reload, and the bell asks again', async () => {
    fakeBackup({ status: FAILED });
    await renderApp('/');
    await waitFor(() => {
      expect(bar()).toHaveAttribute('data-cloud-tone', 'bad');
    });
    expect(visible(bar()?.textContent)).toContain(m('backup-problem-refused'));
    const statusReads = vi.mocked(backupApi.backupStatus).mock.calls.length;
    const bellReads = vi.mocked(dashboardApi.assistAttention).mock.calls.length;

    // The upload is confirmed: the backend sends the new state.
    send('backup_state_changed', STATUS_AFTER);

    await waitFor(() => {
      expect(bar()).toHaveAttribute('data-cloud-tone', 'good');
    });
    expect(bar()?.className).toContain('text-money-in');
    expect(visible(bar()?.textContent)).toContain('10-10-2026');
    // The state came with the event: it was not asked for again; the bell was.
    expect(vi.mocked(backupApi.backupStatus).mock.calls).toHaveLength(statusReads);
    await waitFor(() => {
      expect(vi.mocked(dashboardApi.assistAttention).mock.calls.length).toBeGreaterThan(bellReads);
    });
  });

  it('says why a save waits while the previous day’s copy is made, and when it could not be made', async () => {
    fakeBackup();
    await renderApp('/');
    await waitFor(() => {
      expect(events.get('backup-catch-up')?.size).toBe(1);
    });
    expect(catchUp()).toBeNull();
    send('backup-catch-up', { phase: 'running' });
    expect(catchUp()).toHaveAttribute('role', 'status');
    expect(visible(catchUp()?.textContent)).toContain(m('backup-catch-up'));
    if (language === 'ur') {
      expect(visible(catchUp()?.textContent)).toContain('پچھلے دن کا بیک اپ بن رہا ہے');
    }
    send('backup-catch-up', { phase: 'done' });
    expect(catchUp()).toBeNull();
    send('backup-catch-up', { phase: 'running' });
    send('backup-catch-up', { phase: 'failed' });
    expect(catchUp()).toBeNull();
    expect(
      await screen.findByText((text) => visible(text) === m('backup-catch-up-failed')),
    ).toBeInTheDocument();
  });

  it('shows the notice for a catch-up that began before the screen listened', async () => {
    fakeBackup({ status: { catch_up_running: true } });
    await renderApp('/');
    await waitFor(() => {
      expect(catchUp()).not.toBeNull();
    });
    // The backend says it ended: the notice goes, whatever the older state said.
    send('backup-catch-up', { phase: 'done' });
    expect(catchUp()).toBeNull();
  });

  it('shows a waiting copy with its day, tries and why, and tries again on a press', async () => {
    fakeBackup({ rows: [WAITING_ROW, ...LIST_ALL.rows] });
    await renderApp('/backup');
    const user = userEvent.setup();
    const cell = (column: string) =>
      document.querySelector<HTMLElement>(
        `.ag-row[row-id="cloud:${WAITING_ROW.name}"] [col-id="${column}"]`,
      );
    await waitFor(() => {
      expect(visible(cell('day')?.textContent)).toBe('10-10-2026');
    });
    expect(visible(cell('status')?.textContent)).toBe(m('backup-status-waiting'));
    expect(visible(cell('waiting')?.textContent)).toContain(
      `${m('backup-waiting-tries', { count: 3 })} · ${m('backup-problem-offline')}`,
    );
    const retry = within(cell('waiting') ?? document.body).getByRole('button', {
      name: (name) => visible(name) === m('backup-retry'),
    });
    await user.click(retry);
    await waitFor(() => {
      expect(backupApi.backupRetryNow).toHaveBeenCalledTimes(1);
    });
    // Only the waiting copy has the button.
    expect(
      screen.getAllByRole('button', { name: (name) => visible(name) === m('backup-retry') }),
    ).toHaveLength(1);
    // A restore was not started by the press.
    expect(backupApi.backupRestorePreview).not.toHaveBeenCalled();
  });

  it('a damaged waiting file says it is skipped and has no “try again”', async () => {
    fakeBackup({
      rows: [
        { ...WAITING_ROW, last_reason: null, last_code: 'ERR_BACKUP_CHECK_FAILED' },
        ...LIST_ALL.rows,
      ],
    });
    await renderApp('/backup');
    await waitFor(() => {
      expect(
        visible(
          document.querySelector(`.ag-row[row-id="cloud:${WAITING_ROW.name}"] [col-id="waiting"]`)
            ?.textContent,
        ),
      ).toBe(m('backup-waiting-damaged'));
    });
    expect(
      screen.queryByRole('button', { name: (name) => visible(name) === m('backup-retry') }),
    ).toBeNull();
  });

  it('warns that the computer’s clock is behind, on every screen and on the backup screen', async () => {
    fakeBackup();
    await renderApp('/backup');
    const line = () => document.querySelector<HTMLElement>('footer [data-clock-behind]');
    await waitFor(() => {
      expect(events.get('backup_state_changed')?.size).toBe(1);
    });
    expect(line()).toBeNull();
    send('backup_state_changed', { ...STATUS_AFTER, clock_behind: true });
    await waitFor(() => {
      expect(visible(line()?.textContent)).toBe(m('backup-clock-behind-short'));
    });
    expect(visible(document.body.textContent)).toContain(m('backup-clock-behind'));
    send('backup_state_changed', STATUS_AFTER);
    await waitFor(() => {
      expect(line()).toBeNull();
    });
    expect(visible(document.body.textContent)).not.toContain(m('backup-clock-behind'));
  });

  it('warns when two copies are kept for a day', async () => {
    fakeBackup({ status: { cloud_conflict_days: ['2026-10-09'] } });
    await renderApp('/backup');
    const words = m('backup-state-conflict', { days: '09-10-2026' });
    await waitFor(() => {
      expect(visible(document.body.textContent)).toContain(words);
    });
  });

  it('says why the cloud backup is stuck on the old-backup line', () => {
    const item = {
      kind: 'backup_old',
      count: 1,
      amount_paisa: null,
      qty: null,
      days: 2,
      first: null,
    } as const;
    const say = (id: string) => m(id);
    expect(wordsOfItem({ ...item, problem: 'offline' }, () => '', say)).toEqual({
      id: 'attention-backup-problem',
      vars: { problem: m('backup-problem-offline') },
    });
    expect(wordsOfItem({ ...item, problem: 'ERR_KEYSTORE_DENIED' }, () => '', say).vars).toEqual({
      problem: m('backup-problem-keychain'),
    });
    expect(wordsOfItem(item, () => '', say).id).toBe('attention-backup-old');
  });

  it('the monthly restore test reminder is in the bell and opens the backup screen (NFR-BAK-11)', () => {
    const item = {
      kind: 'restore_test_due',
      count: 1,
      amount_paisa: null,
      qty: null,
      days: null,
      first: null,
    } as const;
    expect(wordsOfItem(item, () => '').id).toBe('attention-restore-test-due');
    expect(m('attention-restore-test-due')).not.toBe('attention-restore-test-due');
    expect(destinationOfKind(item.kind)).toEqual({ kind: 'backup' });
  });
});
