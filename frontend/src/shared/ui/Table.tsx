// A small read-only table for lists inside a screen (a card of vouchers, the learned words, the
// result of a rule test). Grids where the user types are `shared/grid`; this is for showing.
//
// It keeps the rules of the design system in one place (Code Standards F17, F18, F19, NFR-USE-19,
// plan 39):
//   - a `number` column (a figure, a date, a code, a number of days) is written left to right and
//     CENTRED, in Urdu and in English; its heading and its total are centred the same way, so a
//     figure stands under the middle of its heading (R1);
//   - a `text` column's words and heading start at the start edge, right in Urdu and left in
//     English (R2);
//   - a `centre` column (a tick, a chip, an icon) and an `action` column (a button) are centred (R3);
//   - a heading is never cut and never broken inside a word, it may take two lines, and every
//     heading of the table has one height, in the middle of its row (R4);
//   - a column with a `size` has the width token of its kind, the same in every table (R5);
//   - a total row, when a column has one, is the backend's figure under its column (R6);
//   - one row height, the cells' content in the middle of the row (R7).
// Every cell is a `td` or `th` with the same padding, so the same column type has the same look
// on every screen (F12).
//
// `dense` (plan 75) is for a table with many figure columns in a narrow card (the lines of a saved
// lot: nine columns in 852 px). Its cells keep 8 px instead of 12 at each side, a quantity and a figure
// column take the dense widths (`--col-dense-*-w`), and a heading is balanced over its two lines, so
// no heading takes more than two lines and no column is squeezed to a word (R4). Everything else is
// as before: the same kinds, the same alignment, the same row height.

import type { ReactNode } from 'react';

export type TableColumnKind = 'text' | 'number' | 'centre' | 'action';

/**
 * The kinds of column that have one width everywhere (plan 39 R5, `--col-*-w` in tokens.css).
 * `ledger` is an amount column of a block of journal lines (the day book): a sixth of the table, so
 * بنام and جمع stand close to the account names in every block, at every window size.
 */
export type TableColumnSize = 'code' | 'money' | 'qty' | 'date' | 'datetime' | 'status' | 'ledger';

export interface TableColumn<Row> {
  id: string;
  /** The column heading. For an `action` column it is read aloud and not shown. */
  header: ReactNode;
  kind?: TableColumnKind;
  /** The width of this kind of column, the same in every table. A text column takes the room left. */
  size?: TableColumnSize;
  cell: (row: Row) => ReactNode;
  /** The backend's total for this column. A column with a total puts it in the last row. */
  total?: ReactNode;
}

interface TableProps<Row> {
  /** The name of the table for a screen reader. */
  label: string;
  columns: readonly TableColumn<Row>[];
  rows: readonly Row[];
  rowKey: (row: Row) => string;
  /**
   * Every column of words keeps room for its words, and a table that is wider than its box scrolls
   * sideways inside the box instead of squeezing its columns (the answers in the chat window, plan 51).
   */
  scrolls?: boolean;
  /** Many figure columns in a narrow card: the dense look described at the top of this file. */
  dense?: boolean;
}

const CELL = 'px-3 py-2 align-middle';
const CELL_DENSE = 'px-2 py-2 align-middle';
const KIND_CLASS: Record<TableColumnKind, string> = {
  text: 'text-start',
  // direction: ltr + text-align: center is the middle of the column in both languages (F17).
  number: 'text-center',
  centre: 'text-center',
  action: 'text-center',
};

/**
 * The width classes of a size: the width of its kind, the same in every table (plan 39 R5). It is the
 * width the column has when there is room; a table with many figures in a narrow card shrinks its
 * columns together, like a grid that must fit (NFR-USE-15), so there is never a sideways scroll.
 */
const SIZE_CLASS: Record<TableColumnSize, string> = {
  code: 'w-col-code',
  money: 'w-col-money',
  qty: 'w-col-qty',
  date: 'w-col-date',
  datetime: 'w-col-datetime',
  status: 'w-col-status',
  ledger: 'w-1/6',
};

/** The sizes a dense table narrows (plan 75). The others keep their width. */
const DENSE_SIZE_CLASS: Partial<Record<TableColumnSize, string>> = {
  money: 'w-col-dense-figure',
  qty: 'w-col-dense-count',
};

/** The same widths as least widths, for a table that scrolls instead of squeezing (`scrolls`). */
const MIN_SIZE_CLASS: Record<TableColumnSize, string> = {
  code: 'min-w-col-code',
  money: 'min-w-col-money',
  qty: 'min-w-col-qty',
  date: 'min-w-col-date',
  datetime: 'min-w-col-datetime',
  status: 'min-w-col-status',
  ledger: 'min-w-col-money',
};

/** What the alignment check reads: which edge the column's words and figures stand on. */
const ALIGN_OF: Record<TableColumnKind, 'text' | 'num' | 'centre'> = {
  text: 'text',
  number: 'num',
  centre: 'centre',
  action: 'centre',
};

/** Direction is set once per column kind, never by the language of the screen (F37). */
function directionOf(kind: TableColumnKind): 'ltr' | undefined {
  return kind === 'number' ? 'ltr' : undefined;
}

function classOf(
  column: { kind?: TableColumnKind; size?: TableColumnSize },
  nameColumn: boolean,
  holdSize: boolean,
  dense: boolean,
): string {
  const kind = column.kind ?? 'text';
  const hold = holdSize && column.size !== undefined ? ` ${MIN_SIZE_CLASS[column.size]}` : '';
  const width =
    column.size === undefined
      ? ''
      : ` ${(dense ? DENSE_SIZE_CLASS[column.size] : undefined) ?? SIZE_CLASS[column.size]}`;
  return `${dense ? CELL_DENSE : CELL} ${KIND_CLASS[kind]}${width}${hold}${nameColumn ? (dense ? ' min-w-col-dense-name' : ' min-w-col-name') : ''}`;
}

export function Table<Row>({
  label,
  columns,
  rows,
  rowKey,
  scrolls = false,
  dense = false,
}: TableProps<Row>) {
  const hasTotal = columns.some((column) => column.total !== undefined);
  // The first column of words keeps room for a name; the figure columns give way (plan 39 R5).
  const nameAt = columns.findIndex((column) => (column.kind ?? 'text') === 'text');
  /** Which columns keep room for words: the first one, or every column of words when the table scrolls. */
  const keepsRoom = (column: TableColumn<Row>, position: number) =>
    position === nameAt || (scrolls && (column.kind ?? 'text') === 'text');
  return (
    <div className="min-w-0 overflow-x-auto">
      <table aria-label={label} className="w-full border-collapse type-body">
        <thead className="bg-surface-readonly text-ink-muted">
          <tr>
            {columns.map((column, position) => {
              const kind = column.kind ?? 'text';
              return (
                <th
                  key={column.id}
                  scope="col"
                  dir={directionOf(kind)}
                  data-align={ALIGN_OF[kind]}
                  className={`${classOf(column, keepsRoom(column, position), scrolls, dense)} font-normal${dense ? ' text-balance' : ''}`}
                >
                  {kind === 'action' ? (
                    <span className="sr-only">{column.header}</span>
                  ) : (
                    column.header
                  )}
                </th>
              );
            })}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={rowKey(row)} className="border-t border-border">
              {columns.map((column, position) => {
                const kind = column.kind ?? 'text';
                return (
                  <td
                    key={column.id}
                    dir={directionOf(kind)}
                    data-align={ALIGN_OF[kind]}
                    className={classOf(column, keepsRoom(column, position), scrolls, dense)}
                  >
                    {column.cell(row)}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
        {hasTotal ? (
          <tfoot className="bg-surface-sunken type-label">
            <tr className="border-t border-border">
              {columns.map((column, position) => {
                const kind = column.kind ?? 'text';
                return (
                  <td
                    key={column.id}
                    dir={directionOf(kind)}
                    data-align={ALIGN_OF[kind]}
                    className={classOf(column, keepsRoom(column, position), scrolls, dense)}
                  >
                    {column.total}
                  </td>
                );
              })}
            </tr>
          </tfoot>
        ) : null}
      </table>
    </div>
  );
}
