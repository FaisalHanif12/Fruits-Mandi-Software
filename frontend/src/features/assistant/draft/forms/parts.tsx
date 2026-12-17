// The small pieces every form of the entry card is built from (plan 113 Section 7.2): the three parts of the card
// (ضروری, اختیاری, اثر), the amount in words under an amount, the cursor that starts on the first missing box, and the
// list of what the backend refused or warned about. Each is the shared design system's piece; nothing is new.

import { useQuery } from '@tanstack/react-query';
import { Localized } from '@fluent/react';
import { useEffect, useRef, useState, type ReactNode, type RefObject } from 'react';
import type { Balance as BalanceData } from '../../../../bindings/Balance';
import type { DraftAction } from '../../../../bindings/DraftAction';
import type { DraftCard } from '../../../../bindings/DraftCard';
import type { FieldError } from '../../../../bindings/FieldError';
import type { CashCheck } from '../../../../bindings/CashCheck';
import type { UiError } from '../../../../bindings/UiError';
import { formatPaisa, useGrouping } from '../../../../shared/format';
import { useDebouncedValue } from '../../../../shared/hooks';
import { useLanguage } from '../../../../shared/i18n';
import {
  Balance,
  Button,
  CashNote,
  ErrorMessage,
  ErrorNotice,
  Notice,
  Num,
} from '../../../../shared/ui';
import { CardLines } from '../line/Lines';
import { isStop } from '../model';
import { amountWords } from './api';
import { isRequired } from './fields';
import { useShort, useYesLine } from './short';

/** How long the amount must stay as typed before its words are asked for (NFR-SPD-7). */
const WORDS_DELAY_MS = 50;

/** The parts that say what the entry does. */
const EFFECT_PARTS: ReadonlySet<string> = new Set([
  'assistant-draft-form-part-effect',
  'edit-review-title',
]);

interface CardPartProps {
  /** The Fluent id of the heading: `assistant-draft-form-part-required`, `-optional` or `-effect`. */
  titleId: string;
  children: ReactNode;
}

/** One part of the card, with its heading. */
export function CardPart({ titleId, children }: CardPartProps) {
  // In a short window (1366 x 768) the effect's heading stands beside what it heads, so the card fits (FR-7.97).
  const short = useShort() !== null;
  const beside = EFFECT_PARTS.has(titleId) && !short;
  return (
    // A part never scrolls by itself: only the card's body does, so no part is ever squeezed out of sight.
    <section
      className={
        beside
          ? 'flex shrink-0 flex-col gap-1 short:flex-row short:items-baseline short:gap-3'
          : 'flex shrink-0 flex-col gap-1'
      }
      data-part={titleId}
    >
      <Localized id={titleId}>
        {/* In the shortest window (1024 x 600) the headings are read out but not drawn, so the compulsory boxes fit (FR-7.97). */}
        <h3 className={short ? 'sr-only' : 'type-label shrink-0 text-ink-muted shortest:sr-only'} />
      </Localized>
      {beside ? <div className="flex min-w-0 flex-1 flex-col gap-1">{children}</div> : children}
    </section>
  );
}

/**
 * The amount in words under an amount (PRD FR-19.7): the backend writes it, from the text typed in the box (it reads
 * `5000+2000` as 7,000). Nothing shows while the box is empty or the backend finds no amount in it.
 */
export function AmountWords({ text }: { text: string }) {
  const language = useLanguage();
  const typed = useDebouncedValue(text.trim(), WORDS_DELAY_MS);
  const words = useQuery({
    queryKey: ['assistant-draft', 'words', typed, language],
    queryFn: () => amountWords(typed, language),
    enabled: typed !== '',
    staleTime: Infinity,
  });
  const shown = words.data?.words;
  if (typed === '' || shown === undefined || shown === null || shown === '') return null;
  return <span className="type-body text-ink-muted">{shown}</span>;
}

/**
 * Puts the cursor on the first missing box when the card opens (plan 113 Section 7.3). Each box sits in an element
 * with `data-box="<key>"`. Without a missing box nothing moves: the shell focuses the save button.
 */
export function useStartAt(key: string | null | undefined) {
  const root = useRef<HTMLDivElement>(null);
  // Only when the card opens: the Owner's own typing moves the cursor after that.
  const first = useRef(key);
  useEffect(() => {
    const wanted = first.current;
    if (wanted === null || wanted === undefined) return;
    // A choice box (a garden, a trip, a kind) is a button with the combobox role, not an input.
    const inBox = ['input', 'textarea', '[role="combobox"]'].map(
      (what) => `[data-box="${wanted}"] ${what}`,
    );
    // Without scrolling: the card opens at its top, so the first line is in view whatever box the cursor starts in.
    root.current?.querySelector<HTMLElement>(inBox.join(', '))?.focus({ preventScroll: true });
  }, []);
  return root;
}

/**
 * The warnings a card shows (plan 113 Section 9, PRD FR-7.99): those of the screen's own preview, then the backend's
 * reading of the card (`card.warnings`: above the usual, the same entry today, a date that is not today, a credit
 * limit passed ...), once each by code. A code the form already draws itself is left out (`own`). They ask and never
 * block: the shell reads them as the need of a yes.
 */
export function noteWarnings(
  preview: readonly FieldError[] | undefined,
  card: DraftCard,
  own: readonly string[] = [],
): FieldError[] {
  const seen = new Set<string>(own);
  return [...(preview ?? []), ...(card.warnings ?? [])].filter((warning) => {
    // A stop is no warning to say yes to: the list row says it itself (plan 114 17.6).
    if (isStop(warning.code) || seen.has(warning.code)) return false;
    seen.add(warning.code);
    return true;
  });
}

/** The warnings of the backend's preview, one amber note each, as the screens show them. */
export function WarningNotes({ warnings }: { warnings: readonly FieldError[] }) {
  // In the short mode the first warning carries the "ہاں، پھر بھی" button, on its own line (plan 114 Section 5.4).
  const yes = useYesLine(warnings.length > 0);
  return (
    <>
      {warnings.map((warning, index) => (
        <Notice
          key={`${warning.code}-${String(index)}`}
          tone="warn"
          {...(index === 0 && yes !== null ? { action: yes } : {})}
        >
          {/* A part of his own message can be long and has no spaces to break at: it wraps (plan 114 Section 21 point 25). */}
          <ErrorMessage item={warning}>
            <span className="break-words" />
          </ErrorMessage>
        </Notice>
      ))}
    </>
  );
}

/** What the last save refused, for what no box shows. */
export function SaveRefusal({
  error,
  fieldsShown,
}: {
  error: UiError | null;
  fieldsShown: readonly string[];
}) {
  // The short mode draws no box, so no refusal waits for its box: all of them are told here (plan 114 Section 5.3).
  const short = useShort();
  return error === null ? null : (
    <ErrorNotice error={error} fieldsShown={short === null ? fieldsShown : []} />
  );
}

/** One box of a form: its key, whether it is compulsory when the card does not say, and what draws it (null: not shown now). */
export interface BoxSpec {
  key: string;
  required: boolean;
  node: ReactNode;
  /** The box takes the whole row of the part (the lines of a جنرل). */
  wide?: boolean;
  /** The box takes two columns of the row (a pair of names side by side), so other boxes can stand beside it. */
  pair?: boolean;
  /** An optional box that holds nothing and has nothing to say: it may wait behind "more boxes" (PRD FR-7.97). */
  fold?: boolean;
  /**
   * The reason, sign or partner code (of an edit, or of a new جنرل): the only boxes the short mode still draws
   * (PRD FR-7.100).
   */
  proof?: boolean;
}

/** The cards with many small boxes take one column more at 1366 x 768 (PRD FR-7.97). */
const DENSE_CARDS: ReadonlySet<DraftAction> = new Set(['account', 'commission_rule']);

/** How much of its row a box takes. */
function cellOf(box: BoxSpec): string {
  if (box.wide === true) return 'col-span-full min-w-0';
  return box.pair === true ? 'col-span-2 min-w-0' : 'min-w-0';
}

/**
 * The optional boxes that wait behind "more boxes". Which boxes can wait is settled when the card is first drawn, and
 * they stand last, so a box never moves while it is typed in. One that gets a value or a problem shows by itself.
 */
function useMoreBoxes(optional: readonly BoxSpec[], grid: RefObject<HTMLDivElement | null>) {
  const [behind] = useState(
    () => new Set(optional.filter((box) => box.fold === true).map((box) => box.key)),
  );
  const [opened, setOpened] = useState<{ first: string } | null>(null);
  const ordered = [
    ...optional.filter((box) => !behind.has(box.key)),
    ...optional.filter((box) => behind.has(box.key)),
  ];
  const waits = (box: BoxSpec) => behind.has(box.key) && box.fold === true;
  const first = opened === null ? ordered.find(waits) : undefined;
  useEffect(() => {
    if (opened === null) return;
    // The button is gone: the cursor goes on to the first of the boxes it showed.
    const cell = grid.current?.querySelector(`[data-cell="${opened.first}"]`);
    cell?.querySelector<HTMLElement>('input, textarea, [role="combobox"]')?.focus();
  }, [opened, grid]);
  return {
    visible: opened === null ? ordered.filter((box) => !waits(box)) : ordered,
    open:
      first === undefined
        ? null
        : () => {
            setOpened({ first: first.key });
          },
  };
}

/**
 * The compulsory boxes first, then what the entry does, then the optional ones (plan 113 Section 7.2: the plan lists the
 * effect last, but the effect stands before the optional boxes, so it is seen first). The card says which boxes are
 * compulsory; a box the card does not list is what the form's own `required` says.
 */
export function Boxes({
  card,
  boxes,
  between,
  dense = false,
}: {
  card: DraftCard;
  boxes: readonly BoxSpec[];
  /** What stands between the compulsory and the optional boxes: the effect, so it is seen before them. */
  between?: ReactNode;
  /** One column more, for a card whose compulsory boxes would otherwise take two rows. */
  dense?: boolean;
}) {
  const shown = boxes.filter((box) => box.node !== null);
  // The date is filled by the app (today), so it stands with the compulsory boxes where it is seen (NFR-USE-27).
  const up = (box: BoxSpec) => isRequired(card, box.key, box.required) || box.key === 'date';
  const compulsory = shown.filter(up);
  const optional = shown.filter((box) => !up(box));
  const grid = dense || DENSE_CARDS.has(card.action) ? 'card-boxes card-boxes-dense' : 'card-boxes';
  const optionalGrid = useRef<HTMLDivElement>(null);
  const more = useMoreBoxes(optional, optionalGrid);
  const short = useShort() !== null;
  if (short) {
    // The short mode: the lines of the entry (read-only), what it does and says, then only the boxes of the proof.
    const proof = shown.filter((box) => box.proof === true);
    return (
      <>
        <CardLines card={card} />
        {between}
        {proof.length === 0 ? null : (
          <div className="card-boxes" data-slot="assistant-draft-proof">
            {proof.map((box) => (
              <div key={box.key} className={cellOf(box)}>
                {box.node}
              </div>
            ))}
          </div>
        )}
      </>
    );
  }
  return (
    <>
      <CardPart titleId="assistant-draft-form-part-required">
        <div className={grid}>
          {compulsory.map((box) => (
            <div key={box.key} className={cellOf(box)}>
              {box.node}
            </div>
          ))}
        </div>
      </CardPart>
      {between}
      {optional.length === 0 ? null : (
        <CardPart titleId="assistant-draft-form-part-optional">
          <div ref={optionalGrid} className={grid}>
            {more.visible.map((box) => (
              <div key={box.key} data-cell={box.key} className={cellOf(box)}>
                {box.node}
              </div>
            ))}
            {more.open === null ? null : (
              <div className="min-w-0 self-end">
                <Button navStop expanded={false} onClick={more.open}>
                  <Localized id="assistant-draft-form-more-boxes">
                    <span />
                  </Localized>
                </Button>
              </div>
            )}
          </div>
        </CardPart>
      )}
    </>
  );
}

/**
 * Cash in hand before and after the entry (plan 113 Section 7.2), when the entry takes cash out and the backend read
 * it (PRD FR-6.7). A receipt does not lower cash, so the backend does not read it: nothing shows then.
 */
export function CashLine({ cash }: { cash: CashCheck }) {
  const grouping = useGrouping();
  if (!cash.lowers_cash) return null;
  return (
    <Localized
      id="assistant-draft-form-cash-line"
      vars={{
        before: formatPaisa(cash.cash_before_paisa, { grouping }),
        after: formatPaisa(cash.cash_after_paisa, { grouping }),
      }}
      elems={{ num: <Num /> }}
    >
      <p className="type-body" />
    </Localized>
  );
}

/** The words of the two balances: a party's own balance, or what a payable khata owes (plan 113 Section 13.2). */
export type BalanceWords = 'balance' | 'khata';

/** A party's balance before and after the entry, then the cash line: what most entries do (plan 113 Section 7.2, B5). */
export function BalanceEffect({
  now,
  after,
  words = 'balance',
  cash,
}: {
  now: BalanceData;
  after: BalanceData;
  words?: BalanceWords;
  cash: CashCheck;
}) {
  const khata = words === 'khata';
  return (
    <div className="flex flex-col gap-2">
      <p className="flex flex-wrap items-baseline gap-x-6 gap-y-1 type-body">
        <span className="flex items-baseline gap-2">
          <Localized
            id={khata ? 'assistant-draft-form-khata-owes-now' : 'vouchers-current-balance'}
          />
          <Balance balance={now} />
        </span>
        <span className="flex items-baseline gap-2">
          <Localized
            id={khata ? 'assistant-draft-form-khata-owes-after' : 'vouchers-new-balance'}
          />
          <Balance balance={after} />
        </span>
      </p>
      <CashLine cash={cash} />
      <CashNote cash={cash} />
    </div>
  );
}
