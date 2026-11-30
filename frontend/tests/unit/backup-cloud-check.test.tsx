// The look into a cloud place before new cloud details are saved, and the list of this shop's copies
// (plan 105 4.4 to 4.10, PRD FR-20.3), in the Urdu and the English app, against a fake backend: nothing
// found saves as before; another shop's copies show a warning with three ways on, the safe one focused;
// the list leaves the old shop's and old copies out until switched on, which "bring back" does; a refusal
// of the look shows on its field as for a save.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as backupApi from '../../src/features/backup/api';
import { LANGUAGES } from '../../src/i18n';
import { CLOUD_EMPTY, LIST_ALL, OTHER_SHOP, fakeBackup, refused } from '../helpers/backup';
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

const ENDPOINT = 'https://example.r2.cloudflarestorage.com';
const TYPED_INPUT = {
  cloud_endpoint: ENDPOINT,
  cloud_bucket: 'old-shop',
  cloud_region: 'auto',
  cloud_prefix: 'mandi',
  cloud_access_key_id: 'AKIA-EXAMPLE',
  cloud_secret_access_key: 'example-secret',
};

beforeEach(() => {
  vi.resetAllMocks();
  healthyBackend();
});

afterEach(() => {
  leaveAppWindow();
});

/** The keys a button shows after its name (PRD FR-7.4); the name is the words before them. */
const KEY_CHIPS = new Set(['F10', 'Enter', 'Esc']);

/** Matches a name that is exactly `text`, or `text` followed by the key chip of its button. */
const named = (text: string) => (name: string) => {
  const seen = visible(name);
  return seen === text || (seen.startsWith(text) && KEY_CHIPS.has(seen.slice(text.length).trim()));
};

describe.each(LANGUAGES)('new cloud details are looked into first (%s)', (language) => {
  const m = (id: string, vars: Record<string, string | number> = {}) => message(language, id, vars);

  beforeEach(() => {
    resetClientState(language);
    signedIn(sessionUser({ language }));
  });

  const label = (id: string) => screen.findByLabelText<HTMLInputElement>(named(m(id)));
  const save = () => screen.getByRole('button', { name: named(m('layout-save-save')) });
  const box = () => screen.findByRole('alertdialog');
  const way = (dialog: HTMLElement, id: string) =>
    within(dialog).getByRole('button', { name: named(m(id)) });

  /** The backup screen with the cloud switched on and a place and keys typed. */
  async function typeCloud(options: Parameters<typeof fakeBackup>[0] = {}) {
    const store = fakeBackup(options);
    await renderApp('/backup');
    const user = userEvent.setup();
    await user.click(
      await screen.findByRole('checkbox', { name: named(m('backup-set-cloud-on')) }),
    );
    await user.type(await label('backup-set-endpoint'), ENDPOINT);
    await user.type(await label('backup-set-bucket'), TYPED_INPUT.cloud_bucket);
    await user.type(await label('backup-set-key-id'), TYPED_INPUT.cloud_access_key_id);
    await user.type(await label('backup-set-secret'), TYPED_INPUT.cloud_secret_access_key);
    return { user, store };
  }

  const savedCloud = () =>
    expect.objectContaining({
      settings: expect.objectContaining({ cloud_bucket: 'old-shop' }) as unknown,
      cloud_access_key_id: 'AKIA-EXAMPLE',
      cloud_secret_access_key: 'example-secret',
    }) as unknown;

  it('with nothing found, it saves as before, after one look with what was typed', async () => {
    const { user } = await typeCloud();
    await user.click(save());
    await waitFor(() => {
      expect(backupApi.backupSettingsSet).toHaveBeenCalledWith(savedCloud(), null);
    });
    expect(backupApi.backupCloudCheck).toHaveBeenCalledWith(TYPED_INPUT);
    expect(screen.queryByRole('alertdialog')).toBeNull();
  });

  it('another shop’s copies: a warning with three ways, the safe one focused', async () => {
    const { user } = await typeCloud();
    vi.mocked(backupApi.backupCloudCheck).mockResolvedValue({
      ...OTHER_SHOP,
      unlabelled_copies: 2,
    });
    await user.click(save());
    let dialog = await box();
    expect(visible(dialog.textContent)).toContain(m('backup-other-shop-title'));
    expect(visible(dialog.textContent)).toContain(
      language === 'ur'
        ? '61 دن کی کاپیاں، آخری 30-11-2026 کی۔'
        : 'Copies of 61 days, the newest from 30-11-2026.',
    );
    expect(visible(dialog.textContent)).toContain(m('backup-other-shop-unlabelled'));
    expect(way(dialog, 'backup-other-shop-restore')).toBeEnabled();
    expect(way(dialog, 'backup-other-shop-carry-on')).toBeEnabled();
    expect(way(dialog, 'backup-other-shop-other-bucket')).toHaveFocus();
    // A different bucket: nothing saved, the cursor in the bucket box, the typing kept.
    await user.keyboard('{Enter}');
    const bucket = await label('backup-set-bucket');
    await waitFor(() => {
      expect(bucket).toHaveFocus();
    });
    expect(bucket.value).toBe('old-shop');
    expect(backupApi.backupSettingsSet).not.toHaveBeenCalled();
    // Carry on: saved as typed, and no restore opens.
    await user.click(save());
    dialog = await box();
    await user.click(way(dialog, 'backup-other-shop-carry-on'));
    await waitFor(() => {
      expect(backupApi.backupSettingsSet).toHaveBeenCalledWith(savedCloud(), null);
    });
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('the old shop’s copies stay out of the list until switched on, which bring back does', async () => {
    const cloudRow = LIST_ALL.rows.find((row) => row.kind === 'cloud');
    if (cloudRow === undefined) throw new Error('the sample list has a cloud copy');
    const oldShop = {
      ...cloudRow,
      name: OTHER_SHOP.other_shop_newest_name ?? '',
      shop: 'other' as const,
    };
    const oldCopy = {
      ...cloudRow,
      name: 'mandi-20260901T160000000Z.mbk',
      shop: 'unknown' as const,
    };
    const { user } = await typeCloud({ rows: [...LIST_ALL.rows, oldShop, oldCopy] });
    const place = (name: string) =>
      visible(
        document.querySelector(`.ag-row[row-id="cloud:${name}"] [col-id="kind"]`)?.textContent,
      );
    const hidden = () => document.querySelector('[data-hidden-copies]');
    await waitFor(() => {
      expect(visible(hidden()?.textContent)).toBe(
        m('backup-hidden-others', { count: 2, copies: '2' }),
      );
    });
    expect(place(oldShop.name)).toBe('');
    const toggle = screen.getByRole('checkbox', { name: named(m('backup-show-other-shops')) });
    expect(toggle).not.toBeChecked();
    await user.click(toggle);
    await waitFor(() => {
      expect(place(oldShop.name)).toBe(
        `${m('backup-filter-cloud')} · ${m('backup-row-shop-other')}`,
      );
    });
    expect(place(oldCopy.name)).toContain(m('backup-row-shop-unknown'));
    expect(hidden()).toBeNull();
    await user.click(toggle);

    // Bring back: saved, the switch turned on, and the restore box on the old shop's newest copy,
    // which asks for that copy's key.
    vi.mocked(backupApi.backupCloudCheck).mockResolvedValue(OTHER_SHOP);
    vi.mocked(backupApi.backupRestorePreview).mockRejectedValue(
      refused({ code: 'ERR_BACKUP_KEY_WRONG', field: 'key' }),
    );
    await user.click(save());
    await user.click(way(await box(), 'backup-other-shop-restore'));
    const dialog = await screen.findByRole('dialog');
    expect(backupApi.backupSettingsSet).toHaveBeenCalledWith(savedCloud(), null);
    expect(backupApi.backupRestorePreview).toHaveBeenCalledWith({
      backup: { kind: 'cloud', name: OTHER_SHOP.other_shop_newest_name },
      key: null,
    });
    expect(
      await within(dialog).findByLabelText(named(m('backup-restore-key-label'))),
    ).toBeInTheDocument();
    expect(toggle).toBeChecked();
    await user.keyboard('{Escape}');

    // Only old copies of an unknown shop: no copy to open, so the cloud list asks him to pick one.
    await user.click(toggle);
    await user.type(await label('backup-set-bucket'), '-2');
    vi.mocked(backupApi.backupCloudCheck).mockResolvedValue({
      ...CLOUD_EMPTY,
      unlabelled_copies: 4,
    });
    await user.click(save());
    const warning = await box();
    expect(visible(warning.textContent)).toContain(m('backup-other-shop-unlabelled-title'));
    await user.click(way(warning, 'backup-other-shop-restore'));
    await waitFor(() => {
      expect(visible(document.body.textContent)).toContain(m('backup-list-pick'));
    });
    expect(toggle).toBeChecked();
    await waitFor(() => {
      expect(document.activeElement?.closest('.ag-row')?.getAttribute('row-id')).toMatch(/^cloud:/);
    });
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('a look the cloud refuses shows on its fields, saves nothing and shows no box', async () => {
    const { user } = await typeCloud();
    vi.mocked(backupApi.backupCloudCheck).mockRejectedValue(
      refused(
        ...['cloud_access_key_id', 'cloud_secret_access_key'].map((field) => ({
          code: 'ERR_BACKUP_CLOUD_FAILED' as const,
          field,
          values: { reason: 'refused' },
        })),
      ),
    );
    await user.click(save());
    for (const id of ['backup-set-key-id', 'backup-set-secret']) {
      const input = await label(id);
      await waitFor(() => {
        expect(input).toHaveAttribute('aria-invalid', 'true');
      });
    }
    expect(visible(document.body.textContent)).toContain(
      m('err-backup-cloud-failed', { reason: 'refused' }),
    );
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(backupApi.backupSettingsSet).not.toHaveBeenCalled();
  });
});
