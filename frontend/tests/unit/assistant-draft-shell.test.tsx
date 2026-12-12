// The entry card's shell in the question panel (plan 113 T3, PRD FR-7.94, FR-7.97, FR-7.98), from the backend's
// own draft fixtures, in the Urdu and the English app: a reply of outcome `draft` opens a card above the question
// box in the form size; its question is answered by a button or by typing; F10 saves with the form's own save; a
// save that needs a yes asks and starts on "Go back"; Esc and the leave button ask first when something was typed;
// a card ends after 30 minutes, on "new question", and when another write request comes; a language switch
// loses nothing. The small forms are replaced by a stand-in, so this tests the shell only.

import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { AskReply } from '../../src/bindings/AskReply';
import * as assistantApi from '../../src/features/assistant/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { DRAFT_IDLE_MS } from '../../src/features/assistant/draft/hooks';
import { useAssistantStore } from '../../src/features/assistant/store';
import { LANGUAGES } from '../../src/i18n';
import { DEFAULT_GROUPING, groupDigits } from '../../src/shared/format';
import answerChoice from '../fixtures/assistant_draft_answer_choice.json';
import answerText from '../fixtures/assistant_draft_answer_text.json';
import closed from '../fixtures/assistant_draft_close.json';
import replyAsksKind from '../fixtures/assistant_reply_draft_asks_kind.json';
import replyAsksParty from '../fixtures/assistant_reply_draft_asks_party.json';
import replyAsksWhich from '../fixtures/assistant_reply_draft_asks_which.json';
import replyReady from '../fixtures/assistant_reply_draft_ready.json';
import replyAnswered from '../fixtures/assistant_reply_answered.json';
import { fakeForm, resetFakeForm } from '../helpers/fake-card-form';
import { authState, press } from '../helpers/app';
import { REPLY_CHANGE_REFUSED } from '../helpers/assistant-real';
import {
  boxOf,
  named,
  panelOf,
  newClient,
  renderShellRouted,
  resetAssistantFakes,
  setLanguage,
} from '../helpers/assistant-shell';
import { message, visible } from '../helpers/render';

vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/assistant/draft/ActionForm', async () => {
  const { FakeForm } = await import('../helpers/fake-card-form');
  return { ActionForm: FakeForm };
});

const READY = replyReady as unknown as AskReply;
const ASKS_KIND = replyAsksKind as unknown as AskReply;
const ASKS_PARTY = replyAsksParty as unknown as AskReply;
const ASKS_WHICH = replyAsksWhich as unknown as AskReply;
const ANSWER_TEXT = answerText as unknown as AskReply;
const ANSWER_CHOICE = answerChoice as unknown as AskReply;

/** A button that carries its key badge (the F10 of the Save button) is named by its words and then the key. */
function namedWithKey(language: (typeof LANGUAGES)[number], id: string) {
  return (name: string) => visible(name) === `${message(language, id)}F10`;
}

/** The backend's answer fixture, said about another draft: the card in the store takes an answer of its own draft only. */
function forDraft(reply: AskReply, draftId: string): AskReply {
  if (reply.draft === undefined) return reply;
  return { ...reply, draft: { ...reply.draft, draft_id: draftId } };
}

beforeEach(() => {
  resetAssistantFakes();
  resetFakeForm();
  useCardStore.getState().close();
  vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue(closed as never);
});

afterEach(() => {
  useCardStore.getState().close();
  useAssistantStore.getState().reset();
  vi.useRealTimers();
});

/** Asks something and gets the reply: the card opens. */
async function askFor(language: (typeof LANGUAGES)[number], reply: AskReply) {
  await renderShellRouted();
  vi.mocked(assistantApi.assistantAsk).mockResolvedValue(reply);
  const user = userEvent.setup();
  press('F1');
  await user.type(boxOf(language), 'akram se 5000 wasooli{Enter}');
  const card = await screen.findByRole('region', {
    name: message(language, 'assistant-draft-label'),
  });
  return { user, card };
}

describe.each(LANGUAGES)('the entry card (%s)', (language) => {
  beforeEach(() => {
    setLanguage(language);
  });

  // Plan 114 17.6 F2: an amount above the limit gets no card: one line, and the full form to write it in.
  it('says an amount is too large in one line with the full form, and opens no card (plan 114 17.6)', async () => {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue({
      ...REPLY_CHANGE_REFUSED,
      edit_refusal: {
        error: {
          code: 'ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT',
          field: 'amount',
          values: { reason: 'named', amount_paisa: 2000000000, limit_paisa: 1000000000 },
        },
        entry: null,
      },
    });
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'akram se 20000000 wasooli{Enter}');
    // The line names the figure and the limit.
    const words = visible(
      message(language, 'err-assistant-amount-above-limit', {
        reason: 'named',
        amount: '20,000,000',
        limit: '10,000,000',
      }),
    );
    expect(await screen.findByText((content) => visible(content) === words)).toBeInTheDocument();
    expect(
      screen.getByRole('button', { name: message(language, 'assistant-line-full-form') }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole('region', { name: message(language, 'assistant-draft-label') }),
    ).not.toBeInTheDocument();
  });

  // Plan 114 18: with no open trip there is no card; one button opens the new trip's card.
  it.each([
    ['ERR_ASSISTANT_NO_OPEN_TRIP', 'market_trips', 'trip_new', 'trips-new'],
    ['ERR_ASSISTANT_NO_OPEN_GARDEN', 'gardens', 'garden_new', 'gardens-new'],
  ] as const)('offers to make a new one first (%s)', async (code, screenName, start, label) => {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue({
      ...REPLY_CHANGE_REFUSED,
      entry_route: { screen: screenName, party: null, start },
      edit_refusal: { error: { code, field: null, values: {} }, entry: null },
    });
    vi.mocked(assistantApi.assistantDraftStart).mockResolvedValue(READY);
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'safar ka kharcha 500{Enter}');
    const make = await screen.findByRole('button', { name: message(language, label) });
    // It stands in place of the full form button.
    expect(
      screen.queryByRole('button', { name: message(language, 'assistant-line-full-form') }),
    ).not.toBeInTheDocument();
    await user.click(make);
    expect(assistantApi.assistantDraftStart).toHaveBeenCalledWith(
      expect.objectContaining({ action: start }),
    );
  });

  // Plan 114 17.6: an unusual amount is checked once before the card is ready; Save waits for the answer.
  it('asks "is this amount right?" with the amount, and keeps Save off until he answers (plan 114 17.6)', async () => {
    const base = READY.draft;
    if (base === undefined) throw new Error('the fixture has no card');
    const check = {
      key: 'amount_check',
      ask: 'assistant-ask-amount-check',
      choices: [{ value: 'yes' }, { value: 'no' }],
    };
    const asking: AskReply = {
      ...READY,
      draft: { ...base, missing: ['amount_check'], question: check, questions: [check] },
    };
    const { user, card } = await askFor(language, asking);
    const amount = base.fields.find((field) => field.key === 'amount')?.text ?? '';
    expect(visible(card.textContent)).toContain(
      visible(
        message(language, 'assistant-ask-amount-check-amount', {
          amount: groupDigits(amount, DEFAULT_GROUPING),
        }),
      ),
    );
    expect(
      within(card).getByRole('button', { name: namedWithKey(language, 'assistant-draft-save') }),
    ).toBeDisabled();
    vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue(READY);
    await user.click(
      within(card).getByRole('button', {
        name: message(language, 'assistant-draft-choice-amount-yes'),
      }),
    );
    expect(assistantApi.assistantDraftAnswer).toHaveBeenCalledWith(
      expect.objectContaining({ key: 'amount_check', choice: 'yes' }),
    );
  });

  // Plan 114 17.6: one press, not two. The amount check's yes is also the yes to the warning about the amount; Save
  // is then one press more.
  it('takes the amount check as the yes to the warning about the amount (plan 114 17.6)', async () => {
    const base = READY.draft;
    if (base === undefined) throw new Error('the fixture has no card');
    fakeForm.needsConfirm = true;
    fakeForm.warnings = ['extra_credit'];
    fakeForm.onlyAboutAmount = true;
    const check = {
      key: 'amount_check',
      ask: 'assistant-ask-amount-check',
      choices: [{ value: 'yes' }, { value: 'no' }],
    };
    const { user, card } = await askFor(language, {
      ...READY,
      draft: { ...base, missing: ['amount_check'], question: check, questions: [check] },
    });
    expect(
      within(card).queryByRole('button', { name: message(language, 'assistant-line-yes') }),
    ).not.toBeInTheDocument();
    vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue(READY);
    await user.click(
      within(card).getByRole('button', {
        name: message(language, 'assistant-draft-choice-amount-yes'),
      }),
    );
    await waitFor(() => {
      expect(
        within(card).getByRole('button', { name: namedWithKey(language, 'assistant-draft-save') }),
      ).toBeEnabled();
    });
    expect(
      within(card).queryByRole('button', { name: message(language, 'assistant-line-yes') }),
    ).not.toBeInTheDocument();
    press('F10');
    await waitFor(() => {
      expect(fakeForm.saves).toEqual([true]);
    });
  });

  // Plan 114 17.6: "no" empties the amount, and the cursor goes to it to be typed again.
  it('puts the cursor on the amount when he says it is not right (plan 114 17.6)', async () => {
    const base = READY.draft;
    if (base === undefined) throw new Error('the fixture has no card');
    const check = {
      key: 'amount_check',
      ask: 'assistant-ask-amount-check',
      choices: [{ value: 'yes' }, { value: 'no' }],
    };
    const { user, card } = await askFor(language, {
      ...READY,
      draft: { ...base, missing: ['amount_check'], question: check, questions: [check] },
    });
    const again = { key: 'amount', ask: 'assistant-ask-amount', choices: [] };
    vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue({
      ...READY,
      draft: {
        ...base,
        fields: base.fields.map((field) =>
          field.key === 'amount' ? { ...field, text: '' } : field,
        ),
        missing: ['amount'],
        question: again,
        questions: [again],
      },
    });
    await user.click(
      within(card).getByRole('button', {
        name: message(language, 'assistant-draft-choice-amount-no'),
      }),
    );
    await waitFor(() => {
      const box = card.querySelector('[data-draft-question="amount"] input');
      expect(box).not.toBeNull();
      expect(box).toHaveFocus();
    });
  });

  // PRD FR-7.97 (v1.71), plan 114 Section 5: the line and its buttons never scroll away; only the body scrolls.
  // jsdom has no layout, so the structure is pinned: the line is in the fixed header, the buttons in the fixed footer.
  it('keeps the line, Save and Never mind out of the only part that scrolls (plan 114 C4)', async () => {
    const { card } = await askFor(language, READY);
    const body = card.querySelector<HTMLElement>('[data-slot="assistant-draft-body"]');
    expect(body).toHaveClass('overflow-y-auto', 'min-h-0', 'flex-1');
    expect(card.querySelectorAll('[class*="overflow-"]')).toHaveLength(1);
    const save = within(card).getByRole('button', {
      name: namedWithKey(language, 'assistant-draft-save'),
    });
    const leave = within(card).getByRole('button', {
      name: named(language, 'assistant-draft-leave'),
    });
    for (const fixed of [save, leave, boxOf(language)]) {
      expect(body).not.toContainElement(fixed);
    }
    expect(save.closest('footer')).toHaveClass('shrink-0');
    expect(card.querySelector('header')).toHaveClass('shrink-0');
    expect(card.querySelector('header [data-slot="assistant-draft-line"]')).not.toBeNull();
    expect(card).not.toContainElement(boxOf(language));
  });

  it('opens as a centred card over the dimmed conversation, with no line in the chat (plan 114 D1 to D4)', async () => {
    const { card } = await askFor(language, READY);
    const panel = panelOf(language);
    // The panel keeps the size the Owner had; while he writes it is only widened a little (plan 114 Section 16 D2).
    expect(panel.dataset['size']).toBe('normal');
    expect(panel.dataset['writing']).toBe('');
    // The card stands over the conversation, which is dimmed and out of reach behind it.
    const area = card.parentElement;
    expect(area).toHaveClass('scrim-soft', 'items-center', 'justify-center');
    expect(area?.previousElementSibling).toHaveAttribute('inert');
    expect(card).toHaveClass('max-w-dialog');
    // The card is the reply: the assistant says nothing in the chat.
    expect(panel.querySelector('[aria-live="polite"]')).toBeNull();
    // Its heading says the kind, its line the amount, and no heading of a form.
    const kind = message(language, 'vouchers-type-receipt');
    const title = card.querySelector('[data-slot="assistant-draft-title"]');
    expect(visible(title?.textContent)).toBe(
      visible(message(language, 'assistant-draft-title-new-entry', { kind })),
    );
    const line = card.querySelector('[data-slot="assistant-draft-line"]');
    expect(visible(line?.textContent)).toContain('5,000');
    // No box of the entry is in the panel: the form draws only what the entry does (plan 114 acceptance 3).
    expect(within(card).queryByRole('textbox')).toBeNull();
    expect(within(card).getByTestId('fake-party')).toHaveTextContent('a20');
    expect(within(card).getByTestId('fake-effect')).toHaveTextContent('5000');
    // The question box is still under the card, in the same panel.
    expect(boxOf(language)).toBeVisible();
  });

  // Plan 114 S8: a kind that was not said ("anas se 5000") is a card of its own that only asks it. It is never ready,
  // has no form, no Save and no screen to open: the three buttons are the only way on.
  it('a card that asks the kind has only its question: no Save, no full form, no "unsupported" (plan 114 S8)', async () => {
    const base = ASKS_KIND.draft;
    if (base === undefined) throw new Error('the fixture has no card');
    const entry: AskReply = {
      ...ASKS_KIND,
      draft: {
        ...base,
        action: 'entry',
        missing: ['type'],
        question: {
          key: 'type',
          ask: 'assistant-ask-type',
          choices: [{ value: 'receipt' }, { value: 'payment' }, { value: 'advance' }],
        },
        questions: [
          {
            key: 'type',
            ask: 'assistant-ask-type',
            choices: [{ value: 'receipt' }, { value: 'payment' }, { value: 'advance' }],
          },
        ],
      },
    };
    const { user, card } = await askFor(language, entry);
    expect(
      within(card).queryByRole('button', { name: namedWithKey(language, 'assistant-draft-save') }),
    ).toBeNull();
    expect(
      within(card).queryByRole('button', { name: named(language, 'assistant-line-full-form') }),
    ).toBeNull();
    expect(within(card).queryByText(message(language, 'assistant-draft-unsupported'))).toBeNull();
    expect(
      within(card).getByText(
        (content) => visible(content) === visible(message(language, 'assistant-ask-type')),
      ),
    ).toBeInTheDocument();
    vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue(
      forDraft(ANSWER_CHOICE, base.draft_id),
    );
    await user.click(
      within(card).getByRole('button', { name: named(language, 'vouchers-type-payment') }),
    );
    expect(vi.mocked(assistantApi.assistantDraftAnswer).mock.calls[0]?.[0]).toMatchObject({
      key: 'type',
      choice: 'payment',
    });
  });

  // Plan 114 E6: "bijli ka kharcha 1200 kar do" may be a new expense or the saved one changed. While the card asks,
  // nothing saves it, though the form itself has every box it needs.
  it('while "new, or change the saved one?" is open, Save and F10 are off (plan 114 E6)', async () => {
    const base = READY.draft;
    if (base === undefined) throw new Error('the fixture has no card');
    const asking: AskReply = {
      ...READY,
      draft: {
        ...base,
        missing: ['mode'],
        question: {
          key: 'mode',
          ask: 'assistant-ask-new-or-edit',
          choices: [{ value: 'new' }, { value: 'edit' }],
        },
        questions: [
          {
            key: 'mode',
            ask: 'assistant-ask-new-or-edit',
            choices: [{ value: 'new' }, { value: 'edit' }],
          },
        ],
      },
    };
    const { card } = await askFor(language, asking);
    const save = within(card).getByRole('button', {
      name: namedWithKey(language, 'assistant-draft-save'),
    });
    expect(save).toBeDisabled();
    press('F10');
    expect(fakeForm.saves).toEqual([]);
    expect(
      within(card).getByRole('button', {
        name: named(language, 'assistant-draft-choice-mode-edit'),
      }),
    ).toBeEnabled();
  });

  // Plan 114 S19: "akram ka bakaya batao aur 5000 wasooli likh do" asks and writes in one message. The reply is a draft
  // that also carries the answer: both show, and a short window keeps the answer in view beside the line.
  it('shows the answer and the line when one message asks and writes (plan 114 S19)', async () => {
    const both: AskReply = { ...READY, answer: (replyAnswered as unknown as AskReply).answer };
    const { card } = await askFor(language, both);
    const panel = panelOf(language);
    expect(card.querySelector('[data-slot="assistant-draft-line"]')).not.toBeNull();
    // The answer's own words and its figure are in the conversation, with the line of what was prepared.
    await waitFor(() => {
      expect(visible(panel.textContent)).toContain('2,880');
    });
    // Nothing dims the answer the Owner asked for, and it can still be read and scrolled.
    expect(card.parentElement).not.toHaveClass('scrim-soft');
    expect(card.parentElement?.previousElementSibling).not.toHaveAttribute('inert');
  });

  // Plan 114 D8: a vague message leaves several things to ask; they stand one under the other in a wider card, each is
  // answered by its own key, and the card is compact again when only one is left.
  it('asks every open thing at once in a wider card, and narrows as they are answered (plan 114 D8)', async () => {
    const base = READY.draft;
    if (base === undefined) throw new Error('the fixture has no card');
    const party = { key: 'party', ask: 'assistant-ask-party', choices: [] };
    const amount = { key: 'amount', ask: 'assistant-ask-amount', choices: [] };
    const empty = base.fields.map((field) =>
      field.key === 'party' || field.key === 'amount' ? { ...field, text: '' } : field,
    );
    const vague: AskReply = {
      ...READY,
      draft: {
        ...base,
        fields: empty,
        missing: ['party', 'amount'],
        question: party,
        questions: [party, amount],
      },
    };
    const { user, card } = await askFor(language, vague);
    expect(card).toHaveClass('max-w-entry-list');
    const asked = card.querySelectorAll('[data-draft-question]');
    expect(asked).toHaveLength(2);
    // The second may be answered first.
    vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue({
      ...vague,
      draft: {
        ...base,
        fields: empty.map((field) => (field.key === 'amount' ? { ...field, text: '5000' } : field)),
        missing: ['party'],
        question: party,
        questions: [party],
      },
    });
    const second = asked[1];
    if (!(second instanceof HTMLElement)) throw new Error('The card asks two things.');
    await user.type(within(second).getByRole('textbox'), '5000{Enter}');
    expect(assistantApi.assistantDraftAnswer).toHaveBeenCalledWith(
      expect.objectContaining({ draft_id: 'd-7a1f', key: 'amount', text: '5000' }),
    );
    await waitFor(() => {
      expect(card.querySelectorAll('[data-draft-question]')).toHaveLength(1);
    });
    expect(card).toHaveClass('max-w-dialog');
  });

  it('puts the cursor on what the card asks, and the cross leaves it unsaved (plan 114 D4, D6)', async () => {
    const base = READY.draft;
    if (base === undefined) throw new Error('the fixture has no card');
    const { user, card } = await askFor(language, {
      ...READY,
      draft: {
        ...base,
        missing: ['mode'],
        question: {
          key: 'mode',
          ask: 'assistant-ask-new-or-edit',
          choices: [{ value: 'new' }, { value: 'edit' }],
        },
        questions: [
          {
            key: 'mode',
            ask: 'assistant-ask-new-or-edit',
            choices: [{ value: 'new' }, { value: 'edit' }],
          },
        ],
      },
    });
    expect(
      within(card).getByRole('button', {
        name: named(language, 'assistant-draft-choice-mode-new'),
      }),
    ).toHaveFocus();
    await user.click(
      within(card).getByRole('button', {
        name: message(language, 'assistant-draft-card-close'),
      }),
    );
    await waitFor(() => {
      expect(useCardStore.getState().open).toBeNull();
    });
    expect(fakeForm.saves).toEqual([]);
  });

  // The entry was locked or cancelled after the question: the same card goes on asking, with the reason under it.
  it('a refused "change the saved one" says why and the card goes on asking (plan 114 E6)', async () => {
    const base = READY.draft;
    if (base === undefined) throw new Error('the fixture has no card');
    const asking: AskReply = {
      ...READY,
      draft: {
        ...base,
        missing: ['mode'],
        question: {
          key: 'mode',
          ask: 'assistant-ask-new-or-edit',
          choices: [{ value: 'new' }, { value: 'edit' }],
        },
        questions: [
          {
            key: 'mode',
            ask: 'assistant-ask-new-or-edit',
            choices: [{ value: 'new' }, { value: 'edit' }],
          },
        ],
      },
    };
    const { user, card } = await askFor(language, asking);
    vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue({
      ...asking,
      edit_refusal: {
        error: { code: 'ERR_EDIT_NOT_ALLOWED', field: 'entry', values: { rule: 'locked' } },
        entry: null,
      },
    });
    await user.click(
      within(card).getByRole('button', {
        name: named(language, 'assistant-draft-choice-mode-edit'),
      }),
    );
    const why = visible(message(language, 'assistant-draft-edit-locked'));
    await waitFor(() => {
      expect(within(card).getByText((content) => visible(content) === why)).toBeInTheDocument();
    });
    expect(
      within(card).getByRole('button', {
        name: named(language, 'assistant-draft-choice-mode-new'),
      }),
    ).toBeEnabled();
    expect(useCardStore.getState().open?.card.draft_id).toBe(base.draft_id);
  });

  // Plan 114 E6: "change the saved one" ends the card that asked; the backend answers with another card (a new draft).
  it('"change the saved one" puts the saved entry\'s card in the place of the one that asked (plan 114 E6)', async () => {
    const base = READY.draft;
    if (base === undefined) throw new Error('the fixture has no card');
    const asking: AskReply = {
      ...READY,
      draft: {
        ...base,
        missing: ['mode'],
        question: {
          key: 'mode',
          ask: 'assistant-ask-new-or-edit',
          choices: [{ value: 'new' }, { value: 'edit' }],
        },
        questions: [
          {
            key: 'mode',
            ask: 'assistant-ask-new-or-edit',
            choices: [{ value: 'new' }, { value: 'edit' }],
          },
        ],
      },
    };
    const { user, card } = await askFor(language, asking);
    vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue({
      ...READY,
      draft: { ...base, draft_id: 'd-edit' },
    });
    await user.click(
      within(card).getByRole('button', {
        name: named(language, 'assistant-draft-choice-mode-edit'),
      }),
    );
    await waitFor(() => {
      expect(useCardStore.getState().open?.card.draft_id).toBe('d-edit');
    });
    expect(useCardStore.getState().waiting).toBeNull();
  });

  it('asks the question with buttons, sends the value of a button, and the card goes on without it', async () => {
    const { user, card } = await askFor(language, ASKS_KIND);
    vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue(
      forDraft(ANSWER_CHOICE, 'd-7a21'),
    );
    const shop = within(card).getByRole('button', {
      name: named(language, 'assistant-draft-choice-kind-shop'),
    });
    expect(
      within(card).getByRole('button', {
        name: named(language, 'assistant-draft-choice-kind-partner-return'),
      }),
    ).toBeEnabled();
    await user.click(shop);
    expect(assistantApi.assistantDraftAnswer).toHaveBeenCalledWith({
      conversation_id: expect.any(String) as string,
      draft_id: 'd-7a21',
      key: 'kind',
      text: null,
      choice: 'shop',
    });
    // The backend's next card has no question: the buttons are gone.
    await waitFor(() => {
      expect(
        within(card).queryByRole('button', {
          name: named(language, 'assistant-draft-choice-kind-shop'),
        }),
      ).toBeNull();
    });
  });

  it('asks a typed question and sends what was typed as text', async () => {
    const { user, card } = await askFor(language, ASKS_PARTY);
    vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue(ANSWER_TEXT);
    expect(visible(card.textContent)).toContain(
      visible(message(language, 'assistant-draft-ask-party')),
    );
    await user.type(
      within(card).getByRole('textbox', {
        name: message(language, 'assistant-draft-answer-label'),
      }),
      'akram{Enter}',
    );
    expect(assistantApi.assistantDraftAnswer).toHaveBeenCalledWith({
      conversation_id: expect.any(String) as string,
      draft_id: 'd-7a20',
      key: 'party',
      text: 'akram',
      choice: null,
    });
  });

  // Plan 114 S2: a missing value is one small box, alone under the line; Save waits until it is answered.
  it('shows a missing value as one small box alone, and Save waits (plan 114 S2)', async () => {
    const { card } = await askFor(language, ASKS_PARTY);
    expect(within(card).getAllByRole('textbox')).toHaveLength(1);
    expect(
      within(card).getByRole('textbox', {
        name: message(language, 'assistant-draft-answer-label'),
      }),
    ).toBeInTheDocument();
    // Nothing is said yet but the kind, which the heading has: no empty line stands above the question.
    expect(card.querySelector('[data-slot="assistant-draft-line"]')).toBeNull();
    expect(
      within(card).getByRole('button', { name: namedWithKey(language, 'assistant-draft-save') }),
    ).toBeDisabled();
  });

  it('lists the matches of "which one" with their names and sends the key of the one chosen', async () => {
    const { user, card } = await askFor(language, ASKS_WHICH);
    vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue(
      forDraft(ANSWER_CHOICE, 'd-7a22'),
    );
    const first = within(card)
      .getAllByRole('button')
      .find((button) => button.textContent.includes('0020'));
    if (first === undefined) throw new Error('no button with the code 0020');
    await user.click(first);
    expect(assistantApi.assistantDraftAnswer).toHaveBeenCalledWith(
      expect.objectContaining({ draft_id: 'd-7a22', key: 'party', choice: 'a20', text: null }),
    );
  });

  it('F10 saves with the form’s own save, no yes given, and then says what was saved (plan 114 C4: a double press saves once)', async () => {
    const { user, card } = await askFor(language, READY);
    await waitFor(() => {
      expect(
        within(card).getByRole('button', { name: namedWithKey(language, 'assistant-draft-save') }),
      ).toHaveFocus();
    });
    press('F10');
    await waitFor(() => {
      expect(fakeForm.saves).toEqual([false]);
    });
    // The saved line: the number, the new balance and the cash after, all from the save.
    await waitFor(() => {
      expect(visible(card.textContent)).toContain(
        visible(message(language, 'assistant-draft-saved', { action: 'receipt', number: '14' })),
      );
    });
    expect(visible(card.textContent)).toContain(
      visible(message(language, 'assistant-draft-saved-cash')),
    );
    // Pressing it again saves nothing more: a draft saves once.
    press('F10');
    expect(fakeForm.saves).toEqual([false]);
    // "Another one" takes the card away and the panel goes back to its size.
    await user.click(
      within(card).getByRole('button', { name: named(language, 'assistant-draft-another') }),
    );
    expect(
      screen.queryByRole('region', { name: message(language, 'assistant-draft-label') }),
    ).toBeNull();
    expect(panelOf(language).dataset['size']).toBe('normal');
    expect(panelOf(language).dataset['writing']).toBeUndefined();
  });

  // PRD FR-7.99, plan 114 Section 5.4: a warned entry is saved only after the Owner's own "ہاں، پھر بھی", which is on
  // the line of the warning. Until then Save and F10 do nothing.
  it('saves a warned entry only after the yes on the warning line (plan 114 Section 5.4)', async () => {
    fakeForm.needsConfirm = true;
    fakeForm.warnings = ['ERR_RECEIPT_EXCEEDS_DUES'];
    const { user, card } = await askFor(language, READY);
    const yes = await within(card).findByRole('button', {
      name: named(language, 'assistant-line-yes'),
    });
    // The button is on the warning's own line, and the focus starts on it.
    expect(within(card).getByTestId('fake-warning').closest('[role="status"]')).toContainElement(
      yes,
    );
    await waitFor(() => {
      expect(yes).toHaveFocus();
    });
    const save = within(card).getByRole('button', {
      name: namedWithKey(language, 'assistant-draft-save'),
    });
    expect(save).toBeDisabled();
    press('F10');
    expect(fakeForm.saves).toEqual([]);
    await user.click(yes);
    expect(visible(card.textContent)).toContain(
      visible(message(language, 'assistant-line-yes-given')),
    );
    await user.click(save);
    await waitFor(() => {
      expect(fakeForm.saves).toEqual([true]);
    });
  });

  it('takes the yes back when the entry changes, because the warning may be another one', async () => {
    fakeForm.needsConfirm = true;
    fakeForm.warnings = ['ERR_RECEIPT_EXCEEDS_DUES'];
    const { user, card } = await askFor(language, READY);
    await user.click(
      await within(card).findByRole('button', { name: named(language, 'assistant-line-yes') }),
    );
    expect(
      within(card).queryByRole('button', { name: named(language, 'assistant-line-yes') }),
    ).toBeNull();
    // The backend's next card (the Owner corrected the amount in the chat) is a different entry.
    act(() => {
      const now = useCardStore.getState().open;
      if (now === null) throw new Error('no card');
      useCardStore.getState().setField('amount', '9000', Date.now());
    });
    await waitFor(() => {
      expect(
        within(card).getByRole('button', { name: named(language, 'assistant-line-yes') }),
      ).toBeEnabled();
    });
    expect(
      within(card).getByRole('button', { name: namedWithKey(language, 'assistant-draft-save') }),
    ).toBeDisabled();
  });

  // Plan 114 C10: a refused save keeps the line, filled, and a second press can save.
  it('keeps the card and says nothing was saved when the save is refused (plan 114 C10)', async () => {
    fakeForm.failNext = true;
    const { card } = await askFor(language, READY);
    await waitFor(() => {
      expect(
        within(card).getByRole('button', { name: namedWithKey(language, 'assistant-draft-save') }),
      ).toHaveFocus();
    });
    press('F10');
    await waitFor(() => {
      expect(fakeForm.saves).toEqual([false]);
    });
    // Still open, still filled; a second press can save.
    expect(within(card).getByTestId('fake-effect')).toHaveTextContent('5000');
    press('F10');
    await waitFor(() => {
      expect(fakeForm.saves).toEqual([false, false]);
    });
  });

  it('leaves with one press of Never mind or Esc, and tells the backend it was left', async () => {
    const { user, card } = await askFor(language, READY);
    await user.click(
      within(card).getByRole('button', { name: named(language, 'assistant-draft-leave') }),
    );
    expect(assistantApi.assistantDraftClose).toHaveBeenCalledWith({
      draft_id: 'd-7a1f',
      outcome: 'left',
    });
    expect(
      screen.queryByRole('region', { name: message(language, 'assistant-draft-label') }),
    ).toBeNull();
    // The panel goes back to the size it had (plan 114 Section 5.7).
    expect(panelOf(language).dataset['size']).toBe('normal');
  });

  // Plan 114 C6 and C13: a language switch redraws the line in the other language and loses nothing.
  it('redraws the line in the other language and loses nothing (plan 114 C6, C13)', async () => {
    await askFor(language, READY);
    const other = language === 'ur' ? 'en' : 'ur';
    setLanguage(other);
    const again = await screen.findByRole('region', {
      name: message(other, 'assistant-draft-label'),
    });
    const title = again.querySelector('[data-slot="assistant-draft-title"]');
    expect(visible(title?.textContent)).toContain(visible(message(other, 'vouchers-type-receipt')));
    const line = again.querySelector('[data-slot="assistant-draft-line"]');
    expect(visible(line?.textContent)).toContain('5,000');
    expect(within(again).getByTestId('fake-effect')).toHaveTextContent('5000');
    expect(useCardStore.getState().open?.card.draft_id).toBe('d-7a1f');
  });

  // Plan 114 C7: the app locks with an unsaved line open. It is closed (the backend is told), nothing is saved, and the
  // panel goes back to its size.
  it('closes an unsaved line and saves nothing when the app locks (plan 114 C7)', async () => {
    const client = newClient();
    await renderShellRouted(client);
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue(READY);
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'akram se 5000 wasooli{Enter}');
    await screen.findByRole('region', { name: message(language, 'assistant-draft-label') });
    act(() => {
      client.setQueryData(['auth_status'], authState({ locked: true }));
    });
    await waitFor(() => {
      expect(useCardStore.getState().open).toBeNull();
    });
    expect(assistantApi.assistantDraftClose).toHaveBeenCalledWith({
      draft_id: 'd-7a1f',
      outcome: 'expired',
    });
    expect(fakeForm.saves).toEqual([]);
    expect(useAssistantStore.getState().open).toBe(false);
  });

  it('ends after 30 minutes untouched and says so, and tells the backend it expired', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { card } = await askFor(language, READY);
    act(() => {
      vi.advanceTimersByTime(DRAFT_IDLE_MS + 60_000);
    });
    await waitFor(() => {
      expect(visible(card.textContent)).toContain(
        visible(message(language, 'assistant-draft-expired')),
      );
    });
    expect(assistantApi.assistantDraftClose).toHaveBeenCalledWith({
      draft_id: 'd-7a1f',
      outcome: 'expired',
    });
  });

  it('ends with the conversation: "new question" takes the card away', async () => {
    const { user, card } = await askFor(language, READY);
    await user.click(
      within(panelOf(language)).getByRole('button', {
        name: named(language, 'assistant-new-conversation'),
      }),
    );
    expect(card).not.toBeInTheDocument();
    expect(assistantApi.assistantDraftClose).toHaveBeenCalledWith({
      draft_id: 'd-7a1f',
      outcome: 'expired',
    });
  });

  it('asks before a second write request takes the place of a card that is not saved (plan 114 C5)', async () => {
    const { user, card } = await askFor(language, READY);
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue(ASKS_KIND);
    await user.type(boxOf(language), 'kharcha add karo{Enter}');
    await waitFor(() => {
      expect(visible(panelOf(language).textContent)).toContain(
        visible(message(language, 'assistant-draft-waiting')),
      );
    });
    // Back keeps the first card.
    await user.click(
      within(panelOf(language)).getByRole('button', {
        name: named(language, 'assistant-draft-waiting-no'),
      }),
    );
    expect(card).toBeInTheDocument();
    // The WAITING draft is the one that is over, so the backend is told it; the first is not (finding 12).
    expect(assistantApi.assistantDraftClose).toHaveBeenCalledWith({
      draft_id: 'd-7a21',
      outcome: 'left',
    });
    expect(assistantApi.assistantDraftClose).not.toHaveBeenCalledWith({
      draft_id: 'd-7a1f',
      outcome: 'left',
    });
    // Leave it: the first card goes (told to the backend) and the second opens.
    await user.type(boxOf(language), 'kharcha add karo{Enter}');
    await user.click(
      await within(panelOf(language)).findByRole('button', {
        name: named(language, 'assistant-draft-waiting-yes'),
      }),
    );
    expect(assistantApi.assistantDraftClose).toHaveBeenCalledWith({
      draft_id: 'd-7a1f',
      outcome: 'left',
    });
    expect(useCardStore.getState().open?.card.draft_id).toBe('d-7a21');
  });
});

// No form of any action scrolls by itself or squeezes its own height: only the card's body scrolls (PRD FR-7.97).
describe('the forms of the entry card', () => {
  const folder = path.resolve(__dirname, '../../src/features/assistant/draft/forms');
  const files = readdirSync(folder).filter((name) => name.endsWith('.tsx'));

  it.each(files)('%s makes no scroll area of its own', (name) => {
    const source = readFileSync(path.join(folder, name), 'utf8');
    expect(source).not.toMatch(/overflow-(y-)?(auto|scroll)/);
    expect(source).not.toContain('flex min-h-0');
  });
});
