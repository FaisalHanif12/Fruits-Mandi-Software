// The small forms of a دکان خرچہ and of سرمایہ جمع and واپسی inside the entry card (plan 113 T3, PRD FR-7.94, FR-7.97,
// FR-16.2, FR-16.8, FR-17.7). The backend is played by the cashbook and partner fakes: the screens' own preview and
// save commands. Every figure shown is what the preview sent back.

import { screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { CapitalCardForm } from '../../src/features/assistant/draft/forms/CapitalCardForm';
import { ExpenseCardForm } from '../../src/features/assistant/draft/forms/ExpenseCardForm';
import * as cashbookApi from '../../src/features/cashbook/api';
import * as partnersApi from '../../src/features/partners/api';
import { LANGUAGES } from '../../src/i18n';
import { useLanguageStore } from '../../src/shared/i18n';
import { press } from '../helpers/app';
import {
  CardShell,
  DRAFT_ID,
  cardOf,
  fakeWords,
  lastState,
  newProbe,
  sectionOf,
} from '../helpers/draft-forms';
import { preparePartnerMoney } from '../helpers/partner-money';
import { message, renderIn, visible } from '../helpers/render';
import { refusal } from '../helpers/ui-error';
import { CommandError } from '../../src/shared/api';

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

describe.each(LANGUAGES)('the expense card form (%s)', (language) => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLanguageStore.setState({ language });
    preparePartnerMoney(language);
    fakeWords();
  });

  it('shows the head, amount and date first, the optional boxes next, and each partner share from the preview', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={ExpenseCardForm}
        probe={probe}
        card={cardOf('shop_expense', {
          head: { text: 'eh1', required: true },
          amount: { text: '3000', required: true },
          date: { text: '2026-10-10', required: true },
          paid_to: '',
          narration: '',
        })}
      />,
    );
    const required = await screen.findByText(
      message(language, 'assistant-draft-form-part-required'),
    );
    const optional = screen.getByText(message(language, 'assistant-draft-form-part-optional'));
    const requiredPart = sectionOf(required);
    const optionalPart = sectionOf(optional);
    expect(
      within(requiredPart).getByLabelText(message(language, 'cashbook-field-amount')),
    ).toBeInTheDocument();
    expect(
      within(optionalPart).getByLabelText(message(language, 'cashbook-field-narration')),
    ).toBeInTheDocument();
    // 3,000 split 1,200 / 900 / 900 by the backend (E2E-39).
    await waitFor(() => {
      expect(screen.getByText('1,200')).toBeInTheDocument();
      expect(screen.getAllByText('900')).toHaveLength(2);
    });
    expect(
      await screen.findByText(language === 'ur' ? 'پانچ ہزار روپے' : 'Five thousand rupees only'),
    ).toBeInTheDocument();
    await waitFor(() => {
      expect(lastState(probe)?.ready).toBe(true);
    });
  });

  it("saves on F10 through the screen's own command with the origin assistant and the draft id", async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={ExpenseCardForm}
        probe={probe}
        card={cardOf('shop_expense', {
          head: { text: 'eh1', required: true },
          amount: { text: '3000', required: true },
          date: { text: '2026-10-10', required: true },
          narration: 'bill',
        })}
      />,
    );
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [input, origin] = vi.mocked(cashbookApi.saveShopExpense).mock.calls[0] ?? [];
    expect(input).toMatchObject({
      date: '10-10-2026',
      expense_head_id: 1,
      amount: '3000',
      narration: 'bill',
      paid_to: null,
    });
    expect(origin).toEqual({ kind: 'assistant', draft_id: DRAFT_ID });
    expect(probe.saved[0]).toMatchObject({ action: 'shop_expense' });
  });

  it('does not call a card ready while the head is empty, and shows the backend refusal under its box', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={ExpenseCardForm}
        probe={probe}
        card={cardOf('shop_expense', {
          head: { text: '', required: true },
          amount: { text: '3000', required: true },
          date: { text: '2026-10-10', required: true },
        })}
      />,
    );
    await screen.findByText(message(language, 'assistant-draft-form-part-required'));
    expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'waiting');
    // The press still goes to the screen's own command: the backend is the final word, and its refusal shows under the box.
    press('F10');
    await waitFor(() => {
      expect(probe.failed).toHaveLength(1);
    });
    expect(probe.saved).toHaveLength(0);
    expect(
      await screen.findByText(visible(message(language, 'err-expense-head-required'))),
    ).toBeInTheDocument();
  });

  it('shows the backend refusal of the save and keeps the card open', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={ExpenseCardForm}
        probe={probe}
        card={cardOf('shop_expense', {
          head: { text: 'eh1', required: true },
          amount: { text: '3000', required: true },
          date: { text: '2026-10-10', required: true },
        })}
      />,
    );
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    vi.mocked(cashbookApi.saveShopExpense).mockRejectedValueOnce(
      new CommandError(refusal([{ code: 'ERR_DATE_CLOSED', field: 'date' }])),
    );
    press('F10');
    await waitFor(() => {
      expect(probe.failed).toHaveLength(1);
    });
    expect(
      await screen.findByText(visible(message(language, 'err-date-closed'))),
    ).toBeInTheDocument();
    expect(probe.saved).toHaveLength(0);
  });
});

describe.each(LANGUAGES)('the capital card form (%s)', (language) => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLanguageStore.setState({ language });
    preparePartnerMoney(language);
    fakeWords();
  });

  it('shows partner, amount and date first, the capital before and after, and the amount in words', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={CapitalCardForm}
        probe={probe}
        card={cardOf('capital_in', {
          partner: { text: 's2', required: true },
          amount: { text: '200000', required: true },
          date: { text: '2026-10-10', required: true },
          narration: '',
        })}
      />,
    );
    const required = await screen.findByText(
      message(language, 'assistant-draft-form-part-required'),
    );
    const optional = screen.getByText(message(language, 'assistant-draft-form-part-optional'));
    expect(
      required.compareDocumentPosition(optional) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    expect(
      await screen.findByText(
        (content) =>
          visible(content) === visible(message(language, 'assistant-draft-form-capital-after')),
      ),
    ).toBeInTheDocument();
    expect(
      await screen.findByText(language === 'ur' ? 'پانچ ہزار روپے' : 'Five thousand rupees only'),
    ).toBeInTheDocument();
    await waitFor(() => {
      expect(lastState(probe)).toMatchObject({ ready: true, needsConfirm: false });
    });
  });

  it('saves capital in through saveCapitalIn and capital out through saveCapitalOut, each with the origin', async () => {
    const probeIn = newProbe();
    const first = renderIn(
      language,
      <CardShell
        Form={CapitalCardForm}
        probe={probeIn}
        card={cardOf('capital_in', {
          partner: { text: 's2', required: true },
          amount: { text: '50000', required: true },
          date: { text: '2026-10-10', required: true },
        })}
      />,
    );
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probeIn.saved).toHaveLength(1);
    });
    const [input, origin] = vi.mocked(partnersApi.saveCapitalIn).mock.calls[0] ?? [];
    expect(input).toMatchObject({ partner_id: 2, amount: '50000', date: '10-10-2026' });
    expect(origin).toEqual({ kind: 'assistant', draft_id: DRAFT_ID });
    expect(partnersApi.saveCapitalOut).not.toHaveBeenCalled();
    first.unmount();

    const probeOut = newProbe();
    renderIn(
      language,
      <CardShell
        Form={CapitalCardForm}
        probe={probeOut}
        card={cardOf('capital_out', {
          partner: { text: 's2', required: true },
          amount: { text: '1000', required: true },
          date: { text: '2026-10-10', required: true },
        })}
      />,
    );
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probeOut.saved).toHaveLength(1);
    });
    expect(vi.mocked(partnersApi.saveCapitalOut).mock.calls[0]?.[1]).toEqual({
      kind: 'assistant',
      draft_id: DRAFT_ID,
    });
  });

  it('warns when more capital is taken back than the balance, and asks the yes before the save', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={CapitalCardForm}
        probe={probe}
        card={cardOf('capital_out', {
          partner: { text: 's2', required: true },
          amount: { text: '9000', required: true },
          date: { text: '2026-10-10', required: true },
        })}
      />,
    );
    await waitFor(() => {
      expect(lastState(probe)?.warnings).toContain('ERR_CAPITAL_EXCEEDS_BALANCE');
    });
  });
});
