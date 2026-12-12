// One entry card of every action for the development page /dev/assistant, so each card can be opened and measured in a
// plain browser tab (PRD FR-7.97): `#/dev/assistant?open&ask=x&reply=card_<action>`. With `&asking` the card also shows a
// question, as it does while a compulsory box is missing. The values are samples in the shapes the backend sends; every
// figure the card draws still comes from the dev stand-in's previews. Never part of a build.

import type { DraftAction } from '../../src/bindings/DraftAction';
import { IDS } from './bikri-data';
import { TRIP_REF } from './trips-data';

const TODAY = '2026-10-10';
const akram = `a${String(IDS.akram)}`;
const banana = `i${String(IDS.banana)}`;
const box = `p${String(IDS.box)}`;
const trip = `r${String(TRIP_REF.id)}`;

/** `[text, required]` of each box. */
type Boxes = Record<string, [string, boolean]>;

const yes = (text: string): [string, boolean] => [text, true];
const no = (text = ''): [string, boolean] => [text, false];

const NAMES: Boxes = { name_ur: yes('طارق محمود'), name_en: yes('Tariq Mehmood') };
const MONEY: Boxes = { amount: yes('50000'), date: yes(TODAY) };
const SHARES: Boxes = {
  shares: yes('custom'),
  p1_share: yes('60'),
  p2_share: yes('40'),
  p3_share: yes('0'),
};

export const DEV_CARDS: Readonly<Record<DraftAction, Boxes>> = {
  // A kind that is not said: a card of its own that only asks it (plan 114 S8).
  entry: { type: yes(''), party: yes(akram), ...MONEY },
  account: {
    kind: yes('buyer'),
    ...NAMES,
    opening_side: yes('dr'),
    opening_amount: yes('50000'),
  },
  money_lent_person: { ...NAMES, person_type: yes('staff'), link: no('shop') },
  khata: { ...NAMES, link: no('none') },
  item: { ...NAMES, item_group: yes('fruit') },
  packing: NAMES,
  city: NAMES,
  store: NAMES,
  expense_head: NAMES,
  adda: NAMES,
  marka: { mark_text: yes('AK') },
  narration: { text_ur: yes('کرایہ'), text_en: yes('Freight') },
  staff: { ...NAMES, job: yes('munshi') },
  commission_rule: {
    side: yes('seller'),
    charge: yes('commission'),
    method: yes('percent'),
    value: yes('5'),
    from_date: yes(TODAY),
  },
  agent_shop: NAMES,
  receipt: { party: yes(akram), ...MONEY },
  payment: { party: yes(akram), ...MONEY },
  advance: { party: yes(`a${String(IDS.rahim)}`), ...MONEY },
  shop_expense: { kind: yes('shop'), head: yes('h1'), ...MONEY },
  personal_expense: { kind: yes('partner'), partner: yes('s1'), ...MONEY, reason: yes('home') },
  personal_return: { kind: yes('partner_return'), partner: yes('s1'), ...MONEY },
  payable_khata_payment: { khata: yes(akram), ...MONEY },
  money_lent: { person: yes(akram), ...MONEY, reason: yes('home') },
  money_lent_return: { person: yes(akram), ...MONEY, mode: no('cash') },
  khata_out: { khata: yes(akram), ...MONEY, reason: yes('family') },
  khata_in: { khata: yes(akram), ...MONEY, reason: yes('family') },
  general: {
    l1_account: yes(akram),
    l1_side: yes('dr'),
    l1_amount: yes('1000'),
    l2_account: yes(`a${String(IDS.rahim)}`),
    l2_side: yes('cr'),
    l2_amount: yes('1000'),
    date: yes(TODAY),
  },
  fruit: {
    for: yes('partner'),
    partner: yes('s1'),
    source: yes('shop'),
    lot: yes('l1'),
    qty: yes('2'),
    rate: yes('500'),
    date: yes(TODAY),
  },
  capital_in: { partner: yes('s2'), ...MONEY },
  capital_out: { partner: yes('s2'), ...MONEY },
  garden_new: {
    ...NAMES,
    rent: yes('50000'),
    date: yes(TODAY),
    ...SHARES,
    paid_now: no('30000'),
  },
  garden_installment: { garden: yes('g1'), ...MONEY, reason: yes('second') },
  garden_cost: { garden: yes('g1'), ...MONEY, reason: yes('spray') },
  garden_other_sale: { garden: yes('g1'), qty: yes('10'), ...MONEY, shop: no('Noor') },
  garden_arrival: {
    garden: yes('g1'),
    l1_item: yes(banana),
    l1_packing: yes(box),
    l1_qty: yes('20'),
    date: yes(TODAY),
    sell_date: no(TODAY),
  },
  garden_close: { garden: yes('g1'), date: yes(TODAY) },
  trip_new: { ...SHARES, date: yes(TODAY) },
  trip_purchase: {
    trip: yes(trip),
    l1_item: yes(banana),
    l1_packing: yes(box),
    l1_qty: yes('20'),
    l1_rate: yes('500'),
    l2_item: yes(`i${String(IDS.apple)}`),
    l2_packing: yes(box),
    l2_qty: yes('10'),
    l2_rate: yes('800'),
    date: yes(TODAY),
    sell_date: no(TODAY),
  },
  trip_cost: { trip: yes(trip), ...MONEY, reason: yes('truck') },
  trip_other_sale: { trip: yes(trip), purchase: yes('u7'), qty: yes('5'), ...MONEY },
  trip_write_off: { purchase: yes('u7'), qty: yes('5'), reason: yes('spoiled') },
};
