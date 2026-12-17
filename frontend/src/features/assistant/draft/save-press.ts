// One press of Save after typed answers (plan 114 Section 20, PRD FR-7.98, FR-7.99): the press first sends what he
// typed and not yet sent, in order, then waits until the form has read the card, and saves only when what he sees is
// what is saved. A figure written in words ("30 hazar"), a name the app looks up, a warning, another question or a
// refusal end the press with no save: the card shows what was read and he presses again. Nothing is parsed or worked
// out here (CLAUDE.md rule 1): "plain digits" only looks at the text he typed.

import type { DraftCard } from '../../../bindings/DraftCard';
import { isConfirmed, signatureOf } from './card-fields';
import type { DraftFormState } from './forms/types';
import { drawnQuestions, isStop, nameStemOf, openQuestionsOf, waitsOnChoice } from './model';
import { boxesOf, sendNames, sendTyped, typedText, useTypedStore, type Answered } from './typed';

// A box of a line or a partner's row asks what the same box of any entry asks (`l1_amount`, `p2_share`).
const LINE = '^(?:[lp]\\d+_)?';

/** Boxes whose value is a figure: saved in the same press only when typed as plain digits. */
const FIGURES = new RegExp(`${LINE}(?:amount|opening_amount|qty|rate|weight|rent|share|value)$`);

/** Boxes whose value is a day: only one written out as DD-MM-YYYY is exactly what is saved. */
const DAYS = /^(?:date|from_date|to_date|return_by)$/;

/** Boxes whose words are saved as he typed them. Any other box is looked up, so he sees what was found first. */
const WORDS = new RegExp(
  `${LINE}(?:reason|note|narration|paid_to|taken_by|phone1?|tag|mark_text|(?:name|text|father_or_firm)_(?:ur|en))$`,
);

/** Plain digits, with or without the group marks the app shows: 30000, 30,000, 3,00,000. */
const PLAIN = /^(?:\d+|\d{1,3}(?:,\d{2,3})*,\d{3})$/;

/** True when what he typed in a box is exactly what is saved, so the same press may save it. */
export function savedAsTyped(key: string, text: string): boolean {
  if (FIGURES.test(key)) return PLAIN.test(text);
  if (DAYS.test(key)) return /^\d{2}-\d{2}-\d{4}$/.test(text);
  return WORDS.test(key);
}

/** Sends every typed answer of a card that is not sent yet, one after another, in the order of the questions. */
export async function flushTyped(
  draftId: string,
  current: () => DraftCard | undefined,
  send: (key: string, given: { text: string }) => Promise<Answered>,
): Promise<{ saves: boolean }> {
  const card = current();
  if (card === undefined) return { saves: false };
  let saves = true;
  for (const question of boxesOf(card, useTypedStore.getState()).questions) {
    const now = current();
    if (now === undefined) return { saves: false };
    // Answered meanwhile by an earlier answer: its box is gone.
    const boxes = boxesOf(now, useTypedStore.getState()).questions;
    if (!boxes.some((box) => box.key === question.key)) continue;
    const stem = nameStemOf(question.key);
    let going: Promise<Answered> | null = null;
    if (stem !== null) going = sendNames(now, stem, send, current);
    else if (question.choices.length === 0) {
      const text = typedText(draftId, question.key).trim();
      if (text !== '' && !savedAsTyped(question.key, text)) saves = false;
      going = sendTyped(draftId, question.key, (given) => send(question.key, given));
    }
    if (going === null) continue;
    const result = await going;
    // Words the app could not read, or a reply with words of its own ("no such account").
    if (result.error !== null || result.reply !== null) return { saves: false };
  }
  return { saves };
}

/** What a press waits for: the card as it is now and what its form says about it. */
export interface Read {
  card: DraftCard;
  form: DraftFormState;
}

/** A card store, as far as the press needs it. */
interface Watched<State> {
  getState: () => State;
  subscribe: (listener: () => void) => () => void;
}

/** How long a press waits for the form to read the card. */
const READ_WAIT_MS = 10_000;

/**
 * Waits until the form has read the card as it is now. Null when the card has gone or the reading takes too long:
 * nothing is saved then.
 */
export function whenRead<State>(
  store: Watched<State>,
  pick: (state: State) => { card: DraftCard; form: DraftFormState | null } | null,
): Promise<Read | null> {
  return new Promise((done) => {
    let stop: (() => void) | undefined;
    let limit: number | undefined;
    const finish = (read: Read | null) => {
      stop?.();
      stop = undefined;
      window.clearTimeout(limit);
      done(read);
    };
    const look = () => {
      const now = pick(store.getState());
      if (now === null) {
        finish(null);
        return;
      }
      const { card, form } = now;
      if (form === null || form.reading === true) return;
      if (form.of !== undefined && form.of !== signatureOf(card)) return;
      finish({ card, form });
    };
    // One turn of the event loop first: the form draws the new card and reports after the store has changed.
    window.setTimeout(() => {
      limit = window.setTimeout(() => {
        finish(null);
      }, READ_WAIT_MS);
      stop = store.subscribe(look);
      look();
    }, 0);
  });
}

/** True when the press that sent the typed answers may also save: everything is there and nothing is asked. */
export function savesNow({ card, form }: Read, yes: string | null): boolean {
  return (
    form.ready &&
    !form.saving &&
    (!form.needsConfirm || isConfirmed(yes, card)) &&
    drawnQuestions(openQuestionsOf(card)).length === 0 &&
    !waitsOnChoice(card) &&
    !(card.warnings ?? []).some((warning) => isStop(warning.code))
  );
}

/**
 * A press of the mouse on a button of the card does not take the cursor out of a question box that holds words: Save
 * then sends them itself, once, and "never mind" sends nothing.
 */
export function keepFocus(event: { preventDefault: () => void }): void {
  const active = document.activeElement;
  if (
    active instanceof HTMLInputElement &&
    active.value !== '' &&
    active.closest('[data-draft-question]') !== null
  ) {
    event.preventDefault();
  }
}

/** The short line under a locked Save (plan 114 Section 20 rule 6): what is still missing, as a Fluent id. */
export function missingWordsOf(questionKey: string): string {
  if (/(?:^|_)(?:amount|opening_amount)$/.test(questionKey)) return 'assistant-draft-locked-amount';
  if (nameStemOf(questionKey) !== null) return 'assistant-draft-locked-name';
  return 'assistant-draft-locked-question';
}
