// The cloud backup in the status bar (plans 18 and 104, PRD FR-5.5, FR-20.3, FR-20.6, FR-20.7,
// NFR-BAK-10), in the Urdu and in the English app, against a fake backend: green with the day the cloud
// copy is fresh up to and the time of its upload ("28-11-2026 تک ✓ (رات 1:08)"), amber while a copy
// waits or new entries are not backed up, red with the reason when it failed or is old or a copy failed
// its check, grey when the cloud copy is off, the state when it cannot be read, a click that opens the
// backup screen. The state, day, time and reason are the backend's; colour always has an icon and words
// with it (NFR-USE-12). The live updates are in backup-live.test.tsx; the overlay while the copy at exit
// runs is in backup-exit-overlay.test.tsx.

import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as backupApi from '../../src/features/backup/api';
import { statusBarWords } from '../../src/features/backup/components/BackupStatusItem';
import {
  STATUS_POLL_MS,
  STATUS_POLL_RUNNING_MS,
  statusPollMs,
} from '../../src/features/backup/hooks';
import { LANGUAGES } from '../../src/i18n';
import { STATUS_AFTER, STATUS_NEW, fakeBackup, refused } from '../helpers/backup';
import {
  healthyBackend,
  leaveAppWindow,
  renderApp,
  resetClientState,
  sessionUser,
  signedIn,
} from '../helpers/app';
import { message, visible } from '../helpers/render';

vi.mock('../../src/app/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/backup/api');

/** The lead's own example (plan 104): uploaded at 20:08 UTC on 28-11, which is 01:08 in Pakistan. */
const NIGHT = {
  ...STATUS_AFTER,
  cloud_fresh_day: '2026-11-28',
  last_cloud_at: '2026-11-28T20:08:00.000Z',
};
const OFFLINE = { code: 'ERR_BACKUP_CLOUD_FAILED', reason: 'offline' } as const;

beforeEach(() => {
  vi.resetAllMocks();
  healthyBackend();
});

afterEach(() => {
  leaveAppWindow();
});

/** The words of the status bar, without the number markup. */
const bar = () => visible(document.querySelector('footer')?.textContent);

describe('which words the status bar shows', () => {
  it('green when uploaded, up to the day, with the time of the upload', () => {
    expect(statusBarWords(NIGHT)).toEqual({
      tone: 'good',
      messageId: 'backup-bar-cloud',
      words: {
        tone: 'good',
        messageId: 'backup-cloud-fresh',
        day: '28-11-2026',
        time: { clock: '1:08', part: 'night', meridian: 'am' },
        problemId: null,
      },
    });
  });

  it('amber while a copy waits or new entries are not backed up, red when it failed or is old', () => {
    const shown = (status: typeof STATUS_AFTER) => {
      const { tone, words } = statusBarWords(status);
      return [tone, words?.messageId, words?.problemId];
    };
    expect(shown({ ...NIGHT, cloud_state: 'waiting', cloud_failure: OFFLINE })).toEqual([
      'warn',
      'backup-cloud-waiting',
      'backup-problem-offline',
    ]);
    expect(shown({ ...NIGHT, cloud_state: 'new_entries' })).toEqual([
      'warn',
      'backup-cloud-new-entries',
      null,
    ]);
    // While a copy is being sent it is calm, whatever failed before (plan 111 I3).
    expect(shown({ ...NIGHT, cloud_state: 'uploading', cloud_failure: OFFLINE })).toEqual([
      'quiet',
      'backup-cloud-uploading',
      null,
    ]);
    expect(
      shown({
        ...NIGHT,
        cloud_state: 'failed',
        cloud_failure: { code: 'ERR_KEYSTORE_DENIED', reason: null },
      }),
    ).toEqual(['bad', 'backup-cloud-failed', 'backup-problem-keychain']);
    expect(shown({ ...NIGHT, cloud_state: 'old' })).toEqual(['bad', 'backup-cloud-old', null]);
    expect(shown(STATUS_NEW)).toEqual(['bad', 'backup-cloud-never', null]);
  });

  it('grey and today’s own line when the cloud copy is off', () => {
    expect(statusBarWords({ ...STATUS_NEW, cloud_state: 'off', cloud_level: 'off' })).toEqual({
      tone: 'quiet',
      messageId: 'layout-status-backup-none',
      words: null,
    });
  });

  it('a copy that failed its check is the loudest thing, even when the cloud copy is fresh', () => {
    const failed = {
      kind: 'local' as const,
      code: 'ERR_BACKUP_CHECK_FAILED' as const,
      at: '2026-10-10T09:02:00.000Z',
      check_failed: true,
      file: 'x',
      reason: null,
    };
    expect(statusBarWords({ ...STATUS_AFTER, errors: [failed] })).toEqual({
      tone: 'bad',
      messageId: 'backup-bar-check-failed',
      words: null,
    });
    // A problem that is not a failed check does not change the colour.
    expect(
      statusBarWords({ ...STATUS_AFTER, errors: [{ ...failed, check_failed: false }] }).tone,
    ).toBe('good');
  });
});

describe('how often the state is read', () => {
  it('about once a minute, and every two seconds while a copy or a restore runs', () => {
    expect(statusPollMs(undefined)).toBe(STATUS_POLL_MS);
    expect(statusPollMs(STATUS_AFTER)).toBe(STATUS_POLL_MS);
    expect(statusPollMs({ ...STATUS_AFTER, running: true })).toBe(STATUS_POLL_RUNNING_MS);
    expect(STATUS_POLL_MS).toBe(60_000);
    expect(STATUS_POLL_RUNNING_MS).toBe(2_000);
  });
});

describe.each(LANGUAGES)('the status bar item (%s)', (language) => {
  beforeEach(() => {
    resetClientState(language);
    signedIn(sessionUser({ language }));
  });

  const m = (id: string, vars: Record<string, string> = {}) => message(language, id, vars);
  const item = () => document.querySelector<HTMLElement>('footer [data-cloud-state]');
  const words = () => visible(item()?.textContent);

  it('says the day it is fresh up to and the time of the upload, in green with an icon', async () => {
    fakeBackup({ status: NIGHT });
    await renderApp('/');
    const expected =
      language === 'ur'
        ? 'کلاؤڈ بیک اپ: 28-11-2026 تک ✓ (رات 1:08)'
        : 'Cloud backup: up to 28-11-2026 ✓ (1:08 am)';
    await waitFor(() => {
      expect(words()).toBe(expected);
    });
    expect(item()).toHaveAttribute('data-cloud-state', 'uploaded');
    expect(item()?.className).toContain('text-money-in');
    expect(item()?.querySelector('svg')).not.toBeNull();
  });

  it('is amber with why while the upload waits for the internet', async () => {
    fakeBackup({ status: { ...NIGHT, cloud_state: 'waiting', cloud_failure: OFFLINE } });
    await renderApp('/');
    await waitFor(() => {
      expect(words()).toContain(m('backup-cloud-waiting'));
    });
    expect(words()).toContain(m('backup-problem-offline'));
    expect(item()?.className).toContain('text-warn');
  });

  it('says it is uploading while a copy is sent, with no warning colour', async () => {
    fakeBackup({ status: { ...NIGHT, cloud_state: 'uploading', running: true } });
    await renderApp('/');
    await waitFor(() => {
      expect(words()).toContain(m('backup-cloud-uploading'));
    });
    expect(item()).toHaveAttribute('data-cloud-state', 'uploading');
    expect(item()).toHaveAttribute('data-cloud-tone', 'quiet');
    expect(item()?.className).not.toContain('text-warn');
  });

  it('is red with why when the upload failed', async () => {
    fakeBackup({
      status: {
        ...NIGHT,
        cloud_level: 'red',
        cloud_state: 'failed',
        cloud_failure: { code: 'ERR_DISK_FULL', reason: null },
      },
    });
    await renderApp('/');
    await waitFor(() => {
      expect(words()).toContain(m('backup-problem-disk-full'));
    });
    expect(words()).toContain(m('backup-cloud-failed'));
    expect(item()?.className).toContain('text-due');
  });

  it('says so when no cloud copy was ever made, and when the cloud copy is off', async () => {
    fakeBackup({ status: STATUS_NEW });
    const view = await renderApp('/');
    await waitFor(() => {
      expect(words()).toContain(m('backup-cloud-never'));
    });
    view.unmount();
    fakeBackup({
      status: { ...STATUS_NEW, cloud_state: 'off', cloud_level: 'off', cloud_enabled: false },
    });
    await renderApp('/');
    await waitFor(() => {
      expect(bar()).toContain(m('layout-status-backup-none'));
    });
  });

  it('a state that cannot be read is written as unknown, not as good', async () => {
    fakeBackup();
    vi.mocked(backupApi.backupStatus).mockRejectedValue(refused({ code: 'ERR_INTERNAL' }));
    await renderApp('/');
    await waitFor(() => {
      expect(bar()).toContain(message(language, 'backup-bar-unknown'));
    });
  });

  it('a click opens the backup screen', async () => {
    fakeBackup();
    const { router } = await renderApp('/');
    const footer = await screen.findByRole('contentinfo');
    await waitFor(() => {
      expect(footer.querySelector('[data-cloud-state="uploaded"]')).not.toBeNull();
    });
    const button = footer.querySelector<HTMLElement>('[data-cloud-state]');
    if (button === null) throw new Error('no backup item');
    await userEvent.setup().click(button);
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/backup');
    });
  });
});
