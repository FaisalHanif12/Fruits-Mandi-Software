// What the assistant's "مکمل فارم" button fills into an entry screen besides the party (plan 114 U2, PRD FR-7.97, FR-7.79).
// The address carries the values of the entry's line as plain text, under the names of the screen's own boxes:
// `?type=money_lent&amount=500&date=2026-12-10&reason=...`. The screen starts its new entry with them in the boxes.
// Nothing is saved by it and the screen checks every value as it always does. An amount stays the text the Owner
// said (CLAUDE.md rule 1: the frontend never works with money); the day is `YYYY-MM-DD` in the address and shown
// the way the boxes show it. A box the screen's draft does not have is left out.

import { isIsoDay, isoToDisplayDate } from '../format';

/** The boxes an address can fill, by the name of the draft's own box. */
export const FILL_TEXTS = [
  'amount',
  'narration',
  'note',
  'reason',
  'returnBy',
  'takenBy',
  'paidTo',
  'qty',
  'shop',
  'weight',
  'rate',
  'deduction',
  'nameUr',
  'nameEn',
  'tag',
  'phone1',
  'phone2',
] as const;

export type FillText = (typeof FILL_TEXTS)[number];

export type EntryFill = Partial<Record<FillText, string>> & {
  /** The day as `YYYY-MM-DD`. */
  date?: string;
};

/** The values of an address that fill boxes. A value that is not text, or is empty, is left out. */
export function parseEntryFill(search: Record<string, unknown>): EntryFill {
  const fill: EntryFill = {};
  for (const key of FILL_TEXTS) {
    // A hand-written address gives `amount=5000` as the number 5000 (the router reads JSON); the app's own links give text.
    const value = search[key];
    const text =
      typeof value === 'string'
        ? value.trim()
        : typeof value === 'number' && Number.isFinite(value)
          ? String(value)
          : '';
    if (text !== '') fill[key] = text;
  }
  const date = search['date'];
  if (typeof date === 'string' && isIsoDay(date)) fill.date = date;
  return fill;
}

/** True when the address fills nothing. */
export function noFill(fill: EntryFill): boolean {
  return Object.keys(fill).length === 0;
}

/** A short text of the fill, for the `key` of a screen so a new fill starts the entry again. */
export function fillKey(fill: EntryFill): string {
  return JSON.stringify(fill);
}

/**
 * The draft with the fill: a text goes into the box of the same name that the draft has, the day is written the
 * way the boxes show it. A box the draft does not have is not added.
 */
export function withFill<T extends object>(draft: T, fill: EntryFill): T {
  const filled: Record<string, unknown> = { ...(draft as Record<string, unknown>) };
  for (const key of FILL_TEXTS) {
    const value = fill[key];
    if (value !== undefined && key in filled) filled[key] = value;
  }
  if (fill.date !== undefined && 'date' in filled) filled['date'] = isoToDisplayDate(fill.date);
  return filled as T;
}
