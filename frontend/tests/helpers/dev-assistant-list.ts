// A list card for the development page /dev/assistant (plan 113 Section 5.3, PRD FR-7.101), so it can be opened and
// measured in a plain browser tab: `#/dev/assistant?open&ask=x&reply=list` (a mixed list with a row that asks and a name
// that is not found) or `reply=list30` (the longest list). The values are samples in the shapes `backend` sends. Every
// figure a row draws still comes from the dev stand-in's previews. Never part of a build.

import type { AnswerName } from '../../src/bindings/AnswerName';
import type { AnswerOption } from '../../src/bindings/AnswerOption';
import type { AskReply } from '../../src/bindings/AskReply';
import type { DraftAction } from '../../src/bindings/DraftAction';
import type { DraftCard } from '../../src/bindings/DraftCard';
import type { DraftList } from '../../src/bindings/DraftList';
import type { DraftListRow } from '../../src/bindings/DraftListRow';
import type { ListRowState } from '../../src/bindings/ListRowState';
import draftReady from '../fixtures/assistant_reply_draft_ready.json';
import { IDS } from './bikri-data';

type Boxes = Record<string, [string, boolean]>;

const TODAY = '2026-10-10';
const akram = `a${String(IDS.akram)}`;
const rahim = `a${String(IDS.rahim)}`;

const NAMES = new Map<string, AnswerName>([
  [akram, { name_ur: 'اکرم', name_en: 'Akram', tag: null, code: '0021' }],
  [rahim, { name_ur: 'رحیم', name_en: 'Rahim', tag: null, code: '0019' }],
]);

const money = (party: string, amount: string): Boxes => ({
  party: [party, true],
  amount: [amount, true],
  date: [TODAY, true],
});

function cardOf(action: DraftAction, boxes: Boxes, draftId: string): DraftCard {
  const base = (draftReady as unknown as AskReply).draft;
  if (base === undefined) throw new Error('The sample card is missing.');
  return {
    ...base,
    draft_id: draftId,
    action,
    fields: Object.entries(boxes).map(([key, [text, required]]) => ({
      key,
      text,
      source: 'question' as const,
      required,
    })),
    missing: [],
    question: null,
  };
}

function rowOf(
  number: number,
  action: DraftAction,
  boxes: Boxes,
  state: ListRowState = 'ready',
): DraftListRow {
  const party = boxes['party']?.[0];
  const amount = Number(boxes['amount']?.[0] ?? '0');
  return {
    number,
    card: cardOf(action, boxes, `dl-${String(number)}`),
    name: party === undefined ? null : (NAMES.get(party) ?? null),
    amount: (amount === 0 ? null : amount * 100) as never,
    state,
    unknown_name: null,
    saved: null,
  };
}

/** A row whose party is one of two of the same name: the question is on this row only. */
function asking(number: number): DraftListRow {
  const row = rowOf(number, 'receipt', money('', '1000'), 'asks');
  const options: AnswerOption[] = [...NAMES].map(([key, name]) => ({
    key,
    name,
    city: null,
    balance: null,
    checked: false,
    dead: false,
  }));
  return {
    ...row,
    card: {
      ...row.card,
      missing: ['party'],
      question: { key: 'party', choices: options.map((option) => ({ value: option.key, option })) },
    },
  };
}

/** A name that matches no account. */
function unknown(number: number): DraftListRow {
  return {
    ...rowOf(number, 'receipt', money('', '500'), 'not_found'),
    unknown_name: 'فراز',
  };
}

function listOf(rows: DraftListRow[]): DraftList {
  const ready = rows.filter((row) => row.state === 'ready');
  // Summed from the text of the amount box, as a stand-in for the backend's own totals.
  const sum = (kinds: DraftAction[]) =>
    ready
      .filter((row) => kinds.includes(row.card.action))
      .reduce(
        (total, row) =>
          total +
          Number(row.card.fields.find((field) => field.key === 'amount')?.text ?? '0') * 100,
        0,
      );
  return {
    list_id: 'dev-list',
    rows,
    totals: {
      count: ready.length,
      money_in: sum(['receipt']) as never,
      money_out: sum(['payment', 'shop_expense']) as never,
      cash_after: 6148400 as never,
    },
    unread: [],
    too_many: false,
  };
}

const LISTS: Readonly<Record<string, () => DraftList>> = {
  list: () =>
    listOf([
      rowOf(1, 'receipt', money(akram, '5000')),
      rowOf(2, 'receipt', money(rahim, '3000')),
      rowOf(3, 'payment', money(akram, '2500')),
      rowOf(4, 'shop_expense', {
        kind: ['shop', true],
        head: ['h1', true],
        amount: ['3000', true],
        date: [TODAY, true],
      }),
      asking(5),
      unknown(6),
    ]),
  // The longest list: 30 rows, mixed (PRD FR-7.101).
  list30: () =>
    listOf(
      Array.from({ length: 30 }, (_, index) =>
        rowOf(
          index + 1,
          'receipt',
          money(index % 2 === 0 ? akram : rahim, String(1000 + index * 100)),
        ),
      ),
    ),
};

/** The reply for `reply=list` or `reply=list30`, or undefined for any other name. */
export function listReplyFor(name: string | null): AskReply | undefined {
  const make = name === null ? undefined : LISTS[name];
  if (make === undefined) return undefined;
  const base = draftReady as unknown as AskReply;
  return { ...base, outcome: 'draft', draft: undefined, list: make() } as unknown as AskReply;
}

/** What the list's own commands answer: the same list again (the stand-in changes nothing). */
export const listHandlers: Record<string, (input: Record<string, unknown>) => unknown> = {
  assistant_list_refresh: () => ({
    ...(draftReady as unknown as AskReply),
    outcome: 'draft',
    draft: undefined,
    list: LISTS['list']?.(),
  }),
};
