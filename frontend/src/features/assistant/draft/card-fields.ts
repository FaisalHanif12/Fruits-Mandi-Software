// The boxes of a card as the Owner and the backend change them (plan 113, Code Standards F39). The single card and the
// rows of a list card keep their boxes by the same rules.

import type { DraftCard } from '../../../bindings/DraftCard';
import type { DraftField } from '../../../bindings/DraftField';
import type { DraftFormState } from './forms/types';
import { AMOUNT_CHECK } from './model';

/** The card with one box's text changed and marked as typed on the card. A box the card lacks is added. */
export function withField(card: DraftCard, key: string, text: string): DraftCard {
  const before = card.fields.find((field) => field.key === key);
  // What else the box carries (the saved text of an edit card) stays with it.
  const typed: DraftField = {
    ...before,
    key,
    text,
    source: 'card',
    required: before?.required ?? false,
  };
  return {
    ...card,
    fields:
      before === undefined
        ? [...card.fields, typed]
        : card.fields.map((field) => (field.key === key ? typed : field)),
  };
}

/** The text of one box of a card, or null when the card has no such box. */
function textIn(card: DraftCard, key: string): string | null {
  return card.fields.find((field) => field.key === key)?.text ?? null;
}

/**
 * The card after the backend sent it again. `now` is the card on screen, `before` the card as the backend sent it
 * last. Every box the Owner typed keeps his text, unless the reply is not a `sync` and the backend itself changed that
 * box (he said "6000" in the chat after typing 5000).
 */
export function mergedCard(
  now: DraftCard,
  before: DraftCard,
  reply: DraftCard,
  mode: 'reply' | 'sync',
): DraftCard {
  const changed = (key: string) => textIn(before, key) !== textIn(reply, key);
  return (
    now.fields
      .filter((field) => field.source === 'card')
      // A rule's value written with "%" also sets its method, so the method follows the backend when it changed it.
      .filter((field) => !changed(field.key) || (mode === 'sync' && field.key !== 'method'))
      .reduce((next, field) => withField(next, field.key, field.text), reply)
  );
}

/**
 * What the Owner said "ہاں، پھر بھی" to (plan 114 Section 5.4): the text of every box. A change of any box takes his yes
 * back, because the warning it was about may be a different one now.
 */
export function signatureOf(card: DraftCard): string {
  return JSON.stringify(card.fields.map((field) => [field.key, field.text]));
}

/** True when the Owner's yes (`yes`, the signature he said it to) still holds for the card as it is. */
export function isConfirmed(yes: string | null, card: DraftCard): boolean {
  return yes !== null && yes === signatureOf(card);
}

/** True while the card still asks "is this amount right?" and its one yes also answers the warnings on screen. */
export function checkCovers(card: DraftCard, form: DraftFormState | null): boolean {
  return card.missing.includes(AMOUNT_CHECK) && form?.onlyAboutAmount === true;
}

/**
 * The Owner's yes after the card's next reading (plan 114 17.6): when he answered the amount check with yes (its box
 * and every other box unchanged), that one press is also his yes to the warnings about the amount he had on screen.
 */
export function yesAfterCheck(
  was: { card: DraftCard; form: DraftFormState | null; yes: string | null },
  next: DraftCard,
): string | null {
  const answered =
    checkCovers(was.card, was.form) &&
    was.form?.needsConfirm === true &&
    !next.missing.includes(AMOUNT_CHECK) &&
    signatureOf(was.card) === signatureOf(next);
  return answered ? signatureOf(next) : was.yes;
}

/** The boxes the app reads again when the Owner types in a card, so its warnings follow what is on it. */
export const SYNCED_BOXES: Readonly<Record<string, 'text' | 'choice'>> = {
  party: 'choice',
  partner: 'choice',
  person: 'choice',
  khata: 'choice',
  head: 'choice',
  item: 'choice',
  // The side of a new account's opening balance, switched with one press on its line (PRD FR-7.98).
  opening_side: 'choice',
  // A commission rule is checked against the rules that cover the same dates (X15, PRD FR-11.5).
  side: 'choice',
  charge: 'choice',
  method: 'choice',
  value: 'text',
  from_date: 'text',
  to_date: 'text',
  amount: 'text',
  date: 'text',
};
