// "مکمل فارم" (plan 114 U2, PRD FR-7.97): the panel never shows an entry's boxes, so each line has a button that opens
// the entry's own screen with what is known filled in: who it is about, the type of the entry, the expense head, the
// amount, the day and the other texts of the line (reason, narration, the day to return, ...). Nothing is saved by
// opening it, and the screen checks everything as it always does. A value the screen has no box for is left out.

import type { AnswerRecord } from '../../../bindings/AnswerRecord';
import type { DraftAction } from '../../../bindings/DraftAction';
import type { DraftCard } from '../../../bindings/DraftCard';
import type { EntryRoute } from '../../../bindings/EntryRoute';
import type { EntryScreen } from '../../../bindings/EntryScreen';
import { accountsGet } from '../../../shared/accounts';
import type { EntryFill, FillText } from '../../../shared/navigation';
import { findMaster } from '../../../shared/search';
import { isEmpty, recordIdOf, valuesOf } from './forms/fields';
import { recordKindOf } from './line/ValueText';

/** The screen each kind of entry belongs to. A kind not listed opens no screen from here. */
const SCREENS: Partial<Record<DraftAction, EntryScreen>> = {
  receipt: 'wasooli',
  payment: 'adaigi',
  advance: 'peshgi',
  shop_expense: 'kharcha',
  personal_expense: 'kharcha',
  personal_return: 'kharcha',
  money_lent: 'udhar_raqam',
  money_lent_return: 'udhar_raqam',
  khata_out: 'alag_khata',
  khata_in: 'alag_khata',
  payable_khata_payment: 'alag_khata',
  capital_in: 'sarmaya',
  capital_out: 'sarmaya',
  general: 'general',
  fruit: 'phal',
  account: 'accounts',
  commission_rule: 'commission_rules',
  item: 'masters',
  packing: 'masters',
  city: 'masters',
  store: 'masters',
  expense_head: 'masters',
  adda: 'masters',
  marka: 'masters',
  narration: 'masters',
  staff: 'masters',
  money_lent_person: 'masters',
  khata: 'masters',
  agent_shop: 'masters',
  garden_new: 'gardens',
  garden_arrival: 'gardens',
  garden_installment: 'garden_installment',
  garden_cost: 'garden_cost',
  garden_other_sale: 'garden_sale',
  garden_close: 'garden_close',
  trip_new: 'market_trips',
  trip_purchase: 'trip_purchase',
  trip_cost: 'trip_cost',
  trip_other_sale: 'trip_sale',
  trip_write_off: 'market_trips',
};

/** The box that says who the entry is about, by its kind. */
const WHO = ['party', 'khata', 'person', 'partner', 'garden', 'trip'];

/** The boxes of the line that go into the screen's boxes by their own name (card key to the draft's box). */
const TEXTS: Readonly<Record<string, FillText>> = {
  amount: 'amount',
  narration: 'narration',
  note: 'note',
  reason: 'reason',
  return_by: 'returnBy',
  taken_by: 'takenBy',
  paid_to: 'paidTo',
  qty: 'qty',
  shop: 'shop',
  weight: 'weight',
  rate: 'rate',
  deduction: 'deduction',
  name_ur: 'nameUr',
  name_en: 'nameEn',
  tag: 'tag',
  phone1: 'phone1',
  phone2: 'phone2',
};

/** What the screen is given besides the party: the type of the entry, the expense head, and the texts of the line. */
export interface FullFill extends EntryFill {
  /** The kind of the entry (`personal_expense`, `capital_out`); a screen takes it only when it is one of its types. */
  type?: string;
  /** The expense head of a خرچہ, with its names, so the screen's box can show it. */
  head?: AnswerRecord;
}

export interface FullForm {
  route: EntryRoute;
  fill: FullFill;
}

/** The record the card names, with its names when the screen shows them (an account); null when nothing is chosen. */
async function recordOf(key: string, text: string): Promise<AnswerRecord | null> {
  const id = recordIdOf(text);
  if (id === null) return null;
  const kind = recordKindOf(key);
  if (kind === 'account') {
    try {
      const row = await accountsGet(id);
      return {
        id,
        code: row.code === '' ? null : row.code,
        name_ur: row.name_ur,
        name_en: row.name_en,
        tag: row.tag === '' || row.tag == null ? null : row.tag,
      };
    } catch {
      // The screen opens without the party; the Owner chooses him there.
      return null;
    }
  }
  if (kind === 'partner' || kind === 'garden' || kind === 'trip' || kind === null) {
    // A partner, a garden or a trip is told to its screen by its id alone.
    return { id, code: null, name_ur: '', name_en: '', tag: null };
  }
  // A record of a master list (an expense head): its names come from the list the pickers read.
  try {
    const hit = await findMaster(kind, id);
    if (hit === null) return null;
    return {
      id,
      code: hit.code === '' ? null : hit.code,
      name_ur: hit.name_ur,
      name_en: hit.name_en,
      tag: null,
    };
  } catch {
    return null;
  }
}

/** Where "مکمل فارم" goes for this card, or null when there is no screen for it. */
export async function fullFormOf(card: DraftCard): Promise<FullForm | null> {
  const screen = SCREENS[card.action];
  if (screen === undefined) return null;
  const v = valuesOf(card);
  const who = WHO.find((key) => !isEmpty(v[key]));
  const party = who === undefined ? null : await recordOf(who, v[who] ?? '');
  const date = v['date'] ?? '';
  const head =
    screen === 'kharcha' && !isEmpty(v['head']) ? await recordOf('head', v['head'] ?? '') : null;
  const texts: Partial<Record<FillText, string>> = {};
  for (const [key, box] of Object.entries(TEXTS)) {
    const text = (v[key] ?? '').trim();
    if (text !== '') texts[box] = text;
  }
  return {
    route: { screen, party },
    fill: {
      ...texts,
      ...(date === '' ? {} : { date }),
      // A new account is made on the side its card names (buyer or seller); the other screens by the kind of entry.
      type: card.action === 'account' ? (v['kind'] ?? '') : card.action,
      ...(head === null ? {} : { head }),
    },
  };
}
