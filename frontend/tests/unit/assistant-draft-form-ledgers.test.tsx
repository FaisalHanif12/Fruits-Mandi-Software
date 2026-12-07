// The small forms of ادھار رقم دی and واپسی, الگ کھاتہ رقم دی and آئی, the ادائیگی of a payable khata, and the two personal
// خرچہ types inside the entry card (plan 113 T4, PRD FR-7.94, FR-16.2, FR-16.4 to FR-16.6, FR-16.15). The backend is
// played by the cashbook fakes: the screens' own preview and save commands. Every figure shown is what the preview sent
// back, and each save is the screen's own command with the origin `assistant` and the draft id.

import { screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ExpenseCardForm } from '../../src/features/assistant/draft/forms/ExpenseCardForm';
import {
  KhataCardForm,
  PayableKhataCardForm,
} from '../../src/features/assistant/draft/forms/KhataCardForm';
import { LentCardForm } from '../../src/features/assistant/draft/forms/LentCardForm';
import * as cashbookApi from '../../src/features/cashbook/api';
import * as vouchersApi from '../../src/features/vouchers/api';
import { LANGUAGES } from '../../src/i18n';
import { useLanguageStore } from '../../src/shared/i18n';
import { balance } from '../helpers/accounts';
import { press } from '../helpers/app';
import {
  CardShell,
  DRAFT_ID,
  cardOf,
  fakeWords,
  newProbe,
  sectionOf,
} from '../helpers/draft-forms';
import { preparePartnerMoney } from '../helpers/partner-money';
import { message, renderIn } from '../helpers/render';
import { AKRAM } from '../helpers/vouchers';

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
vi.mock('../../src/features/assistant/draft/forms/api');

function ready() {
  return waitFor(() => {
    expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
  });
}

describe.each(LANGUAGES)('the ادھار رقم card form (%s)', (language) => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLanguageStore.setState({ language });
    preparePartnerMoney(language);
    fakeWords();
  });

  it('shows person, amount, reason and date first, then the balance before and after, and saves money lent with the origin', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={LentCardForm}
        probe={probe}
        card={cardOf('money_lent', {
          person: { text: 'a61', required: true },
          amount: { text: '5000', required: true },
          reason: { text: 'home', required: true },
          date: { text: '2026-10-10', required: true },
          return_by: '',
          narration: '',
        })}
      />,
    );
    const required = await screen.findByText(
      message(language, 'assistant-draft-form-part-required'),
    );
    const optional = screen.getByText(message(language, 'assistant-draft-form-part-optional'));
    const requiredPart = sectionOf(required);
    for (const id of ['cashbook-field-amount', 'cashbook-field-reason', 'cashbook-field-date']) {
      expect(within(requiredPart).getByLabelText(message(language, id))).toBeInTheDocument();
    }
    expect(
      within(sectionOf(optional)).getByLabelText(message(language, 'cashbook-field-return-by')),
    ).toBeInTheDocument();
    // The balance before and after are the preview's own words and figures.
    expect(await screen.findByText(message(language, 'vouchers-new-balance'))).toBeInTheDocument();
    await ready();
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [input, origin] = vi.mocked(cashbookApi.saveMoneyLent).mock.calls[0] ?? [];
    expect(input).toMatchObject({
      date: '10-10-2026',
      person_account_id: 61,
      amount: '5000',
      reason: 'home',
      link: null,
      return_by: null,
    });
    expect(origin).toEqual({ kind: 'assistant', draft_id: DRAFT_ID });
  });

  it('is not ready while the reason is empty', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={LentCardForm}
        probe={probe}
        card={cardOf('money_lent', {
          person: { text: 'a61', required: true },
          amount: { text: '5000', required: true },
          reason: { text: '', required: true },
          date: { text: '2026-10-10', required: true },
        })}
      />,
    );
    await screen.findByText(message(language, 'assistant-draft-form-part-required'));
    expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'waiting');
  });

  it('returns money in cash, or from his salary with the salary head, through the return command', async () => {
    // He has 5,000 open to return.
    await cashbookApi.saveMoneyLent({
      link: null,
      date: '10-10-2026',
      person_account_id: 61,
      amount: '5000',
      reason: 'home',
      return_by: null,
      narration: null,
      confirm_cash_below_zero: false,
    });
    vi.mocked(cashbookApi.saveMoneyLent).mockClear();
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={LentCardForm}
        probe={probe}
        card={cardOf('money_lent_return', {
          person: { text: 'a61', required: true },
          amount: { text: '2000', required: true },
          date: { text: '2026-10-10', required: true },
          mode: 'salary',
          salary_head: '',
          narration: '',
        })}
      />,
    );
    // The mode and the salary head are boxes of the return, not of money lent.
    expect(
      await screen.findByText(message(language, 'cashbook-field-salary-head')),
    ).toBeInTheDocument();
    expect(screen.queryByLabelText(message(language, 'cashbook-field-reason'))).toBeNull();
    await ready();
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [input, origin] = vi.mocked(cashbookApi.saveMoneyLentReturn).mock.calls[0] ?? [];
    expect(input).toMatchObject({
      person_account_id: 61,
      amount: '2000',
      mode: 'salary',
      salary_head_id: null,
    });
    expect(origin).toEqual({ kind: 'assistant', draft_id: DRAFT_ID });
  });
});

describe.each(LANGUAGES)('the الگ کھاتہ card form (%s)', (language) => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLanguageStore.setState({ language });
    preparePartnerMoney(language);
    fakeWords();
  });

  it('pays out with a reason and saves through the khata command with the origin', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={KhataCardForm}
        probe={probe}
        card={cardOf('khata_out', {
          khata: { text: 'a71', required: true },
          amount: { text: '10000', required: true },
          reason: { text: 'family', required: true },
          date: { text: '2026-10-10', required: true },
          narration: '',
        })}
      />,
    );
    expect(await screen.findByText(message(language, 'vouchers-new-balance'))).toBeInTheDocument();
    await ready();
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [input, origin] = vi.mocked(cashbookApi.saveKhataOut).mock.calls[0] ?? [];
    expect(input).toMatchObject({ khata_account_id: 71, amount: '10000', reason: 'family' });
    expect(origin).toEqual({ kind: 'assistant', draft_id: DRAFT_ID });
    expect(cashbookApi.saveKhataIn).not.toHaveBeenCalled();
  });

  it('receives money through the other command', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={KhataCardForm}
        probe={probe}
        card={cardOf('khata_in', {
          khata: { text: 'a71', required: true },
          amount: { text: '4000', required: true },
          reason: { text: 'back', required: true },
          date: { text: '2026-10-10', required: true },
        })}
      />,
    );
    await ready();
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    expect(cashbookApi.saveKhataIn).toHaveBeenCalledTimes(1);
    expect(cashbookApi.saveKhataOut).not.toHaveBeenCalled();
  });
});

describe.each(LANGUAGES)('the payable khata card form (%s)', (language) => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLanguageStore.setState({ language });
    preparePartnerMoney(language);
    fakeWords();
    vi.mocked(cashbookApi.vouchersPayableKhatas).mockResolvedValue({
      rows: [
        {
          account_id: AKRAM.id,
          code: '02010002',
          name_ur: 'کرایہ کھاتہ',
          name_en: 'Freight Payable',
          owes: balance(31000, 'cr'),
        },
      ],
    });
  });

  it('pays the khata as an ادائیگی on its account, with the origin', async () => {
    // The books of the fake do not preview a payment: the answer of another entry's preview stands in for it.
    const base = await vouchersApi.vouchersPreview(
      {
        type: 'khata_out',
        date: '10-10-2026',
        khata_account_id: 71,
        amount: '10000',
        reason: 'x',
        narration: null,
        confirm_cash_below_zero: false,
      },
      null,
    );
    vi.mocked(vouchersApi.vouchersPreview).mockClear();
    vi.mocked(vouchersApi.vouchersPreview).mockResolvedValue({ ...base, errors: [] });
    // And the save answers with a saved voucher, as the real command does.
    const done = await cashbookApi.saveKhataOut({
      date: '10-10-2026',
      khata_account_id: 71,
      amount: '1000',
      reason: 'x',
      narration: null,
      confirm_cash_below_zero: false,
    });
    vi.mocked(vouchersApi.vouchersSave).mockResolvedValue(done);
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={PayableKhataCardForm}
        probe={probe}
        card={cardOf('payable_khata_payment', {
          khata: { text: `a${String(AKRAM.id)}`, required: true },
          amount: { text: '10000', required: true },
          date: { text: '2026-10-10', required: true },
          narration: '',
        })}
      />,
    );
    await screen.findByText(message(language, 'assistant-draft-form-part-required'));
    await waitFor(() => {
      expect(vouchersApi.vouchersPreview).toHaveBeenCalled();
    });
    const asked = vi.mocked(vouchersApi.vouchersPreview).mock.calls[0]?.[0];
    expect(asked).toMatchObject({
      type: 'payment',
      account_id: AKRAM.id,
      amount: '10000',
      reason: '',
    });
    await ready();
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [built, origin] = vi.mocked(vouchersApi.vouchersSave).mock.calls[0] ?? [];
    expect(built).toMatchObject({
      type: 'payment',
      input: { account_id: AKRAM.id, amount: '10000' },
    });
    expect(origin).toEqual({ kind: 'assistant', draft_id: DRAFT_ID });
  });
});

describe.each(LANGUAGES)('the personal expense cards (%s)', (language) => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLanguageStore.setState({ language });
    preparePartnerMoney(language);
    fakeWords();
  });

  it("a partner's own spending shows his total, needs a reason, and saves through its own command", async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={ExpenseCardForm}
        probe={probe}
        card={cardOf('personal_expense', {
          partner: { text: 's1', required: true },
          amount: { text: '2000', required: true },
          reason: { text: 'home', required: true },
          date: { text: '2026-10-10', required: true },
          return_by: '',
          taken_by: '',
          narration: '',
        })}
      />,
    );
    expect(
      await screen.findByText(message(language, 'cashbook-effect-total-after')),
    ).toBeInTheDocument();
    expect(screen.getByLabelText(message(language, 'cashbook-field-reason'))).toBeInTheDocument();
    await ready();
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [input, origin] = vi.mocked(cashbookApi.savePersonalExpense).mock.calls[0] ?? [];
    expect(input).toMatchObject({ partner_id: 1, amount: '2000', reason: 'home' });
    expect(origin).toEqual({ kind: 'assistant', draft_id: DRAFT_ID });
    expect(cashbookApi.saveShopExpense).not.toHaveBeenCalled();
  });

  it("a partner's return has no reason, asks the screen's preview, and saves through the return command", async () => {
    // He took 3,000, so 2,000 can be returned.
    await cashbookApi.savePersonalExpense({
      date: '10-10-2026',
      partner_id: 1,
      amount: '3000',
      reason: 'home',
      return_by: null,
      taken_by: null,
      narration: null,
      confirm_cash_below_zero: false,
    });
    vi.mocked(cashbookApi.savePersonalExpense).mockClear();
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={ExpenseCardForm}
        probe={probe}
        card={cardOf('personal_return', {
          partner: { text: 's1', required: true },
          amount: { text: '2000', required: true },
          date: { text: '2026-10-10', required: true },
          narration: '',
        })}
      />,
    );
    await screen.findByText(message(language, 'assistant-draft-form-part-required'));
    expect(screen.queryByLabelText(message(language, 'cashbook-field-reason'))).toBeNull();
    await ready();
    expect(vi.mocked(cashbookApi.expensePreview).mock.calls.at(-1)?.[0]).toMatchObject({
      type: 'personal_return',
      partner_id: 1,
      amount: '2000',
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    expect(vi.mocked(cashbookApi.savePersonalReturn).mock.calls[0]?.[1]).toEqual({
      kind: 'assistant',
      draft_id: DRAFT_ID,
    });
  });
});
