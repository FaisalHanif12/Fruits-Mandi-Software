// An edit in the question panel, end to end through the real card shell and the real edit form (plan 113 D4, PRD
// FR-7.95): "کون سا؟" with the saved entries, the card of the one picked, the change saved with the reason and the sign,
// and the fixed words of a refusal in the chat. The backend is played by mocks of the commands.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { AskReply } from '../../src/bindings/AskReply';
import type { DraftCard } from '../../src/bindings/DraftCard';
import type { DraftEntryRef } from '../../src/bindings/DraftEntryRef';
import type { VoucherEditable } from '../../src/bindings/VoucherEditable';
import * as assistantApi from '../../src/features/assistant/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { useAssistantStore } from '../../src/features/assistant/store';
import * as vouchersApi from '../../src/features/vouchers/api';
import { LANGUAGES } from '../../src/i18n';
import * as editApi from '../../src/shared/edit/api';
import * as urduApi from '../../src/shared/urdu/api';
import replyReady from '../fixtures/assistant_reply_draft_ready.json';
import { press } from '../helpers/app';
import {
  boxOf,
  named,
  renderShellRouted,
  resetAssistantFakes,
  setLanguage,
} from '../helpers/assistant-shell';
import { fakeWords } from '../helpers/draft-forms';
import { paisaForTest } from '../helpers/paisa';
import { message, visible } from '../helpers/render';
import { suggestionsFor } from '../helpers/translit';

vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/edit/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/assistant/draft/forms/api');

const READY = replyReady as unknown as AskReply;
const money = (rupees: number) => paisaForTest(rupees * 100);

const ENTRY = (id: number, number: number): DraftEntryRef => ({
  key: `vo${String(id)}`,
  action: 'receipt',
  id,
  number,
  date: '2026-12-07',
  name: { name_ur: 'اکرم', name_en: 'Akram', tag: null, code: '0020' },
  amount: '10000',
});

/** "کون سا؟": two receipts of his today. */
const WHICH: DraftCard = {
  draft_id: 'pick-1',
  action: 'receipt',
  mode: 'edit',
  entity_id: null,
  fields: [],
  missing: ['entry'],
  question: {
    key: 'entry',
    ask: 'assistant-ask-which',
    choices: [
      { value: 'vo7', entry: ENTRY(7, 1) },
      { value: 'vo9', entry: ENTRY(9, 3) },
    ],
  },
  questions: [
    {
      key: 'entry',
      ask: 'assistant-ask-which',
      choices: [
        { value: 'vo7', entry: ENTRY(7, 1) },
        { value: 'vo9', entry: ENTRY(9, 3) },
      ],
    },
  ],
  edit: { entry: null, version: 0, needs_reopen: false, needs_partner_code: false },
};

/** The card of the one picked: 10,000 was saved, the Owner said 9,000. */
const CARD: DraftCard = {
  draft_id: 'edit-7',
  action: 'receipt',
  mode: 'edit',
  entity_id: 7,
  fields: [
    { key: 'party', text: 'a21', old: 'a21', source: 'saved', required: true },
    { key: 'amount', text: '9000', old: '10000', source: 'question', required: true },
    { key: 'date', text: '2026-12-07', old: '2026-12-07', source: 'saved', required: true },
    { key: 'narration', text: '', old: '', source: 'saved', required: false },
  ],
  missing: [],
  question: null,
  questions: [],
  edit: { entry: ENTRY(7, 1), version: 3, needs_reopen: false, needs_partner_code: false },
};

const SAVED = {
  row: {
    id: 7,
    voucher_type: 'receipt',
    number: 1,
    entry_date: '2026-12-07',
    version: 3,
    can_edit: true,
    locked_reason: null,
    needs_reopen: false,
  },
  entry: {
    type: 'receipt',
    date: '07-12-2026',
    account_id: 21,
    amount: '10000',
    collector_staff_id: null,
    narration: null,
  },
} as unknown as VoucherEditable;

const reply = (more: Partial<AskReply>): AskReply => ({ ...READY, ...more });

beforeEach(() => {
  resetAssistantFakes();
  useCardStore.getState().close();
  fakeWords();
  vi.mocked(urduApi.translitSuggest).mockImplementation(({ text, direction }) =>
    Promise.resolve(suggestionsFor({}, text, direction)),
  );
  vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue({} as never);
  vi.mocked(vouchersApi.vouchersOpenForEdit).mockResolvedValue(SAVED);
  vi.mocked(vouchersApi.vouchersEditPreview).mockResolvedValue({
    errors: [],
    review: {
      entry_date: '2026-12-07',
      changes: [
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
          before: { type: 'money', paisa: money(10000) },
          after: { type: 'money', paisa: money(9000) },
        },
      ],
      effect: { parties: [], cash: null, partners: [], partners_locked: false },
      reason_required: true,
      needs_reopen: false,
    },
  });
  vi.mocked(vouchersApi.vouchersEdit).mockResolvedValue({
    voucher_id: 7,
    number: 1,
    new_balance: null,
  } as unknown as Awaited<ReturnType<typeof vouchersApi.vouchersEdit>>);
});

afterEach(() => {
  useCardStore.getState().close();
  useAssistantStore.getState().reset();
});

async function ask(language: (typeof LANGUAGES)[number], answer: AskReply) {
  await renderShellRouted();
  vi.mocked(assistantApi.assistantAsk).mockResolvedValue(answer);
  const user = userEvent.setup();
  press('F1');
  await user.type(boxOf(language), 'wasooli ki raqam 9000 karo{Enter}');
  return user;
}

describe.each(LANGUAGES)('an edit in the question panel (%s)', (language) => {
  beforeEach(() => {
    setLanguage(language);
  });

  const cardRegion = () =>
    screen.findByRole('region', { name: message(language, 'assistant-draft-label') });
  const saveButton = (card: HTMLElement) =>
    within(card).queryByRole('button', {
      name: (name: string) => visible(name) === `${message(language, 'assistant-draft-save')}F10`,
    });

  it('asks which one, opens the card of the one picked and saves the change', async () => {
    const user = await ask(language, reply({ draft: WHICH }));
    const picking = await cardRegion();
    // Nothing to save until an entry is picked.
    expect(saveButton(picking)).toBeNull();
    const choices = within(picking).getAllByRole('button', { name: /07-12-2026/ });
    expect(choices).toHaveLength(2);

    vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue(reply({ draft: CARD }));
    const first = choices[0];
    if (first !== undefined) await user.click(first);
    expect(assistantApi.assistantDraftAnswer).toHaveBeenCalledWith(
      expect.objectContaining({ draft_id: 'pick-1', key: 'entry', choice: 'vo7' }),
    );

    const card = await cardRegion();
    const sign = await waitFor(() => {
      const box = card.querySelector<HTMLInputElement>('[data-box="edit_sign"] input');
      if (box === null) throw new Error('no sign box yet');
      return box;
    });
    expect(visible(card.querySelector('header h2')?.textContent)).toContain(
      visible(message(language, 'vouchers-type-receipt')),
    );
    // "Change: ...", never "New entry: ...".
    expect(visible(card.querySelector('header h2')?.textContent)).toMatch(
      language === 'ur' ? /^تبدیلی/ : /^Change/,
    );
    // The fixed header names the saved entry: its number and its day.
    expect(visible(card.querySelector('header h2')?.textContent)).toContain('07-12-2026');
    // The day of a saved entry never changes, so there is no date box.
    expect(card.querySelector('[data-box="date"]')).toBeNull();
    expect(saveButton(card)).toBeDisabled();

    const reason = card.querySelector<HTMLInputElement>('[data-box="edit_reason"] input');
    if (reason !== null) await user.type(reason, 'ghalti');
    await user.type(sign, 'adnan');
    await waitFor(() => {
      expect(saveButton(card)).toBeEnabled();
    });
    press('F10');
    await waitFor(() => {
      expect(vouchersApi.vouchersEdit).toHaveBeenCalledWith(
        expect.objectContaining({ id: 7, version: 3, reason: 'ghalti', sign: 'adnan' }),
        { kind: 'assistant', draft_id: 'edit-7', reason: 'ghalti', sign: 'adnan' },
      );
    });
    // The saved line says it was a change.
    await waitFor(() => {
      expect(
        within(card).queryByRole('button', { name: named(language, 'assistant-draft-another') }),
      ).not.toBeNull();
    });
    expect(editApi.dayFixOpen).not.toHaveBeenCalled();
    // The sign is nowhere in what the panel keeps.
    expect(JSON.stringify(useCardStore.getState().open)).not.toContain('adnan');
    expect(JSON.stringify(useAssistantStore.getState())).not.toContain('adnan');
  });

  it('says in fixed words why there is no card', async () => {
    const refused: AskReply = {
      ...READY,
      outcome: 'change_refused',
      edit_refusal: {
        error: { code: 'ERR_EDIT_DATE_FIXED', field: 'date', values: {} },
        entry: ENTRY(7, 1),
      },
    };
    delete refused.draft;
    await ask(language, refused);
    await waitFor(() => {
      expect(
        visible(document.querySelector('[data-slot="assistant-edit-refusal"]')?.textContent),
      ).toBe(visible(message(language, 'err-edit-date-fixed')));
    });
    expect(
      screen.getByRole('button', { name: named(language, 'assistant-open-entry') }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole('region', { name: message(language, 'assistant-draft-label') }),
    ).toBeNull();
  });
});
