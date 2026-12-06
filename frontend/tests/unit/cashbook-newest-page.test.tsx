// The روکڑ بک lists its rows NEWEST FIRST, 50 to a page, and opens on page 1 (plan 113 B1, PRD FR-16.14, FR-19.11).
// Umar could not find بکری 7's money paid on the spot because the book, oldest first and 25 to a page, opened on
// page 1 of 2, and the last balance on it looked like the closing. Now page 1 starts with the newest entry, its
// balance IS the closing, the closing stands under the rows too, a month that goes on in another page says so, and
// the totals row says what it totals. In the Urdu and in the English app, against a fake backend that pages like
// the real one (newest first, with no sort chosen).

import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as cashbookApi from '../../src/features/cashbook/api';
import { LANGUAGES, type Language } from '../../src/i18n';
import { useLanguageStore } from '../../src/shared/i18n';
import { longCashRows, type CashRec } from '../helpers/cashbook-books';
import { choose, named, pageText, prepareCashbook } from '../helpers/cashbook-screen';
import { leaveAppWindow, renderApp } from '../helpers/app';
import { CASHBOOK_ROWS, pagerButton, pageText as pagerPage, rangeText } from '../helpers/pager';
import { message, visible } from '../helpers/render';

vi.mock('../../src/app/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/reports/api');
vi.mock('../../src/features/masters/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');

/**
 * 60 lines in the 30 days that end today (10-10-2026): the 4 oldest on 29 and 30 September, the other 56 in
 * October, 7 a day from 01 to 08. Pages of 50, newest first: page 1 holds 50 lines of October (lines 59 to 10), page
 * 2 the 6 oldest of October (lines 9 to 4) and the 4 of September. So October goes on in the next page from page 1,
 * and from the page before on page 2, and September is wholly on page 2. The grid draws only the first rows in the
 * test window, so each month that goes on is at the top of its page.
 */
const BOOK: CashRec[] = longCashRows(60).map((line, index) => ({
  ...line,
  date:
    index < 4
      ? `2026-09-${String(29 + Math.floor(index / 2))}`
      : `2026-10-0${String(1 + Math.floor((index - 4) / 7))}`,
}));
/** The newest line (a shop expense, 20th of its kind) and the cash in hand after it: the closing. */
const CLOSING = BOOK.at(-1)?.running ?? 0;
const commas = (rupees: number) => rupees.toLocaleString('en-US');

/** The rows of the book on screen that are lines (not a month heading), top to bottom. */
function lineRows(): string[] {
  return Array.from(document.querySelectorAll<HTMLElement>('.ag-row[row-id]'))
    .filter(
      (row) =>
        !row.classList.contains('ag-row-pinned') && row.querySelector('.month-heading') === null,
    )
    .sort((a, b) => Number(a.getAttribute('row-index')) - Number(b.getAttribute('row-index')))
    .map((row) => visible(row.textContent));
}

/** The month heading with this month's name (a month heading is a row of its own). */
function headingOf(language: Language, month: number): string {
  const name = message(language, `report-month-${String(month)}`);
  return visible(
    Array.from(document.querySelectorAll('.month-heading')).find((heading) =>
      visible(heading.textContent).includes(name),
    )?.textContent,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  leaveAppWindow();
});

describe.each(LANGUAGES)('the روکڑ بک lists the newest rows first (%s)', (language) => {
  const m = (id: string, vars: Record<string, string | number> = {}) => message(language, id, vars);
  const pick = (ur: string, en: string) => (language === 'ur' ? ur : en);
  const shopExpense20 = pick('دکان خرچہ 20', 'Shop Expense 20');

  beforeEach(() => {
    // The stand-in pages as the backend does: newest first with no sort, with the months of the page.
    prepareCashbook(language, [], { cash: CLOSING, cashRows: BOOK, months: true });
  });

  async function open() {
    const app = await renderApp('/rokar');
    await screen.findByRole('heading', { level: 1, name: m('cashbook-title') });
    return { ...app, user: userEvent.setup() };
  }

  async function onPageOne() {
    const app = await open();
    await waitFor(() => {
      expect(visible(pageText())).toContain(rangeText(language, 1, CASHBOOK_ROWS, 60));
    });
    return app;
  }

  it('opens on page 1 of 50 rows, asking with offset 0 and no sort, and shows the count of the whole filter', async () => {
    await onPageOne();
    // One request, for the first page, in the natural order: exactly this input and nothing else (no "last page" ask).
    expect(cashbookApi.cashbookGet).toHaveBeenCalledWith({
      from: '11-09-2026',
      to: '10-10-2026',
      offset: 0,
      limit: CASHBOOK_ROWS,
      sort: null,
      group_by_month: true,
      show_reversed: false,
    });
    expect(CASHBOOK_ROWS).toBe(50);
    expect(visible(pageText())).toContain(pagerPage(language, 1, 2));
  });

  it('page 1 starts with the newest entry, and its balance is the closing, shown in its card and under the rows', async () => {
    await onPageOne();
    await waitFor(() => {
      expect(lineRows().length).toBeGreaterThan(1);
    });
    const [top, second] = lineRows();
    // Line 59, the newest, is on top and carries the cash in hand after it: the closing.
    expect(top).toContain(shopExpense20);
    expect(top).toContain('08-10-2026');
    expect(top).toContain(commas(CLOSING));
    // The line under it is the one before: a payment, with the balance before the newest line.
    expect(second).toContain(pick('ادائیگی 20', 'Payment 20'));
    expect(second).not.toContain(commas(CLOSING));
    // The closing stands twice: in its card (آخر میں روکڑ) and again under the rows, where the eye ends.
    const labels = await screen.findAllByText(named(m('cashbook-closing')));
    expect(labels).toHaveLength(2);
    for (const label of labels) {
      expect(visible(label.parentElement?.textContent)).toContain(commas(CLOSING));
    }
  });

  it('page 2 holds the older rows, the 10 oldest, and the closing is still in view', async () => {
    const { user } = await onPageOne();
    await user.click(await pagerButton(language, 'next'));
    await waitFor(() => {
      expect(visible(pageText())).toContain(rangeText(language, 51, 60, 60));
    });
    expect(visible(pageText())).toContain(pagerPage(language, 2, 2));
    // A page turn is an ordinary request with its own offset.
    expect(cashbookApi.cashbookGet).toHaveBeenLastCalledWith(
      expect.objectContaining({ offset: CASHBOOK_ROWS, limit: CASHBOOK_ROWS, sort: null }),
    );
    await waitFor(() => {
      expect(lineRows().length).toBeGreaterThan(0);
    });
    // Line 9 (a receipt, 4th of its kind) is on top of page 2; the newest line is not on it.
    const [top] = lineRows();
    expect(top).toContain(pick('وصولی 4', 'Receipt 4'));
    // (The newest lines are of 08-10-2026; page 2 has nothing after 01-10-2026. A cell's text runs into the next one
    // in the page text, so the date is the sure sign, not the number of an entry.)
    expect(lineRows().join(' ')).not.toContain('08-10-2026');
    expect(top).toContain('01-10-2026');
    // The closing is the book's, not the page's: it stays under the rows and in its card.
    const labels = await screen.findAllByText(named(m('cashbook-closing')));
    expect(labels).toHaveLength(2);
    for (const label of labels) {
      expect(visible(label.parentElement?.textContent)).toContain(commas(CLOSING));
    }
    // The first page is one click back.
    await user.click(await pagerButton(language, 'first'));
    await waitFor(() => {
      expect(visible(pageText())).toContain(rangeText(language, 1, CASHBOOK_ROWS, 60));
    });
  });

  it('says in words that October goes on in the next page, and that the totals row is for every page', async () => {
    await onPageOne();
    // Only October is on page 1; it has 56 lines and 50 are here.
    await waitFor(() => {
      expect(document.querySelectorAll('.month-heading')).toHaveLength(1);
    });
    const october = headingOf(language, 10);
    expect(october).toContain(m('common-month-count', { count: 56 }));
    expect(october).toContain(m('common-month-continues-next'));
    // The totals row says what it totals; the page's own totals are under the page buttons, apart.
    const list = await screen.findByRole('group', { name: named(m('cashbook-list-label')) });
    expect(visible(list.textContent)).toContain(m('cashbook-totals-all'));
    expect(visible(pageText())).toContain(m('cashbook-page-totals'));
  });

  it('page 2 says October comes from the page before, and September, wholly on it, says nothing', async () => {
    const { user } = await onPageOne();
    await user.click(await pagerButton(language, 'next'));
    await waitFor(() => {
      expect(document.querySelectorAll('.month-heading')).toHaveLength(2);
    });
    const [october, september] = [headingOf(language, 10), headingOf(language, 9)];
    // The whole month's count stays on each heading: 56 for October (6 here), 4 for September (all here).
    expect(october).toContain(m('common-month-count', { count: 56 }));
    expect(october).toContain(m('common-month-continues-previous'));
    expect(september).toContain(m('common-month-count', { count: 4 }));
    expect(september).not.toContain(m('common-month-continues-previous'));
    expect(september).not.toContain(m('common-month-continues-next'));
  });

  it('rows per page offers 25, 50 and 100; 25 gives 25 rows on page 1 of 3 and is asked as such', async () => {
    const { user } = await onPageOne();
    await user.click(await screen.findByRole('combobox', { name: named(m('common-pager-size')) }));
    const options = (await screen.findAllByRole('option')).map((option) =>
      visible(option.textContent),
    );
    expect(options).toEqual(expect.arrayContaining(['25', '50', '100']));
    await user.click(await screen.findByRole('option', { name: named('25') }));
    await waitFor(() => {
      expect(visible(pageText())).toContain(rangeText(language, 1, 25, 60));
    });
    expect(visible(pageText())).toContain(pagerPage(language, 1, 3));
    expect(cashbookApi.cashbookGet).toHaveBeenLastCalledWith(
      expect.objectContaining({ offset: 0, limit: 25 }),
    );
  });

  it('a new type filter opens on page 1 of the new filter, not on the page the Owner was on', async () => {
    const { user } = await onPageOne();
    await user.click(await pagerButton(language, 'next'));
    await waitFor(() => {
      expect(visible(pageText())).toContain(rangeText(language, 51, 60, 60));
    });
    await choose(user, language, 'cashbook-filter-type', m('cashbook-group-receipt'));
    await waitFor(() => {
      const input = vi.mocked(cashbookApi.cashbookGet).mock.calls.at(-1)?.[0];
      expect(input?.kinds).toContain('receipt');
      expect(input?.offset).toBe(0);
    });
    // The receipts are 20 of the 60 lines: one page of twenty rows.
    await waitFor(() => {
      expect(visible(pageText())).toContain(rangeText(language, 1, 20, 20));
    });
  });

  it('a click on a column title is another order: page 1 of that order, asked with the sort', async () => {
    const { user } = await onPageOne();
    const list = await screen.findByRole('group', { name: named(m('cashbook-list-label')) });
    // The title in the header of the column (the month heading's own "In" is another text).
    const titles = await within(list).findAllByText(named(m('cashbook-col-in')));
    const title = titles.find((found) => found.closest('.ag-header-cell') !== null);
    if (title === undefined) throw new Error('no column title');
    await user.click(title);
    await waitFor(() => {
      expect(cashbookApi.cashbookGet).toHaveBeenLastCalledWith(
        expect.objectContaining({
          sort: { column: 'in_paisa', direction: 'asc', language },
          offset: 0,
        }),
      );
    });
    await waitFor(() => {
      expect(visible(pageText())).toContain(rangeText(language, 1, CASHBOOK_ROWS, 60));
    });
  });

  it('a language switch keeps the page the book is on', async () => {
    const { user } = await onPageOne();
    await user.click(await pagerButton(language, 'next'));
    await waitFor(() => {
      expect(visible(pageText())).toContain(rangeText(language, 51, 60, 60));
    });
    const other: Language = language === 'ur' ? 'en' : 'ur';
    act(() => {
      useLanguageStore.setState({ language: other });
    });
    await waitFor(() => {
      expect(visible(pageText())).toContain(pagerPage(other, 2, 2));
    });
    expect(visible(pageText())).toContain(rangeText(other, 51, 60, 60));
  });
});

/**
 * Umar's case (07-12-2026): بکری 7 took 47,900 on the spot, انس 21,000 and عمران 26,900, and he could not find it on
 * روکڑ. 52 lines, the two payments the newest, and the closing 916,360. Page 1 starts with them.
 */
describe.each(LANGUAGES)(
  "Umar's case: بکری 7's money paid on the spot is on top (%s)",
  (language) => {
    const m = (id: string, vars: Record<string, string | number> = {}) =>
      message(language, id, vars);
    const person = (id: number, code: string, ur: string, en: string) => ({
      id,
      code,
      name_ur: ur,
      name_en: en,
    });
    const CASE: CashRec[] = longCashRows(52).map((line, index): CashRec => {
      // Two lines a day from 15 September: the last is on 10 October.
      const date = new Date(Date.UTC(2026, 8, 15 + Math.floor(index / 2)))
        .toISOString()
        .slice(0, 10);
      if (index < 50) return { ...line, date, running: index === 49 ? 868_460 : line.running };
      const anas = index === 50;
      return {
        ...line,
        date,
        type: 'receipt',
        number: 7,
        kind: 'bikri_paid',
        refs: {
          parties: [
            anas ? person(40, '0040', 'انس', 'Anas') : person(41, '0041', 'عمران', 'Imran'),
          ],
          party_count: 1,
        },
        inRupees: anas ? 21_000 : 26_900,
        outRupees: 0,
        running: anas ? 889_460 : 916_360,
      };
    });

    beforeEach(() => {
      vi.clearAllMocks();
      prepareCashbook(language, [], { cash: 916_360, cashRows: CASE });
    });

    it('the first two rows are the two payments, newest first, with their balances, and the closing is 916,360', async () => {
      await renderApp('/rokar');
      await screen.findByRole('heading', { level: 1, name: m('cashbook-title') });
      await waitFor(() => {
        expect(visible(pageText())).toContain(rangeText(language, 1, CASHBOOK_ROWS, 52));
      });
      await waitFor(() => {
        expect(lineRows().length).toBeGreaterThan(2);
      });
      const [first, second, third] = lineRows();
      const paid = m('cashbook-row-kind-bikri-paid');
      const sale = m('cashbook-row-bikri', { number: '7' });
      // The newest: عمران 26,900, the cash in hand after it is the closing.
      expect(first).toContain(sale);
      expect(first).toContain(paid);
      expect(first).toContain(language === 'ur' ? 'عمران' : 'Imran');
      expect(first).toContain('26,900');
      expect(first).toContain('916,360');
      // Then انس 21,000, with the balance before عمران's money.
      expect(second).toContain(sale);
      expect(second).toContain(language === 'ur' ? 'انس' : 'Anas');
      expect(second).toContain('21,000');
      expect(second).toContain('889,460');
      // Under them the lines before; بکری 7 is not among them.
      expect(third).not.toContain(sale);
      // The closing, in its card and under the rows.
      const labels = await screen.findAllByText(named(m('cashbook-closing')));
      for (const label of labels) {
        expect(visible(label.parentElement?.textContent)).toContain('916,360');
      }
      expect(visible(pageText())).toContain(pagerPage(language, 1, 2));
    });
  },
);
