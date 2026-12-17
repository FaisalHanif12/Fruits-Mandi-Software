// The lines of an entry that has lines (a جنرل, a مال آیا, a خریداری), read-only, on the short card (plan 114 Section 5.1,
// PRD FR-7.97, S16): the Owner sees every account with its side and amount, or every item with its quantity and rate,
// before the one press. Each line is drawn from the card's own values, so a side or an amount the model swapped can be
// seen. Nothing is worked out here (CLAUDE.md rule 1): an amount is the text it came as, with the app's group marks.

import { Localized, useLocalization } from '@fluent/react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import { choiceId } from '../choice-words';
import { isEmpty, valuesOf } from '../forms/fields';
import { Joined } from './Sep';
import { ValueText } from './ValueText';

/**
 * The parts of a line, in the order they are read, each with the words of its box. A part without words (the account,
 * the item, the packing, the side) names the line itself.
 */
const PARTS: readonly (readonly [string, string | null])[] = [
  ['account', null],
  ['side', null],
  ['amount', null],
  ['item', null],
  ['packing', null],
  ['qty', 'goods-line-col-qty'],
  ['weight', 'goods-line-col-weight'],
  ['rate', 'goods-line-col-rate'],
  ['freight', 'glossary-kiraya'],
  ['labour', 'glossary-mazdoori'],
  ['other_cost', 'purchases-field-other-cost'],
  ['other_qty', 'goods-line-col-other-qty'],
  ['shop_name', 'goods-line-col-shop'],
  ['narration', null],
];

/** The key of one box of one line: `l3_qty` is the quantity of line 3. */
function keyOf(n: number, part: string): string {
  return ['l', String(n), '_', part].join('');
}

/** The numbers of the lines that hold something, in order. */
export function lineNumbersOf(card: DraftCard): number[] {
  const v = valuesOf(card);
  const numbers = new Set<number>();
  for (const key of Object.keys(v)) {
    const n = /^l(\d+)_/.exec(key)?.[1];
    if (n !== undefined && !isEmpty(v[key])) numbers.add(Number(n));
  }
  return [...numbers].sort((a, b) => a - b);
}

/** Every line of the card, one row each. Nothing is drawn for a card with no lines. */
export function CardLines({ card }: { card: DraftCard }) {
  const { l10n } = useLocalization();
  const v = valuesOf(card);
  const numbers = lineNumbersOf(card);
  if (numbers.length === 0) return null;
  return (
    <ul
      data-slot="assistant-draft-lines"
      aria-label={l10n.getString('cashbook-general-lines-title')}
      className="flex shrink-0 flex-col gap-1"
    >
      {numbers.map((n) => {
        const parts = PARTS.flatMap(([part, label]) => {
          const key = keyOf(n, part);
          const text = v[key] ?? '';
          if (isEmpty(text)) return [];
          const side = part === 'side' ? choiceId(key, text) : null;
          return [
            <span key={part} className="inline-flex items-baseline gap-1">
              {label === null ? null : (
                <span className="text-ink-muted">
                  <Localized id={label} />
                </span>
              )}
              {side === null ? (
                <ValueText fieldKey={key} text={text} />
              ) : (
                <Localized id={side}>
                  <span className="type-lead text-ink" />
                </Localized>
              )}
            </span>,
          ];
        });
        return (
          <li
            key={n}
            data-line={n}
            className="flex flex-wrap items-baseline gap-x-2 type-body text-ink"
          >
            <Joined parts={parts} />
          </li>
        );
      })}
    </ul>
  );
}
