// A list card for the development page /dev/assistant (plan 113 Section 5.3, PRD FR-7.101), so it can be opened and
// measured in a plain browser tab: `#/dev/assistant?open&ask=x&reply=list` (a mixed list with a row that asks and a name
// that is not found), `reply=umar` (Umar's message of 10-12-2026) or `reply=list30` (the longest list, 50 rows). The values are samples in the shapes `backend` sends. Every
// figure a row draws still comes from the dev stand-in's previews. Never part of a build.

import type { AnswerName } from '../../src/bindings/AnswerName';
import type { AnswerOption } from '../../src/bindings/AnswerOption';
import type { AskReply } from '../../src/bindings/AskReply';
import type { DraftAction } from '../../src/bindings/DraftAction';
import type { DraftCard } from '../../src/bindings/DraftCard';
import type { DraftList } from '../../src/bindings/DraftList';
import type { DraftListRow } from '../../src/bindings/DraftListRow';
import type { FieldError } from '../../src/bindings/FieldError';
import type { ListRowState } from '../../src/bindings/ListRowState';
import draftReady from '../fixtures/assistant_reply_draft_ready.json';
import { IDS } from './bikri-data';
import { devValue } from './dev-bridge';

type Boxes = Record<string, [string, boolean]>;

const TODAY = '2026-10-10';
const akram = `a${String(IDS.akram)}`;
const rahim = `a${String(IDS.rahim)}`;

const NAMES = new Map<string, AnswerName>([
  [akram, { name_ur: 'اکرم', name_en: 'Akram', tag: null, code: '0021' }],
  [rahim, { name_ur: 'رحیم', name_en: 'Rahim', tag: null, code: '0019' }],
]);

// Umar's second message of 10-12-2026: "haroon ki wasooli 10k or ans ki 20k or mani ki 50k add krdo".
// The row names him; the party of its card is a real account of the dev data, so the row's own form can read it.
const HAROON: AnswerName = { name_ur: 'ہارون', name_en: 'Haroon', tag: null, code: '0021' };
// What the backend gives for each button: the name, the code, the city and the balance with its side (plan 114 S7).
const LAHORE = { ur: 'لاہور', en: 'Lahore' };
const MULTAN = { ur: 'ملتان', en: 'Multan' };
interface Near {
  /** The kind of record, said after the name (plan 114 S18). */
  role?: AnswerOption['role'];
  key: string;
  name: AnswerName;
  city: AnswerOption['city'];
  balance: AnswerOption['balance'];
}
const owes = (paisa: number): AnswerOption['balance'] => ({
  type: 'balance',
  paisa: paisa as never,
  side: 'dr',
});
export const ANS: Near[] = [
  {
    role: 'buyer',
    key: 'a31',
    name: { name_ur: 'انس', name_en: 'Anas', tag: null, code: '0022' },
    city: LAHORE,
    balance: owes(26726000),
  },
  {
    role: 'seller',
    key: 'a32',
    name: { name_ur: 'انس', name_en: 'Anas', tag: null, code: '03050001' },
    city: MULTAN,
    balance: owes(1250000),
  },
];
export const CLOSE: Near[] = [
  {
    role: 'buyer',
    key: 'a41',
    name: { name_ur: 'مانی', name_en: 'Maani', tag: null, code: '0044' },
    city: LAHORE,
    balance: owes(4500000),
  },
  {
    role: 'money_lent',
    key: 'a42',
    name: { name_ur: 'ماہی', name_en: 'Mahi', tag: null, code: '0045' },
    city: MULTAN,
    balance: owes(0),
  },
];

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
    questions: [],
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
function asking(
  number: number,
  amount = '1000',
  same: Near[] = [...NAMES].map(([key, name]) => ({
    key,
    name,
    city: LAHORE,
    balance: owes(1000000),
  })),
): DraftListRow {
  const row = rowOf(number, 'receipt', money('', amount), 'asks');
  const options: AnswerOption[] = same.map(({ key, name, city, balance, role }) => ({
    key,
    name,
    city,
    balance,
    ...(role === undefined ? {} : { role }),
    checked: false,
    dead: false,
  }));
  return {
    ...row,
    card: {
      ...row.card,
      missing: ['party'],
      question: {
        key: 'party',
        ask: 'assistant-ask-which',
        choices: options.map((option) => ({ value: option.key, option })),
      },
      questions: [
        {
          key: 'party',
          ask: 'assistant-ask-which',
          choices: options.map((option) => ({ value: option.key, option })),
        },
      ],
    },
  };
}

/** A name that matches no account, with the close names as buttons (plan 114 U4). */
function unknown(number: number, amount = '500', word = 'فراز', close: Near[] = []): DraftListRow {
  const row = rowOf(number, 'receipt', money('', amount), 'not_found');
  const options: AnswerOption[] = close.map(({ key, name, city, balance, role }) => ({
    key,
    name,
    city,
    balance,
    ...(role === undefined ? {} : { role }),
    checked: false,
    dead: false,
  }));
  return {
    ...row,
    unknown_name: word,
    card: {
      ...row.card,
      missing: ['party'],
      // The same question the single card asks: the words he typed, and the close names as buttons (plan 114 S9).
      question: {
        key: 'party',
        ask: options.length === 1 ? 'assistant-ask-meant' : 'assistant-ask-not-found',
        typed: word,
        choices: options.map((option) => ({ value: option.key, option })),
      },
      questions: [
        {
          key: 'party',
          ask: options.length === 1 ? 'assistant-ask-meant' : 'assistant-ask-not-found',
          typed: word,
          choices: options.map((option) => ({ value: option.key, option })),
        },
      ],
    },
  };
}

/** The warning "this part of your message is not on this card" with the part he typed (long: one that must wrap). */
export function leftOutWarning(kind: string): FieldError {
  const line =
    kind === 'long'
      ? 'pehle ka baqaya 12000 aur uske upar wala purana hisaab jo pichle saal ke aakhir tak ka baqi hai 3500000 aur mazeed 7500000'
      : 'pehle ka baqaya 12000';
  // The code is not in the generated types until `pnpm gen:types` lists it, so it is read as a warning through `unknown`.
  return {
    code: 'ERR_ASSISTANT_NUMBER_LEFT_OUT',
    field: '',
    values: { line },
  } as unknown as FieldError;
}

/** A line the app stops (plan 114 17.6): above the limit, or a day ahead. The box keeps what was said. */
function stoppedRow(
  number: number,
  box: 'amount' | 'date',
  code: 'ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT' | 'ERR_DATE_IN_FUTURE',
  boxes: Boxes,
): DraftListRow {
  const row = rowOf(number, 'receipt', boxes, 'asks');
  const question = {
    key: box,
    ask: box === 'date' ? 'assistant-ask-date' : 'assistant-ask-amount',
    choices: [],
  };
  return {
    ...row,
    card: {
      ...row.card,
      missing: [box],
      warnings: [
        {
          code,
          field: box,
          values:
            box === 'amount'
              ? { reason: 'named', amount_paisa: 2000000000, limit_paisa: 1000000000 }
              : { today: '10-10-2026' },
        },
      ],
      question,
      questions: [question],
    },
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
  // Umar's message: one clear line, one name two accounts have, one name that is not in the books.
  umar: () =>
    listOf([
      { ...rowOf(1, 'receipt', money(akram, '10000')), name: HAROON },
      asking(2, '20000', ANS),
      unknown(3, '50000', 'مانی', CLOSE),
    ]),
  // Plan 114 17.6: a line above the limit and a line dated ahead.
  stops: () =>
    listOf([
      rowOf(1, 'receipt', money(akram, '5000')),
      stoppedRow(2, 'amount', 'ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT', money(rahim, '20000000')),
      stoppedRow(3, 'date', 'ERR_DATE_IN_FUTURE', {
        ...money(akram, '3000'),
        date: ['2026-10-12', true],
      }),
    ]),
  // Plan 114 Section 21 point 25: the second line has a number of his message that is on no box (`&leftout=long`: a long one).
  leftout: () => {
    const warned = rowOf(2, 'receipt', money(rahim, '3000'));
    return listOf([
      rowOf(1, 'receipt', money(akram, '5000')),
      {
        ...warned,
        card: { ...warned.card, warnings: [leftOutWarning(devValue('leftout') ?? '')] },
      },
    ]);
  },
  // The longest list: 50 rows, mixed (plan 114, PRD FR-7.101).
  list30: () =>
    listOf(
      Array.from({ length: 50 }, (_, index) =>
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
