// The address of a new account (PRD FR-10.2, FR-7.79): `/index/accounts/new?type=seller&nameUr=...&nameEn=...`. The
// assistant's "مکمل فارم" (plan 114 U2) opens it with what the line has: the side, the two names, the tag, the phones
// and the note. Nothing is saved by it, and the form checks everything as it always does. Kept apart from the screen so
// the router can read the address without loading it (Code Standards F36).

import { parseEntryFill, type EntryFill } from '../../shared/navigation';

/** The sides a card can name; the form's other types are chosen on the screen. */
const SIDES = ['buyer', 'seller'] as const;

export interface NewAccountSearch extends EntryFill {
  type?: (typeof SIDES)[number];
}

export function parseNewAccountSearch(search: Record<string, unknown>): NewAccountSearch {
  const type = SIDES.find((side) => side === search['type']);
  return { ...(type === undefined ? {} : { type }), ...parseEntryFill(search) };
}
