// A stand-in for the Tauri bridge for the development page /dev/roznamcha (plan 103) only. In a plain
// browser tab there is no backend, so the day book cannot be looked at. This answers its commands with
// the numbers of the worked day (tests/helpers/roznamcha-data.ts): start 50,000, in 22,800, out
// 14,316, end 58,484, six blocks. A filter narrows the blocks; its totals are written out by hand
// (the stand-in adds nothing up, like the page). The print preview gets the same day as ready text.
// Any other command is refused with ERR_NOT_IMPLEMENTED. Never part of a build: only the development
// route imports it.
//
// Flags in the hash, for example `#/dev/roznamcha?closed&history=true`:
//   empty   nothing on the day   down    the read fails   closed  the day is closed
//   unequal debit and credit differ (the warning)       history shows the old receipt and its reversal

import type { RoznamchaDay } from '../../src/bindings/RoznamchaDay';
import type { RoznamchaDayInput } from '../../src/bindings/RoznamchaDayInput';
import type { RoznamchaEntry } from '../../src/bindings/RoznamchaEntry';
import type { RoznamchaPrintInput } from '../../src/bindings/RoznamchaPrintInput';
import { dashboardHandlers, inputOf, refusal } from './dev-bridge-dashboard';
import { devFlag } from './dev-bridge';
import { rokarHandlers } from './dev-bridge-rokar';
import {
  AKRAM,
  CASH,
  RECEIPT_1,
  WORKED_ENTRIES,
  WORKED_SUMMARY,
  emptyDay,
  entry,
  line,
  refsOf,
  roznamchaDayOf,
  rupees,
} from './roznamcha-data';
import { roznamchaPrintDataOf } from './roznamcha-print-data';

type Input = Record<string, unknown>;

/** The first receipt as it was typed first (9,000), and the entry that took it back. */
const OLD_RECEIPT: RoznamchaEntry = entry({
  entry_id: 51,
  entry_type: 'receipt',
  kind: 'receipt',
  number: 1,
  saved_at: '2026-10-10T08:00:00.000Z',
  refs: refsOf({ parties: [AKRAM] }),
  status: 'reversed',
  total: 9_000,
  lines: [line(1, CASH, 9_000, 0), line(2, AKRAM, 0, 9_000)],
});
const OLD_REVERSAL: RoznamchaEntry = entry({
  entry_id: 52,
  entry_type: 'receipt',
  kind: 'receipt',
  number: 1,
  saved_at: '2026-10-10T08:20:00.000Z',
  refs: refsOf({ parties: [AKRAM] }),
  status: 'reversal',
  total: 9_000,
  lines: [line(1, AKRAM, 9_000, 0), line(2, CASH, 0, 9_000)],
});

const EDITED_RECEIPT: RoznamchaEntry = {
  ...RECEIPT_1,
  edited: {
    at: '2026-10-10T08:20:00.000Z',
    local_date: '2026-10-10',
    local_time: '13:20',
    by: 'Owner',
    count: 1,
    reason: 'رقم غلط تھی',
  },
};

/** Debit and credit of each type alone, written out by hand. */
const TOTAL_OF: Record<string, number> = {
  bikri: 62_164,
  receipt: 10_000,
  payment: 4_316,
  expense: 5_000,
};

function day(input: Input): RoznamchaDay {
  if (devFlag('down')) throw refusal('ERR_INTERNAL');
  const asked = input as unknown as RoznamchaDayInput;
  const date = asked.date ?? '2026-10-10';
  if (devFlag('empty') || date !== '2026-10-10') {
    return emptyDay(date, {
      day_state: !devFlag('closed') && date === '2026-10-10' ? 'open' : 'closed',
    });
  }
  const type = asked.filters?.entry_type ?? null;
  const party = asked.filters?.party?.account_id ?? null;
  const number = asked.filters?.number === undefined ? null : Number(asked.filters.number);
  let entries: RoznamchaEntry[] = WORKED_ENTRIES.map((one) =>
    one.entry_id === RECEIPT_1.entry_id ? EDITED_RECEIPT : one,
  );
  if (asked.show_history) {
    entries = [...entries.slice(0, 2), OLD_RECEIPT, OLD_REVERSAL, ...entries.slice(2)];
  }
  if (type !== null) entries = entries.filter((one) => one.entry_type === type);
  if (party !== null) {
    entries = entries.filter((one) => one.lines.some((each) => each.account.id === party));
  }
  if (number !== null) entries = entries.filter((one) => one.number === number);
  const total = type !== null ? (TOTAL_OF[type] ?? 0) : 81_480;
  return roznamchaDayOf({
    entries: entries.slice(asked.offset, asked.offset + asked.limit),
    total_count: entries.length,
    offset: asked.offset,
    limit: asked.limit,
    day_state: devFlag('closed') ? 'closed' : 'open',
    summary: {
      ...WORKED_SUMMARY,
      dr_total_paisa: rupees(total),
      cr_total_paisa: rupees(devFlag('unequal') ? total - 2 : total),
      balanced: !devFlag('unequal'),
    },
  });
}

const handlers: Record<string, (input: Input) => unknown> = {
  ...dashboardHandlers,
  // The books began on 31-08-2026 (the opening position, PRD 4.3): the previous-day button stops there.
  day_status: () => ({
    today: '2026-10-10',
    closed_up_to: '2026-10-09',
    today_open: true,
    first_entry_date: '2026-08-31',
  }),
  roznamcha_day: day,
  roznamcha_print_data: (input) => roznamchaPrintDataOf(input as unknown as RoznamchaPrintInput),
  search_accounts: (input) => rokarHandlers['search_accounts']?.(input),
  search_accounts_recent: (input) => rokarHandlers['search_accounts_recent']?.(input),
  search_accounts_touch: () => null,
};

/** Puts the stand-in where Tauri's `invoke` looks for the bridge. */
export function installRoznamchaDevBridge(): void {
  Object.defineProperty(window, '__TAURI_INTERNALS__', {
    configurable: true,
    value: {
      transformCallback: () => 0,
      invoke: (command: string, args: unknown): Promise<unknown> =>
        new Promise((resolve, reject) => {
          window.setTimeout(() => {
            const handler = handlers[command];
            if (handler === undefined) {
              reject(refusal('ERR_NOT_IMPLEMENTED'));
              return;
            }
            try {
              resolve(handler(inputOf(args)));
            } catch (error) {
              reject(error instanceof Error ? error : refusal('ERR_INTERNAL'));
            }
          }, 20);
        }),
    },
  });
}
