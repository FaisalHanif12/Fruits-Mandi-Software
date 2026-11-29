// Paying a payable khata from the خرچہ screen (PRD FR-16.15, FR-14.2, plan 101), in the Urdu and the
// English app, against a fake backend with Umar's numbers: کرایہ کھاتہ owes 31,000 and 10,000 is paid,
// which leaves 21,000. The خرچہ مد box offers the expense heads, then the khatas with what each owes and
// an ادائیگی mark. A khata is saved as an ادائیگی on it (never a shop expense), no partner is affected,
// paying more than it owes warns and still saves, and the cash question applies. The day's list marks
// the payment and keeps its total apart from the expenses. Every figure is the backend's.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { CashCheck } from '../../src/bindings/CashCheck';
import type { PayableKhata } from '../../src/bindings/PayableKhata';
import type { VoucherPreview } from '../../src/bindings/VoucherPreview';
import type { VoucherRow } from '../../src/bindings/VoucherRow';
import * as cashbookApi from '../../src/features/cashbook/api';
import * as vouchersApi from '../../src/features/vouchers/api';
import type { PayableKhatas } from '../../src/bindings/PayableKhatas';
import type { VoucherSaved } from '../../src/bindings/VoucherSaved';
import type { VouchersList } from '../../src/bindings/VouchersList';
import payableKhatasReal from '../fixtures/vouchers_payable_khatas.json';
import previewKhataReal from '../fixtures/vouchers_preview_khata_payment.json';
import previewKhataOverReal from '../fixtures/vouchers_preview_khata_payment_over.json';
import listKhataReal from '../fixtures/vouchers_list_shop_expense_khata.json';
import savedKhataReal from '../fixtures/vouchers_save_payment_khata.json';
import { LANGUAGES } from '../../src/i18n';
import { HEADS } from '../helpers/cashbook-books';
import {
  dropdown,
  labelled,
  prepareCashbook,
  startsWith,
  typeAmount,
} from '../helpers/cashbook-screen';
import { leaveAppWindow, press, renderApp } from '../helpers/app';
import { message, visible } from '../helpers/render';
import { paisaForTest } from '../helpers/paisa';
import { settlePreview } from '../helpers/preview-settled';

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

const rupees = (value: number) => paisaForTest(value * 100);
const owed = (value: number) => ({ amount_paisa: rupees(value), side: 'cr' }) as const;

const FREIGHT: PayableKhata = {
  account_id: 900,
  code: '02010002',
  name_ur: 'کرایہ کھاتہ',
  name_en: 'Freight Payable',
  owes: owed(31_000),
};
const LABOUR: PayableKhata = {
  account_id: 901,
  code: '02010001',
  name_ur: 'مزدوری کھاتہ',
  name_en: 'Labour Payable',
  owes: owed(300),
};

const cash = (after: number, needs = false): CashCheck => ({
  cash_before_paisa: rupees(after + 10_000),
  change_paisa: rupees(10_000),
  cash_after_paisa: rupees(after),
  below_zero: after < 0,
  lowers_cash: true,
  needs_confirm: needs,
});

function preview(over: Partial<VoucherPreview> = {}): VoucherPreview {
  return {
    account: {
      id: FREIGHT.account_id,
      code: FREIGHT.code,
      name_ur: FREIGHT.name_ur,
      name_en: FREIGHT.name_en,
    },
    amount_paisa: rupees(10_000),
    current_balance: owed(31_000),
    new_balance: owed(21_000),
    bill_effects: [],
    extra_credit_paisa: rupees(0),
    advance_effects: [],
    owes_settled_paisa: rupees(0),
    return_limit_paisa: null,
    payable_open_paisa: rupees(31_000),
    payable_is_zero_for_seller: false,
    cash: cash(48_484),
    linked_parts: [],
    errors: [],
    warnings: [],
    ...over,
  };
}

function voucherRow(over: Partial<VoucherRow>): VoucherRow {
  return {
    id: 1,
    voucher_type: 'shop_expense',
    entered_as: null,
    number: 1,
    entry_date: '2026-10-10',
    account: null,
    amount_paisa: rupees(3_000),
    mode: 'cash',
    bank_account_id: null,
    cheque_no: '',
    cheque_date: null,
    expected_goods: '',
    narration: '',
    status: 'saved',
    version: 1,
    collector_staff_id: null,
    reason: '',
    cancel_reason: '',
    entry_id: 11,
    can_edit: true,
    can_cancel: true,
    locked_reason: null,
    needs_reopen: false,
    edited: null,
    ...over,
  };
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  leaveAppWindow();
});

describe.each(LANGUAGES)('paying a payable khata from the خرچہ screen (%s)', (language) => {
  const m = (id: string, vars: Record<string, string> = {}) => message(language, id, vars);
  const name = (khata: PayableKhata) => (language === 'ur' ? khata.name_ur : khata.name_en);
  const headName = (index: number) => {
    const head = HEADS[index];
    if (head === undefined) throw new Error('no head');
    return language === 'ur' ? head.name_ur : head.name_en;
  };

  beforeEach(() => {
    prepareCashbook(language);
    vi.mocked(cashbookApi.vouchersPayableKhatas).mockImplementation((text) =>
      Promise.resolve({
        rows: [FREIGHT, LABOUR].filter(
          (khata) => text === '' || khata.name_ur.includes(text) || khata.name_en.includes(text),
        ),
      }),
    );
    vi.mocked(vouchersApi.vouchersPreview).mockResolvedValue(preview());
    vi.mocked(vouchersApi.vouchersSave).mockResolvedValue({
      voucher_id: 40,
      voucher_type: 'payment',
      number: 3,
      entry_id: 90,
      new_balance: owed(21_000),
    });
  });

  async function open() {
    const app = await renderApp('/rokar/expense?type=shop_expense');
    await screen.findByRole('heading', { level: 1, name: m('cashbook-expense-title') });
    return { ...app, user: userEvent.setup() };
  }

  async function pickFreight(user: ReturnType<typeof userEvent.setup>) {
    await user.click(await dropdown(language, 'cashbook-field-head'));
    await user.click(await screen.findByRole('option', { name: startsWith(name(FREIGHT)) }));
  }

  const khataCard = () => document.querySelector<HTMLElement>('[data-khata-payment]');

  it('the box offers the expense heads first, then each khata with what it owes and the ادائیگی mark', async () => {
    const { user } = await open();
    await user.click(await dropdown(language, 'cashbook-field-head'));
    await screen.findByRole('option', { name: startsWith(name(FREIGHT)) });
    const rows = screen.getAllByRole('option').map((row) => visible(row.textContent));
    const freightAt = rows.findIndex((row) => row.includes(name(FREIGHT)));
    expect(rows.findIndex((row) => row.includes(headName(0)))).toBeLessThan(freightAt);
    expect(rows[freightAt]).toContain(m('cashbook-khata-mark'));
    expect(rows[freightAt]).toContain('31,000');
    expect(rows[freightAt]).toContain(m('common-side-cr'));
    // An expense head carries no mark.
    const headRow = rows.find((row) => row.includes(headName(0))) ?? '';
    expect(headRow).not.toContain(m('cashbook-khata-mark'));
  });

  it('shows what the khata owes now and after, says no partner is affected, and saves an ادائیگی', async () => {
    const { user } = await open();
    await pickFreight(user);
    // A khata payment has no "paid to": it goes to the khata.
    expect(
      screen.queryByRole('textbox', { name: new RegExp(m('cashbook-field-paid-to')) }),
    ).toBeNull();
    expect(visible(khataCard()?.textContent)).toContain('31,000');
    expect(visible(document.body.textContent)).toContain(m('cashbook-khata-no-partner'));
    await typeAmount(user, language, '10000');
    await waitFor(() => {
      expect(vi.mocked(vouchersApi.vouchersPreview).mock.calls.at(-1)?.[0]).toMatchObject({
        type: 'payment',
        account_id: FREIGHT.account_id,
        amount: '10000',
        reason: '',
        confirm_cash_below_zero: false,
      });
    });
    await waitFor(() => {
      expect(visible(khataCard()?.textContent)).toContain('21,000');
    });
    // No partner's share is drawn for it.
    expect(visible(document.body.textContent)).not.toContain(m('cashbook-shares-title'));
    await settlePreview();
    press('F10');
    await waitFor(() => {
      expect(vi.mocked(vouchersApi.vouchersSave)).toHaveBeenCalledTimes(1);
    });
    expect(vi.mocked(vouchersApi.vouchersSave).mock.calls[0]?.[0]).toEqual({
      type: 'payment',
      input: {
        date: '10-10-2026',
        account_id: FREIGHT.account_id,
        amount: '10000',
        reason: '',
        narration: '',
        confirm_cash_below_zero: false,
      },
    });
    expect(vi.mocked(cashbookApi.saveShopExpense)).not.toHaveBeenCalled();
    const saved = m('cashbook-khata-saved', {
      number: m('vouchers-number-payment', { number: '3' }),
    });
    expect(await screen.findByText((text) => visible(text) === saved)).toBeInTheDocument();
  });

  it('paying more than the khata owes warns with the backend’s figures, and still saves', async () => {
    vi.mocked(vouchersApi.vouchersPreview).mockResolvedValue(
      preview({
        new_balance: { amount_paisa: rupees(4_000), side: 'dr' },
        warnings: [
          {
            code: 'ERR_PAYMENT_ABOVE_PAYABLE',
            field: 'amount',
            values: { payable_paisa: 3_100_000, over_paisa: 400_000 },
          },
        ],
      }),
    );
    const { user } = await open();
    await pickFreight(user);
    await typeAmount(user, language, '35000');
    const warning = m('cashbook-khata-above', { payable: '31,000', over: '4,000' });
    expect(await screen.findByText((text) => visible(text) === warning)).toBeInTheDocument();
    await settlePreview();
    press('F10');
    await waitFor(() => {
      expect(vi.mocked(vouchersApi.vouchersSave)).toHaveBeenCalledTimes(1);
    });
  });

  it('asks before cash goes below zero, and saves with the yes', async () => {
    vi.mocked(vouchersApi.vouchersPreview).mockResolvedValue(preview({ cash: cash(-5_000, true) }));
    const { user } = await open();
    await pickFreight(user);
    await typeAmount(user, language, '10000');
    await waitFor(() => {
      expect(visible(khataCard()?.textContent)).toContain('21,000');
    });
    await settlePreview();
    press('F10');
    const box = await screen.findByRole('alertdialog');
    expect(vi.mocked(vouchersApi.vouchersSave)).not.toHaveBeenCalled();
    await user.click(
      within(box).getByRole('button', {
        name: (label) => visible(label) === m('common-cash-confirm-yes'),
      }),
    );
    await waitFor(() => {
      expect(vi.mocked(vouchersApi.vouchersSave)).toHaveBeenCalledTimes(1);
    });
    expect(vi.mocked(vouchersApi.vouchersSave).mock.calls[0]?.[0]).toMatchObject({
      input: { confirm_cash_below_zero: true },
    });
  });

  it('the day’s list asks for the khata payments, marks them, and keeps their total apart', async () => {
    vi.mocked(vouchersApi.vouchersList).mockResolvedValue({
      rows: [
        voucherRow({
          id: 1,
          account: { id: 5, code: '05010001', name_ur: 'بجلی', name_en: 'Electricity' },
        }),
        voucherRow({
          id: 2,
          voucher_type: 'payment',
          number: 3,
          amount_paisa: rupees(10_000),
          account: {
            id: 900,
            code: FREIGHT.code,
            name_ur: FREIGHT.name_ur,
            name_en: FREIGHT.name_en,
          },
        }),
      ],
      total_count: 2,
      totals: {
        cancelled_count: 0,
        total_paisa: rupees(3_000),
        khata_payments_paisa: rupees(10_000),
      },
      months: [],
    });
    await open();
    await waitFor(() => {
      expect(document.querySelector('[data-khata-payments-total]')).not.toBeNull();
    });
    expect(vi.mocked(vouchersApi.vouchersList).mock.calls.at(-1)?.[0]).toMatchObject({
      voucher_type: 'shop_expense',
      khata_payments: true,
    });
    const kinds = () =>
      Array.from(
        document.querySelectorAll('.ag-row:not(.ag-row-pinned) [col-id="entry_kind"]'),
      ).map((cell) => visible(cell.textContent));
    await waitFor(() => {
      expect(kinds()).toHaveLength(2);
    });
    expect(kinds()).toEqual(
      expect.arrayContaining([m('cashbook-type-shop-expense'), m('cashbook-khata-mark')]),
    );
    const total = document.querySelector<HTMLElement>('.ag-row-pinned');
    expect(visible(total?.textContent)).toContain(m('cashbook-khata-shop-total'));
    expect(visible(total?.textContent)).toContain('3,000');
    expect(visible(document.querySelector('[data-khata-payments-total]')?.textContent)).toContain(
      '10,000',
    );
  });

  it('a head chosen after a khata saves a shop expense again', async () => {
    const { user } = await open();
    await pickFreight(user);
    await user.click(await dropdown(language, 'cashbook-field-head'));
    await user.click(await screen.findByRole('option', { name: startsWith(headName(0)) }));
    expect(khataCard()).toBeNull();
    expect(await labelled(language, 'cashbook-field-paid-to')).toBeInTheDocument();
  });
});

// The same screen on the backend's own answers (plan 101 T4): the file's figures are drawn as they are.
// Its world: کرایہ کھاتہ owes 3,000, a payment of 1,000 leaves 2,000, and 4,000 is 1,000 more than owed.
const REAL_KHATAS = payableKhatasReal as unknown as PayableKhatas;
const REAL_PREVIEW = previewKhataReal as unknown as VoucherPreview;
const REAL_OVER = previewKhataOverReal as unknown as VoucherPreview;
const REAL_LIST = listKhataReal as unknown as VouchersList;
const REAL_SAVED = savedKhataReal as unknown as VoucherSaved;

describe.each(LANGUAGES)('the khata screens on the backend’s real answers (%s)', (language) => {
  const m = (id: string, vars: Record<string, string> = {}) => message(language, id, vars);
  const freight = REAL_KHATAS.rows.find((khata) => khata.code === '02010002');
  if (freight === undefined) throw new Error('no freight khata in the fixture');
  const name = language === 'ur' ? freight.name_ur : freight.name_en;

  beforeEach(() => {
    prepareCashbook(language);
    vi.mocked(cashbookApi.vouchersPayableKhatas).mockResolvedValue(REAL_KHATAS);
    vi.mocked(vouchersApi.vouchersList).mockResolvedValue(REAL_LIST);
    vi.mocked(vouchersApi.vouchersSave).mockResolvedValue(REAL_SAVED);
  });

  async function openAndPick() {
    await renderApp('/rokar/expense?type=shop_expense');
    await screen.findByRole('heading', { level: 1, name: m('cashbook-expense-title') });
    const user = userEvent.setup();
    await user.click(await dropdown(language, 'cashbook-field-head'));
    const option = await screen.findByRole('option', { name: startsWith(name) });
    expect(screen.getAllByRole('option').length).toBeGreaterThanOrEqual(REAL_KHATAS.rows.length);
    expect(visible(option.textContent)).toContain('3,000');
    await user.click(option);
    return user;
  }

  const card = () => visible(document.querySelector('[data-khata-payment]')?.textContent);

  it('shows 3,000 owed and 2,000 after 1,000, saves it, and lists it apart from the expenses', async () => {
    vi.mocked(vouchersApi.vouchersPreview).mockResolvedValue(REAL_PREVIEW);
    const user = await openAndPick();
    await typeAmount(user, language, '1000');
    await waitFor(() => {
      expect(card()).toContain('2,000');
    });
    expect(card()).toContain('3,000');
    await settlePreview();
    press('F10');
    await waitFor(() => {
      expect(vi.mocked(vouchersApi.vouchersSave)).toHaveBeenCalledTimes(1);
    });
    await waitFor(() => {
      expect(visible(document.querySelector('[data-khata-payments-total]')?.textContent)).toContain(
        '1,000',
      );
    });
    // The pinned total is the shop expenses only: 500.
    expect(visible(document.querySelector('.ag-row-pinned')?.textContent)).toContain('500');
  });

  it('warns with the backend’s figures when 4,000 is more than the 3,000 owed', async () => {
    vi.mocked(vouchersApi.vouchersPreview).mockResolvedValue(REAL_OVER);
    const user = await openAndPick();
    await typeAmount(user, language, '4000');
    const warning = m('cashbook-khata-above', { payable: '3,000', over: '1,000' });
    expect(await screen.findByText((text) => visible(text) === warning)).toBeInTheDocument();
  });
});
