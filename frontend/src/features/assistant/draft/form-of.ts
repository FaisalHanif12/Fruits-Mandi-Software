// Which small forms draw a card (plan 113 Section 13, D4): the new entry's forms from `forms/`, or the edit forms from
// `edit/` when the card changes a saved one.

import type { DraftCard } from '../../../bindings/DraftCard';
import { EDIT_FORMS } from './edit/forms';
import { DRAFT_FORMS } from './forms';

/** The table the card's form comes from. */
export function formsOf(card: DraftCard): typeof DRAFT_FORMS {
  return card.mode === 'edit' ? EDIT_FORMS : DRAFT_FORMS;
}

/** True when the app has a form for this card (without one the card offers the full screen only). */
export function hasForm(card: DraftCard): boolean {
  return formsOf(card)[card.action] !== undefined;
}
