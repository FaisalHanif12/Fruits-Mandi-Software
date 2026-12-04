// The labelled lines under the goods of a party's day slip on screen (PRD FR-19.12, v1.12): the
// buyer's goods value, commission, لاگا, today's total, paid today, what is left, the previous and the
// new balance; the seller's gross sale, deductions and net sale of the day. A card of labels and
// values: the figures end on one physical right edge and a balance has its side word (بنام or جمع) in
// a slot after it, so every figure stands under the one above (NFR-USE-19, plan 39 R8). Every line,
// figure and side is the backend's; nothing is added up here (CLAUDE.md rule 1). A line the backend
// sent EMPTY (nothing paid yet) is a blank for the collector to write on, never a zero. The other
// entries of the day are one line each, named by their kind and number, and the entries that make up
// what was paid stand indented under it, as on the print (plan 112).

import { Localized, useLocalization } from '@fluent/react';
import type { ReactNode } from 'react';
import type { ReportCell } from '../../../bindings/ReportCell';
import type { ReportSummaryLine } from '../../../bindings/ReportSummaryLine';
import { NumberRuns } from '../../../shared/grid/NumberRuns';
import { Num } from '../../../shared/ui';
import { sideMessageId } from '../../../shared/ui/Balance';
import { OTHER_LINE_ID, entryText, isSellerSlip, shownLines, slipLabelId } from '../slip-lines';

/** The lines that close a block of the card: a rule above them and the label weight. */
const SUBTOTAL_IDS: ReadonlySet<string> = new Set([
  'report-r35-today-total',
  'report-r35-net-sale',
]);

/** The line the slip ends on, set apart from the rest. */
const TOTAL_IDS: ReadonlySet<string> = new Set(['report-r35-new-balance']);

function SlipValue({ cell }: { cell: ReportCell }) {
  switch (cell.type) {
    case 'empty':
      return <span className="slip-write-line" aria-hidden="true" />;
    case 'balance': {
      const side = sideMessageId(cell.side);
      return (
        <>
          <Num paisa={cell.paisa} />
          <span className="slip-side">{side === null ? null : <Localized id={side} />}</span>
        </>
      );
    }
    case 'money':
      return (
        <>
          <Num paisa={cell.paisa} />
          <span className="slip-side" />
        </>
      );
    case 'number':
      return (
        <>
          <Num>{String(cell.value)}</Num>
          <span className="slip-side" />
        </>
      );
    default:
      return null;
  }
}

function lineClass(id: string): string {
  if (TOTAL_IDS.has(id)) return 'type-section border-t-2 border-ink pt-2';
  if (SUBTOTAL_IDS.has(id)) return 'type-label border-t border-ink';
  return 'type-body';
}

/** One line of the card: its words at the start edge, its figure at the physical right edge. */
function CardLine({
  label,
  cell,
  className,
}: {
  label: ReactNode;
  cell: ReportCell;
  className: string;
}) {
  return (
    <div
      className={`flex items-center justify-between gap-3 border-b border-border py-1 text-ink ${className}`}
    >
      <dt className="min-w-0">{label}</dt>
      <dd className="value-col">
        <SlipValue cell={cell} />
      </dd>
    </div>
  );
}

export function SlipSummary({ lines }: { lines: readonly ReportSummaryLine[] }) {
  const { l10n } = useLocalization();
  const shown = shownLines(lines);
  if (shown.length === 0) return null;
  const seller = isSellerSlip(lines);
  const say = (id: string, vars?: Record<string, string>) => l10n.getString(id, vars);
  return (
    <section className="flex w-slip-card max-w-full shrink-0 flex-col rounded-3 border border-border bg-surface p-4">
      <dl className="flex flex-col">
        {shown.flatMap((line) => {
          const entries = line.entries ?? [];
          // "Other entries" is not written: each of its entries is, with its own name and figure.
          const named = line.label_id === OTHER_LINE_ID && entries.length > 0;
          const own = named ? null : (
            <CardLine
              key={line.label_id}
              label={<Localized id={slipLabelId(line.label_id, seller)} />}
              cell={line.cell}
              className={lineClass(line.label_id)}
            />
          );
          return [
            own,
            ...entries.map((entry, index) => (
              <CardLine
                key={`${line.label_id}-${String(index)}`}
                label={<NumberRuns text={entryText(entry, say)} />}
                cell={entry.cell}
                // The parts of what was paid stand indented under it; a named entry is a line of its own.
                className={named ? 'type-body' : 'type-label ps-4 text-ink-muted'}
              />
            )),
          ];
        })}
      </dl>
    </section>
  );
}

/** True when the page is one party's day slip (the goods columns), not the table of every party. */
export function isSlipPage(page: { id: string; columns: readonly { key: string }[] }): boolean {
  return page.id === 'R35' && page.columns[0]?.key === 'item';
}
