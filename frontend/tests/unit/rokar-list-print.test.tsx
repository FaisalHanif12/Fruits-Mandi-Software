// The print box of the روکڑ lists (plan 112, PRD FR-19.10, FR-19.3, F12), on the وصولی list and on the
// خرچہ screen, in Urdu and English: the same Print button on each list; one box with the selected entry,
// every entry of the list on screen, or other days; the command gets the screen's own filter; the
// preview holds the backend's rows and totals. The screen adds nothing up.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as cashbookApi from '../../src/features/cashbook/api';
import * as reportsApi from '../../src/features/reports/api';
import * as vouchersApi from '../../src/features/vouchers/api';
import * as urduApi from '../../src/shared/urdu/api';
import { LANGUAGES } from '../../src/i18n';
import { fakeAccountSearch, fakeAccounts } from '../helpers/accounts';
import {
  healthyBackend,
  leaveAppWindow,
  press,
  renderApp,
  resetClientState,
  sessionUser,
  signedIn,
} from '../helpers/app';
import { prepareCashbook, named } from '../helpers/cashbook-screen';
import { fakeListPrint } from '../helpers/list-print';
import { fakeMasters } from '../helpers/masters';
import { EMPTY_PAIRS } from '../helpers/paged';
import { fakePrinting } from '../helpers/print';
import { PRINT_WINDOWS_ONLY } from '../helpers/print-job';
import type { FakeCashbook } from '../helpers/cashbook';
import { message, visible } from '../helpers/render';
import { AKRAM, KARIM, RAHIM, TODAY_ISO, fakeVouchers, voucherRow } from '../helpers/vouchers';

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

const textOf = (element: HTMLElement) => visible(element.textContent);

afterEach(() => {
  leaveAppWindow();
});

type User = ReturnType<typeof userEvent.setup>;

/** The Print button inside the card of a list, found by the card's heading. */
async function listPrintButton(language: (typeof LANGUAGES)[number], headingId: string) {
  const card = (
    await screen.findByRole('heading', { name: named(message(language, headingId)) })
  ).closest('section');
  if (card === null) throw new Error('no list card');
  const button = within(card).getByRole('button', {
    name: (name) => visible(name).startsWith(message(language, 'vouchers-print')),
  });
  await waitFor(() => {
    expect(button).toBeEnabled();
  });
  return button;
}

/** Clicks the first cell of the row, so it has focus in its list. */
async function focusRow(user: User, rowId: string) {
  await waitFor(() => {
    expect(document.querySelector(`.ag-row[row-id="${rowId}"]`)).not.toBeNull();
  });
  const cell = document.querySelector<HTMLElement>(`.ag-row[row-id="${rowId}"] [col-id="date"]`);
  const first = cell ?? document.querySelector<HTMLElement>(`.ag-row[row-id="${rowId}"] .ag-cell`);
  if (first === null) throw new Error('no cell');
  await user.click(first);
}

const pressed = (box: HTMLElement, name: string) =>
  within(box)
    .getByRole('button', { name: named(name) })
    .getAttribute('aria-pressed') === 'true';

describe.each(LANGUAGES)('the print box of the وصولی list (%s)', (language) => {
  let store: ReturnType<typeof fakeVouchers>;
  const say = (id: string, vars?: Record<string, string | number>) => message(language, id, vars);

  beforeEach(() => {
    vi.resetAllMocks();
    healthyBackend();
    resetClientState(language);
    signedIn(sessionUser({ language }));
    vi.mocked(urduApi.translitSuggest).mockResolvedValue({ items: [] });
    vi.mocked(urduApi.translitPairsList).mockResolvedValue(EMPTY_PAIRS);
    const rows = [AKRAM, RAHIM, KARIM];
    fakeAccounts(rows);
    fakeAccountSearch(rows);
    fakeMasters({});
    store = fakeVouchers();
    fakePrinting();
    fakeListPrint();
  });

  async function open() {
    await renderApp('/bikri/voucher?type=receipt');
    await screen.findByRole('heading', { level: 1, name: named(say('vouchers-receipt-title')) });
    return userEvent.setup();
  }

  async function openBox(user: User) {
    await user.click(await listPrintButton(language, 'vouchers-list-title-receipt'));
    return screen.findByRole('dialog');
  }

  it('with no row chosen: all entries of the list on screen, with its filters, to the printer', async () => {
    const user = await open();
    const box = await openBox(user);
    expect(textOf(box)).toContain(
      say('vouchers-list-print-title', { list: say('vouchers-list-title-receipt') }),
    );
    expect(pressed(box, say('vouchers-list-print-all'))).toBe(true);
    expect(
      within(box).getByRole('button', { name: named(say('vouchers-list-print-selected')) }),
    ).toBeDisabled();
    await user.click(within(box).getByRole('button', { name: named(say('print-box-print')) }));
    await waitFor(() => {
      expect(vouchersApi.vouchersPrintList).toHaveBeenCalledTimes(1);
    });
    const input = vi.mocked(vouchersApi.vouchersPrintList).mock.calls[0]?.[0];
    expect(input?.to).toBe('printer');
    expect(input?.copies).toBeNull();
    expect(input?.sheet.language).toBe(language);
    expect(input?.sheet.list).toMatchObject({
      voucher_type: 'receipt',
      account_id: null,
      show_finished: false,
      search: null,
    });
    // The days are the window on screen, as DD-MM-YYYY.
    expect(input?.sheet.list.from).toMatch(/^\d{2}-\d{2}-\d{4}$/);
    expect(input?.sheet.list.to).toMatch(/^\d{2}-\d{2}-\d{4}$/);
    expect(await within(box).findByRole('status')).toHaveTextContent(say('report-print-sent'));
  });

  it('chosen dates: the preview and the PDF ask for those days', async () => {
    const user = await open();
    const box = await openBox(user);
    await user.click(
      within(box).getByRole('button', { name: named(say('vouchers-list-print-dates')) }),
    );
    const from = within(box).getByLabelText(named(say('common-period-from')));
    const to = within(box).getByLabelText(named(say('common-period-to')));
    await user.clear(from);
    await user.type(from, '01-10-2026');
    await user.clear(to);
    await user.type(to, '10-10-2026');
    await user.click(within(box).getByRole('button', { name: named(say('print-box-preview')) }));
    await waitFor(() => {
      expect(textOf(box)).toContain('20,000');
    });
    expect(vi.mocked(vouchersApi.vouchersListPrintData).mock.calls[0]?.[0].list).toMatchObject({
      voucher_type: 'receipt',
      from: '01-10-2026',
      to: '10-10-2026',
    });
    // Back to the form: the dates are kept.
    await user.click(within(box).getByRole('button', { name: named(say('common-back')) }));
    expect(within(box).getByLabelText(named(say('common-period-from')))).toHaveValue('01-10-2026');
    await user.click(within(box).getByRole('button', { name: named(say('print-box-to-pdf')) }));
    await user.click(within(box).getByRole('button', { name: named(say('print-box-save-pdf')) }));
    await waitFor(() => {
      expect(textOf(box)).toContain(`list-${language}.pdf`);
    });
  });

  it('with a row chosen: its slip is offered first, and the whole list is one click away', async () => {
    store.rows.push(voucherRow({ id: 700, number: 7 }));
    vi.mocked(reportsApi.reportsPrintVoucher).mockResolvedValue({
      printed: ['receipt_slip'],
      pdf_paths: null,
    });
    const user = await open();
    await focusRow(user, '700');
    const box = await openBox(user);
    await within(box).findByRole('checkbox');
    expect(pressed(box, say('vouchers-list-print-selected'))).toBe(true);
    expect(textOf(box)).toContain(
      say('vouchers-print-title', {
        number: say('vouchers-number-receipt', { number: 7 }),
      }),
    );
    await user.click(
      within(box).getByRole('button', { name: named(say('vouchers-list-print-all')) }),
    );
    await user.click(within(box).getByRole('button', { name: named(say('print-box-print')) }));
    await waitFor(() => {
      expect(vouchersApi.vouchersPrintList).toHaveBeenCalledTimes(1);
    });
    expect(reportsApi.reportsPrintVoucher).not.toHaveBeenCalled();
  });

  it('an empty list says there is nothing, and a refused print says why', async () => {
    fakeListPrint(0);
    vi.mocked(vouchersApi.vouchersPrintList).mockRejectedValue(PRINT_WINDOWS_ONLY);
    const user = await open();
    const box = await openBox(user);
    await user.click(within(box).getByRole('button', { name: named(say('print-box-print')) }));
    await waitFor(() => {
      expect(textOf(box)).toContain(say('err-print-windows-only'));
    });
    await user.click(within(box).getByRole('button', { name: named(say('print-box-preview')) }));
    await waitFor(() => {
      expect(textOf(box)).toContain(say('print-preview-empty'));
    });
  });
});

describe.each(LANGUAGES)('the print box of the خرچہ screen (%s)', (language) => {
  const say = (id: string, vars?: Record<string, string | number>) => message(language, id, vars);
  let books: FakeCashbook;

  beforeEach(() => {
    vi.resetAllMocks();
    books = prepareCashbook(language);
    fakePrinting();
    fakeListPrint();
  });

  async function open(type: string) {
    await renderApp(`/rokar/expense?type=${type}`);
    await screen.findByRole('heading', { level: 1, name: named(say('cashbook-expense-title')) });
    return userEvent.setup();
  }

  it('F9 opens the box of the shop expense list, which holds the khata payments too', async () => {
    const user = await open('shop_expense');
    await listPrintButton(language, 'cashbook-entries-shop-title');
    press('F9');
    const box = await screen.findByRole('dialog');
    expect(pressed(box, say('vouchers-list-print-all'))).toBe(true);
    await user.click(within(box).getByRole('button', { name: named(say('print-box-print')) }));
    await waitFor(() => {
      expect(vouchersApi.vouchersPrintList).toHaveBeenCalledTimes(1);
    });
    expect(vi.mocked(vouchersApi.vouchersPrintList).mock.calls[0]?.[0].sheet.list).toMatchObject({
      voucher_type: 'shop_expense',
      khata_payments: true,
    });
  });

  it('a chosen shop expense prints alone, as its own slip, with no print-after-save tick', async () => {
    books.store.vouchers.push({
      row: voucherRow({
        id: 900,
        number: 3,
        voucher_type: 'shop_expense',
        entry_date: TODAY_ISO,
      }),
      amount: 3000,
    });
    vi.mocked(reportsApi.reportsPrintVoucher).mockResolvedValue({
      printed: ['receipt_slip'],
      pdf_paths: null,
    });
    const user = await open('shop_expense');
    await focusRow(user, '900');
    await user.click(await listPrintButton(language, 'cashbook-entries-shop-title'));
    const box = await screen.findByRole('dialog');
    expect(pressed(box, say('vouchers-list-print-selected'))).toBe(true);
    expect(textOf(box)).toContain(
      say('vouchers-print-title', {
        number: say('vouchers-number-shop-expense', { number: 3 }),
      }),
    );
    await user.click(
      await within(box).findByRole('button', { name: named(say('print-box-print')) }),
    );
    await waitFor(() => {
      expect(reportsApi.reportsPrintVoucher).toHaveBeenCalledWith({
        voucher_id: 900,
        language,
        copies: null,
        to: 'printer',
      });
    });
    expect(within(box).queryByRole('checkbox')).toBeNull();
  });

  it("the partner's money has the same button and prints through its own command", async () => {
    const user = await open('personal_expense');
    await user.click(await listPrintButton(language, 'cashbook-all-takes-title'));
    const box = await screen.findByRole('dialog');
    await user.click(within(box).getByRole('button', { name: named(say('print-box-print')) }));
    await waitFor(() => {
      expect(cashbookApi.partnerTakesPrint).toHaveBeenCalledTimes(1);
    });
    expect(vi.mocked(cashbookApi.partnerTakesPrint).mock.calls[0]?.[0].sheet.list).toMatchObject({
      partner_id: null,
      show_finished: false,
    });
    expect(vouchersApi.vouchersPrintList).not.toHaveBeenCalled();
  });
});
