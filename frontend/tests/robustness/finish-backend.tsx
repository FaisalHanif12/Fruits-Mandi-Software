// Shared helpers for the "every card can be finished and saved" tests (plan 114 Section 20, Q2). Not a test file.
//
// `FakeDraft` stands in for the backend's draft: it keeps its own copy of the card, and an answer (or the warning
// sync) through `assistant_draft_answer` changes that copy the way the app does: the box is filled with what the app
// read, its question goes away, and the card comes back. What the app reads from a typed text is given by the test
// (`reads`), so "30 hazar" can come back as 30000 like the real reading does.

import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen, waitFor, within, type RenderResult } from '@testing-library/react';
import type userEvent from '@testing-library/user-event';
import { LocalizationProvider } from '@fluent/react';
import { Direction } from 'radix-ui';
import { vi } from 'vitest';
import type { AskReply } from '../../src/bindings/AskReply';
import type { AssistantDraftAnswerInput } from '../../src/bindings/AssistantDraftAnswerInput';
import type { DraftCard } from '../../src/bindings/DraftCard';
import type { DraftChoice } from '../../src/bindings/DraftChoice';
import type { DraftQuestion } from '../../src/bindings/DraftQuestion';
import * as assistantApi from '../../src/features/assistant/api';
import { DraftCardView } from '../../src/features/assistant/draft/DraftCardView';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import type { Language } from '../../src/i18n';
import { createLocalization } from '../../src/i18n/localization';
import { directionOf, useLanguageStore } from '../../src/shared/i18n';
import replyReady from '../fixtures/assistant_reply_draft_ready.json';
import { cardOf } from '../helpers/draft-forms';
import { message, visible } from '../helpers/render';

export type Spec = string | { text: string; required?: boolean };

/** A question of a card, as the backend writes it. */
export function question(key: string, ask: string, choices: DraftChoice[] = []): DraftQuestion {
  return { key, ask, choices };
}

/** A choice button that is a fixed word. */
export const word = (value: string): DraftChoice => ({ value });

/**
 * A card with these boxes and these questions. `missing` is every box a question asks about (a name asks both of its
 * spellings), in the order of the questions.
 */
export function askingCard(
  action: DraftCard['action'],
  fields: Record<string, Spec>,
  questions: DraftQuestion[],
  extra: Partial<DraftCard> = {},
): DraftCard {
  const base = cardOf(action, fields);
  const missing = questions.flatMap((asked) => {
    const name = /^(name|text)_(ur|en)$/.exec(asked.key)?.[1];
    return name === undefined ? [asked.key] : [`${name}_ur`, `${name}_en`];
  });
  return {
    ...base,
    missing,
    questions,
    question: questions[0] ?? null,
    ...extra,
  };
}

/** What the app reads from an answer: the boxes it fills, by key. */
export type Reads = (input: AssistantDraftAnswerInput) => Record<string, string>;

/** The default reading: the text (or the button's value) goes into the box asked; a name fills both spellings. */
export const plainReading: Reads = (input) => {
  const given = (input.text ?? input.choice ?? '').trim();
  const name = /^(name|text)_(ur|en)$/.exec(input.key)?.[1];
  if (name === undefined) return { [input.key]: given };
  return { [`${name}_${input.key.endsWith('_ur') ? 'ur' : 'en'}`]: given };
};

export class FakeDraft {
  card: DraftCard;
  /** Every answer sent, in order. */
  readonly answers: AssistantDraftAnswerInput[] = [];

  constructor(
    card: DraftCard,
    private readonly reads: Reads = plainReading,
  ) {
    this.card = card;
  }

  /** The card after one answer, as the backend would send it. */
  private apply(input: AssistantDraftAnswerInput): DraftCard {
    const filled = this.reads(input);
    const fields = [...this.card.fields];
    for (const [key, text] of Object.entries(filled)) {
      const at = fields.findIndex((field) => field.key === key);
      const before = fields[at];
      if (before === undefined) fields.push({ key, text, source: 'question', required: false });
      else fields[at] = { ...before, text, source: 'question' };
    }
    // A name is one question for two boxes: once one spelling is given, the app makes the other (PRD FR-7.24).
    const has = (key: string) => (fields.find((field) => field.key === key)?.text ?? '') !== '';
    const open = this.card.questions.filter((asked) => {
      const name = /^(name|text)_(ur|en)$/.exec(asked.key)?.[1];
      if (name !== undefined) return !has(`${name}_ur`) && !has(`${name}_en`);
      return !has(asked.key);
    });
    const missing = this.card.missing.filter((key) => !has(key));
    this.card = { ...this.card, fields, questions: open, question: open[0] ?? null, missing };
    return this.card;
  }

  /** The reply around a card. */
  private reply(card: DraftCard): AskReply {
    return { ...(replyReady as unknown as AskReply), outcome: 'draft', draft: card };
  }

  /** Puts this fake behind `assistant_draft_answer`. */
  install(): void {
    vi.mocked(assistantApi.assistantDraftAnswer).mockImplementation((input) => {
      this.answers.push(input);
      return Promise.resolve(this.reply(this.apply(input)));
    });
  }

  /** Puts this fake behind `assistant_draft_answer`, but every answer waits until the test lets it through. */
  installHeld(): { release: () => Promise<void> } {
    const waiting: (() => void)[] = [];
    vi.mocked(assistantApi.assistantDraftAnswer).mockImplementation((input) => {
      this.answers.push(input);
      return new Promise<AskReply>((resolve) => {
        waiting.push(() => {
          resolve(this.reply(this.apply(input)));
        });
      });
    });
    return {
      release: async () => {
        await act(async () => {
          waiting.splice(0).forEach((go) => {
            go();
          });
          await Promise.resolve();
        });
      },
    };
  }
}

/** Draws the card that is in the store, alone, with its own query client, in one language. */
export function drawCard(language: Language): RenderResult {
  act(() => {
    useLanguageStore.setState({ language });
  });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const dir = directionOf(language);
  return render(
    <LocalizationProvider l10n={createLocalization(language)}>
      <Direction.Provider dir={dir}>
        <div lang={language} dir={dir}>
          <QueryClientProvider client={client}>
            <DraftCardView />
          </QueryClientProvider>
        </div>
      </Direction.Provider>
    </LocalizationProvider>,
  );
}

/** Draws the card and opens it. */
export function openCard(language: Language, card: DraftCard): RenderResult {
  const drawn = drawCard(language);
  act(() => {
    useCardStore.getState().openCard(1, card, Date.now());
  });
  return drawn;
}

export function theCard(language: Language): HTMLElement {
  return screen.getByRole('region', { name: message(language, 'assistant-draft-label') });
}

/** The card's محفوظ کریں, by its place: the button the Owner sees. */
export function saveButton(language: Language): HTMLButtonElement {
  const found = theCard(language).querySelector<HTMLButtonElement>('[data-draft-save] button');
  if (found === null) throw new Error('The card has no Save button.');
  return found;
}

export function questionBox(language: Language, key: string): HTMLElement {
  const found = theCard(language).querySelector<HTMLElement>(`[data-draft-question="${key}"]`);
  if (found === null) throw new Error(`The card does not ask "${key}".`);
  return found;
}

/** Clicks into the box of a question and types, without Enter. */
export async function typeAnswer(
  user: ReturnType<typeof userEvent.setup>,
  language: Language,
  key: string,
  text: string,
): Promise<HTMLInputElement> {
  const box = await waitFor(() => questionBox(language, key));
  const input = within(box).getByRole<HTMLInputElement>('textbox');
  await user.click(input);
  await user.type(input, text);
  return input;
}

/** Clicks the button of a choice with the words of this message. */
export async function clickChoice(
  user: ReturnType<typeof userEvent.setup>,
  language: Language,
  key: string,
  messageId: string,
): Promise<void> {
  const box = await waitFor(() => questionBox(language, key));
  const words = message(language, messageId);
  await user.click(
    within(box).getByRole('button', { name: (name) => visible(name).includes(words) }),
  );
}

/** The two boxes of the name question, filled by clicking and typing, without Enter. */
export async function typeNames(
  user: ReturnType<typeof userEvent.setup>,
  language: Language,
  english: string,
  urdu: string,
): Promise<void> {
  const box = await waitFor(() => {
    const found = theCard(language).querySelector<HTMLElement>('[data-draft-question=""]');
    if (found === null) throw new Error('The card asks no name.');
    return found;
  });
  const byLabel = (id: string) =>
    within(box).getByLabelText<HTMLInputElement>(
      (content) => visible(content) === message(language, id),
    );
  const en = byLabel('accounts-field-name-en');
  const ur = byLabel('accounts-field-name-ur');
  await user.click(en);
  await user.type(en, english);
  await user.click(ur);
  await user.clear(ur);
  await user.type(ur, urdu);
}

/** Time for a save that would come twice to come. */
export async function settle(milliseconds = 250): Promise<void> {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, milliseconds));
  });
}
