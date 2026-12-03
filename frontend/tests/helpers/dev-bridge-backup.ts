// A stand-in for the Tauri bridge for the development page /dev/backup only (plan 18). In a plain
// browser tab there is no backend, so the backup screen cannot be looked at. This answers the ten
// backup commands with the backend's own fixtures (backup-real.ts), so the screen can be opened in a
// browser and photographed in both languages. It answers nothing else: any other command is refused
// with ERR_NOT_IMPLEMENTED. Never part of a build: only the development route imports it.
//
// Flags in the hash, for example `#/dev/backup?old&many`:
//   new     no key and no copy yet        old     the last cloud copy is over a day old
//   key     a key made but not confirmed  cloud   the cloud copy is on with its keys stored
//   empty   no copies at all              many    120 copies (page by page)
//   bad     one copy failed its check     down    the cloud could not be reached
//   lost    the restore would lose records
//   (see the key again: a password `wrong` is refused as a wrong password, a sign `bad` as a wrong sign,
//   anything else shows the backend's stand-in key)
//   big     a shop with thousands of records (the counts of the restore dialog carry the thousands sign)

import type { BackupList } from '../../src/bindings/BackupList';
import type { BackupRow } from '../../src/bindings/BackupRow';
import type { BackupStatus } from '../../src/bindings/BackupStatus';
import { devFlag } from './dev-bridge';
import { CLOUD_EMPTY, OTHER_SHOP } from './backup-cloud-check';
import {
  KEY_SETUP,
  LIST_ALL,
  NOW_ALL_OK,
  NOW_QUEUED,
  PREVIEW,
  RESTORE_DONE,
  SETTINGS_GET,
  STATUS_AFTER,
  STATUS_NEW,
  TEST_RESULT,
} from './backup-real';
import { KEY_REVEAL, WRONG_PASSWORD_WIRE, WRONG_SIGN_WIRE } from './backup-key-reveal';

type Input = Record<string, unknown>;

function status(): BackupStatus {
  if (devFlag('new')) return STATUS_NEW;
  const base = { ...STATUS_AFTER };
  // Plan 104: `&waiting` an upload waits (no internet), `&failed` the Keychain refused, `&conflict` two
  // copies kept for a day, `&entries` new entries not yet backed up, `&catch` the catch-up runs,
  // `&behind` the computer's clock is behind, `&damaged` (with `&waiting`) the waiting file is damaged.
  // Plan 111 I3: `&uploading` a copy is being sent, `&nousb` the USB copy is off.
  if (devFlag('uploading')) {
    return { ...base, cloud_state: 'uploading', running: true };
  }
  if (devFlag('nousb')) return { ...base, usb_enabled: false };
  if (devFlag('waiting')) {
    return {
      ...base,
      cloud_state: 'waiting',
      cloud_fresh_day: '2026-10-09',
      cloud_failure: { code: 'ERR_BACKUP_CLOUD_FAILED', reason: 'offline' },
      queue_len: 1,
    };
  }
  if (devFlag('failed')) {
    return {
      ...base,
      cloud_level: 'red',
      cloud_state: 'failed',
      cloud_failure: { code: 'ERR_KEYSTORE_DENIED', reason: null },
      errors: [
        {
          kind: 'cloud',
          code: 'ERR_KEYSTORE_DENIED',
          at: '2026-10-10T09:02:00.000Z',
          check_failed: false,
          file: null,
          reason: null,
        },
      ],
    };
  }
  if (devFlag('conflict')) return { ...base, cloud_conflict_days: ['2026-10-09'] };
  if (devFlag('entries')) return { ...base, cloud_state: 'new_entries' };
  if (devFlag('catch')) return { ...base, catch_up_running: true };
  if (devFlag('behind')) return { ...base, clock_behind: true };
  if (devFlag('old')) {
    return {
      ...base,
      cloud_level: 'red',
      cloud_state: 'old',
      cloud_fresh_day: '2026-10-08',
      cloud_age_hours: 30,
      queue_len: 2,
      errors: [
        {
          kind: 'cloud',
          code: 'ERR_BACKUP_CLOUD_FAILED',
          at: '2026-10-10T09:02:00.000Z',
          check_failed: false,
          file: null,
          reason: 'offline',
        },
      ],
    };
  }
  if (devFlag('key')) return { ...base, key_confirmed: false, key_confirm_due: true };
  if (devFlag('set'))
    return { ...base, key_set: true, key_confirmed: true, key_confirm_due: false };
  return base;
}

function rows(): BackupRow[] {
  if (devFlag('empty')) return [];
  const template = LIST_ALL.rows[0];
  if (devFlag('many') && template !== undefined) {
    return Array.from({ length: 120 }, (_, index) => ({
      ...template,
      name: `mandi-local-${String(index).padStart(4, '0')}.db`,
      size_bytes: 2_500_000 + index * 1_000,
    }));
  }
  const sized: BackupRow[] = LIST_ALL.rows.map((row, index) => ({
    ...row,
    size_bytes: 3_400_000 * (index + 1),
  }));
  const cloud = sized.find((row) => row.kind === 'cloud');
  if (devFlag('waiting') && cloud !== undefined) {
    sized.splice(2, 0, {
      ...cloud,
      name: 'mandi-20261010T160000000Z_20261010.mbk',
      created_at: '2026-10-10T16:00:00.000Z',
      status: 'waiting',
      attempts: 3,
      ...(devFlag('damaged')
        ? { last_reason: null, last_code: 'ERR_BACKUP_CHECK_FAILED' }
        : { last_reason: 'offline', last_code: 'ERR_BACKUP_CLOUD_FAILED' }),
    });
  }
  if (devFlag('conflict') && cloud !== undefined) {
    sized.push(
      {
        ...cloud,
        name: 'mandi-20261009T090000000Z_20261009.mbk',
        created_at: '2026-10-09T09:00:00.000Z',
        shop_day: '2026-10-09',
        status: 'conflict',
      },
      {
        ...cloud,
        name: 'mandi-20261009T180000000Z_20261009.mbk',
        created_at: '2026-10-09T18:00:00.000Z',
        shop_day: '2026-10-09',
        status: 'conflict',
      },
    );
  }
  // Plan 105 4.10: `&othershop` or `&unlabelled` add the old shop's copies and an old copy, hidden
  // until the switch is on.
  if ((devFlag('othershop') || devFlag('unlabelled')) && cloud !== undefined) {
    sized.push(
      { ...cloud, name: OTHER_SHOP.other_shop_newest_name ?? '', shop: 'other' },
      {
        ...cloud,
        name: 'mandi-20260901T160000000Z.mbk',
        created_at: '2026-09-01T16:00:00.000Z',
        shop_day: '2026-09-01',
        shop: 'unknown',
      },
    );
  }
  return devFlag('bad')
    ? sized.map((row) => (row.kind === 'usb' ? { ...row, status: 'bad' as const } : row))
    : sized;
}

const handlers: Record<string, (input: Input) => unknown> = {
  backup_status: () => status(),
  backup_list: (input) => {
    const kind = typeof input['kind'] === 'string' ? input['kind'] : null;
    const offset = Number(input['offset'] ?? 0);
    const limit = Number(input['limit'] ?? 100) || 100;
    const inPlace = rows().filter((row) => kind === null || row.kind === kind);
    const wanted =
      input['show_other_shops'] === true ? inPlace : inPlace.filter((row) => row.shop === 'this');
    const page: BackupList = {
      rows: wanted.slice(offset, offset + limit),
      total_count: wanted.length,
      hidden_other_count: inPlace.length - wanted.length,
      cloud_reachable: !devFlag('down'),
    };
    return page;
  },
  backup_now: () => (devFlag('old') ? NOW_QUEUED : NOW_ALL_OK),
  backup_retry_now: () => NOW_ALL_OK,
  backup_restore_preview: (input) => ({
    ...PREVIEW,
    backup: input['backup'],
    lost: devFlag('lost') ? { journal_entries: 12, bikri_entries: 2, vouchers: 3 } : PREVIEW.lost,
    ...(devFlag('big')
      ? {
          totals: {
            ...PREVIEW.totals,
            accounts: 2413,
            bikri_entries: 1204,
            vouchers: 3100,
            journal_entries: 9050,
          },
          current: {
            ...PREVIEW.current,
            accounts: 2400,
            bikri_entries: 1190,
            vouchers: 3080,
            journal_entries: 9000,
          },
        }
      : {}),
  }),
  backup_restore: () => RESTORE_DONE,
  backup_test_restore: () => TEST_RESULT,
  backup_settings_get: () =>
    devFlag('cloud')
      ? {
          ...SETTINGS_GET,
          cloud_access_key_set: true,
          cloud_secret_set: true,
          settings: {
            ...SETTINGS_GET.settings,
            usb_enabled: true,
            usb_folder: 'E:\\MandiBackup',
            cloud_enabled: true,
            cloud_endpoint: 'https://example.r2.cloudflarestorage.com',
            cloud_bucket: 'mandi-backup',
          },
        }
      : SETTINGS_GET,
  backup_settings_set: (input) => ({ ...SETTINGS_GET, settings: input['settings'] }),
  // Plan 105: `&othershop` another shop's copies are in the place, `&unlabelled` old copies of an
  // unknown shop (both together show both lines).
  backup_cloud_check: () => ({
    ...(devFlag('othershop') ? OTHER_SHOP : CLOUD_EMPTY),
    unlabelled_copies: devFlag('unlabelled') ? 4 : 0,
  }),
  backup_key_setup: () => KEY_SETUP,
  backup_key_confirm: () => null,
  backup_key_reveal: (input) => {
    // The backend checks the password first, then the sign (PRD FR-20.10 v1.54); its recorded refusals are used here.
    if (input['password'] === 'wrong') throw WRONG_PASSWORD_WIRE;
    if (input['sign'] === 'bad') throw WRONG_SIGN_WIRE;
    return KEY_REVEAL;
  },
};

/** What Tauri rejects with for a command this page does not answer. */
function refusal(): Error {
  return Object.assign(new Error('ERR_NOT_IMPLEMENTED'), {
    ok: false,
    errors: [{ code: 'ERR_NOT_IMPLEMENTED', field: null, values: {} }],
    ref: '',
  });
}

function inputOf(args: unknown): Input {
  if (typeof args !== 'object' || args === null) return {};
  const inner = (args as Input)['input'];
  return typeof inner === 'object' && inner !== null ? (inner as Input) : {};
}

/** Puts the stand-in where Tauri's `invoke` looks for the bridge. */
export function installBackupDevBridge(): void {
  Object.defineProperty(window, '__TAURI_INTERNALS__', {
    configurable: true,
    value: {
      invoke: (command: string, args: unknown): Promise<unknown> =>
        new Promise((resolve, reject) => {
          window.setTimeout(() => {
            const handler = handlers[command];
            if (handler === undefined) {
              reject(refusal());
              return;
            }
            try {
              resolve(handler(inputOf(args)));
            } catch (wire) {
              // A refusal as the backend sends it (ok, errors, ref), on an Error like the page's other refusals.
              reject(Object.assign(new Error('refused'), wire));
            }
          }, 20);
        }),
    },
  });
}
