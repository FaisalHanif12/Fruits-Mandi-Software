// The item lines of a مال آیا and of a خریداری inside the entry card (plan 113 Sections 13.4 and 13.5, PRD FR-12.41), in the
// same way the جنرل card draws its lines: one set of shared boxes per line, line 1 always, then the filled ones and one
// blank line, at most ten. The compulsory boxes of every line stand in ضروری and the optional ones in اختیاری (FR-7.97). A line's boxes are `l<n>_item`, `l<n>_packing`, `l<n>_qty`, `l<n>_weight`, then (a purchase)
// `l<n>_rate`, `l<n>_freight`, `l<n>_labour`, `l<n>_other_cost`, and `l<n>_other_qty`, `l<n>_shop_name`. The text is what the
// Owner typed; the backend reads it and works out every figure (CLAUDE.md rule 1).

import { useLocalization } from '@fluent/react';
import type { ArrivalLineInput } from '../../../../bindings/ArrivalLineInput';
import type { PurchaseLineInput } from '../../../../bindings/PurchaseLineInput';
import { Num } from '../../../../shared/ui';
import { MasterBox, MoneyBox, QtyBox, TextBox } from './boxes';
import { isEmpty, recordIdOf, recordKey, textOrNull, type Values } from './fields';

export const MAX_GOODS_LINES = 10;

export type GoodsLineKind = 'arrival' | 'purchase';

const PARTS = [
  'item',
  'packing',
  'qty',
  'weight',
  'rate',
  'freight',
  'labour',
  'other_cost',
  'other_qty',
  'shop_name',
] as const;

export type GoodsLinePart = (typeof PARTS)[number];

export function lineKey(n: number, part: GoodsLinePart): string {
  return `l${String(n)}_${part}`;
}

/** True when anything is typed or chosen on line `n`. */
function isFilled(v: Values, n: number): boolean {
  return PARTS.some((part) => !isEmpty(v[lineKey(n, part)]));
}

/** The numbers of the lines the card draws: line 1, every line up to the last filled one, and one blank after it. */
export function shownLines(v: Values): number[] {
  let last = 0;
  for (let n = 1; n <= MAX_GOODS_LINES; n += 1) if (isFilled(v, n)) last = n;
  const count = Math.min(MAX_GOODS_LINES, last + 1);
  return Array.from({ length: count }, (_, index) => index + 1);
}

/** The numbers of the filled lines, in order: the lines that are sent, so `lines[i]` of an error is the i-th of these. */
export function filledLineNumbers(v: Values): number[] {
  return shownLines(v).filter((n) => isFilled(v, n));
}

function common(v: Values, n: number, note: string | null) {
  const at = (part: GoodsLinePart) => (v[lineKey(n, part)] ?? '').trim();
  return {
    key: `l${String(n)}`,
    item_id: recordIdOf(at('item')),
    packing_id: recordIdOf(at('packing')),
    qty: at('qty'),
    weight: textOrNull(at('weight')),
    note,
    other_qty: textOrNull(at('other_qty')),
    shop_name: textOrNull(at('shop_name')),
  };
}

/** What the مال آیا screen sends for these lines. */
export function arrivalLinesOf(v: Values): ArrivalLineInput[] {
  return filledLineNumbers(v).map((n) => common(v, n, textOrNull(v['note'])));
}

/** What the خریداری screen sends for these lines. */
export function purchaseLinesOf(v: Values): PurchaseLineInput[] {
  return filledLineNumbers(v).map((n) => ({
    ...common(v, n, textOrNull(v['note'])),
    rate: (v[lineKey(n, 'rate')] ?? '').trim(),
    freight: textOrNull(v[lineKey(n, 'freight')]),
    labour: textOrNull(v[lineKey(n, 'labour')]),
    other_cost: textOrNull(v[lineKey(n, 'other_cost')]),
  }));
}

interface GoodsCardLinesProps {
  kind: GoodsLineKind;
  /** Which boxes of each line: the compulsory ones (ضروری) or the optional ones (اختیاری), as the card's parts are. */
  part: 'required' | 'optional';
  v: Values;
  onChange: (key: string, text: string) => void;
  /** The backend's problem of one box of line `n`, if any. */
  errorOf: (n: number, field: string) => React.ReactNode;
}

/** The columns of one row, written whole so the style build finds each class. */
const COLUMNS: Record<GoodsLineKind, Record<GoodsCardLinesProps['part'], string>> = {
  purchase: { required: 'grid-cols-5', optional: 'grid-cols-5' },
  arrival: { required: 'grid-cols-4', optional: 'grid-cols-4' },
};

/**
 * The lines as a small table: the column headings are drawn once, on the first row (the other rows keep them for a
 * screen reader), and each row starts with its line number, so an optional box is never taken for another line's.
 */
export function GoodsCardLines({ kind, part, v, onChange, errorOf }: GoodsCardLinesProps) {
  const { l10n } = useLocalization();
  const purchase = kind === 'purchase';
  return (
    <div
      role="group"
      aria-label={l10n.getString('goods-lines-title')}
      className="flex flex-col gap-1"
    >
      {shownLines(v).map((n, index) => {
        const text = (field: GoodsLinePart) => v[lineKey(n, field)] ?? '';
        // The key of a record is `i12` or `p3`, as the card keeps every record.
        const pick = (prefix: 'i' | 'p') => (key: string, chosen: string) => {
          const id = recordIdOf(chosen);
          onChange(key, id === null ? '' : recordKey(prefix, id));
        };
        const quiet = index > 0;
        return (
          <div
            key={n}
            role="group"
            aria-label={l10n.getString('assistant-draft-ventures-line', { line: String(n) })}
            className="flex items-end gap-2"
          >
            <span
              aria-hidden="true"
              className="flex h-control w-4 shrink-0 items-center text-ink-muted"
            >
              <Num inherit>{n}</Num>
            </span>
            <div className={`grid min-w-0 flex-1 items-start gap-2 ${COLUMNS[kind][part]}`}>
              {part === 'required' ? (
                <>
                  <MasterBox
                    name={lineKey(n, 'item')}
                    labelId="glossary-qism-maal"
                    scope="item"
                    value={text('item')}
                    onChange={pick('i')}
                    error={errorOf(n, 'item_id')}
                    hideLabel={quiet}
                  />
                  <MasterBox
                    name={lineKey(n, 'packing')}
                    labelId="glossary-packing"
                    scope="packing"
                    value={text('packing')}
                    onChange={pick('p')}
                    error={errorOf(n, 'packing_id')}
                    hideLabel={quiet}
                  />
                  <QtyBox
                    name={lineKey(n, 'qty')}
                    labelId="goods-line-col-qty"
                    value={text('qty')}
                    onChange={onChange}
                    error={errorOf(n, 'qty')}
                    hideLabel={quiet}
                  />
                  <QtyBox
                    name={lineKey(n, 'weight')}
                    labelId="goods-line-col-weight"
                    value={text('weight')}
                    onChange={onChange}
                    error={errorOf(n, 'weight')}
                    hideLabel={quiet}
                  />
                  {purchase ? (
                    <MoneyBox
                      name={lineKey(n, 'rate')}
                      labelId="goods-line-col-rate"
                      value={text('rate')}
                      onChange={onChange}
                      error={errorOf(n, 'rate')}
                      hideLabel={quiet}
                    />
                  ) : null}
                </>
              ) : (
                <>
                  {purchase ? (
                    <>
                      <MoneyBox
                        name={lineKey(n, 'freight')}
                        labelId="glossary-kiraya"
                        value={text('freight')}
                        onChange={onChange}
                        error={errorOf(n, 'freight')}
                        hideLabel={quiet}
                      />
                      <MoneyBox
                        name={lineKey(n, 'labour')}
                        labelId="glossary-mazdoori"
                        value={text('labour')}
                        onChange={onChange}
                        error={errorOf(n, 'labour')}
                        hideLabel={quiet}
                      />
                      <MoneyBox
                        name={lineKey(n, 'other_cost')}
                        labelId="purchases-field-other-cost"
                        value={text('other_cost')}
                        onChange={onChange}
                        error={errorOf(n, 'other_cost')}
                        hideLabel={quiet}
                      />
                    </>
                  ) : null}
                  <QtyBox
                    name={lineKey(n, 'other_qty')}
                    labelId="goods-line-col-other-qty"
                    value={text('other_qty')}
                    onChange={onChange}
                    error={errorOf(n, 'other_qty')}
                    hideLabel={quiet}
                  />
                  <div className={purchase ? 'min-w-0' : 'col-span-3 min-w-0'}>
                    <TextBox
                      name={lineKey(n, 'shop_name')}
                      labelId="goods-line-col-shop"
                      value={text('shop_name')}
                      onChange={onChange}
                      error={errorOf(n, 'shop_name')}
                      hideLabel={quiet}
                    />
                  </div>
                </>
              )}
            </div>
          </div>
        );
      })}
    </div>
  );
}
