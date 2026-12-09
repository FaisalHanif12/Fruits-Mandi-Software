// The edit card's shell (plan 113 D4, PRD FR-7.70, FR-7.95, FR-7.100), driven by a small وصولی family. The backend is
// played by mocks of the screen's own commands: `vouchers_open_for_edit`, `vouchers_edit_preview`, `vouchers_edit` and
// the reopen of a closed day. Every figure shown is what the preview sent back (the plan's E2E-76: وصولی 1 from 10,000 to
// 9,000, اکرم 3,880 debit, cash 57,484).

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { DraftCard } from '../../src/bindings/DraftCard';
import type { EditReview } from '../../src/bindings/EditReview';
import type { VoucherEditable } from '../../src/bindings/VoucherEditable';
import * as cardApi from '../../src/features/assistant/draft/edit/api';
import { VoucherEditFrame } from '../../src/features/assistant/draft/edit/VoucherEditFrame';
import { DateBox, MoneyBox } from '../../src/features/assistant/draft/forms/boxes';
import { valuesOf } from '../../src/features/assistant/draft/forms/fields';
import type { DraftFormProps } from '../../src/features/assistant/draft/forms/types';
import * as partnersApi from '../../src/features/partners/api';
import * as vouchersApi from '../../src/features/vouchers/api';
import { LANGUAGES } from '../../src/i18n';
import type { Language } from '../../src/i18n';
import { CommandError } from '../../src/shared/api';
import { useLanguageStore } from '../../src/shared/i18n';
import * as urduApi from '../../src/shared/urdu/api';
import { press } from '../helpers/app';
import {
  CardShell,
  DRAFT_ID,
  cardOf,
  fakeWords,
  lastState,
  newProbe,
} from '../helpers/draft-forms';
import { paisaForTest } from '../helpers/paisa';
import { message, renderIn, visible } from '../helpers/render';
import { suggestionsFor } from '../helpers/translit';

vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/assistant/draft/edit/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/assistant/draft/forms/api');

const paisa = (rupees: number) => paisaForTest(rupees * 100);

const SAVED: VoucherEditable = {
  row: {
    id: 7,
    voucher_type: 'receipt',
    entered_as: null,
    number: 1,
    entry_date: '2026-12-07',
    account: null,
    amount_paisa: paisa(10000),
    mode: 'cash',
    bank_account_id: null,
    cheque_no: '',
    cheque_date: null,
    expected_goods: '',
    narration: '',
    status: 'posted',
    version: 3,
    collector_staff_id: null,
    reason: '',
    cancel_reason: '',
    entry_id: 70,
    can_edit: true,
    can_cancel: true,
    locked_reason: null,
    needs_reopen: false,
    edited: null,
  },
  entry: {
    type: 'receipt',
    date: '07-12-2026',
    account_id: 21,
    amount: '10000',
    collector_staff_id: null,
    narration: null,
    confirm_cash_below_zero: false,
  } as unknown as VoucherEditable['entry'],
};

function reviewOf(changes: boolean, extra: Partial<EditReview> = {}): EditReview {
  return {
    entry_date: '2026-12-07',
    changes: changes
      ? [
          {
            place: {
              kind: 'entry',
              lot_no: null,
              lot_counter: null,
              item_ur: null,
              item_en: null,
              line_no: null,
              label_ur: null,
              label_en: null,
            },
            field: 'amount',
            before: { type: 'money', paisa: paisa(10000) },
            after: { type: 'money', paisa: paisa(9000) },
          },
        ]
      : [],
    effect: {
      parties: [],
      cash: { before_paisa: paisa(58484), after_paisa: paisa(57484), needs_confirm: false },
      partners: [],
      partners_locked: false,
    },
    reason_required: true,
    needs_reopen: false,
    ...extra,
  };
}

/** The smallest family: only the amount can change. The real families come from the new-entry forms. */
function ReceiptAmountEdit(props: DraftFormProps) {
  const v = valuesOf(props.card);
  return (
    <VoucherEditFrame
      {...props}
      fieldsShown={['amount']}
      boxes={(shown) => [
        {
          key: 'amount',
          required: true,
          node: (
            <MoneyBox
              name="amount"
              labelId="vouchers-field-amount"
              value={v['amount'] ?? ''}
              onChange={props.onChange}
              error={shown('amount')}
            />
          ),
        },
        {
          key: 'date',
          required: true,
          node: (
            <DateBox
              name="date"
              labelId="vouchers-field-date"
              value={v['date'] ?? ''}
              onChange={props.onChange}
            />
          ),
        },
      ]}
    />
  );
}

/** The edit card of وصولی 1: the amount was 10,000, the Owner said 9,000 (plan 113 D1: `old` beside `text`). */
function card(needsReopen = false): DraftCard {
  const base = cardOf('receipt', {
    amount: { text: '9000', required: true },
    date: { text: '2026-12-07', required: true },
  });
  const old: Record<string, string> = { amount: '10000', date: '2026-12-07' };
  return {
    ...base,
    mode: 'edit',
    entity_id: 7,
    fields: base.fields.map((field) => ({ ...field, old: old[field.key] })),
    edit: {
      entry: {
        key: 'vo7',
        action: 'receipt',
        id: 7,
        number: 1,
        date: '2026-12-07',
        name: null,
        amount: '10000',
      },
      version: 3,
      needs_reopen: needsReopen,
    },
  } as DraftCard;
}

/** The label of the sign box: its glossary word is wrapped in isolation marks, so it is matched without them. */
function signLabel(language: Language) {
  return (content: string) =>
    visible(content) === visible(message(language, 'assistant-draft-form-sign'));
}

function refusal(code: 'ERR_SIGN_WRONG', field: string): CommandError {
  return new CommandError({ ok: false, errors: [{ code, field, values: {} }], ref: '' });
}

beforeEach(() => {
  vi.clearAllMocks();
  fakeWords();
  vi.mocked(urduApi.translitSuggest).mockImplementation(({ text, direction }) =>
    Promise.resolve(suggestionsFor({}, text, direction)),
  );
  vi.mocked(vouchersApi.vouchersOpenForEdit).mockResolvedValue(SAVED);
  vi.mocked(vouchersApi.vouchersEditPreview).mockResolvedValue({
    errors: [],
    review: reviewOf(true),
  });
  vi.mocked(cardApi.vouchersEditFromCard).mockResolvedValue({
    voucher_id: 7,
    voucher_type: 'receipt',
    number: 1,
    entry_id: 71,
    new_balance: { amount_paisa: paisa(3880), side: 'dr' },
  });
  vi.mocked(partnersApi.partnersCodeStatus).mockResolvedValue({
    is_set: true,
    unlocked: true,
    wait_seconds: 0,
  });
  vi.mocked(cardApi.dayFixOpenFromCard).mockResolvedValue({
    token: 't-1',
    days: ['2026-12-07'],
    closed_up_to: null,
  });
  vi.mocked(cardApi.dayFixCloseFromCard).mockResolvedValue(
    {} as Awaited<ReturnType<typeof cardApi.dayFixCloseFromCard>>,
  );
});

const ready = () => screen.getByTestId('ready');

async function typeProof(language: Language) {
  const user = userEvent.setup();
  await user.type(
    screen.getByLabelText(message(language, 'assistant-draft-edit-reason')),
    'ghalti',
  );
  await user.type(screen.getByLabelText(signLabel(language)), 'adnan');
}

describe.each(LANGUAGES)('the edit card (%s)', (language) => {
  beforeEach(() => {
    useLanguageStore.setState({ language });
  });

  it('shows old and new and the effect, and has no date box', async () => {
    renderIn(language, <CardShell Form={ReceiptAmountEdit} probe={newProbe()} card={card()} />);
    const review = () => visible(document.querySelector('[data-edit-review]')?.textContent);
    await waitFor(() => {
      expect(review()).toContain('9,000');
    });
    expect(review()).toContain('10,000');
    expect(review()).toContain('57,484');
    expect(screen.queryByLabelText(message(language, 'vouchers-field-date'))).toBeNull();
    // The sign box is masked.
    expect(screen.getByLabelText(signLabel(language))).toHaveAttribute('type', 'password');
  });

  it('is ready only with the reason and the sign, and sends them only to the save', async () => {
    const probe = newProbe();
    renderIn(language, <CardShell Form={ReceiptAmountEdit} probe={probe} card={card()} />);
    await waitFor(() => {
      expect(vouchersApi.vouchersEditPreview).toHaveBeenCalled();
    });
    expect(ready()).toHaveAttribute('data-state', 'waiting');
    await typeProof(language);
    await waitFor(() => {
      expect(ready()).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    expect(cardApi.vouchersEditFromCard).toHaveBeenCalledWith(
      {
        id: 7,
        version: 3,
        entry: { ...SAVED.entry, amount: '9000', confirm_cash_below_zero: false },
        reason: 'ghalti',
        sign: 'adnan',
        confirm: false,
      },
      { kind: 'assistant', draft_id: DRAFT_ID, reason: 'ghalti', sign: 'adnan' },
    );
    // The review never gets the reason or the sign, and the card's own boxes never hold them.
    for (const [asked] of vi.mocked(vouchersApi.vouchersEditPreview).mock.calls) {
      expect(asked.reason).toBe('');
      expect(JSON.stringify(asked)).not.toContain('adnan');
    }
    expect(probe.changes).toEqual([]);
    expect(JSON.stringify(probe.card())).not.toContain('adnan');
    expect(cardApi.dayFixOpenFromCard).not.toHaveBeenCalled();
    expect(probe.saved[0]).toMatchObject({ number: 1, edited: true });
  });

  it('says the sign is wrong under its box and keeps the card', async () => {
    vi.mocked(cardApi.vouchersEditFromCard).mockRejectedValue(refusal('ERR_SIGN_WRONG', 'sign'));
    const probe = newProbe();
    renderIn(language, <CardShell Form={ReceiptAmountEdit} probe={probe} card={card()} />);
    await waitFor(() => {
      expect(vouchersApi.vouchersEditPreview).toHaveBeenCalled();
    });
    await typeProof(language);
    await waitFor(() => {
      expect(ready()).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    const box = screen.getByLabelText(signLabel(language)).closest('[data-box="edit_sign"]');
    await waitFor(() => {
      expect(
        within(box as HTMLElement).getByText(
          (content) => visible(content) === visible(message(language, 'err-sign-wrong')),
        ),
      ).toBeInTheDocument();
    });
    expect(probe.saved).toHaveLength(0);
  });

  it('reopens a closed day for the one save and closes it again', async () => {
    vi.mocked(vouchersApi.vouchersEditPreview).mockResolvedValue({
      errors: [],
      review: reviewOf(true, { needs_reopen: true }),
    });
    const probe = newProbe();
    renderIn(language, <CardShell Form={ReceiptAmountEdit} probe={probe} card={card()} />);
    await waitFor(() => {
      expect(vouchersApi.vouchersEditPreview).toHaveBeenCalled();
    });
    await typeProof(language);
    await waitFor(() => {
      expect(ready()).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const origin = { kind: 'assistant', draft_id: DRAFT_ID, reason: 'ghalti', sign: 'adnan' };
    expect(cardApi.dayFixOpenFromCard).toHaveBeenCalledWith(
      '2026-12-07',
      'ghalti',
      'adnan',
      origin,
    );
    expect(cardApi.dayFixCloseFromCard).toHaveBeenCalledWith('t-1', origin);
  });

  it('never saves an edit that changes nothing', async () => {
    vi.mocked(vouchersApi.vouchersEditPreview).mockResolvedValue({
      errors: [],
      review: reviewOf(false),
    });
    const probe = newProbe();
    renderIn(language, <CardShell Form={ReceiptAmountEdit} probe={probe} card={card()} />);
    await waitFor(() => {
      expect(vouchersApi.vouchersEditPreview).toHaveBeenCalled();
    });
    await typeProof(language);
    await screen.findByText(message(language, 'edit-review-none'));
    expect(lastState(probe)?.ready).toBe(false);
  });

  it('says why a locked entry cannot change', async () => {
    vi.mocked(vouchersApi.vouchersOpenForEdit).mockResolvedValue({
      ...SAVED,
      row: { ...SAVED.row, can_edit: false, locked_reason: 'month_closed' },
    });
    const probe = newProbe();
    renderIn(language, <CardShell Form={ReceiptAmountEdit} probe={probe} card={card()} />);
    await waitFor(() => {
      expect(
        visible(document.querySelector('[data-slot="assistant-edit-refused"]')?.textContent),
      ).toBe(visible(message(language, 'edit-locked-month-closed')));
    });
    await typeProof(language);
    expect(lastState(probe)?.ready).toBe(false);
  });

  it('asks the partner code first for a capital edit while it is locked', async () => {
    vi.mocked(partnersApi.partnersCodeStatus).mockResolvedValue({
      is_set: true,
      unlocked: false,
      wait_seconds: 0,
    });
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={ReceiptAmountEdit}
        probe={probe}
        card={{ ...card(), action: 'capital_in' }}
      />,
    );
    expect(
      await screen.findByText(message(language, 'partners-code-box-text')),
    ).toBeInTheDocument();
    expect(screen.queryByLabelText(signLabel(language))).toBeNull();
    expect(lastState(probe)?.ready).toBe(false);
  });

  it('asks the partner code on a capital edit, also while the section is open (W6)', async () => {
    vi.mocked(partnersApi.partnersCodeStatus).mockResolvedValue({
      is_set: true,
      unlocked: true,
      wait_seconds: 0,
    });
    vi.mocked(vouchersApi.vouchersEditPreview).mockResolvedValue({
      errors: [],
      review: reviewOf(true, { needs_reopen: true }),
    });
    const base = card();
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={ReceiptAmountEdit}
        probe={probe}
        card={{
          ...base,
          action: 'capital_in',
          edit: {
            entry: null,
            version: 3,
            needs_reopen: false,
            ...base.edit,
            needs_partner_code: true,
          },
        }}
      />,
    );
    const codeBox = () => document.querySelector<HTMLInputElement>('[data-box="edit_code"] input');
    await waitFor(() => {
      expect(codeBox()).toHaveAttribute('type', 'password');
    });
    await typeProof(language);
    // Not ready without the code.
    expect(lastState(probe)?.ready).toBe(false);
    const box = codeBox();
    if (box !== null) await userEvent.setup().type(box, '1234');
    await waitFor(() => {
      expect(ready()).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const mark = { kind: 'assistant', draft_id: DRAFT_ID, reason: 'ghalti', sign: 'adnan' };
    expect(cardApi.vouchersEditFromCard).toHaveBeenCalledWith(expect.anything(), {
      ...mark,
      code: '1234',
    });
    // The code goes only to the save that checks it, and never into a preview.
    expect(cardApi.dayFixOpenFromCard).toHaveBeenCalledWith('2026-12-07', 'ghalti', 'adnan', mark);
    expect(JSON.stringify(vi.mocked(vouchersApi.vouchersEditPreview).mock.calls)).not.toContain(
      '1234',
    );
  });
});
