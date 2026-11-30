// A party's statement with one row for each entry (PRD FR-12.47, FR-19.16, plan 78 A7, B1 to B3, plan 109):
// date, entry ("بکری 1", "ادائیگی 1", with the mark of an edit), the goods, each on its own short line as
// "(item qty . rate)", then what makes up a sale so its total is explained: a buyer's goods value, commission
// and لاگا, then بنام, جمع, the part of the credit paid on the spot (نقد) and the running balance; a seller's
// خام بکری, commission and other deductions, then جمع, بنام and the balance. The first row is the balance the
// account was made with
// (ابتدائی بقایا, its own entry) or, in a window that starts later, the balance brought forward. One بکری is one
// row, with the money paid on the spot in it, and an entry that an edit or a cancel replaced is not on the list
// (it is behind "منسوخ بھی دکھائیں"). A row opens under itself with its items in full (the same lines as the
// party ledger R13), its narration and its edit, and two buttons: that day's slip and the record itself. The
// figures are the backend's; this adds up nothing (CLAUDE.md rule 1). The table is the shared `DayTable`, with
// a key for each row, because one date can hold many rows.

import { Localized, useLocalization } from '@fluent/react';
import { Pencil, Printer } from 'lucide-react';
import { useMemo, type ReactNode } from 'react';
import type { LedgerSide } from '../../../bindings/LedgerSide';
import type { StatementRows } from '../../../bindings/StatementRows';
import type { StatementRowsRow } from '../../../bindings/StatementRowsRow';
import { isZeroPaisa, isoToDisplayDate } from '../../../shared/format';
import { DayTable, NumberRuns, useListContext, type DayColumn } from '../../../shared/grid';
import { Balance, Button, Num, RUNNING_NUMBER } from '../../../shared/ui';
import { PartyDaySlip, detailLines, goodsLineParts, useOpenRowSource } from '../../reports';

// Each column's share of the width, so all nine or ten fit at every window size with nothing cut or sideways
// (NFR-USE-15): the goods, the balance with its side word and the long headings are wider, short ones narrower.
const SHARE = {
  date: 1.05,
  entry: 0.85,
  detail: 1.75,
  figure: 0.9,
  commission: 1.28,
  laga: 0.7,
  deductions: 1.18,
  balance: 1.5,
} as const;

/** The key of a row: one date can hold many entries. */
export function entryKey(row: Pick<StatementRowsRow, 'entry_id'>): string {
  return String(row.entry_id);
}

interface StatementEntriesProps {
  /** The party: an opened entry can show the R35 slip of its day for him. */
  accountId: number;
  /** Buyer or seller: a buyer has the column for the money he paid on the spot. */
  kind: LedgerSide;
  rows: readonly StatementRowsRow[];
  /** The backend's figures of the period: the balance brought forward, its sums and its closing balance. */
  totals: Pick<
    StatementRows,
    | 'brought_forward'
    | 'goods_total_paisa'
    | 'commission_total_paisa'
    | 'laga_total_paisa'
    | 'other_deductions_total_paisa'
    | 'dr_total_paisa'
    | 'cr_total_paisa'
    | 'on_spot_total_paisa'
    | 'closing'
  >;
  open: ReadonlySet<string>;
  onToggle: (key: string, open: boolean) => void;
  active: string | null;
  onActive: (key: string) => void;
  /** The keys of the entries whose day slip shows in place; it is the screen's, so it outlives a print preview. */
  slips: ReadonlySet<string>;
  onSlip: (key: string, shown: boolean) => void;
  /** Prints the slip of one day (the R35 slip of this party). */
  onDaySlip: (date: string) => void;
  empty: ReactNode;
  busy: boolean;
  /** The Fluent message ID of the list's name, read by screen readers. */
  labelId: string;
}

/** The mark of an edited entry: the word is always written (NFR-USE-12); pointing at it shows the reason. */
function EditedBadge({ edited }: { edited: NonNullable<StatementRowsRow['edited']> }) {
  const { l10n } = useLocalization();
  const reason = edited.reason ?? '';
  return (
    <span
      className="inline-flex items-center gap-1 rounded-1 bg-warn-soft px-2 type-body text-warn"
      title={reason === '' ? undefined : l10n.getString('party-ledgers-edited-reason', { reason })}
      data-edited-mark=""
    >
      <Pencil aria-hidden="true" className="size-icon-sm" />
      <Localized id="edit-mark" />
    </span>
  );
}

/**
 * The goods of a sale row, one short line each in the way of R5, "(آم 20 . 1,000)": the item (a lot's name on a
 * seller), the quantity and the rate (plan 109). A narrow column breaks a line only between the item and
 * "qty . rate)". Nothing on a row with no sale.
 */
function GoodsLines({ row }: { row: StatementRowsRow }) {
  const context = useListContext();
  return (
    <span className="flex flex-col items-center gap-1 type-body">
      {row.goods.map((line, index) => {
        const [item, figures] = goodsLineParts(line, context);
        // The space between the two parts is for a reader of the text; the gap draws it.
        return (
          <span key={index} className="flex flex-wrap justify-center gap-x-1" data-goods-line="">
            <span className="whitespace-nowrap">
              <NumberRuns text={item} />
            </span>{' '}
            <span className="whitespace-nowrap">
              <NumberRuns text={figures} />
            </span>
          </span>
        );
      })}
    </span>
  );
}

/**
 * A part of a sale's total (goods value, commission, لاگا, deductions), the backend's figure. A 0 is left empty,
 * as on the print: an opening, a receipt or cash lent has none of them.
 */
function SalePart({ paisa }: { paisa: StatementRowsRow['goods_paisa'] }) {
  return isZeroPaisa(paisa) ? null : <Num paisa={paisa} />;
}

/** The entry's own words: its kind and number, and the mark of an edit or of a replaced entry. */
function EntryLabel({ row }: { row: StatementRowsRow }) {
  return (
    <span className="inline-flex flex-wrap items-center justify-center gap-x-2 gap-y-1">
      <Localized id={row.type_id}>
        <span />
      </Localized>
      {row.number === null ? null : <Num>{String(row.number)}</Num>}
      {row.edited === null ? null : <EditedBadge edited={row.edited} />}
      {row.is_replaced ? (
        <Localized id="party-ledgers-replaced">
          <span className="type-body text-ink-muted" />
        </Localized>
      ) : null}
    </span>
  );
}

/** The R35 slip of the day of an entry, in place, with its own print preview (PRD FR-12.47, FR-19.12). */
function DaySlipInPlace({
  accountId,
  date,
  onPrint,
}: {
  accountId: number;
  date: string;
  onPrint: (date: string) => void;
}) {
  const { l10n } = useLocalization();
  const shown = isoToDisplayDate(date);
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <Localized id="party-ledgers-day-heading" vars={{ date: shown }} elems={RUNNING_NUMBER}>
          <h3 className="type-section" />
        </Localized>
        <Button
          accessibleName={l10n.getString('party-ledgers-day-print-name', { date: shown })}
          onClick={() => {
            onPrint(date);
          }}
        >
          <Printer aria-hidden="true" className="size-icon-md" />
          <Localized id="report-preview" />
        </Button>
      </div>
      <PartyDaySlip accountId={accountId} date={date} inPlace />
    </div>
  );
}

/**
 * What an open row shows: the items in full, the narration and the edit, then two buttons: the slip of that
 * day, shown in place, and the record itself.
 */
function EntryDetail({
  accountId,
  row,
  slip,
  onSlip,
  onDaySlip,
}: {
  accountId: number;
  row: StatementRowsRow;
  slip: boolean;
  onSlip: (shown: boolean) => void;
  onDaySlip: (date: string) => void;
}) {
  const { l10n } = useLocalization();
  const context = useListContext();
  const openSource = useOpenRowSource();
  const lines = detailLines(row.parts, context);
  const editReason = row.edited?.reason ?? '';
  return (
    <div className="flex flex-col gap-2">
      {lines.length === 0 ? null : (
        <ul className="flex list-none flex-col gap-1 type-body">
          {lines.map((line, index) => (
            <li key={index}>
              <bdi dir="auto">{line}</bdi>
            </li>
          ))}
        </ul>
      )}
      {row.narration === null || row.narration === '' ? null : (
        <p className="type-body text-ink-muted">
          <bdi dir="auto">{row.narration}</bdi>
        </p>
      )}
      {editReason === '' ? null : (
        <p className="type-body text-ink-muted">
          <bdi dir="auto">
            {l10n.getString('party-ledgers-edited-reason', { reason: editReason })}
          </bdi>
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        <Button
          expanded={slip}
          onClick={() => {
            onSlip(!slip);
          }}
        >
          <Localized id="party-ledgers-day-slip-button" />
        </Button>
        <Button
          onClick={() => {
            openSource(row.source);
          }}
        >
          <Localized id="party-ledgers-open-record" />
        </Button>
      </div>
      {slip ? <DaySlipInPlace accountId={accountId} date={row.date} onPrint={onDaySlip} /> : null}
    </div>
  );
}

export function StatementEntries({
  accountId,
  kind,
  totals,
  slips,
  onSlip,
  onDaySlip,
  ...table
}: StatementEntriesProps) {
  const buyer = kind === 'buyer';
  // The money paid on the spot waits for the normal step, so the compact step (1024 px) never scrolls sideways
  // (NFR-USE-15, F22); it is already inside the row's جمع. The parts of a sale always show (plan 109).
  const columns = useMemo<readonly DayColumn<StatementRowsRow>[]>(() => {
    type Column = DayColumn<StatementRowsRow>;
    const part = (
      key: string,
      headerId: string,
      value: (row: StatementRowsRow) => StatementRowsRow['goods_paisa'],
      total: StatementRowsRow['goods_paisa'],
      grow: number = SHARE.figure,
    ): Column => ({
      key,
      headerId,
      grow,
      cell: (row) => <SalePart paisa={value(row)} />,
      footer: <Num paisa={total} />,
    });
    const debit: Column = {
      key: 'debit',
      grow: SHARE.figure,
      headerId: 'party-ledgers-col-debit',
      cell: (row) => <Num paisa={row.dr_paisa} />,
      footer: <Num paisa={totals.dr_total_paisa} />,
    };
    const credit: Column = {
      key: 'credit',
      grow: SHARE.figure,
      headerId: 'party-ledgers-col-credit',
      cell: (row) => <Num paisa={row.cr_paisa} />,
      footer: <Num paisa={totals.cr_total_paisa} />,
    };
    const commission = part(
      'commission',
      'party-ledgers-col-commission',
      (row) => row.commission_paisa,
      totals.commission_total_paisa,
      SHARE.commission,
    );
    // A buyer: مال کی رقم + کمیشن + لاگا = his بنام. A seller: خام بکری − کمیشن − کٹوتی = his جمع.
    const money: Column[] = buyer
      ? [
          part(
            'goods',
            'party-ledgers-col-goods',
            (row) => row.goods_paisa,
            totals.goods_total_paisa,
          ),
          commission,
          part(
            'laga',
            'party-ledgers-col-laga',
            (row) => row.laga_paisa,
            totals.laga_total_paisa,
            SHARE.laga,
          ),
          debit,
          credit,
          {
            key: 'cash',
            grow: SHARE.figure,
            headerId: 'party-ledgers-col-cash',
            fromStep: 'normal',
            cell: (row) => <Num paisa={row.on_spot_paisa} />,
            footer: <Num paisa={totals.on_spot_total_paisa} />,
          },
        ]
      : [
          part(
            'gross',
            'party-ledgers-col-gross',
            (row) => row.goods_paisa,
            totals.goods_total_paisa,
          ),
          commission,
          part(
            'deductions',
            'party-ledgers-col-deductions',
            (row) => row.other_deductions_paisa,
            totals.other_deductions_total_paisa,
            SHARE.deductions,
          ),
          credit,
          debit,
        ];
    return [
      {
        key: 'date',
        grow: SHARE.date,
        headerId: 'party-ledgers-col-date',
        cell: (row) => <Num>{isoToDisplayDate(row.date)}</Num>,
        footer: (
          <Localized id="glossary-meezan">
            <span />
          </Localized>
        ),
      },
      {
        key: 'entry',
        grow: SHARE.entry,
        headerId: 'party-ledgers-col-entry',
        cell: (row) => <EntryLabel row={row} />,
        lead: <Localized id="party-ledgers-brought-forward" />,
      },
      {
        key: 'detail',
        headerId: 'party-ledgers-col-detail',
        grow: SHARE.detail,
        cell: (row) => <GoodsLines row={row} />,
      },
      ...money,
      {
        key: 'balance',
        headerId: 'party-ledgers-col-running',
        grow: SHARE.balance,
        cell: (row) => <Balance balance={row.balance} />,
        footer: <Balance balance={totals.closing} />,
        lead: <Balance balance={totals.brought_forward} />,
      },
    ];
  }, [buyer, totals]);
  // The balance brought forward is a line of its own only when there is one (a window that starts after the
  // first entry, or an account made with a balance before the period).
  const withLead = totals.brought_forward.side !== 'zero';
  return (
    <DayTable
      columns={columns}
      rowKey={entryKey}
      withLead={withLead}
      renderDay={(key) => {
        const row = table.rows.find((candidate) => entryKey(candidate) === key);
        return row === undefined ? null : (
          <EntryDetail
            accountId={accountId}
            row={row}
            slip={slips.has(key)}
            onSlip={(shown) => {
              onSlip(key, shown);
            }}
            onDaySlip={onDaySlip}
          />
        );
      }}
      {...table}
    />
  );
}
