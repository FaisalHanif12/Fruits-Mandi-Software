// What `backup_cloud_check` answers (plan 105), kept apart from the fake backend so the dev preview in
// a browser can use it too.

import type { BackupCloudCheck } from '../../src/bindings/BackupCloudCheck';

/** The look into a cloud place that found nothing to warn about (plan 105). */
export const CLOUD_EMPTY: BackupCloudCheck = {
  other_shop_days: 0,
  other_shop_newest_day: null,
  other_shop_newest_at: null,
  other_shop_newest_name: null,
  unlabelled_copies: 0,
};

/** The old shop's copies of plan 105's worked example: 61 days, the newest of 30-11-2026. */
export const OTHER_SHOP: BackupCloudCheck = {
  other_shop_days: 61,
  other_shop_newest_day: '2026-11-30',
  other_shop_newest_at: '2026-11-30T16:00:00.000Z',
  other_shop_newest_name: 'mandi-20261130T160000000Z_20261130.mbk',
  unlabelled_copies: 0,
};
