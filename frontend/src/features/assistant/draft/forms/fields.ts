// The boxes of a card as plain text (plan 113 Section 17): `card.fields` has one text for each key. These small
// functions read them. Nothing here works out money (CLAUDE.md rule 1): an amount stays the text it came as.

import type { DraftCard } from '../../../../bindings/DraftCard';
import type { DraftField } from '../../../../bindings/DraftField';
import { isoToDisplayDate } from '../../../../shared/format';

/** The text of every box of the card, by key. */
export type Values = Readonly<Record<string, string>>;

export function valuesOf(card: DraftCard): Values {
  return Object.fromEntries(card.fields.map((field) => [field.key, field.text]));
}

/** The field of a key, or undefined when the card has no such box. */
export function fieldOf(card: DraftCard, key: string): DraftField | undefined {
  return card.fields.find((field) => field.key === key);
}

/**
 * True when a box is compulsory: the card says so; a box the card does not list at all is what the form's own list
 * says (`fallback`). Example: a وصولی card always has `party` and `amount` compulsory.
 */
export function isRequired(card: DraftCard, key: string, fallback: boolean): boolean {
  return fieldOf(card, key)?.required ?? fallback;
}

/** The id inside a record key: `a20` (an account), `s3` (a partner), `eh12` (an expense head) give 20, 3, 12. Null for none. */
export function recordIdOf(text: string): number | null {
  const found = /^[a-z]*(\d+)$/.exec(text.trim());
  if (found?.[1] === undefined) return null;
  const id = Number(found[1]);
  return Number.isSafeInteger(id) && id > 0 ? id : null;
}

/** The key of a record, as the backend writes it: a letter prefix and the id. Example: `recordKey('a', 20)` is `a20`. */
export function recordKey(prefix: string, id: number): string {
  return `${prefix}${String(id)}`;
}

const ISO_DAY = /^\d{4}-\d{2}-\d{2}$/;

/** A day as the date box shows it: the card holds `YYYY-MM-DD`, the box `DD-MM-YYYY`; text typed in the box stays as typed. */
export function dateShown(text: string): string {
  return ISO_DAY.test(text) ? isoToDisplayDate(text) : text;
}

/** A tick box as the card holds it. */
export function isTicked(text: string | undefined): boolean {
  return text === 'true';
}

/** Text or nothing: an empty optional box is sent as null. */
export function textOrNull(text: string | undefined): string | null {
  const trimmed = (text ?? '').trim();
  return trimmed === '' ? null : trimmed;
}

/** True when a compulsory box is still empty. */
export function isEmpty(text: string | undefined): boolean {
  return (text ?? '').trim() === '';
}
