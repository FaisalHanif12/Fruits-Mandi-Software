// A stand-in for the backend for the development page /dev/assistant (plan 49): the question panel and
// the Settings group "سوال پوچھیں" with the backend's own fixtures (tests/fixtures/assistant_*.json), so
// every state can be opened in a plain browser tab and photographed in both languages and at every
// window size. It answers the assistant commands and what the app shell asks; every other command is
// refused with ERR_NOT_IMPLEMENTED. These are the contract's shapes with the worked numbers, not the
// backend's own answers. Never part of a build: only the development route imports it.
//
// Flags in the hash, for example `#/dev/assistant?open&ask=ikram&reply=answered`:
//   open            the panel is open        tall      the tall height        screen=settings  the Settings group
//   ask=<text>      one question is asked at once       reply=<key>  which reply the model gives (see REPLIES)
//   chip=<chip>     one quick question is asked at once   slow  the reply takes 6 seconds
//   status=off|nokey   questions are off / no key is saved       down   every command fails
//   steps           two step lines are shown while the question works (use with slow)
//   lang=en|ur      the language the `instant` reply writes its sentences in (default: the page's)

import type { AskReply } from '../../src/bindings/AskReply';
import type { DraftCard } from '../../src/bindings/DraftCard';
import type { DraftAction } from '../../src/bindings/DraftAction';
import { DEV_CARDS } from './dev-assistant-cards';
import { dashboardHandlers, inputOf, refusal, type Input } from './dev-bridge-dashboard';
import { bikriDevHandlers, devValue } from './dev-bridge';
import { IDS } from './bikri-data';
import { leftOutWarning, listHandlers, listReplyFor } from './dev-assistant-list';
import { TRIP_REF } from './trips-data';
import { gardensHandlers } from './dev-bridge-gardens';
import { rokarHandlers } from './dev-bridge-rokar';
import { FRUIT_EDIT_PREVIEW_HOME_3, VOUCHERS_EDIT_PREVIEW_RECEIPT_4000 } from './edit-real';
import { listsHandlers } from './dev-bridge-lists';
import {
  VENTURE_EDIT_CARDS,
  VENTURE_EDIT_IDS,
  ventureEditReads,
} from './dev-assistant-venture-edits';
import { seededRules } from './rules';
import fruitSaved from '../fixtures/fruit_get_home.json';
import type { VoucherType } from '../../src/bindings/VoucherType';
import { paisaForTest } from './paisa';
import { voucherRow } from './voucher-books';
import draftReady from '../fixtures/assistant_reply_draft_ready.json';
import draftClosed from '../fixtures/assistant_draft_close.json';
import askParty from '../fixtures/assistant_reply_draft_asks_party.json';
import { ANS, CLOSE } from './dev-assistant-list';
import generalBalanced from '../fixtures/general_preview_balanced.json';
import { bundles } from '../../src/i18n';
import { useLanguageStore } from '../../src/shared/i18n';
import * as real from './assistant-real';

/**
 * The backend's receipt card (plan 113), said about Akram's account of the dev books (id 21): `reply=draft` opens it,
 * 5,000 typed, 12,880 owed, so the card shows 7,880 left.
 */
function receiptDraft(): AskReply {
  const reply = draftReady as unknown as AskReply;
  if (reply.draft === undefined) return reply;
  return {
    ...reply,
    draft: {
      ...reply.draft,
      fields: reply.draft.fields.map((field) =>
        field.key === 'party' ? { ...field, text: 'a21' } : field,
      ),
    },
  };
}

/**
 * An edit card (plan 113 D4): `reply=edit` opens Akram's saved receipt of 10,000 changed to 4,000, the story of the
 * backend's own `vouchers_edit_preview` file. `&closedday` makes it of a closed day.
 */
function receiptEditDraft(): AskReply {
  const reply = draftReady as unknown as AskReply;
  if (reply.draft === undefined) return reply;
  const saved = (key: string, text: string, required: boolean) => ({
    key,
    text,
    old: text,
    source: 'saved' as const,
    required,
  });
  return {
    ...reply,
    draft: {
      ...reply.draft,
      action: 'receipt',
      mode: 'edit',
      entity_id: 501,
      fields: [
        saved('party', 'a21', true),
        { key: 'amount', text: '4000', old: '10000', source: 'question', required: true },
        saved('date', '2026-10-10', true),
        saved('collector', '', false),
        saved('narration', '', false),
      ],
      missing: [],
      question: null,
      questions: [],
      edit: {
        entry: {
          key: 'vo501',
          action: 'receipt',
          id: 501,
          number: 3,
          date: '2026-10-10',
          name: { name_ur: 'اکرم ٹول ٹیکس', name_en: 'Akram Toll Tax', tag: null, code: '0020' },
          amount: '10000',
        },
        version: 1,
        needs_reopen: devValue('closedday') !== null,
        needs_partner_code: false,
      },
    },
  };
}

/** The saved receipt the edit card changes. */
function savedReceipt() {
  return {
    row: voucherRow({
      id: 501,
      number: 3,
      amount_paisa: paisaForTest(1_000_000),
      ...(devValue('closedday') === null ? {} : { needs_reopen: true }),
    }),
    entry: {
      type: 'receipt',
      date: '10-10-2026',
      account_id: 21,
      amount: '10000',
      collector_staff_id: null,
      narration: null,
      confirm_cash_below_zero: false,
    },
  };
}

/** A card of another action, with the boxes given as `key: [text, required]` (plan 113 T4: the جنرل and the commission rule). */
function cardReply(action: string, boxes: Record<string, [string, boolean]>): AskReply {
  const reply = draftReady as unknown as AskReply;
  if (reply.draft === undefined) return reply;
  const fields = Object.entries(boxes).map(([key, [text, required]]) => ({
    key,
    text,
    source: 'question' as const,
    required,
  }));
  return {
    ...reply,
    draft: {
      ...reply.draft,
      action: action as NonNullable<AskReply['draft']>['action'],
      fields,
      missing: [],
      question: null,
      questions: [],
    },
  };
}

/** A new garden card (plan 113 T5): the rent 50,000, the first installment 30,000, the bananas of the dev books. */
function gardenDraft(): AskReply {
  return cardReply('garden_new', {
    name_ur: ['شاہ پور باغ', true],
    name_en: ['Shahpur Garden', true],
    rent: ['50000', true],
    date: ['2026-10-11', true],
    // The shares of the dev preview (18,000 and 12,000 of the 30,000).
    shares: ['custom', true],
    p1_share: ['60', true],
    p2_share: ['40', true],
    p3_share: ['0', true],
    paid_now: ['30000', false],
    item1: [`i${String(IDS.banana)}`, false],
    season_end: ['', false],
    note: ['', false],
  });
}

/** A purchase of two lines for the open trip of the dev books (plan 113 T5): 20 bananas at 500 and 10 apples at 800. */
function tripDraft(): AskReply {
  return cardReply('trip_purchase', {
    trip: [`r${String(TRIP_REF.id)}`, true],
    l1_item: [`i${String(IDS.banana)}`, true],
    l1_packing: [`p${String(IDS.box)}`, true],
    l1_qty: ['20', true],
    l1_rate: ['500', true],
    l2_item: [`i${String(IDS.apple)}`, true],
    l2_packing: [`p${String(IDS.box)}`, true],
    l2_qty: ['10', true],
    l2_rate: ['800', true],
    date: ['2026-10-10', true],
    sell_date: ['2026-10-10', false],
  });
}

/** The amounts in words the dev card knows (the real words come from the backend's own functions). */
const DEV_WORDS: Readonly<Record<string, readonly [string, string]>> = {
  '5000': ['پانچ ہزار روپے', 'Five thousand rupees only'],
  '5,000': ['پانچ ہزار روپے', 'Five thousand rupees only'],
  '1000': ['ایک ہزار روپے', 'One thousand rupees only'],
  // The edit card of the receipt.
  '4000': ['چار ہزار روپے', 'Four thousand rupees only'],
  // The new garden card: its rent and its first installment.
  '50000': ['پچاس ہزار روپے', 'Fifty thousand rupees only'],
  '30000': ['تیس ہزار روپے', 'Thirty thousand rupees only'],
};

/**
 * The states of plan 114 Section 16 D7, for the pictures: Umar's "ans ki 10k ki wasooli add krdo" (two accounts have the
 * name), "20k ki wasooli add krdo" (no party) and a name that matches no account.
 */
function askingParty(amount: string, ask: string, typed: string | undefined, near: typeof ANS) {
  const reply = askParty as unknown as AskReply;
  if (reply.draft === undefined) return reply;
  const party = {
    key: 'party',
    ask,
    ...(typed === undefined ? {} : { typed }),
    choices: near.map(({ key, name, city, balance, role }) => ({
      value: key,
      option: {
        key,
        name,
        city,
        balance,
        ...(role === undefined ? {} : { role }),
        checked: false,
        dead: false,
      },
    })),
  };
  // With no amount said, the amount is a second open question under the first (plan 114 D8), as the engine sends it.
  const rest = amount === '' ? [{ key: 'amount', ask: 'assistant-ask-amount', choices: [] }] : [];
  return {
    ...reply,
    draft: {
      ...reply.draft,
      fields: reply.draft.fields.map((field) =>
        field.key === 'amount' ? { ...field, text: amount, source: 'question' as const } : field,
      ),
      missing: ['party', ...rest.map((q) => q.key)],
      question: party,
      questions: [party, ...rest],
    } as DraftCard,
  };
}

/** A question of a card as the engine sends it (plan 114 Section 17): the id, the box and its buttons. */
function asks(key: string, ask: string, values: readonly string[] = []) {
  return { key, ask, choices: values.map((value) => ({ value })) };
}

/** The new کھاتہ card of plan 114 Section 17: what is known, and what is asked. */
function khataCard(boxes: Record<string, string>, questions: ReturnType<typeof asks>[]): AskReply {
  const keys = ['kind', 'name_ur', 'name_en', 'opening_side', 'opening_amount'];
  const reply = cardReply(
    'account',
    Object.fromEntries(keys.map((key) => [key, [boxes[key] ?? '', true]])),
  );
  if (reply.draft === undefined) return reply;
  const missing = questions.map((question) => question.key);
  return {
    ...reply,
    draft: { ...reply.draft, missing, question: questions[0] ?? null, questions },
  };
}

const BOON = { kind: 'buyer', name_ur: 'بون', name_en: 'Boon', opening_amount: '20000' };

/** A receipt of 5,00,000 from a party whose entries are small: "is this amount right?" before the card. */
function amountCheck(): AskReply {
  const reply = cardReply('receipt', {
    party: ['a21', true],
    amount: ['500000', true],
    date: ['2026-10-10', true],
  });
  if (reply.draft === undefined) return reply;
  const check = asks('amount_check', 'assistant-ask-amount-check', ['yes', 'no']);
  return {
    ...reply,
    draft: { ...reply.draft, missing: ['amount_check'], question: check, questions: [check] },
  };
}

/** The replies a page can ask for with `reply=<key>`. */
export const REPLIES: Readonly<Record<string, AskReply>> = {
  answered: real.REPLY_ANSWERED,
  sum: real.REPLY_ANSWERED_SUM,
  chart: real.REPLY_ANSWERED_CHART,
  estimate: real.REPLY_ESTIMATE,
  target: real.REPLY_ESTIMATE_TARGET,
  // A what-if: the same-pace figure scaled by a factor the Owner asked for (plan 52 item 5).
  whatif: real.REPLY_ESTIMATE_WHAT_IF,
  // To the end of the year: the books so far, the months left and the whole year (PRD FR-7.86, v1.20).
  yearend: real.REPLY_ESTIMATE_YEAR_END,
  advice: real.REPLY_ADVICE,
  // The books had too little: short general advice with its own band (PRD FR-7.88, v1.19).
  general: real.REPLY_GENERAL_ADVICE,
  // An answer or advice whose question also asked for a change carries the route of the entry screen.
  advice_route: real.REPLY_ADVICE_ROUTE,
  answered_route: real.REPLY_ANSWERED_ROUTE,
  which_one: real.REPLY_WHICH_ONE,
  not_found: real.REPLY_NOT_FOUND,
  need_dates: real.REPLY_NEED_DATES,
  need_party: real.REPLY_NEED_PARTY,
  not_understood: real.REPLY_NOT_UNDERSTOOD,
  outside: real.REPLY_OUTSIDE_BOOKS,
  change: real.REPLY_CHANGE_REFUSED,
  checks_failed: real.REPLY_CHECKS_FAILED,
  differ: real.REPLY_RECORDS_DIFFER,
  locked: real.REPLY_LOCKED,
  limit: real.REPLY_LIMIT_REACHED,
  offline: real.REPLY_OFFLINE,
  error: real.REPLY_ERROR_404,
  // The line gave no answer in time, and a connection that dropped: the PRD line first, then the reason (FR-7.81).
  timeout: { ...real.REPLY_ERROR_404, failure: { kind: 'timeout', http_status: null } },
  dropped: { ...real.REPLY_ERROR_404, failure: { kind: 'dropped', http_status: null } },
  // "How do I print this?" (plan 54 S2): the how-to words, numbered steps and a link-only button for each report.
  print: real.REPLY_PRINT_R5_RANGE,
  print_day: real.REPLY_PRINT_R35_DAY,
  print_ledger: real.REPLY_PRINT_R13_LEDGER,
  // The question ran out of time after it read (plan 55): what was read, as plain tables.
  time_limit: real.REPLY_TIME_LIMIT,
  // An entry card (plan 113): the receipt of the backend's fixture, with Akram's account of the dev books.
  draft: receiptDraft(),
  ans: askingParty('10000', 'assistant-ask-which', 'ans', ANS),
  // Vague messages that leave two questions open (plan 114 D8): "wasooli likh do", and "ans se wasooli".
  vague: askingParty('', 'assistant-ask-party', undefined, []),
  vague_which: askingParty('', 'assistant-ask-which', 'ans', ANS),
  // "khata add krdo": the kind, the name once, and the side.
  khata: khataCard({}, [
    asks('kind', 'assistant-ask-account-type', ['seller', 'buyer', 'khata']),
    asks('name_ur', 'assistant-ask-name'),
    asks('opening_side', 'assistant-ask-opening-side', ['none', 'dr', 'cr']),
  ]),
  // The same after بنام: how much.
  khata_dr: khataCard({ ...BOON, opening_amount: '', opening_side: 'dr' }, [
    asks('opening_amount', 'assistant-ask-opening-dr'),
  ]),
  // Umar's "boon gahaq ke naam ka ... initial amount 20k": only the side is asked, with the amount in the question.
  boon: khataCard(BOON, [asks('opening_side', 'assistant-ask-opening-side', ['dr', 'cr'])]),
  boon_ready: khataCard({ ...BOON, opening_side: 'dr' }, []),
  // Plan 114 17.6: an amount above the limit gets no card, and an unusual one is checked first.
  too_big: {
    ...real.REPLY_CHANGE_REFUSED,
    edit_refusal: {
      error: {
        code: 'ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT',
        field: 'amount',
        values: { reason: 'named', amount_paisa: 2000000000, limit_paisa: 1000000000 },
      },
      entry: null,
    },
  } as unknown as AskReply,
  sure: amountCheck(),
  // Plan 114 18: no open trip, so one button makes the new one.
  no_trip: {
    ...real.REPLY_CHANGE_REFUSED,
    entry_route: { screen: 'market_trips', party: null, start: 'trip_new' },
    edit_refusal: {
      error: { code: 'ERR_ASSISTANT_NO_OPEN_TRIP', field: null, values: {} },
      entry: null,
    },
  } as unknown as AskReply,
  no_party: askingParty('20000', 'assistant-ask-party', undefined, []),
  wrong_name: askingParty('50000', 'assistant-ask-not-found', 'مانی', CLOSE),
  // Plan 114 S18: "did you mean?" with up to four close names, the closest first and the main button.
  meant3: askingParty('5000', 'assistant-ask-meant', 'مانے', CLOSE),
  // A change of a saved receipt (plan 113 D4).
  edit: receiptEditDraft(),
  // A new garden, a purchase of a market trip and a new trip with no shares chosen yet (plan 113 T5).
  garden: gardenDraft(),
  trip: tripDraft(),
  // Goods of a trip's purchase written off: the card shows the trip's result before it.
  write_off: cardReply('trip_write_off', {
    purchase: ['u7', true],
    qty: ['5', true],
    reason: ['spoiled', true],
  }),
  // A new seller or buyer, and goods that arrived for a garden: the two other tall cards.
  account: cardReply('account', {
    kind: ['buyer', true],
    name_ur: ['طارق محمود', true],
    name_en: ['Tariq Mehmood', true],
    opening_side: ['dr', true],
    opening_amount: ['5000', true],
  }),
  arrival: cardReply('garden_arrival', {
    garden: ['g1', true],
    l1_item: [`i${String(IDS.banana)}`, true],
    l1_packing: [`p${String(IDS.box)}`, true],
    l1_qty: ['20', true],
    date: ['2026-10-10', true],
    sell_date: ['2026-10-10', false],
  }),
  trip_new: cardReply('trip_new', {
    shares: ['', true],
    market: ['', false],
    date: ['2026-10-10', true],
    note: ['', false],
  }),
  // A جنرل of two lines that balance, and a seller commission rule that overlaps an older one (plan 113 T4).
  entry_general: cardReply('general', {
    l1_account: ['a21', true],
    l1_side: ['dr', true],
    l1_amount: ['1000', true],
    l1_narration: ['', false],
    l2_account: ['a19', true],
    l2_side: ['cr', true],
    l2_amount: ['1000', true],
    l2_narration: ['', false],
    date: ['2026-10-11', true],
    narration: ['', false],
  }),
  rule: {
    ...cardReply('commission_rule', {
      side: ['seller', true],
      charge: ['commission', true],
      method: ['percent', true],
      value: ['5', true],
      from_date: ['2026-10-11', true],
      party: ['', false],
      item: ['', false],
      group: ['', false],
      to_date: ['', false],
      note: ['', false],
    }),
  },
};

/**
 * An instant answer of two sentences (PRD FR-7.90): the sale and the commission of today, one "•" line each,
 * written from the app's own Fluent messages in the language of the page, with the real money figure.
 */
function instantTwoLines(): AskReply {
  const base = real.REPLY_ANSWERED;
  const money = base.answer?.parts[6];
  if (base.answer === null || money?.type !== 'figure') return base;
  // `lang=en|ur` in the address chooses the language of the sentences, because a question asked at once is
  // answered before the page switches to the language of the picture.
  const flag = devValue('lang');
  const bundle =
    bundles[flag === 'en' || flag === 'ur' ? flag : useLanguageStore.getState().language];
  const format = (id: string, args: Record<string, string>): string => {
    const pattern = bundle.getMessage(id)?.value;
    return pattern == null
      ? ''
      : bundle.formatPattern(pattern, args).replace(/[\u2066-\u2069]/g, '');
  };
  const period = format('assistant-instant-period', { shape: 'today' });
  const line = (id: string) =>
    format(id, { role: 'shop', period, figure: 'FIGUREMARK' })
      .split(/(FIGUREMARK)/)
      .filter((piece) => piece !== '')
      .map((piece) => (piece === 'FIGUREMARK' ? money : { type: 'text' as const, text: piece }));
  const parts = [
    { type: 'text' as const, text: '• ' },
    ...line('assistant-instant-sale'),
    { type: 'text' as const, text: '\n• ' },
    ...line('assistant-instant-commission'),
  ];
  return { ...base, answer: { ...base.answer, parts, tables: [] } };
}

/**
 * A card of any action (`reply=card_<action>`). With `asking`, it also holds a question about the first box that has
 * choices, or else about a typed box, so a card with a question open can be measured.
 */
function anyCard(action: DraftAction): AskReply {
  // `&lines=10`: a جنرل with that many lines (up to ten), so the card with its lines can be measured.
  const many = Number(devValue('lines') ?? '0');
  const lines: Record<string, [string, boolean]> = {};
  for (let n = 3; action === 'general' && n <= Math.min(many, 10); n += 1) {
    lines[`l${String(n)}_account`] = [
      n % 2 === 1 ? `a${String(IDS.akram)}` : `a${String(IDS.rahim)}`,
      true,
    ];
    lines[`l${String(n)}_side`] = [n % 2 === 1 ? 'dr' : 'cr', true];
    lines[`l${String(n)}_amount`] = [String(n * 100), true];
  }
  const reply = cardReply(action, { ...DEV_CARDS[action], ...lines });
  if (reply.draft === undefined) return reply;
  // `&warn`: the books' warning of plan 114 Section 5.4 ("much more than usual"), so its line can be measured.
  // `&leftout` (or `&leftout=long`): a number of his message that is on no box (plan 114 Section 21 point 25).
  const leftout = devValue('leftout');
  const warnings = [
    ...(devValue('warn') === null
      ? []
      : [{ code: 'ERR_AMOUNT_FAR_ABOVE_USUAL', field: 'amount', values: { usual: '3,000' } }]),
    ...(leftout === null ? [] : [leftOutWarning(leftout)]),
  ];
  const warned = warnings.length === 0 ? {} : { warnings };
  // `&queued`: two more garden entries of the same message wait behind this card (plan 114 batch 3, BK-G04).
  const waiting: DraftAction[] = ['garden_installment', 'garden_arrival'];
  const queued =
    devValue('queued') === null
      ? {}
      : {
          then: waiting[0],
          queued: waiting.map((next) => ({
            action: next,
            fields: cardReply(next, DEV_CARDS[next]).draft?.fields ?? [],
          })),
        };
  // `&answered`: one message that asked and wrote (plan 114 S19), so the answer and the line are measured together.
  const asked = devValue('answered') === null ? {} : { answer: real.REPLY_ANSWERED.answer };
  if (devValue('asking') === null) {
    return { ...reply, ...asked, draft: { ...reply.draft, ...warned, ...queued } as DraftCard };
  }
  const key = Object.keys(DEV_CARDS[action])[0] ?? 'amount';
  const words =
    key === 'kind'
      ? ['seller', 'buyer', 'money_lent_person', 'khata']
      : key === 'type'
        ? ['receipt', 'payment', 'advance']
        : [];
  return {
    ...reply,
    draft: {
      ...reply.draft,
      ...warned,
      ...queued,
      // The box asked about is empty, as it is while the app asks for it.
      fields: reply.draft.fields.map((field) =>
        field.key === key ? { ...field, text: '' } : field,
      ),
      missing: [key],
      question: {
        key,
        ask:
          words.length > 0
            ? 'assistant-ask-type'
            : key === 'amount'
              ? 'assistant-ask-amount'
              : 'assistant-ask-field',
        choices: words.map((value) => ({ value })),
      },
      questions: [
        {
          key,
          ask:
            words.length > 0
              ? 'assistant-ask-type'
              : key === 'amount'
                ? 'assistant-ask-amount'
                : 'assistant-ask-field',
          choices: words.map((value) => ({ value })),
        },
      ],
    } as DraftCard,
  };
}

/** The action of the edit card on show, for the stand-ins that read the saved record. */
let editing: DraftAction = 'receipt';

/** What an edit card of an account holds besides the new card's boxes (the longest edit card). */
const MORE_ACCOUNT_BOXES: Record<string, [string, boolean]> = {
  tag: ['', false],
  city: ['', false],
  adda: ['', false],
  phone1: ['0300-1234567', false],
  phone2: ['', false],
  address: ['', false],
  linked_account: ['', false],
  opening_is_advance: ['false', false],
  credit_allowed: ['true', false],
  credit_limit: ['', false],
  default_marka: ['', false],
  collector: ['', false],
  father_or_firm_ur: ['', false],
  father_or_firm_en: ['', false],
  note: ['', false],
};

/** `&filled`: the worst case of the account edit card, every box with something in it. */
function filledAccountBoxes(): Record<string, [string, boolean]> {
  return Object.fromEntries(
    Object.entries(MORE_ACCOUNT_BOXES).map(([key, [text, required]]) => [
      key,
      [text === '' || text === 'false' ? 'true' : text, required],
    ]),
  );
}

const NOT_ON_AN_EDIT = new Set(['kind', 'code', 'opening_date']);
const CHANGED_FIRST = [
  'amount',
  'value',
  'qty',
  'l1_amount',
  'name_en',
  'text_en',
  'mark_text',
  'l1_qty',
  'market',
];

const RECORD_ACTIONS: ReadonlySet<DraftAction> = new Set([
  'account',
  'money_lent_person',
  'khata',
  'agent_shop',
  'item',
  'packing',
  'city',
  'store',
  'expense_head',
  'adda',
  'marka',
  'narration',
  'staff',
  'commission_rule',
]);

/** `reply=edit_<action>`: the card that changes a saved record of the action, one box changed (plan 113 D4). */
function anyEditCard(action: DraftAction): AskReply {
  editing = action;
  const more = devValue('filled') === null ? MORE_ACCOUNT_BOXES : filledAccountBoxes();
  const boxes = VENTURE_EDIT_CARDS[action] ?? {
    ...DEV_CARDS[action],
    ...(action === 'account' ? more : {}),
  };
  const reply = cardReply(action, boxes);
  if (reply.draft === undefined) return reply;
  const changed = CHANGED_FIRST.find((key) => key in boxes);
  const record = RECORD_ACTIONS.has(action);
  const accounts = ['account', 'money_lent_person', 'khata', 'agent_shop'];
  const id = accounts.includes(action) ? IDS.akram : (VENTURE_EDIT_IDS[action] ?? 1);
  return {
    ...reply,
    draft: {
      ...reply.draft,
      mode: 'edit',
      entity_id: id,
      fields: reply.draft.fields
        .filter((field) => !NOT_ON_AN_EDIT.has(field.key))
        .map((field) => ({
          ...field,
          source: field.key === changed ? ('question' as const) : ('saved' as const),
          old: field.key === changed ? '40' : field.text,
        })),
      edit: {
        entry: {
          key: `e${String(id)}`,
          action,
          id,
          number: record ? null : 3,
          date: record ? null : '2026-10-10',
          name: { name_ur: 'طارق محمود', name_en: 'Tariq Mehmood', tag: null, code: '0020' },
          amount: null,
        },
        version: 1,
        needs_reopen: false,
        needs_partner_code: action === 'capital_in' || action === 'capital_out',
      },
    },
  };
}

/** The saved voucher behind the edit card on show. */
function savedVoucher() {
  if (editing === 'receipt') return savedReceipt();
  const type = editing === 'payable_khata_payment' ? 'payment' : (editing as VoucherType);
  return {
    row: voucherRow({ id: 1, number: 3, voucher_type: type }),
    entry: { type, date: '10-10-2026', amount: '40', lines: [] },
  };
}

/** The reply for a question: the one the flag names, else by a word of the question. */
function replyFor(text: string): AskReply {
  const named = devValue('reply');
  if (named === 'instant') return instantTwoLines();
  if (named?.startsWith('card_') === true) return anyCard(named.slice(5) as DraftAction);
  if (named?.startsWith('edit_') === true) return anyEditCard(named.slice(5) as DraftAction);
  const list = listReplyFor(named);
  if (list !== undefined) return list;
  const found = named === null ? undefined : REPLIES[named];
  if (found !== undefined) return found;
  const lower = text.toLowerCase();
  if (lower.includes('print')) return real.REPLY_PRINT_R5_RANGE;
  if (lower.includes('aakhir')) return real.REPLY_ESTIMATE_YEAR_END;
  if (lower.includes('double')) return real.REPLY_ESTIMATE_WHAT_IF;
  if (lower.includes('barhayen')) return real.REPLY_GENERAL_ADVICE;
  if (lower.includes('agar') || lower.includes('estimate')) return real.REPLY_ESTIMATE;
  if (lower.includes('kis se') || lower.includes('pehle')) return real.REPLY_ADVICE;
  if (lower.includes('mila kar') || lower.includes('dono')) return real.REPLY_ANSWERED_SUM;
  if (lower.includes('partner')) return real.REPLY_LOCKED;
  if (lower.includes('likh')) return real.REPLY_CHANGE_REFUSED;
  if (lower.includes('akram') || lower.includes('akrm')) return real.REPLY_WHICH_ONE;
  if (lower.includes('ikram')) return real.REPLY_ANSWERED;
  return real.REPLY_NOT_UNDERSTOOD;
}

function status() {
  const mode = devValue('status');
  if (mode === 'off') return real.STATUS_OFF;
  if (mode === 'nokey') return { ...real.STATUS_OFF, key_saved: false, key_last4: null };
  return real.STATUS_ON;
}

const handlers: Record<string, (input: Input) => unknown> = {
  // The entry card calls the screens' own commands (a voucher's preview and save, the party card, the search).
  ...bikriDevHandlers,
  ...dashboardHandlers,
  // What the edit card of a voucher asks: the saved voucher and the effect of the change.
  vouchers_open_for_edit: () => savedVoucher(),
  fruit_get: () => fruitSaved,
  fruit_edit_preview: () => FRUIT_EDIT_PREVIEW_HOME_3,
  rules_get: () => seededRules()[0],
  masters_list: (input) => listsHandlers['masters_list']?.({ ...input, id: undefined }),
  vouchers_edit_preview: () => VOUCHERS_EDIT_PREVIEW_RECEIPT_4000,
  // What the other cards ask of their screens, answered by those screens' own stand-ins.
  ...Object.fromEntries(
    [
      'partners_list',
      'vouchers_payable_khatas',
      'vouchers_preview_expense',
      'fruit_preview',
      'fruit_lots',
    ].map((command) => [command, (input: Input) => rokarHandlers[command]?.(input)]),
  ),
  ...Object.fromEntries(
    [
      'gardens_list',
      'gardens_arrivals_list',
      'gardens_arrival_entry_preview',
      'gardens_entry_preview',
      'gardens_close_preview',
    ].map((command) => [command, (input: Input) => gardensHandlers[command]?.(input)]),
  ),
  // What a garden or trip edit card reads (plan 113 D5).
  ...ventureEditReads,
  // The list card's own command (plan 113 Section 5.3).
  ...listHandlers,
  // What the new garden card asks: the default shares and the preview of the first installment.
  gardens_defaults: (input) => gardensHandlers['gardens_defaults']?.(input),
  gardens_create_preview: (input) => gardensHandlers['gardens_create_preview']?.(input),
  gardens_create: (input) => gardensHandlers['gardens_create']?.(input),
  assistant_status: () => status(),
  assistant_ask: (input) => {
    const text = input['text'];
    return replyFor(typeof text === 'string' ? text : '');
  },
  assistant_quick: () => real.QUICK_CASH_IN_HAND,
  assistant_pick: () => real.PICK_MATCH,
  assistant_rerun: () => real.RERUN,
  assistant_new_conversation: () => real.NEW_CONVERSATION,
  assistant_draft_close: () => draftClosed,
  general_preview: () => generalBalanced,
  assist_amount_words: (input) => {
    const typed = input['text'];
    const text = typeof typed === 'string' ? typed.trim() : '';
    const found = DEV_WORDS[text] ?? (/^[0-9,]+$/.test(text) ? DEV_WORDS['50000'] : undefined);
    return { words: found === undefined ? null : found[input['language'] === 'en' ? 1 : 0] };
  },
  // The warm-up of the model connection has no answer (plan 82).
  assistant_warm: () => null,
  assistant_settings_set: () => real.SETTINGS_SET,
  assistant_key_save: () => real.KEY_SAVE,
  assistant_key_remove: () => real.KEY_REMOVE,
  assistant_test: () => (devValue('test') === 'bad' ? real.TEST_NO_ENDPOINT : real.TEST_WORKED),
  assistant_log_list: () => real.LOG_LIST_FIRST_PAGE,
  partners_code_status: () => ({
    is_set: true,
    // A سرمایہ edit card is drawn behind an open section; its own code box asks again (plan 113 W6).
    unlocked: devValue('reply')?.startsWith('edit_capital') === true,
    wait_seconds: 0,
  }),
  // So the real routes (for example /partners with its code card) can be opened from this page.
  app_data_status: () => ({ state: 'ok', reference: null }),
};

/** The commands a page asked that have no answer here (development only). */
const missing: string[] = [];

/** Puts the stand-in where Tauri's `invoke` looks for the bridge. */
export function installAssistantDevBridge(): void {
  Object.defineProperty(window, '__assistantMissing', { configurable: true, value: missing });
  const slow = devValue('slow');
  const seconds = Number(slow);
  const delay =
    slow === null ? 20 : Number.isFinite(seconds) && seconds > 0 ? seconds * 1000 : 6000;
  Object.defineProperty(window, '__TAURI_INTERNALS__', {
    configurable: true,
    value: {
      transformCallback: () => 0,
      invoke: (command: string, args: unknown): Promise<unknown> =>
        new Promise((resolve, reject) => {
          window.setTimeout(
            () => {
              const handler = handlers[command];
              if (handler === undefined) missing.push(command);
              if (handler === undefined || devValue('down') !== null) {
                reject(refusal(handler === undefined ? 'ERR_NOT_IMPLEMENTED' : 'ERR_INTERNAL'));
                return;
              }
              try {
                resolve(handler(inputOf(args)));
              } catch (error) {
                reject(error instanceof Error ? error : refusal('ERR_INTERNAL'));
              }
            },
            command.startsWith('assistant_ask') ? delay : 20,
          );
        }),
    },
  });
}
