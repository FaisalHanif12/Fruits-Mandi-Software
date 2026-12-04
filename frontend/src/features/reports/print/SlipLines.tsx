// The labelled lines under the goods of a party's day slip (PRD FR-19.12, v1.12): for a buyer, the
// goods value, commission, لاگا, today's total, other entries, paid today, what is left today, the
// previous balance, the new balance and the total نگ; for a seller, the gross sale, each deduction,
// the net sale of the day and the same lines after it. They are a card of labels and values, the
// figures in one column on the physical right edge with the side word (بنام or جمع) after a balance in
// a slot of its own, so every figure stands under the one above (NFR-USE-19, plan 39 R8). Every line,
// every figure and every side comes from the backend; this file draws them and adds up nothing
// (CLAUDE.md rule 1). A line the backend sent EMPTY (nothing paid yet) is a blank to write in by hand,
// never a zero. The other entries of the day are one line each, named by their kind and number (پیشگی 4,
// ادائیگی 2), in place of "other entries"; the entries that make up what was paid stand indented under
// it. A line of the sale on a day with no sale is left out (plan 112).

import { useLocalization } from '@fluent/react';
import { Fragment } from 'react';
import type { ReportId } from '../../../bindings/ReportId';
import type { ReportPrintCell } from '../../../bindings/ReportPrintCell';
import type { ReportPrintSummaryLine } from '../../../bindings/ReportPrintSummaryLine';
import { NumberRuns } from '../../../shared/grid/NumberRuns';
import { Num } from '../../../shared/ui/Num';
import { OTHER_LINE_ID, entryText, isSellerSlip, shownLines, slipLabelId } from '../slip-lines';
import { Cell, ZERO_SIDE_ID } from './PrintCell';

/** The lines that close a block of the card: a rule above them and a strong line. */
const SUBTOTAL_IDS: ReadonlySet<string> = new Set([
  'report-r35-today-total',
  'report-r35-net-sale',
]);

/** The side of a balance on a slip is written for the person who reads it (plan 78, Umar 17-11-2026). */
const SLIP_SIDE_ID: Readonly<Record<string, string>> = {
  'report-side-dr': 'print-slip-side-dr',
  'report-side-cr': 'print-slip-side-cr',
};

/** The line the slip ends on: the new balance, with a double rule under it. */
const TOTAL_IDS: ReadonlySet<string> = new Set(['report-r35-new-balance']);

/**
 * True when the print is one party's day slip: the party day sheet (R35) with the goods columns
 * (item, packing, quantity, rate, amount) and not the table of every party, which starts with a code.
 */
export function isSlip(data: {
  report?: ReportId | undefined;
  columns: readonly { key: string }[];
}): boolean {
  return data.report === 'R35' && data.columns[0]?.key === 'item';
}

function rowClass(id: string): string {
  if (TOTAL_IDS.has(id)) return 'print-amount-total';
  return SUBTOTAL_IDS.has(id) ? 'print-amount-subtotal' : '';
}

/** A figure and, in the slot after it, the side word of a balance (empty for plain money). */
function SlipValue({ cell }: { cell: ReportPrintCell }) {
  const { l10n } = useLocalization();
  switch (cell.type) {
    case 'empty':
      // Nothing paid yet: a line for the collector to write the amount on.
      return <span className="print-write-line" aria-hidden="true" />;
    case 'balance':
      return (
        <span className="print-slip-value">
          <Num>{cell.text}</Num>
          <span className="print-balance-side">
            {cell.side_id === ZERO_SIDE_ID
              ? null
              : l10n.getString(SLIP_SIDE_ID[cell.side_id] ?? cell.side_id)}
          </span>
        </span>
      );
    case 'money':
    case 'number':
      return (
        <span className="print-slip-value">
          <Num>{cell.text}</Num>
          <span className="print-balance-side" />
        </span>
      );
    default:
      return <Cell cell={cell} />;
  }
}

/** The entries of a line, one row each, named by their kind and number. */
function EntryRows({
  entries,
  under,
}: {
  entries: NonNullable<ReportPrintSummaryLine['entries']>;
  /** True for the entries that make up the line above them: they stand indented under it. */
  under: boolean;
}) {
  const { l10n } = useLocalization();
  const say = (id: string, vars?: Record<string, string>) => l10n.getString(id, vars);
  return (
    <>
      {entries.map((entry, index) => (
        <tr key={index} className={under ? 'print-slip-sub' : ''} data-entry={entry.type_id}>
          <th scope="row">
            <NumberRuns text={entryText(entry, say)} />
          </th>
          <td className="print-num">
            <SlipValue cell={entry.cell} />
          </td>
        </tr>
      ))}
    </>
  );
}

interface SlipLinesProps {
  lines: readonly ReportPrintSummaryLine[];
  /**
   * False to leave out the entries that make up what was paid, under that line: the parchi is short, so
   * several stand on one A4 page and each figure shows once (PRD FR-19.15).
   */
  paidParts?: boolean;
}

export function SlipLines({ lines, paidParts = true }: SlipLinesProps) {
  const { l10n } = useLocalization();
  const shown = shownLines(lines);
  if (shown.length === 0) return null;
  const seller = isSellerSlip(lines);
  return (
    <div className="print-summary">
      <table className="print-amounts print-slip-lines">
        <tbody>
          {shown.map((line) => {
            const entries = line.entries ?? [];
            // "Other entries" is not written: each of its entries is, with its own name and figure.
            if (line.label_id === OTHER_LINE_ID && entries.length > 0) {
              return <EntryRows key={line.label_id} entries={entries} under={false} />;
            }
            return (
              <Fragment key={line.label_id}>
                <tr className={rowClass(line.label_id)}>
                  <th scope="row">{l10n.getString(slipLabelId(line.label_id, seller))}</th>
                  <td className="print-num">
                    <SlipValue cell={line.cell} />
                  </td>
                </tr>
                {entries.length === 0 || !paidParts ? null : <EntryRows entries={entries} under />}
              </Fragment>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
