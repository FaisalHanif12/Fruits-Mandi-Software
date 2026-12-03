// The columns of the list of a trip's purchases (PRD FR-12.25, FR-12.27): the number in the own
// series (خ-5, PUR-5), the item and packing, what is left, and, in the wider steps, the cost left,
// the result and what was bought, sold and written off. Amounts and counts are the backend's and
// shown with `money` and `String`, never worked out. The list sits under the main menu only, so
// the room is the content area minus the 64 px rail; less used columns come with the wider layout
// steps and the list never scrolls sideways (NFR-USE-15, Code Standards F22). A cancelled
// purchase says so in the item cell, in words.

import { editedTip, statusWithEdited } from '../../shared/edit';
import type { PurchaseRow } from '../../bindings/PurchaseRow';
import { isoToDisplayDate } from '../../shared/format';
import type { ListColumn } from '../../shared/grid';
import { displayName } from '../../shared/i18n';

/** The number of a purchase in its series: "خ-5" or "PUR-5" (letters from Fluent). */
export function purchaseNumberText(
  number: number,
  text: (id: string, vars?: Record<string, string>) => string,
): string {
  return text('purchases-number', { number: String(number) });
}

/**
 * Who an old purchase was bought from, as typed, or null when nobody is named. It is not asked any
 * more (plan 111 I6): only a purchase that has it shows it, and always read only.
 */
export function namedSupplier(supplier: string | null): string | null {
  return supplier === null || supplier.trim() === '' ? null : supplier;
}

export const TRIP_PURCHASE_COLUMNS: readonly ListColumn<PurchaseRow>[] = [
  {
    field: 'number',
    type: 'code',
    headerId: 'purchases-col-number',
    value: (row, { text }) => purchaseNumberText(row.number, text),
  },
  {
    field: 'item',
    type: 'text',
    headerId: 'purchases-col-item',
    grow: true,
    value: (row, context) => {
      const { language, text } = context;
      const words = text('purchases-item-packing', {
        item: displayName(row.item, language),
        packing: displayName(row.packing, language),
      });
      return statusWithEdited(
        row.status === 'cancelled' ? text('purchases-item-cancelled', { item: words }) : words,
        row.edited,
        context,
      );
    },
    tip: (row, context) => editedTip(row.edited, context),
  },
  // The goods left, by part (PRD FR-12.41): what is for our shop and what is for another shop.
  {
    field: 'qty_our_left',
    type: 'figure',
    headerId: 'purchases-col-our-left',
    value: (row) => String(row.qty_our_left),
  },
  {
    field: 'qty_other_left',
    type: 'figure',
    headerId: 'purchases-col-other-left',
    value: (row) => String(row.qty_other_left),
  },
  {
    field: 'qty_left',
    type: 'figure',
    headerId: 'purchases-col-left',
    from: 'normal',
    value: (row) => String(row.qty_left),
  },
  {
    field: 'cost_left',
    type: 'money',
    headerId: 'purchases-col-cost-left',
    from: 'normal',
    value: (row, { money }) => money(row.cost_left_paisa),
  },
  {
    field: 'result',
    type: 'money',
    headerId: 'purchases-col-result',
    from: 'normal',
    value: (row, { money }) => money(row.result_paisa),
  },
  // The shop's commission on this purchase's goods sold in our shop (PRD FR-12.27).
  {
    field: 'commission',
    type: 'money',
    headerId: 'glossary-commission',
    from: 'normal',
    value: (row, { money }) => money(row.commission_paisa),
  },
  {
    field: 'sell_date',
    type: 'date',
    headerId: 'purchases-col-sell-date',
    from: 'wide',
    value: (row) => isoToDisplayDate(row.sell_date),
  },
  {
    field: 'total_cost',
    type: 'money',
    headerId: 'purchases-col-total-cost',
    from: 'wide',
    value: (row, { money }) => money(row.total_cost_paisa),
  },
];
