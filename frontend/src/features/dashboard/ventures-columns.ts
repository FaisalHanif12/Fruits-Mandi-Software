// The columns of the page باغات اور مارکیٹ سفر (plan 111 I2): what it is, its code, its name (a garden) or
// market (a trip), the day it was made, open or closed, its profit or loss and the commission on its goods.
// Every figure is the backend's, shown with `money` and never worked out (CLAUDE.md rule 1). A loss keeps its
// minus sign, reads in the due colour and says "نقصان" / "Loss" (colour is never the only signal, NFR-USE-12).
// The list sits under the main menu only. At the narrowest windows the code steps aside (the name or market and
// the day still tell a row apart), so nothing scrolls sideways (NFR-USE-15, Code Standards F22).

import type { VentureListRow } from '../../bindings/VentureListRow';
import { isNegativePaisa, isoToDisplayDate } from '../../shared/format';
import type { ListColumn, ListContext } from '../../shared/grid';
import { displayName } from '../../shared/i18n';
import { STATUS_CLOSED, STATUS_OPEN } from '../../shared/ui';

/** The word of the kind: "باغ" or "مارکیٹ سفر". */
export function ventureKindText(row: VentureListRow, context: ListContext): string {
  return context.text(row.kind === 'garden' ? 'glossary-bagh' : 'glossary-market-safar');
}

/**
 * The name of a garden, or the market of a trip (as typed, PRD FR-7.25). A trip with no market shows its
 * name, which the backend makes from its code and day.
 */
export function ventureNameText(row: VentureListRow, context: ListContext): string {
  const market = row.market?.trim() ?? '';
  return row.kind === 'trip' && market !== '' ? market : displayName(row, context.language);
}

export const VENTURE_COLUMNS: readonly ListColumn<VentureListRow>[] = [
  {
    field: 'kind',
    type: 'short',
    headerId: 'ventures-page-col-kind',
    value: ventureKindText,
  },
  {
    field: 'code',
    type: 'code',
    headerId: 'ventures-page-col-code',
    from: 'normal',
    value: (row) => row.code,
  },
  {
    field: 'name',
    type: 'name',
    headerId: 'ventures-page-col-name',
    grow: true,
    value: ventureNameText,
  },
  {
    field: 'date',
    type: 'date',
    headerId: 'ventures-page-col-date',
    value: (row) => isoToDisplayDate(row.entry_date),
  },
  {
    field: 'status',
    type: 'status',
    headerId: 'ventures-page-col-status',
    value: (row, { text }) =>
      text(row.status === 'open' ? 'ventures-page-status-open' : 'ventures-page-status-closed'),
    chip: (row) => (row.status === 'open' ? STATUS_OPEN : STATUS_CLOSED),
  },
  {
    field: 'result',
    type: 'balance',
    headerId: 'ventures-page-col-result',
    value: (row, { money }) => money(row.result_paisa),
    unit: (row, { text }) =>
      text(isNegativePaisa(row.result_paisa) ? 'ventures-page-loss' : 'ventures-page-profit'),
    tone: (row) => (isNegativePaisa(row.result_paisa) ? 'due' : undefined),
  },
  {
    field: 'commission',
    type: 'figure',
    headerId: 'glossary-commission',
    value: (row, { money }) => money(row.commission_paisa),
  },
];
