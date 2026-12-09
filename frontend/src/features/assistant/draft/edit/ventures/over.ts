// A saved garden or trip entry with the card's changed boxes laid over the screen's own draft of it (plan 113 D5, PRD
// FR-7.70). Only a changed box replaces what is saved, so an edit never drops something the card does not show. The day
// is never taken from the card: it cannot change (E76). Money stays the text it is (CLAUDE.md rule 1).

import type { DraftCard } from '../../../../../bindings/DraftCard';
import type { MoneySource } from '../../../../../bindings/MoneySource';
import type { VenturePartnerRow } from '../../../../../bindings/VenturePartnerRow';
import { dateShown, recordIdOf, valuesOf } from '../../forms/fields';
import { partnerRowsOf, sourcesOf } from '../../forms/venture-parts';
import { changedText, over } from '../model';

export const typed = (text: string): string => text.trim();
export const dayTyped = (text: string): string => dateShown(text.trim());
/** A choice of a saved record (`v12`) as the screens' drafts hold it: its id as text, or nothing. */
export const chosenId = (text: string): string => String(recordIdOf(text) ?? '');

/** The saved sources, with those the card changed. */
export function sourcesOver(
  saved: Readonly<Record<number, MoneySource>>,
  card: DraftCard,
  partners: readonly VenturePartnerRow[],
): Record<number, MoneySource> {
  const v = valuesOf(card);
  const rows = partnerRowsOf(v, partners);
  const chosen = sourcesOf(partners, v);
  const next = { ...saved };
  partners.forEach((row, index) => {
    const source = chosen[row.partner.id];
    if (changedText(card, `p${String(rows[index])}_source`) !== undefined && source !== undefined) {
      next[row.partner.id] = source;
    }
  });
  return next;
}

/** The boxes of a one-line goods card (`l1_…`), over the saved draft of an arrival or a purchase. */
export function goodsOver<
  Draft extends {
    sellDate: string;
    qty: string;
    weight: string;
    item: { id: number } | null;
    packing: { id: number } | null;
  },
>(draft: Draft, card: DraftCard, picked: (id: number) => NonNullable<Draft['item']>): Draft {
  const record = (key: string, saved: Draft['item']) =>
    over(card, key, saved, (text) => {
      const id = recordIdOf(text);
      return id === null ? null : picked(id);
    });
  return {
    ...draft,
    sellDate: over(card, 'sell_date', draft.sellDate, dayTyped),
    item: record('l1_item', draft.item),
    packing: record('l1_packing', draft.packing),
    qty: over(card, 'l1_qty', draft.qty, typed),
    weight: over(card, 'l1_weight', draft.weight, typed),
  };
}
