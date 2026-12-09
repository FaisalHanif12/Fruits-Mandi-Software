// What an edit card holds (plan 113 D1, PRD FR-7.95) and which boxes the Owner changed. The types are the generated
// ones; this only reads them. Nothing here works out money.

import type { AskReply } from '../../../../bindings/AskReply';
import type { DraftCard } from '../../../../bindings/DraftCard';
import type { DraftChoice } from '../../../../bindings/DraftChoice';
import type { DraftEdit } from '../../../../bindings/DraftEdit';
import type { DraftEntryRef } from '../../../../bindings/DraftEntryRef';
import type { DraftField } from '../../../../bindings/DraftField';
import type { EditRefusal } from '../../../../bindings/EditRefusal';

export type { DraftEdit, DraftEntryRef, EditRefusal };

export function editOf(card: DraftCard): DraftEdit | undefined {
  return card.edit;
}

/** The saved text of a box, when the card has it. */
export function oldOf(field: DraftField): string | undefined {
  return field.old;
}

/** True when the box no longer holds what is saved: the backend filled a new value, or the Owner typed one. */
export function isChanged(field: DraftField): boolean {
  return field.source === 'card' || (field.old !== undefined && field.text !== field.old);
}

/** The new text of a changed box, or undefined when it is not changed (or the card has no such box). */
export function changedText(card: DraftCard, key: string): string | undefined {
  const field = card.fields.find((one) => one.key === key);
  return field !== undefined && isChanged(field) ? field.text : undefined;
}

/** `saved` unless the box is changed; then the box's text, read by `read`. */
export function over<Value>(
  card: DraftCard,
  key: string,
  saved: Value,
  read: (text: string) => Value,
): Value {
  const text = changedText(card, key);
  return text === undefined ? saved : read(text);
}

/** A "which one?" card: an edit whose entry the Owner has still to pick (plan 113 Section 11 point 2). */
export function isPicking(card: DraftCard): boolean {
  return card.mode === 'edit' && card.edit?.entry === null;
}

/** The saved entry a button of "which one?" stands for, or undefined for any other choice. */
export function entryOfChoice(choice: DraftChoice): DraftEntryRef | undefined {
  return choice.entry;
}

/** Why a reply gives no card for an edit, or undefined for every other reply. */
export function refusalOf(reply: AskReply): EditRefusal | undefined {
  return reply.edit_refusal;
}
