// The key numbers of the sale, docked under the grids in compact and normal windows (plan 38, sale
// book), so the munshi sees them while he types in the grids above: the lot on screen, or the whole
// sale when the summary's switch says so. They are خام بکری, کل اخراجات, صافی بکری and the buyers'
// bills, on one line, and the cash note when cash would go below zero. Every number is the
// backend's, taken straight from the preview with formatPaisa; nothing is added up here
// (CLAUDE.md rule 1).
//
// It sits under the scrolling area of the screen, not over it, so it can never cover a grid or the
// cell being typed in. The page puts it at the bottom, on the row of the round assistant button and
// short of it (Umar, 04-12-2026).
//
// It holds no button, link or field, so the Tab key and the arrow keys pass over it (it is not a
// tab stop). It is a region with a name, not a live region, so a screen reader does not read it
// out on every key press. In a wide window the summary has its own column and this is not drawn.

import { Localized, useLocalization } from '@fluent/react';
import { TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import type { CashCheck } from '../../../bindings/CashCheck';
import { formatPaisa, useGrouping } from '../../../shared/format';
import { Num, TimedNote } from '../../../shared/ui';
import { lotLabelVars } from '../lot-name';
import type { SummaryTotals } from '../types';

interface Group {
  /** The words in front of the numbers: the lot, or the whole sale. Null: one lot, no words. */
  label: ReactNode;
  /** Null: the backend could not work this out yet (nothing finished in it). */
  totals: SummaryTotals | null;
  /** The net is below zero: the seller owes it (PRD FR-12.7). */
  netIsNegative: boolean;
  /** How many lines the numbers leave out, their quantity being wrong (PRD FR-12.6). */
  leftOut: number;
}

interface NumbersStripProps {
  lotNumber: number;
  /** The lot's seller and item, said after its number (PRD FR-12.6). Empty: the number alone. */
  lotWho?: string | undefined;
  /** How many lots the sale has. With one lot the lot is the whole sale, so no name is needed. */
  lotCount: number;
  /** The whole sale is on screen (the lot / whole switch of the summary): its numbers are shown. */
  showWhole: boolean;
  lot: Omit<Group, 'label'>;
  whole: Omit<Group, 'label'>;
  cash: CashCheck;
}

/** The four numbers of the strip: the Fluent ID of their words, and the number to show. */
const NUMBERS = [
  { id: 'glossary-kham-bikri', pick: (totals: SummaryTotals) => totals.gross, isNet: false },
  {
    id: 'bikri-summary-deductions',
    pick: (totals: SummaryTotals) => totals.deductions,
    isNet: false,
  },
  { id: 'glossary-safi-bikri', pick: (totals: SummaryTotals) => totals.net, isNet: true },
  {
    id: 'bikri-summary-buyer-total',
    pick: (totals: SummaryTotals) => totals.buyer_total,
    isNet: false,
  },
] as const;

function StripRow({ label, totals, netIsNegative, leftOut }: Group) {
  return (
    <div className="flex flex-wrap items-baseline gap-x-4">
      {label === null ? null : <span className="type-label text-ink">{label}</span>}
      {totals === null ? (
        <Localized id={leftOut > 0 ? 'bikri-strip-waits-qty' : 'bikri-strip-incomplete'}>
          <span className="type-body text-ink-muted" />
        </Localized>
      ) : (
        NUMBERS.map((number) => (
          <span
            key={number.id}
            className={`type-body inline-flex items-baseline gap-1 ${number.isNet && netIsNegative ? 'text-due' : 'text-ink'}`}
          >
            <Localized id={number.id}>
              <span className="text-ink-muted" />
            </Localized>
            <Num paisa={number.pick(totals)} />
          </span>
        ))
      )}
      {totals !== null && leftOut > 0 ? (
        <TimedNote>
          <Localized id="bikri-strip-left-out" vars={{ count: leftOut }}>
            <span className="type-body text-warn" />
          </Localized>
        </TimedNote>
      ) : null}
    </div>
  );
}

export function NumbersStrip({
  lotNumber,
  lotWho,
  lotCount,
  showWhole,
  lot,
  whole,
  cash,
}: NumbersStripProps) {
  const { l10n } = useLocalization();
  const grouping = useGrouping();
  return (
    <section
      aria-label={l10n.getString('bikri-strip-label')}
      className="flex shrink-0 flex-wrap items-baseline gap-x-6 gap-y-1 rounded-3 border border-border bg-surface px-3 py-1"
    >
      {showWhole ? (
        <StripRow label={lotCount > 1 ? <Localized id="bikri-summary-whole" /> : null} {...whole} />
      ) : (
        <StripRow
          label={
            lotCount > 1 ? (
              <Localized
                id="bikri-summary-lot"
                vars={{ ...lotLabelVars(lotNumber, lotWho ?? '') }}
              />
            ) : null
          }
          {...lot}
        />
      )}
      {cash.needs_confirm ? (
        <TimedNote>
          <p className="flex items-center gap-2 type-body text-warn">
            <TriangleAlert aria-hidden="true" className="size-icon-sm shrink-0" />
            <Localized
              id="common-cash-after"
              vars={{ amount: formatPaisa(cash.cash_after_paisa, { grouping }) }}
              elems={{ num: <Num /> }}
            >
              <span />
            </Localized>
          </p>
        </TimedNote>
      ) : null}
    </section>
  );
}
