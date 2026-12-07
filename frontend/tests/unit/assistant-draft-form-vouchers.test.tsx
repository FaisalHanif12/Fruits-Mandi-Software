// The small form of a وصولی, an ادائیگی and a پیشگی inside the entry card (plan 113 T3, PRD FR-7.94, FR-7.97 to FR-7.99).
// The backend is played by the voucher fakes: the screen's own preview and save commands. The form is drawn in a
// stand-in card shell (helpers/draft-forms.tsx). Every figure shown is what the preview sent back.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import * as formsApi from '../../src/features/assistant/draft/forms/api';
import { VoucherCardForm } from '../../src/features/assistant/draft/forms/VoucherCardForm';
import * as vouchersApi from '../../src/features/vouchers/api';
import { LANGUAGES } from '../../src/i18n';
import { useLanguageStore } from '../../src/shared/i18n';
import { AKRAM, RAHIM, fakeVouchers } from '../helpers/vouchers';
import { fakeAccountSearch, fakeAccounts } from '../helpers/accounts';
import {
  CardShell,
  DRAFT_ID,
  cardOf,
  fakeWords,
  lastState,
  newProbe,
  sectionOf,
} from '../helpers/draft-forms';
import { press } from '../helpers/app';
import { message, renderIn, visible } from '../helpers/render';
import { suggestionsFor } from '../helpers/translit';
import * as urduApi from '../../src/shared/urdu/api';

vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/assistant/draft/forms/api');

const ROWS = [AKRAM, RAHIM];

beforeEach(() => {
  vi.clearAllMocks();
  fakeAccounts(ROWS);
  fakeAccountSearch(ROWS);
  fakeWords();
  vi.mocked(urduApi.translitSuggest).mockImplementation(({ text, direction }) =>
    Promise.resolve(suggestionsFor({}, text, direction)),
  );
});

describe.each(LANGUAGES)('the voucher card form (%s)', (language) => {
  beforeEach(() => {
    useLanguageStore.setState({ language });
  });

  it('shows the compulsory boxes first, then the effect, then the optional ones', async () => {
    fakeVouchers();
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={VoucherCardForm}
        probe={probe}
        card={cardOf('receipt', {
          party: { text: 'a21', required: true },
          amount: { text: '5000', required: true },
          date: { text: '2026-10-10', required: true },
          narration: '',
        })}
      />,
    );
    const required = await screen.findByText(
      message(language, 'assistant-draft-form-part-required'),
    );
    const optional = screen.getByText(message(language, 'assistant-draft-form-part-optional'));
    const effect = screen.getByText(message(language, 'assistant-draft-form-part-effect'));
    // Document order: ضروری, then اثر, then اختیاری. Only the optional part scrolls when the card is too tall, so the
    // effect stands before it and is never out of view (plan 113 Section 7.1).
    expect(
      required.compareDocumentPosition(effect) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    expect(
      effect.compareDocumentPosition(optional) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    // The amount and the date are in the compulsory part; the narration is in the optional part.
    const requiredPart = sectionOf(required);
    const optionalPart = sectionOf(optional);
    expect(
      within(requiredPart).getByLabelText(message(language, 'vouchers-field-amount')),
    ).toBeInTheDocument();
    expect(
      within(optionalPart).getByLabelText(message(language, 'vouchers-field-narration')),
    ).toBeInTheDocument();
  });

  it('draws the amount in words and the balance before and after from the preview', async () => {
    fakeVouchers();
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={VoucherCardForm}
        probe={probe}
        card={cardOf('receipt', {
          party: { text: 'a21', required: true },
          amount: { text: '5000', required: true },
          date: { text: '2026-10-10', required: true },
        })}
      />,
    );
    // Akram owes 12,880; 5,000 comes in: 7,880 is left. Both figures are the backend's.
    expect(
      await screen.findByText(message(language, 'vouchers-current-balance')),
    ).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.getByText('12,880')).toBeInTheDocument();
      expect(screen.getByText('7,880')).toBeInTheDocument();
    });
    // The words come from the backend's words command, from the text typed in the box.
    expect(
      await screen.findByText(language === 'ur' ? 'پانچ ہزار روپے' : 'Five thousand rupees only'),
    ).toBeInTheDocument();
    expect(formsApi.amountWords).toHaveBeenCalledWith('5000', language);
    await waitFor(() => {
      expect(lastState(probe)).toMatchObject({ ready: true, warnings: [], needsConfirm: false });
    });
  });

  it("saves on F10 through the screen's own command with the origin assistant and the draft id", async () => {
    fakeVouchers();
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={VoucherCardForm}
        probe={probe}
        card={cardOf('receipt', {
          party: { text: 'a21', required: true },
          amount: { text: '5000', required: true },
          date: { text: '2026-10-10', required: true },
          narration: '',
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
    const [built, origin] = vi.mocked(vouchersApi.vouchersSave).mock.calls[0] ?? [];
    expect(built).toMatchObject({
      type: 'receipt',
      input: { account_id: 21, amount: '5000', date: '10-10-2026', collector_staff_id: null },
    });
    expect(origin).toEqual({ kind: 'assistant', draft_id: DRAFT_ID });
    expect(probe.saved[0]).toMatchObject({ action: 'receipt', code: null });
  });

  it('saves once even when F10 is pressed twice', async () => {
    fakeVouchers();
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={VoucherCardForm}
        probe={probe}
        card={cardOf('receipt', {
          party: { text: 'a21', required: true },
          amount: { text: '5000', required: true },
          date: { text: '2026-10-10', required: true },
        })}
      />,
    );
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    press('F10');
    await waitFor(() => {
      expect(probe.saved.length).toBeGreaterThan(0);
    });
    expect(vi.mocked(vouchersApi.vouchersSave)).toHaveBeenCalledTimes(1);
  });

  it('shows what the backend found under its box and is not ready', async () => {
    fakeVouchers();
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={VoucherCardForm}
        probe={probe}
        card={cardOf('receipt', {
          party: { text: 'a21', required: true },
          amount: { text: '5000.5', required: true },
          date: { text: '2026-10-10', required: true },
        })}
      />,
    );
    // The amount has a decimal point: the preview's error sits under the amount box, in words.
    expect(
      await screen.findByText(message(language, 'err-decimals-not-allowed')),
    ).toBeInTheDocument();
    expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'waiting');
  });

  it('moves with Enter from box to box and puts the cursor on the first missing box', async () => {
    fakeVouchers();
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={VoucherCardForm}
        probe={probe}
        autoFocusKey="amount"
        card={cardOf('receipt', {
          party: { text: 'a21', required: true },
          amount: { text: '', required: true },
          date: { text: '2026-10-10', required: true },
        })}
      />,
    );
    const amount = await screen.findByLabelText(message(language, 'vouchers-field-amount'));
    await waitFor(() => {
      expect(amount).toHaveFocus();
    });
    const user = userEvent.setup();
    await user.keyboard('7000');
    expect(probe.changes.at(-1)).toEqual(['amount', '7000']);
    await user.keyboard('{Enter}');
    // The cursor left the amount for the next box.
    expect(amount).not.toHaveFocus();
  });

  it('asks for the yes when the preview warns, and sends it with the save', async () => {
    fakeVouchers();
    // Rahim is owed 4,316; paying 9,000 is above it: the preview warns and the save needs the yes.
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={VoucherCardForm}
        probe={probe}
        card={cardOf('payment', {
          party: { text: 'a31', required: true },
          amount: { text: '9000', required: true },
          date: { text: '2026-10-10', required: true },
        })}
      />,
    );
    await waitFor(() => {
      expect(screen.getByTestId('confirm')).toHaveAttribute('data-state', 'confirm');
    });
    expect(lastState(probe)?.warnings).toContain('ERR_PAYMENT_ABOVE_PAYABLE');
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [built] = vi.mocked(vouchersApi.vouchersSave).mock.calls[0] ?? [];
    expect(built).toMatchObject({ type: 'payment', input: { confirm_cash_below_zero: true } });
  });

  it('keeps the card open and shows the refusal when the save is refused', async () => {
    fakeVouchers();
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={VoucherCardForm}
        probe={probe}
        card={cardOf('receipt', {
          party: { text: 'a21', required: true },
          amount: { text: '5000', required: true },
          date: { text: '2026-10-10', required: true },
        })}
      />,
    );
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    const { refusal } = await import('../helpers/ui-error');
    const { CommandError } = await import('../../src/shared/api');
    vi.mocked(vouchersApi.vouchersSave).mockRejectedValueOnce(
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
