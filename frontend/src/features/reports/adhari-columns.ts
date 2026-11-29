// The columns of ادھاری تفصیل (R5, PRD R5 v1.62, plan 101): the buyer with his tag (a person in the dead
// amount carries that word), what he bought today in short ("(Banana 20 . 600)"), today's bill, today's credit,
// what he owed at the start of the day and what he owes now, each balance with its side word. It is one list:
// today's buyers first, then the buyers who did not buy today (the backend's order and `bought_today` flag),
// whose three columns of today show a dash. There is no cash column and no cash total (PRD R5 v1.57, plan 95
// item 17): the whole sale print keeps the cash. The words are the print's own (`print-adhari-sheet-col-*`),
// so the screen and the paper say the same. Every figure is the backend's; the list adds up nothing. Money is
// centred (NFR-USE-19). Every column shows at every width: this is the collector's sheet, so none goes
// behind "more columns" in a small window (the lead, 29-11-2026); the headings and the long cells wrap.

import type { AdhariSheetRow } from '../../bindings/AdhariSheetRow';
import type { Balance } from '../../bindings/Balance';
import type { ListColumn } from '../../shared/grid';
import { collectionLineText, nameWithTag } from './cells';

/** What a column of today shows for a buyer who did not buy today: a dash, never a 0 (PRD R5 v1.62). */
export const NOT_TODAY = '-';

/** The side word of a balance: بنام or جمع. A zero balance has none. */
function sideWord(balance: Balance, text: (id: string) => string): string {
  if (balance.side === 'zero') return '';
  return text(balance.side === 'dr' ? 'report-side-dr' : 'report-side-cr');
}

/** The Fluent id of each column title, in the order the sheet shows them (the guide card reads this list). */
export const ADHARI_COLUMN_TITLE_IDS: readonly string[] = [
  'print-adhari-sheet-col-party',
  'print-adhari-sheet-col-detail',
  'print-adhari-sheet-col-bill',
  'print-adhari-sheet-col-today-credit',
  'print-adhari-sheet-col-previous',
  'print-adhari-sheet-col-total',
];

export const ADHARI_COLUMNS: readonly ListColumn<AdhariSheetRow>[] = [
  {
    field: 'party',
    type: 'name',
    headerId: 'print-adhari-sheet-col-party',
    grow: true,
    // The total row's words ("Total credit, all buyers") wrap too, never cut.
    wrap: true,
    value: (row, { language, text }) =>
      row.is_dead
        ? `${nameWithTag(row.party, row.party.tag, language)} (${text('dead-tag')})`
        : nameWithTag(row.party, row.party.tag, language),
  },
  {
    field: 'detail',
    type: 'text',
    headerId: 'print-adhari-sheet-col-detail',
    grow: true,
    // A buyer with many lines is read in full: the row grows with them.
    wrap: true,
    value: (row, context) =>
      row.bought_today
        ? row.lines.map((line) => collectionLineText(line, context)).join(' ')
        : NOT_TODAY,
  },
  {
    field: 'bill',
    type: 'money',
    headerId: 'print-adhari-sheet-col-bill',
    // A buyer who did not buy today has no bill (the backend sends null): a dash, never a 0.
    value: (row, { money }) => (row.bill_paisa === null ? NOT_TODAY : money(row.bill_paisa)),
  },
  {
    field: 'today_credit',
    type: 'money',
    headerId: 'print-adhari-sheet-col-today-credit',
    value: (row, { money }) =>
      row.today_credit_paisa === null ? NOT_TODAY : money(row.today_credit_paisa),
  },
  {
    field: 'previous',
    type: 'money',
    headerId: 'print-adhari-sheet-col-previous',
    value: (row, { money }) => money(row.previous_due.amount_paisa),
    unit: (row, { text }) => sideWord(row.previous_due, text),
  },
  {
    field: 'total_due',
    type: 'money',
    headerId: 'print-adhari-sheet-col-total',
    value: (row, { money }) => money(row.total_due.amount_paisa),
    unit: (row, { text }) => sideWord(row.total_due, text),
  },
];
