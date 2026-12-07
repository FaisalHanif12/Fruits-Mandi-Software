// Which actions the card draws, and what the card is called (plan 113 Section 13, task T3). The
// forms are in `forms/` (one per kind of entry, each with its own boxes, preview and save); the shell
// (DraftCardView) only picks one. An action with no form yet (the rest of the catalogue arrives with tasks
// T4 to T6) is told to the Owner in words; nothing is drawn from a guess.

import type { DraftAction } from '../../../bindings/DraftAction';
import type { DraftCard } from '../../../bindings/DraftCard';
import { draftFormFor } from './forms';

/** True when a small form draws this action (see ActionForm). The forms are listed once, in `forms/index.ts`. */
export function hasForm(action: DraftAction): boolean {
  return draftFormFor(action) !== null;
}

/** The words of an entry's own screen for its kind, so the card and the screen call it the same (NFR-URD-29). */
const TITLES: Partial<Record<DraftAction, string>> = {
  receipt: 'vouchers-type-receipt',
  payment: 'vouchers-type-payment',
  advance: 'vouchers-type-advance',
  shop_expense: 'cashbook-type-shop-expense',
  capital_in: 'cashbook-type-capital-in',
  capital_out: 'cashbook-type-capital-out',
  account: 'accounts-new-title',
};

/** The Fluent id of an action's name. An action with no name of its own says "a new entry". */
export function titleIdOf(action: DraftAction): string {
  return TITLES[action] ?? 'assistant-draft-title-other';
}

/** The backend's text for a field, or empty. Empty text means missing. */
export function textOf(card: DraftCard, key: string): string {
  return card.fields.find((field) => field.key === key)?.text ?? '';
}

/**
 * The question to show: the card's own, as long as the box it asks about is still empty. The Owner may
 * ignore it and type straight into the card (plan 113 Section 8.1); then it goes away.
 */
export function openQuestionOf(card: DraftCard): DraftCard['question'] {
  const { question } = card;
  if (question === null) return null;
  return textOf(card, question.key) === '' ? question : null;
}
