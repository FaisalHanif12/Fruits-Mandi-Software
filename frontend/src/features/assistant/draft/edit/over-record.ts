// A saved account, list record or commission rule with the card's changed boxes laid over it (plan 113 D4, PRD
// FR-7.70). The saved record is read as its screen reads it into the screen's own draft; only a changed box replaces a
// value. The code and the type of a record never change (FR-7.70), and the version comes from the card.

import type { DraftCard } from '../../../../bindings/DraftCard';
import { pickedOf } from '../../../../shared/accounts';
import type { AccountDraft } from '../../../../shared/accounts';
import type { MasterDraft } from '../../../masters';
import type { RuleDraft } from '../../../rules/types';
import { dateShown, recordIdOf } from '../forms/fields';
import { changedText, over } from './model';

const text = (typed: string) => typed;
const ticked = (typed: string) => typed === 'true';
const day = (typed: string) => dateShown(typed);

/** A record box as the picker keeps it; its name is read again by the backend from the id. */
function ref(typed: string) {
  const id = recordIdOf(typed);
  return id === null ? null : pickedOf({ id, code: '', name_ur: '', name_en: '' });
}

/** The two scripts of a name, each replaced only when its own box changed. */
function names<Pair extends { urdu: string; english: string }>(
  card: DraftCard,
  saved: Pair,
  urdu: string,
  english: string,
): Pair {
  return {
    ...saved,
    urdu: over(card, urdu, saved.urdu, text),
    english: over(card, english, saved.english, text),
  };
}

/**
 * The opening of an account is two boxes on the card: its side (none, بنام, جمع) and its amount. They change the
 * screen's two amounts only when one of the two boxes changed.
 */
function opening(card: DraftCard, saved: AccountDraft) {
  const side = changedText(card, 'opening_side');
  const amount = changedText(card, 'opening_amount');
  if (side === undefined && amount === undefined) {
    return { opening_dr: saved.opening_dr, opening_cr: saved.opening_cr };
  }
  const now =
    side ??
    (saved.opening_dr.trim() !== '' ? 'dr' : saved.opening_cr.trim() !== '' ? 'cr' : 'none');
  const value = amount ?? (saved.opening_dr.trim() !== '' ? saved.opening_dr : saved.opening_cr);
  return { opening_dr: now === 'dr' ? value : '', opening_cr: now === 'cr' ? value : '' };
}

/** `phone` is the one phone box of an ادھار رقم person and an agent shop; a seller or buyer has two. */
export function accountOver(saved: AccountDraft, card: DraftCard, version: number): AccountDraft {
  return {
    ...saved,
    version,
    names: names(card, saved.names, 'name_ur', 'name_en'),
    tag: over(card, 'tag', saved.tag, text),
    father: names(card, saved.father, 'father_or_firm_ur', 'father_or_firm_en'),
    city: over(card, 'city', saved.city, ref),
    adda: over(card, 'adda', saved.adda, ref),
    phone1: over(card, 'phone1', over(card, 'phone', saved.phone1, text), text),
    phone2: over(card, 'phone2', saved.phone2, text),
    address: over(card, 'address', saved.address, text),
    linked_account: over(card, 'linked_account', saved.linked_account, ref),
    opening_date: over(card, 'opening_date', saved.opening_date, day),
    ...opening(card, saved),
    opening_is_advance: over(card, 'opening_is_advance', saved.opening_is_advance, ticked),
    credit_allowed: over(card, 'credit_allowed', saved.credit_allowed, ticked),
    credit_limit: over(card, 'credit_limit', saved.credit_limit, text),
    default_marka: over(card, 'default_marka', saved.default_marka, ref),
    collector: over(card, 'collector', saved.collector, ref),
    note: over(card, 'note', saved.note, text),
  };
}

/** The text boxes and record boxes of the lists, by the key the screen's draft uses (the same as the card's). */
const MASTER_TEXTS = ['item_group', 'sold_by', 'approx_kg', 'mark_text', 'job', 'phone'] as const;
const MASTER_REFS = ['default_packing', 'city', 'owner'] as const;

export function masterOver(saved: MasterDraft, card: DraftCard, version: number): MasterDraft {
  const texts: Record<string, string> = { ...saved.text };
  for (const key of MASTER_TEXTS) {
    const typed = changedText(card, key);
    if (typed !== undefined) texts[key] = typed.trim();
  }
  const refs = { ...saved.refs };
  for (const key of MASTER_REFS) {
    const typed = changedText(card, key);
    if (typed !== undefined) refs[key] = ref(typed);
  }
  const used = changedText(card, 'used_in');
  return {
    ...saved,
    version,
    // A تفصیل (narration) has `text_ur` and `text_en`; every other list has `name_ur` and `name_en`.
    names: names(card, names(card, saved.names, 'name_ur', 'name_en'), 'text_ur', 'text_en'),
    text: texts,
    refs,
    lists:
      used === undefined
        ? saved.lists
        : {
            ...saved.lists,
            used_in: used
              .split(',')
              .map((part) => part.trim())
              .filter((part) => part !== ''),
          },
  };
}

export function ruleOver(saved: RuleDraft, card: DraftCard, version: number): RuleDraft {
  const record = (typed: string) => {
    const id = recordIdOf(typed);
    return id === null ? null : { id, code: '', name_ur: '', name_en: '' };
  };
  return {
    ...saved,
    version,
    side: over(card, 'side', saved.side, (typed) => (typed === 'buyer' ? 'buyer' : 'seller')),
    charge_type: over(
      card,
      'charge',
      saved.charge_type,
      (typed) => typed as RuleDraft['charge_type'],
    ),
    method: over(card, 'method', saved.method, (typed) => typed as RuleDraft['method']),
    value: over(card, 'value', saved.value, text),
    from_date: over(card, 'from_date', saved.from_date, day),
    to_date: over(card, 'to_date', saved.to_date, day),
    account: over(card, 'party', saved.account, record),
    item: over(card, 'item', saved.item, record),
    item_group: over(card, 'group', saved.item_group, (typed) => typed as RuleDraft['item_group']),
    note: over(card, 'note', saved.note, text),
  };
}
