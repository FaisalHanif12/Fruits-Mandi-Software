// Every kind of entry card, as one table (plan 114 Section 20, Q2). Each case is a card that is complete but for what it
// asks. The test fills it with the mouse only, never Enter, presses محفوظ کریں and expects the entry to be saved once.
// The guard test (finish-guard.test.ts) fails when `DRAFT_FORMS` has a card kind with no case here.

import type { DraftAction } from '../../src/bindings/DraftAction';
import type { DraftQuestion } from '../../src/bindings/DraftQuestion';
import { question, word, type Spec } from './finish-backend';

/** One thing the Owner does on the card. */
export type Step =
  /** He types this into the box of the question `key`. */
  | { typed: string; key: string }
  /** He clicks the button with these words (a Fluent message id), sent as `value`. */
  | { click: string; key: string; value: string }
  /** He types both spellings of the name. */
  | { names: readonly [english: string, urdu: string] }
  /** He types into a box the card itself draws, by its `data-box` (the جنرل reason and sign). */
  | { cardBox: string; text: string };

/** Which fake backend the case needs. */
export type World = 'voucher' | 'money' | 'record' | 'rule' | 'fruit' | 'garden' | 'trip';

/** Which save command the card's own form uses. */
export type SaveName =
  | 'vouchersSave'
  | 'saveShopExpense'
  | 'savePersonalExpense'
  | 'savePersonalReturn'
  | 'accountsSave'
  | 'saveMoneyLent'
  | 'saveMoneyLentReturn'
  | 'saveKhataOut'
  | 'saveKhataIn'
  | 'generalSave'
  | 'rulesSave'
  | 'fruitSave'
  | 'mastersSave'
  | 'lentPersonCreate'
  | 'khataCreate'
  | 'agentShopAdd'
  | 'saveCapitalIn'
  | 'saveCapitalOut'
  | 'gardensCreate'
  | 'gardensEntrySave'
  | 'gardensArrivalEntrySave'
  | 'gardensClose'
  | 'tripsCreate'
  | 'purchasesEntrySave'
  | 'tripsCostSave'
  | 'tripsOtherSaleSave'
  | 'purchasesWriteOff';

export interface FinishCase {
  action: DraftAction;
  /** Tells two cases of the same action apart. */
  variant: string;
  world: World;
  fields: Record<string, Spec>;
  questions: DraftQuestion[];
  steps: readonly Step[];
  /** What the app reads from a typed answer when it is not the text itself (a name: its record). */
  reads?: Record<string, string>;
  save: SaveName;
  /** Texts the saved input must hold (what he typed or chose is what is saved). */
  sends: readonly string[];
}

const TODAY = '2026-10-10';

/** A box that is compulsory and filled. */
const has = (text: string) => ({ text, required: true });
/** A box that is compulsory and empty: the card asks it. */
const asks = { text: '', required: true };

const amountQuestion = (key = 'amount') => question(key, 'assistant-ask-amount');
const boxQuestion = (key: string) => question(key, 'assistant-ask-box');
const dateQuestion = () => question('date', 'assistant-ask-date');
const nameQuestion = (stem: 'name' | 'text' = 'name') =>
  question(`${stem}_ur`, 'assistant-ask-name');
const headChoiceQuestion = (): DraftQuestion => ({
  key: 'head',
  ask: 'assistant-ask-head',
  choices: [],
});

export const MONEY_CASES: readonly FinishCase[] = [
  {
    action: 'receipt',
    variant: 'amount',
    world: 'voucher',
    fields: { party: has('a21'), amount: asks, date: has(TODAY), collector: '', narration: '' },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '5000' }],
    save: 'vouchersSave',
    sends: ['"5000"'],
  },
  {
    action: 'receipt',
    variant: 'party typed (the app reads the name)',
    world: 'voucher',
    fields: { party: asks, amount: has('5000'), date: has(TODAY), collector: '', narration: '' },
    questions: [question('party', 'assistant-ask-party')],
    steps: [{ key: 'party', typed: 'akram' }],
    reads: { party: 'a21' },
    save: 'vouchersSave',
    sends: ['"account_id":21', '"5000"'],
  },
  {
    action: 'payment',
    variant: 'amount',
    world: 'voucher',
    fields: { party: has('a31'), amount: asks, date: has(TODAY), collector: '', narration: '' },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '1000' }],
    save: 'vouchersSave',
    sends: ['"payment"', '"1000"'],
  },
  {
    action: 'advance',
    variant: 'amount',
    world: 'voucher',
    fields: { party: has('a31'), amount: asks, date: has(TODAY), narration: '' },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '1000' }],
    save: 'vouchersSave',
    sends: ['"advance"', '"1000"'],
  },
  {
    action: 'shop_expense',
    variant: "Umar's case: amount",
    world: 'money',
    fields: { head: has('h1'), amount: asks, date: has(TODAY), paid_to: '', narration: '' },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '30000' }],
    save: 'saveShopExpense',
    sends: ['"30000"', '"expense_head_id":1'],
  },
  {
    action: 'shop_expense',
    variant: 'head typed',
    world: 'money',
    fields: { head: asks, amount: has('3000'), date: has(TODAY), paid_to: '', narration: '' },
    questions: [headChoiceQuestion()],
    steps: [{ key: 'head', typed: 'bijli' }],
    reads: { head: 'h1' },
    save: 'saveShopExpense',
    sends: ['"3000"', '"expense_head_id":1'],
  },
  {
    action: 'shop_expense',
    variant: 'date typed',
    world: 'money',
    fields: { head: has('h1'), amount: has('3000'), date: asks, paid_to: '', narration: '' },
    questions: [dateQuestion()],
    // He types the day as the app writes it (DD-MM-YYYY); the backend reads it back as a day.
    steps: [{ key: 'date', typed: '10-10-2026' }],
    reads: { date: TODAY },
    save: 'saveShopExpense',
    sends: ['"10-10-2026"'],
  },
  {
    action: 'personal_expense',
    variant: 'reason',
    world: 'money',
    fields: {
      partner: has('s1'),
      amount: has('2000'),
      reason: asks,
      date: has(TODAY),
      return_by: '',
      taken_by: '',
      narration: '',
    },
    questions: [boxQuestion('reason')],
    steps: [{ key: 'reason', typed: 'home' }],
    save: 'savePersonalExpense',
    sends: ['"home"', '"2000"'],
  },
  {
    action: 'personal_expense',
    variant: 'amount and reason, two questions',
    world: 'money',
    fields: {
      partner: has('s1'),
      amount: asks,
      reason: asks,
      date: has(TODAY),
      return_by: '',
      taken_by: '',
      narration: '',
    },
    questions: [amountQuestion(), boxQuestion('reason')],
    steps: [
      { key: 'amount', typed: '2000' },
      { key: 'reason', typed: 'home' },
    ],
    save: 'savePersonalExpense',
    sends: ['"home"', '"2000"'],
  },
  {
    action: 'personal_return',
    variant: 'amount',
    world: 'money',
    fields: { partner: has('s1'), amount: asks, date: has(TODAY), narration: '' },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '2000' }],
    save: 'savePersonalReturn',
    sends: ['"2000"'],
  },
  {
    action: 'money_lent',
    variant: 'amount',
    world: 'money',
    fields: {
      person: has('a61'),
      amount: asks,
      reason: has('home'),
      date: has(TODAY),
      return_by: '',
      narration: '',
    },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '5000' }],
    save: 'saveMoneyLent',
    sends: ['"5000"'],
  },
  {
    action: 'money_lent_return',
    variant: 'amount',
    world: 'money',
    fields: { person: has('a61'), amount: asks, date: has(TODAY), mode: 'cash', narration: '' },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '2000' }],
    save: 'saveMoneyLentReturn',
    sends: ['"2000"'],
  },
  {
    action: 'khata_out',
    variant: 'amount',
    world: 'money',
    fields: { khata: has('a71'), amount: asks, reason: has('family'), date: has(TODAY) },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '10000' }],
    save: 'saveKhataOut',
    sends: ['"10000"'],
  },
  {
    action: 'khata_in',
    variant: 'reason',
    world: 'money',
    fields: { khata: has('a71'), amount: has('4000'), reason: asks, date: has(TODAY) },
    questions: [boxQuestion('reason')],
    steps: [{ key: 'reason', typed: 'back' }],
    save: 'saveKhataIn',
    sends: ['"back"', '"4000"'],
  },
  {
    action: 'payable_khata_payment',
    variant: 'amount',
    world: 'money',
    fields: { khata: has('a21'), amount: asks, date: has(TODAY), narration: '' },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '10000' }],
    save: 'vouchersSave',
    sends: ['"10000"'],
  },
  {
    action: 'capital_in',
    variant: 'amount',
    world: 'money',
    fields: { partner: has('s2'), amount: asks, date: has(TODAY) },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '50000' }],
    save: 'saveCapitalIn',
    sends: ['"50000"'],
  },
  {
    action: 'capital_out',
    variant: 'amount',
    world: 'money',
    fields: { partner: has('s2'), amount: asks, date: has(TODAY) },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '1000' }],
    save: 'saveCapitalOut',
    sends: ['"1000"'],
  },
  {
    action: 'general',
    variant: 'line amount, then the reason and the sign on the card',
    world: 'money',
    fields: {
      l1_account: has('a21'),
      l1_side: has('dr'),
      l1_amount: has('5000'),
      l2_account: has('a1'),
      l2_side: has('cr'),
      l2_amount: asks,
      date: has(TODAY),
      narration: '',
    },
    questions: [amountQuestion('l2_amount')],
    steps: [
      { key: 'l2_amount', typed: '5000' },
      { cardBox: 'reason', text: 'fix' },
      { cardBox: 'sign', text: 'adnan' },
    ],
    save: 'generalSave',
    sends: ['"5000"'],
  },
  {
    action: 'account',
    variant: 'type button, both names, opening side button',
    world: 'record',
    fields: { kind: asks, name_ur: asks, name_en: asks, opening_side: asks },
    questions: [
      question('kind', 'assistant-ask-account-type', [word('seller'), word('buyer')]),
      nameQuestion(),
      question('opening_side', 'assistant-ask-opening-side', [
        word('dr'),
        word('cr'),
        word('none'),
      ]),
    ],
    steps: [
      { key: 'kind', click: 'assistant-draft-choice-kind-buyer', value: 'buyer' },
      { names: ['Tariq Mehmood', 'طارق محمود'] },
      { key: 'opening_side', click: 'assistant-draft-form-opening-none', value: 'none' },
    ],
    save: 'accountsSave',
    sends: ['"buyer"', 'Tariq Mehmood', 'طارق محمود'],
  },
  {
    action: 'account',
    variant: 'opening amount typed',
    world: 'record',
    fields: {
      kind: has('buyer'),
      name_ur: has('طارق محمود'),
      name_en: has('Tariq Mehmood'),
      opening_side: has('dr'),
      opening_amount: asks,
    },
    questions: [question('opening_amount', 'assistant-ask-opening-dr')],
    steps: [{ key: 'opening_amount', typed: '5000' }],
    save: 'accountsSave',
    sends: ['"5000"'],
  },
  {
    action: 'commission_rule',
    variant: 'value',
    world: 'rule',
    fields: {
      side: has('seller'),
      charge: has('commission'),
      method: has('percent'),
      value: asks,
      from_date: has(TODAY),
      party: '',
      item: '',
      group: '',
      to_date: '',
      note: '',
    },
    questions: [boxQuestion('value')],
    steps: [{ key: 'value', typed: '5' }],
    save: 'rulesSave',
    sends: ['"value":"5"'],
  },
  {
    action: 'fruit',
    variant: 'rate',
    world: 'fruit',
    fields: {
      for: has('partner'),
      partner: has('s1'),
      source: has('shop'),
      lot: has('k40'),
      qty: has('2'),
      rate: asks,
      date: has(TODAY),
      weight: '',
      note: '',
    },
    questions: [boxQuestion('rate')],
    steps: [{ key: 'rate', typed: '1400' }],
    save: 'fruitSave',
    sends: ['"1400"'],
  },
];

/** A list record asking both its names. */
const named = (
  action: FinishCase['action'],
  save: SaveName,
  fields: Record<string, Spec> = {},
): FinishCase => ({
  action,
  variant: 'names',
  world: 'record',
  fields: { name_ur: asks, name_en: asks, ...fields },
  questions: [nameQuestion()],
  steps: [{ names: ['Test Name', 'ٹیسٹ نام'] }],
  save,
  sends: ['Test Name', 'ٹیسٹ نام'],
});

export const RECORD_CASES: readonly FinishCase[] = [
  {
    action: 'item',
    variant: 'names and group button',
    world: 'record',
    fields: {
      name_ur: asks,
      name_en: asks,
      item_group: asks,
      sold_by: '',
      default_packing: '',
      code: 'next_free_code',
    },
    questions: [
      nameQuestion(),
      question('item_group', 'assistant-ask-box', [word('fruit'), word('vegetable')]),
    ],
    steps: [
      { names: ['Mango', 'آم'] },
      { key: 'item_group', click: 'masters-item-group-fruit', value: 'fruit' },
    ],
    save: 'mastersSave',
    sends: ['Mango', '"fruit"'],
  },
  named('packing', 'mastersSave', { code: 'next_free_code', approx_kg: '' }),
  named('city', 'mastersSave', { code: 'next_free_code' }),
  named('store', 'mastersSave', { code: 'next_free_code' }),
  named('expense_head', 'mastersSave', { code: 'next_free_code' }),
  named('adda', 'mastersSave', { code: 'next_free_code', city: '' }),
  {
    action: 'marka',
    variant: 'mark text',
    world: 'record',
    fields: { mark_text: asks, code: 'next_free_code', owner: '' },
    questions: [boxQuestion('mark_text')],
    steps: [{ key: 'mark_text', typed: 'AB' }],
    save: 'mastersSave',
    sends: ['"AB"'],
  },
  {
    action: 'narration',
    variant: 'both texts',
    world: 'record',
    fields: { text_ur: asks, text_en: asks, used_in: '' },
    questions: [nameQuestion('text')],
    steps: [{ names: ['Freight', 'کرایہ'] }],
    save: 'mastersSave',
    sends: ['Freight', 'کرایہ'],
  },
  {
    action: 'staff',
    variant: 'names and job button',
    world: 'record',
    fields: { name_ur: asks, name_en: asks, job: asks, phone: '', code: 'next_free_code' },
    questions: [
      nameQuestion(),
      question('job', 'assistant-ask-box', [word('munshi'), word('collector'), word('labour')]),
    ],
    steps: [
      { names: ['Test Name', 'ٹیسٹ نام'] },
      { key: 'job', click: 'masters-staff-job-munshi', value: 'munshi' },
    ],
    save: 'mastersSave',
    sends: ['"munshi"'],
  },
  {
    action: 'money_lent_person',
    variant: 'names and person type button',
    world: 'record',
    fields: { name_ur: asks, name_en: asks, person_type: asks, link: 'shop', phone: '', staff: '' },
    questions: [
      nameQuestion(),
      question('person_type', 'assistant-ask-box', [word('staff'), word('other')]),
    ],
    steps: [
      { names: ['Aslam', 'اسلم'] },
      { key: 'person_type', click: 'cashbook-person-type-other', value: 'other' },
    ],
    save: 'lentPersonCreate',
    sends: ['Aslam', '"other"'],
  },
  named('khata', 'khataCreate', { link: 'none', note: '' }),
  named('agent_shop', 'agentShopAdd', { phone: '' }),
];

export const GARDEN_CASES: readonly FinishCase[] = [
  {
    action: 'garden_new',
    variant: 'rent',
    world: 'garden',
    fields: {
      name_ur: has('شاہ پور'),
      name_en: has('Shahpur'),
      rent: asks,
      shares: has('default'),
      date: has(TODAY),
      paid_now: '',
      item1: 'i61',
      note: '',
    },
    questions: [boxQuestion('rent')],
    steps: [{ key: 'rent', typed: '50000' }],
    save: 'gardensCreate',
    sends: ['"50000"'],
  },
  {
    action: 'garden_new',
    variant: 'names, rent and shares button',
    world: 'garden',
    fields: {
      name_ur: asks,
      name_en: asks,
      rent: asks,
      shares: asks,
      date: has(TODAY),
      paid_now: '',
      item1: 'i61',
      note: '',
    },
    questions: [
      nameQuestion(),
      boxQuestion('rent'),
      question('shares', 'assistant-ask-box', [word('default'), word('custom')]),
    ],
    steps: [
      { names: ['Shahpur', 'شاہ پور'] },
      { key: 'rent', typed: '50000' },
      { key: 'shares', click: 'ventures-share-mode-default', value: 'default' },
    ],
    save: 'gardensCreate',
    sends: ['"50000"', 'Shahpur'],
  },
  {
    action: 'garden_installment',
    variant: 'amount',
    world: 'garden',
    fields: { garden: has('g1'), amount: asks, reason: has('second'), date: has(TODAY) },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '30000' }],
    save: 'gardensEntrySave',
    sends: ['"30000"'],
  },
  {
    action: 'garden_cost',
    variant: 'amount',
    world: 'garden',
    fields: { garden: has('g1'), amount: asks, reason: has('spray'), date: has(TODAY) },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '3000' }],
    save: 'gardensEntrySave',
    sends: ['"3000"'],
  },
  {
    action: 'garden_other_sale',
    variant: 'quantity',
    world: 'garden',
    fields: { garden: has('g1'), qty: asks, amount: has('10000'), shop: 'Noor', date: has(TODAY) },
    questions: [boxQuestion('qty')],
    steps: [{ key: 'qty', typed: '10' }],
    save: 'gardensEntrySave',
    sends: ['"qty":"10"'],
  },
  {
    action: 'garden_arrival',
    variant: 'line quantity',
    world: 'garden',
    fields: {
      garden: has('g1'),
      date: has(TODAY),
      l1_item: has('i61'),
      l1_packing: has('p71'),
      l1_qty: asks,
      l1_other_qty: '10',
      l1_shop_name: 'Noor',
    },
    questions: [boxQuestion('l1_qty')],
    steps: [{ key: 'l1_qty', typed: '40' }],
    save: 'gardensArrivalEntrySave',
    sends: ['"qty":"40"'],
  },
  {
    action: 'garden_close',
    variant: 'garden typed',
    world: 'garden',
    fields: { garden: asks, date: has(TODAY) },
    questions: [boxQuestion('garden')],
    steps: [{ key: 'garden', typed: 'Shahpur' }],
    reads: { garden: 'g1' },
    save: 'gardensClose',
    sends: ['"id":1'],
  },
];

export const TRIP_CASES: readonly FinishCase[] = [
  {
    action: 'trip_new',
    variant: 'shares button',
    world: 'trip',
    fields: { shares: asks, date: has(TODAY), market: 'Lahore' },
    questions: [question('shares', 'assistant-ask-box', [word('default'), word('custom')])],
    steps: [{ key: 'shares', click: 'ventures-share-mode-default', value: 'default' }],
    save: 'tripsCreate',
    sends: ['"Lahore"'],
  },
  {
    action: 'trip_purchase',
    variant: 'line rate',
    world: 'trip',
    fields: {
      trip: has('r1'),
      date: has(TODAY),
      l1_item: has('i61'),
      l1_packing: has('p71'),
      l1_qty: has('20'),
      l1_rate: asks,
    },
    questions: [boxQuestion('l1_rate')],
    steps: [{ key: 'l1_rate', typed: '500' }],
    save: 'purchasesEntrySave',
    sends: ['"rate":"500"'],
  },
  {
    action: 'trip_cost',
    variant: 'amount',
    world: 'trip',
    fields: { trip: has('r1'), amount: asks, reason: has('truck'), date: has(TODAY) },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '3000' }],
    save: 'tripsCostSave',
    sends: ['"3000"'],
  },
  {
    action: 'trip_other_sale',
    variant: 'amount',
    world: 'trip',
    fields: {
      trip: has('r1'),
      purchase: has('u7'),
      qty: has('15'),
      amount: asks,
      shop: 'Noor',
      date: has(TODAY),
    },
    questions: [amountQuestion()],
    steps: [{ key: 'amount', typed: '8460' }],
    save: 'tripsOtherSaleSave',
    sends: ['"8460"'],
  },
  {
    action: 'trip_write_off',
    variant: 'reason',
    world: 'trip',
    fields: { purchase: has('u7'), qty: has('5'), reason: asks },
    questions: [boxQuestion('reason')],
    steps: [{ key: 'reason', typed: 'spoiled' }],
    save: 'purchasesWriteOff',
    sends: ['"spoiled"'],
  },
];

export const ALL_CASES: readonly FinishCase[] = [
  ...MONEY_CASES,
  ...RECORD_CASES,
  ...GARDEN_CASES,
  ...TRIP_CASES,
];
