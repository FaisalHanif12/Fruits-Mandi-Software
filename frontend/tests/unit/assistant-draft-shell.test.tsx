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
import answerChoice from '../fixtures/assistant_draft_answer_choice.json';
import answerText from '../fixtures/assistant_draft_answer_text.json';
import closed from '../fixtures/assistant_draft_close.json';
import replyAsksKind from '../fixtures/assistant_reply_draft_asks_kind.json';
import replyAsksParty from '../fixtures/assistant_reply_draft_asks_party.json';
import replyAsksWhich from '../fixtures/assistant_reply_draft_asks_which.json';
import replyReady from '../fixtures/assistant_reply_draft_ready.json';
import { fakeForm, resetFakeForm } from '../helpers/fake-card-form';
import { press } from '../helpers/app';
import {
  boxOf,
  named,
  panelOf,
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

  // PRD FR-7.97 (v1.71): a tall card scrolls its body only. jsdom has no layout, so the structure is pinned: the
  // buttons, the leave question and the question box are outside the one part that scrolls.
  it('keeps Save, Never mind and the question box out of the only part that scrolls', async () => {
    const { user, card } = await askFor(language, READY);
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
    expect(save.closest('header')).toHaveClass('shrink-0');
    expect(card).not.toContainElement(boxOf(language));
    // Asking whether to leave stays in view too, however far the body is scrolled.
    const amount = within(card).getByRole('textbox', {
      name: named(language, 'vouchers-field-amount'),
    });
    await user.type(amount, '6');
    await user.keyboard('{Escape}');
    expect(body).not.toContainElement(
      within(card).getByRole('button', { name: named(language, 'assistant-draft-leave-yes') }),
    );
  });

  it('opens above the question box in the form size, with a line in the chat and the form of the action', async () => {
    const { card } = await askFor(language, READY);
    const panel = panelOf(language);
    expect(panel.dataset['size']).toBe('form');
    // The chat only says what was opened; the card has its heading and the boxes the form draws.
    const kind = message(language, 'vouchers-type-receipt');
    expect(visible(panel.textContent)).toContain(
      visible(message(language, 'assistant-draft-chat-line', { kind })),
    );
    expect(visible(within(card).getByRole('heading').textContent)).toBe(
      visible(message(language, 'assistant-draft-heading', { kind })),
    );
    expect(within(card).getByTestId('fake-party')).toHaveTextContent('a20');
    expect(
      within(card).getByRole('textbox', { name: named(language, 'vouchers-field-amount') }),
    ).toHaveValue('5000');
    // The question box is still under the card, in the same panel.
    expect(boxOf(language)).toBeVisible();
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

  it('F10 saves with the form’s own save, no yes given, and then says what was saved', async () => {
    const { user, card } = await askFor(language, READY);
    await user.click(
      within(card).getByRole('textbox', { name: named(language, 'vouchers-field-amount') }),
    );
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
  });

  it('needs the Owner’s yes when the form says so: "Go back" has the focus and the yes saves with it', async () => {
    fakeForm.needsConfirm = true;
    fakeForm.warnings = ['ERR_RECEIPT_EXCEEDS_DUES'];
    const { user, card } = await askFor(language, READY);
    const back = await within(card).findByRole('button', {
      name: named(language, 'assistant-draft-back'),
    });
    await waitFor(() => {
      expect(back).toHaveFocus();
    });
    await user.click(
      within(card).getByRole('button', {
        name: namedWithKey(language, 'assistant-draft-save-anyway'),
      }),
    );
    await waitFor(() => {
      expect(fakeForm.saves).toEqual([true]);
    });
  });

  it('keeps the card and says nothing was saved when the save is refused', async () => {
    fakeForm.failNext = true;
    const { user, card } = await askFor(language, READY);
    await user.click(
      within(card).getByRole('textbox', { name: named(language, 'vouchers-field-amount') }),
    );
    press('F10');
    await waitFor(() => {
      expect(fakeForm.saves).toEqual([false]);
    });
    // Still open, still filled; a second press can save.
    expect(
      within(card).getByRole('textbox', { name: named(language, 'vouchers-field-amount') }),
    ).toHaveValue('5000');
    press('F10');
    await waitFor(() => {
      expect(fakeForm.saves).toEqual([false, false]);
    });
  });

  it('asks before leaving when something was typed, and tells the backend it was left', async () => {
    const { user, card } = await askFor(language, READY);
    const amount = within(card).getByRole('textbox', {
      name: named(language, 'vouchers-field-amount'),
    });
    await user.clear(amount);
    await user.type(amount, '6000');
    await user.keyboard('{Escape}');
    expect(visible(card.textContent)).toContain(
      visible(message(language, 'assistant-draft-leave-ask')),
    );
    // Staying keeps everything.
    await user.click(
      within(card).getByRole('button', { name: named(language, 'assistant-draft-leave-no') }),
    );
    expect(
      within(card).getByRole('textbox', { name: named(language, 'vouchers-field-amount') }),
    ).toHaveValue('6000');
    await user.keyboard('{Escape}');
    await user.click(
      within(card).getByRole('button', { name: named(language, 'assistant-draft-leave-yes') }),
    );
    expect(assistantApi.assistantDraftClose).toHaveBeenCalledWith({
      draft_id: 'd-7a1f',
      outcome: 'left',
    });
    expect(
      screen.queryByRole('region', { name: message(language, 'assistant-draft-label') }),
    ).toBeNull();
  });

  it('loses nothing typed in the card when the language is switched', async () => {
    const { user, card } = await askFor(language, READY);
    const amount = within(card).getByRole('textbox', {
      name: named(language, 'vouchers-field-amount'),
    });
    await user.clear(amount);
    await user.type(amount, '6000');
    setLanguage(language === 'ur' ? 'en' : 'ur');
    const again = await screen.findByRole('region', {
      name: message(language === 'ur' ? 'en' : 'ur', 'assistant-draft-label'),
    });
    expect(
      within(again).getByRole('textbox', {
        name: named(language === 'ur' ? 'en' : 'ur', 'vouchers-field-amount'),
      }),
    ).toHaveValue('6000');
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

  it('asks before a second write request takes the place of a card that is not saved', async () => {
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
