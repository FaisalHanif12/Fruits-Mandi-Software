// Plan 109 (Umar, 01-12-2026, PRD FR-12.47): a party's statement shows how each total is made. A buyer's sale row:
// "(item qty . rate)", مال کی رقم, کمیشن and لاگا, then بنام; a seller's: خام بکری, کمیشن and کٹوتی, then جمع. The
// print holds the same lines in the same order. The numbers are the plan's worked example (مانی) and the seller
// of the worked day (رحیم, E2E-1); every figure is one the double was given: the screen and the print add up
// nothing (CLAUDE.md rule 1). Today is 10-10-2026. In the Urdu and the English app.

import { screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ReportPrintDocument } from '../../src/features/reports/print/ReportPrintDocument';
import { printTableOf } from '../../src/features/reports/print/table-print';
import { LANGUAGES, type Language } from '../../src/i18n';
import type { TablePrintData } from '../../src/bindings/TablePrintData';
import {
  healthyBackend,
  leaveAppWindow,
  renderApp,
  resetClientState,
  sessionUser,
  signedIn,
} from '../helpers/app';
import { fakePartyLedgers } from '../helpers/party-ledgers';
import { entryRow, footerRow, leadRow, treegrid } from '../helpers/party-statement-rows';
import { MANI_STATEMENT, RAHIM_STATEMENT, maniPrint, rahimPrint } from '../helpers/statement-goods';
import { message, renderIn, visible } from '../helpers/render';

vi.mock('../../src/app/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/party_ledgers/api');
vi.mock('../../src/features/reports/api');
vi.mock('../../src/features/gardens/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');

const SLOW_MS = { timeout: 8_000 };

beforeEach(() => {
  vi.resetAllMocks();
  healthyBackend();
});

afterEach(() => {
  vi.unstubAllGlobals();
  leaveAppWindow();
});

describe.each(LANGUAGES)(
  'a statement that shows how each total is made (%s)',
  (language: Language) => {
    const rtl = language === 'ur';
    const m = (id: string, args: Record<string, string | number> = {}) =>
      message(language, id, args);
    const goods = (ur: string, en: string, qty: string, rate: string) =>
      m('report-detail-sale-short', { item: rtl ? ur : en, qty, rate });
    const dr = rtl ? 'بنام' : 'Debit';
    const cr = rtl ? 'جمع' : 'Credit';

    beforeEach(() => {
      resetClientState(language);
      signedIn(sessionUser({ language }));
      fakePartyLedgers({ statements: { 40: MANI_STATEMENT, 41: RAHIM_STATEMENT } });
    });

    const cellsOf = (row: Element | null | undefined) =>
      Array.from(row?.querySelectorAll('[role="gridcell"]') ?? []).map((cell) =>
        visible(cell.textContent),
      );
    const headings = () =>
      Array.from(treegrid()?.querySelectorAll('[role="columnheader"]') ?? []).map((head) =>
        visible(head.textContent).trim(),
      );
    async function open(account: number, side: 'buyer' | 'seller', firstEntry: number) {
      await renderApp(`/bikri/party-ledgers?side=${side}&party=${String(account)}`);
      await waitFor(() => {
        expect(entryRow(firstEntry)).not.toBeNull();
      }, SLOW_MS);
    }
    /** A cell of a row without its date and its entry: detail, the five figures and the balance. */
    const afterEntry = (id: number) => cellsOf(entryRow(id)).slice(2);

    it('a buyer: item qty . rate, goods value, commission and laga, then debit (the plan’s numbers for مانی)', async () => {
      await open(40, 'buyer', 401);
      expect(headings()).toEqual(
        [
          'col-date',
          'col-entry',
          'col-detail',
          'col-goods',
          'col-commission',
          'col-laga',
          'col-debit',
          'col-credit',
          'col-cash',
          'col-running',
        ].map((id) => m(`party-ledgers-${id}`)),
      );
      // goods, commission, laga | debit, credit, cash paid on the spot | balance.
      expect(afterEntry(401)).toEqual([
        goods('آم', 'Mango', '20', '1,000'),
        '20,000',
        '1,200',
        '160',
        '21,360',
        '21,360',
        '21,360',
        `30,000${dr}`,
      ]);
      expect(afterEntry(402).slice(0, 5)).toEqual([
        goods('کیلا', 'Banana', '40', '400'),
        '16,000',
        '960',
        '320',
        '17,280',
      ]);
      expect(afterEntry(403).slice(0, 5)).toEqual([
        goods('مالٹا', 'Orange', '30', '2,000'),
        '60,000',
        '3,600',
        '240',
        '63,840',
      ]);
      expect(afterEntry(404).slice(0, 5)).toEqual([
        goods('آم', 'Mango', '10', '3,000'),
        '30,000',
        '1,800',
        '80',
        '31,880',
      ]);
      // Cash lent is not a sale: the three new columns stay empty.
      expect(afterEntry(405).slice(0, 5)).toEqual(['', '', '', '', '50,000']);
      expect(cellsOf(leadRow()).at(-1)).toBe(`30,000${dr}`);
      // The totals are the backend’s over the window, the closing 193,000 debit as before.
      expect(cellsOf(footerRow()).slice(3)).toEqual([
        '126,000',
        '7,560',
        '800',
        '184,360',
        '21,360',
        '21,360',
        `193,000${dr}`,
      ]);
    });

    it('a seller: item qty . rate for each line, gross, commission and deductions, then credit before debit', async () => {
      await open(41, 'seller', 501);
      expect(headings()).toEqual(
        [
          'col-date',
          'col-entry',
          'col-detail',
          'col-gross',
          'col-commission',
          'col-deductions',
          'col-credit',
          'col-debit',
          'col-running',
        ].map((id) => m(`party-ledgers-${id}`)),
      );
      // 29,400 − 1,764 − 3,320 = 24,316 credit; the 5,000 paid on the spot to him is in Debit.
      expect(afterEntry(501)).toEqual([
        goods('کیلا-1', 'Banana-1', '20', '600') + goods('کیلا-1', 'Banana-1', '30', '580'),
        '29,400',
        '1,764',
        '3,320',
        '24,316',
        '5,000',
        `4,316${cr}`,
      ]);
      expect(entryRow(501)?.querySelectorAll('[data-goods-line]')).toHaveLength(2);
      expect(afterEntry(502).slice(0, 4)).toEqual(['', '', '', '']);
      expect(cellsOf(footerRow()).slice(3)).toEqual([
        '29,400',
        '1,764',
        '3,320',
        '24,316',
        '9,316',
        '0',
      ]);
    });

    /** The printed page as the hidden print window and the preview draw it. */
    function printed(data: TablePrintData) {
      const view = renderIn(
        language,
        <ReportPrintDocument data={printTableOf(data)} frame={data.frame} />,
      );
      const table = view.container.querySelector('table.print-table');
      if (table === null) throw new Error('no table');
      const heads = Array.from(table.querySelectorAll('thead th')).map((head) =>
        visible(head.textContent),
      );
      const rows = Array.from(table.querySelectorAll('tbody tr')).map((row) =>
        Array.from(row.querySelectorAll('td')).map((cell) => visible(cell.textContent)),
      );
      const totals = Array.from(table.querySelectorAll('tfoot tr:first-child td')).map((cell) =>
        visible(cell.textContent),
      );
      return { heads, rows, totals, table };
    }

    it('the buyer’s print: the same columns and numbers, each goods line as (item qty . rate)', () => {
      const page = printed(maniPrint(language));
      expect(page.heads).toEqual(
        [
          'date',
          'entry',
          'detail',
          'goods',
          'commission',
          'laga',
          'debit',
          'credit',
          'balance',
        ].map((key) => m(`print-statement-rows-col-${key}`)),
      );
      expect(page.rows[1]?.slice(2, 8)).toEqual([
        goods('آم', 'Mango', '20', '1,000'),
        '20,000',
        '1,200',
        '160',
        '21,360',
        '21,360',
      ]);
      // Cash lent: its reason, and no goods value, commission or laga.
      expect(page.rows.at(-1)?.slice(3, 7)).toEqual(['', '', '', '50,000']);
      expect(page.totals.slice(3, 8)).toEqual(['126,000', '7,560', '800', '184,360', '21,360']);
    });

    it('the seller’s print: gross, commission and deductions, credit before debit, one line for each rate', () => {
      const page = printed(rahimPrint(language));
      expect(page.heads.slice(3, 8)).toEqual(
        ['gross', 'commission', 'deductions', 'credit', 'debit'].map((key) =>
          m(`print-statement-rows-col-${key}`),
        ),
      );
      const lines = Array.from(
        page.table.querySelectorAll('tbody tr:nth-child(2) .print-lines p'),
      ).map((line) => visible(line.textContent));
      expect(lines).toEqual([
        goods('کیلا-1', 'Banana-1', '20', '600'),
        goods('کیلا-1', 'Banana-1', '30', '580'),
      ]);
      expect(page.rows[1]?.slice(3, 8)).toEqual(['29,400', '1,764', '3,320', '24,316', '5,000']);
      expect(screen.queryByText(/[۰-۹٠-٩]/)).toBeNull();
    });
  },
);
