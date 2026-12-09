// Stand-ins for the edit cards of gardens and trips (plan 113 D5), for the dev page only: the boxes each card has, the
// saved entry it reads and the review of its change. The figures are the backend's real fixtures where one fits.

import gardenOpen from '../fixtures/gardens_get_open.json';
import arrivalSaved from '../fixtures/gardens_arrival_get_after_a_sale.json';
import tripOpen from '../fixtures/trips_get_open.json';
import purchaseSaved from '../fixtures/purchases_get_after_sales.json';
import { editHandlers } from './dev-bridge-edit';
import type { DraftAction } from '../../src/bindings/DraftAction';

type Box = [string, boolean];
type Input = Record<string, unknown>;

const yes = (text: string): Box => [text, true];
const no = (text: string): Box => [text, false];

const sources: Record<string, Box> = {
  p1_partner: no('s1'),
  p1_source: no('cash'),
  p2_partner: no('s2'),
  p2_source: no('cash'),
  p3_partner: no('s3'),
  p3_source: no('cash'),
};
const goods: Record<string, Box> = {
  l1_item: yes('i1'),
  l1_packing: yes('p1'),
  l1_qty: yes('100'),
  l1_weight: no(''),
};
const split: Record<string, Box> = {
  l1_other_qty: no('40'),
  l1_shop_name: no('Haji Shop'),
};

export const VENTURE_EDIT_CARDS: Partial<Record<DraftAction, Record<string, Box>>> = {
  garden_new: {
    name_ur: yes('آم کا باغ'),
    name_en: yes('Mango Garden'),
    rent: yes('60000'),
    date: yes('2026-10-10'),
    season_end: no('2026-12-31'),
    note: no(''),
    item1: no('i1'),
  },
  trip_new: { market: no('Lahore'), date: yes('2026-10-10'), note: no('') },
  garden_installment: {
    garden: yes('g1'),
    amount: yes('32000'),
    reason: yes('first'),
    date: yes('2026-10-10'),
    ...sources,
  },
  garden_cost: {
    garden: yes('g1'),
    amount: yes('2000'),
    reason: yes('spray'),
    date: yes('2026-10-10'),
    ...sources,
  },
  garden_other_sale: {
    garden: yes('g1'),
    arrival: no('v1'),
    qty: yes('10'),
    amount: yes('9000'),
    shop: no('Noor'),
    date: yes('2026-10-10'),
    note: no(''),
  },
  garden_arrival: {
    garden: yes('g1'),
    ...goods,
    date: yes('2026-10-10'),
    sell_date: no('2026-10-11'),
    ...split,
  },
  trip_cost: {
    trip: yes('r1'),
    amount: yes('4400'),
    reason: yes('truck'),
    date: yes('2026-10-10'),
    ...sources,
  },
  trip_other_sale: {
    trip: yes('r1'),
    purchase: no('u1'),
    qty: yes('5'),
    amount: yes('9000'),
    shop: no('Noor'),
    date: yes('2026-10-10'),
  },
  trip_purchase: {
    trip: yes('r1'),
    ...goods,
    l1_rate: yes('520'),
    date: yes('2026-10-10'),
    sell_date: no('2026-10-11'),
    l1_freight: no(''),
    l1_labour: no(''),
    l1_other_cost: no(''),
    ...split,
    ...sources,
  },
};

/** The saved row each venture edit card changes. */
export const VENTURE_EDIT_IDS: Partial<Record<DraftAction, number>> = {
  garden_installment: 1,
  garden_cost: 3,
  garden_other_sale: 4,
  trip_cost: 8,
  trip_other_sale: 2,
};

/** The trip of the fixture with a cost entry too, and every entry open to a change. */
const trip = {
  ...tripOpen,
  entries: [
    ...tripOpen.entries.map((entry) => ({ ...entry, can_edit: true, locked_reason: null })),
    ...tripOpen.entries
      .slice(0, 1)
      .map((entry) => ({ ...entry, id: 8, kind: 'cost', can_edit: true, locked_reason: null })),
  ],
  entries_count: tripOpen.entries.length + 1,
};

const garden = {
  ...gardenOpen,
  history: gardenOpen.history.map((row) => ({ ...row, can_edit: true, locked_reason: null })),
};

const PREVIEWS = [
  'trips_cost_edit_preview',
  'trips_other_sale_edit_preview',
  'trips_header_edit_preview',
  'purchases_edit_preview',
  'gardens_entry_edit_preview',
  'gardens_arrival_edit_preview',
  'gardens_header_edit_preview',
];

/** A garden sale moves cash and the garden only: one changed amount, no partners' parts. */
function gardenSaleReview() {
  const installment = editHandlers['gardens_entry_edit_preview']?.({}) as {
    errors: unknown[];
    review: { changes: unknown[]; effect: Record<string, unknown> };
  };
  return {
    errors: installment.errors,
    review: {
      ...installment.review,
      changes: installment.review.changes.slice(0, 1),
      effect: { ...installment.review.effect, parts: [], balances: [] },
    },
  };
}

/** What the venture edit cards read. */
export const ventureEditReads: Record<string, (input: Input) => unknown> = {
  gardens_get: () => garden,
  gardens_arrival_get: () => ({ ...arrivalSaved, can_edit: true, locked_reason: null }),
  trips_get: () => trip,
  purchases_get: () => ({ ...purchaseSaved, can_edit: true, locked_reason: null }),
  ...Object.fromEntries(
    PREVIEWS.map((command) => [command, (input: Input) => editHandlers[command]?.(input)]),
  ),
  gardens_entry_edit_preview: (input) =>
    window.location.hash.includes('edit_garden_other_sale')
      ? gardenSaleReview()
      : editHandlers['gardens_entry_edit_preview']?.(input),
};
