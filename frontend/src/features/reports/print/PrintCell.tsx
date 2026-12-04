// The cells of a printed report, in the print language (PRD FR-7.36, FR-19.13): one cell of the
// backend's print data as markup, and the class of its column. The printed report and the slips of all
// the credit buyers (R5) are laid out with these, so a figure, a date, a name and a sale line look the
// same on both. Every figure and date is already written by the backend in the print language; this
// file lays them out and adds up nothing (CLAUDE.md rule 1).

import { useLocalization, type ReactLocalization } from '@fluent/react';
import type { ReportColumnKind } from '../../../bindings/ReportColumnKind';
import type { ReportPrintCell } from '../../../bindings/ReportPrintCell';
import type { ReportPrintDetailPart } from '../../../bindings/ReportPrintDetailPart';
import type { ReportPrintMessageArg } from '../../../bindings/ReportPrintMessageArg';
import { gradedItem } from '../../../shared/format';
import { NumberRuns } from '../../../shared/grid/NumberRuns';
import { PrintName } from '../../../shared/print';
import { scriptOf } from '../../../shared/text/scriptHint';
import { Code } from '../../../shared/ui/Code';
import { Num } from '../../../shared/ui/Num';
import { cashLentMessageId, goodsFigures, monthMessageId } from '../cells';

/** The column kinds that hold figures: they are centred in their column (NFR-USE-19, plan 39 R1). */
const FIGURE_KINDS: ReadonlySet<ReportColumnKind> = new Set([
  'number',
  'money',
  'balance',
  'percent',
  'weight',
]);

/** The message of a zero balance's side: a nil balance has no side word. */
export const ZERO_SIDE_ID = 'report-side-zero';

function DetailLine({ part, shortSale }: { part: ReportPrintDetailPart; shortSale: boolean }) {
  const { l10n } = useLocalization();
  // The words of the print language, for the quality that follows an item (PRD FR-12.42).
  const say = (id: string, vars?: Record<string, string>) => l10n.getString(id, vars);
  switch (part.kind) {
    case 'sale':
      // The buyers' list (R5) writes a line as the client's own print does: "(item qty . rate)".
      if (shortSale) {
        return (
          // Spaces round the dot stay, the line does not wrap, and each number is in Inter (F25).
          <p className="print-nowrap">
            <NumberRuns
              text={l10n.getString('report-detail-sale-short', {
                item: gradedItem(say, part.item, part.grade),
                qty: part.qty,
                rate: part.rate,
              })}
            />
          </p>
        );
      }
      return (
        <p>
          <NumberRuns
            text={l10n.getString('report-detail-sale', {
              number: part.bikri_number,
              item: gradedItem(say, part.item, part.grade),
              qty: part.qty,
              packing: part.packing,
              rate: part.rate,
              value: part.value,
              commission: part.commission,
              laga: part.laga,
            })}
          />
        </p>
      );
    case 'lot':
      return (
        <p>
          <NumberRuns
            text={l10n.getString('report-detail-lot', {
              number: part.bikri_number,
              item: part.item,
              qty: part.qty,
              packing: part.packing,
              gross: part.gross,
              deductions: part.deductions,
            })}
          />
        </p>
      );
    case 'cash_lent':
      return (
        <p>
          <NumberRuns text={l10n.getString(cashLentMessageId(part), { reason: part.reason })} />
        </p>
      );
    case 'paid_on_spot':
      // The mark on the credit line of money paid on the spot (PRD FR-12.44, FR-19.8). The number is
      // the بکری number, already written by the backend.
      return (
        <p>
          <NumberRuns
            text={l10n.getString('report-detail-paid-on-spot', { number: part.bikri_number })}
          />
        </p>
      );
    case 'goods':
      // A goods line of a party's statement (plan 109): "(item qty . rate)" as R5 writes a line, on one line.
      // The kilos of goods sold by weight come before the rate per kg.
      return (
        <p className="print-nowrap">
          <NumberRuns
            text={`${say('party-ledgers-goods-item', { item: gradedItem(say, part.item, part.grade) })} ${goodsFigures(say, part.qty, part.rate, part.weight)}`}
          />
        </p>
      );
    case 'text':
      return (
        <p>
          <bdi dir="auto">
            <NumberRuns text={part.text} />
          </bdi>
        </p>
      );
  }
}

/**
 * A Fluent message with the arguments of a print `message` cell. An argument is a text the backend
 * already wrote, or another message that is worked out first (a voucher number inside a sentence).
 */
function printMessageText(
  l10n: ReactLocalization,
  id: string,
  args: readonly ReportPrintMessageArg[],
): string {
  const vars: Record<string, string> = {};
  for (const arg of args) {
    vars[arg.name] =
      arg.value.type === 'text'
        ? arg.value.text
        : printMessageText(l10n, arg.value.id, arg.value.args);
  }
  return l10n.getString(id, vars);
}

interface CellProps {
  cell: ReportPrintCell;
  /** The buyers' list (R5) writes each sale line as "(item qty . rate)". */
  shortSale?: boolean;
  /**
   * A party is written as his name with tag and phone, without his code: the table has a column of
   * codes before it (the party day sheet R35, the client's own layout, FR-19.12).
   */
  nameOnly?: boolean;
}

export function Cell({ cell, shortSale = false, nameOnly = false }: CellProps) {
  const { l10n } = useLocalization();
  switch (cell.type) {
    case 'empty':
      return null;
    case 'text':
      // One word with no space (a truck number, a code) is never broken at its hyphen: "LES-1234".
      return (
        <bdi dir="auto" className={/\s/.test(cell.text) ? undefined : 'print-nobreak'}>
          <NumberRuns text={cell.text} />
        </bdi>
      );
    case 'label':
      return <NumberRuns text={l10n.getString(cell.id)} />;
    case 'number':
    case 'money':
    case 'percent':
    case 'weight':
    case 'date':
      return <Num>{cell.text}</Num>;
    case 'month':
      return (
        <>
          {l10n.getString(monthMessageId(cell.month))} <Num>{cell.year}</Num>
        </>
      );
    case 'balance':
      return (
        <span className="print-balance">
          <Num>{cell.text}</Num>
          <span className="print-balance-side">
            {cell.side_id === ZERO_SIDE_ID ? null : l10n.getString(cell.side_id)}
          </span>
        </span>
      );
    case 'party': {
      const { party } = cell;
      // The name, then the tag in its own isolate (PRD 10.2, FR-19.13): the shared `PrintName`.
      return (
        <>
          {nameOnly ? null : (
            <>
              <Code>{party.short_code ?? party.code}</Code>{' '}
            </>
          )}
          <PrintName name={party.name} tag={party.tag ?? undefined} />
          {party.phone === undefined ? null : (
            <>
              {' '}
              <Code>{party.phone}</Code>
            </>
          )}
        </>
      );
    }
    case 'names':
      // The script of the whole name; a date inside it keeps its digit order (F25).
      return (
        <bdi lang={scriptOf(cell.text)}>
          <NumberRuns text={cell.text} />
        </bdi>
      );
    case 'doc': {
      const kind = l10n.getString(cell.type_id);
      return cell.number === null ? (
        <>{kind}</>
      ) : (
        <>
          {kind} <Num>{cell.number}</Num>
        </>
      );
    }
    case 'detail':
      return (
        <div className="print-lines">
          {cell.parts.map((part, index) => (
            <DetailLine key={index} part={part} shortSale={shortSale} />
          ))}
        </div>
      );
    case 'message':
      // A sentence of a partner statement line: the backend wrote every figure in the print
      // language, so the message only puts the words around them (PRD FR-17.10).
      return <NumberRuns text={printMessageText(l10n, cell.id, cell.args)} />;
  }
}

/**
 * Which edge a column stands on, for the alignment check (plan 39): `num` is centred, `name` is words
 * at the start edge even when they are made of digits (a trip is its number and its day), `text` is
 * words at the start edge.
 */
export function alignOf(kind: ReportColumnKind): 'num' | 'name' | 'text' {
  if (FIGURE_KINDS.has(kind) || kind === 'date' || kind === 'month') return 'num';
  return kind === 'names' || kind === 'party' ? 'name' : 'text';
}

/** Figures are centred in their column; a date and the kind of an entry stay on one line. */
export function cellClass(kind: ReportColumnKind): string {
  if (FIGURE_KINDS.has(kind)) return 'print-num';
  // A date is a figure: centred with its heading, in the width of a date (plan 39 R1, R5).
  if (kind === 'date' || kind === 'month') return 'print-num print-col-date';
  if (kind === 'doc') return 'print-nowrap';
  return '';
}
