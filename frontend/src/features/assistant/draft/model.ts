// Which actions the card draws, and what the card is called (plan 113 Section 13, task T3). The
// forms are in `forms/` (one per kind of entry, each with its own boxes, preview and save); the shell
// (DraftCardView) only picks one. An action with no form yet (the rest of the catalogue arrives with tasks
// T4 to T6) is told to the Owner in words; nothing is drawn from a guess.

import type { DraftAction } from '../../../bindings/DraftAction';
import type { DraftCard } from '../../../bindings/DraftCard';

/** The words of an entry's own screen for its kind, so the card and the screen call it the same (NFR-URD-29). */
const TITLES: Partial<Record<DraftAction, string>> = {
  receipt: 'vouchers-type-receipt',
  payment: 'vouchers-type-payment',
  advance: 'vouchers-type-advance',
  shop_expense: 'cashbook-type-shop-expense',
  capital_in: 'cashbook-type-capital-in',
  capital_out: 'cashbook-type-capital-out',
  account: 'accounts-new-title',
  personal_expense: 'cashbook-type-personal-expense',
  personal_return: 'cashbook-type-personal-return',
  money_lent: 'cashbook-type-money-lent',
  money_lent_return: 'cashbook-type-money-lent-return',
  khata_out: 'cashbook-type-khata-out',
  khata_in: 'cashbook-type-khata-in',
  payable_khata_payment: 'assistant-draft-title-payable-khata',
  general: 'assistant-draft-title-general',
  commission_rule: 'rules-title',
  fruit: 'glossary-phal',
  money_lent_person: 'cashbook-add-person-title',
  khata: 'cashbook-add-khata-title',
  item: 'masters-item-new',
  packing: 'masters-packing-new',
  city: 'masters-city-new',
  store: 'masters-store-new',
  expense_head: 'masters-expense-head-new',
  adda: 'masters-adda-new',
  marka: 'masters-marka-new',
  narration: 'masters-narration-new',
  staff: 'masters-staff-new',
  agent_shop: 'agent-shop-add-title',
  garden_new: 'glossary-bagh',
  garden_installment: 'gardens-type-installment',
  garden_cost: 'gardens-type-cost',
  garden_other_sale: 'gardens-type-other-sale',
  garden_arrival: 'gardens-type-arrival',
  garden_close: 'assistant-draft-ventures-title-close',
  trip_new: 'glossary-market-safar',
  trip_purchase: 'trips-type-purchase',
  trip_cost: 'trips-type-cost',
  trip_other_sale: 'trips-type-other-sale',
  trip_write_off: 'assistant-draft-ventures-title-write-off',
};

/** The Fluent id of an action's name. An action with no name of its own says "a new entry". */
export function titleIdOf(action: DraftAction): string {
  return TITLES[action] ?? 'assistant-draft-title-other';
}

/** A saved record's kind: the titles of the new cards say "new", which an edit must not. */
const SAVED_RECORDS: Partial<Record<DraftAction, string>> = {
  account: 'assistant-draft-edit-kind-account',
  money_lent_person: 'assistant-draft-edit-kind-person',
  khata: 'assistant-draft-edit-kind-khata',
  agent_shop: 'assistant-draft-edit-kind-agent-shop',
  item: 'assistant-draft-edit-kind-item',
  packing: 'assistant-draft-edit-kind-packing',
  city: 'assistant-draft-edit-kind-city',
  store: 'assistant-draft-edit-kind-store',
  expense_head: 'assistant-draft-edit-kind-expense-head',
  adda: 'assistant-draft-edit-kind-adda',
  marka: 'assistant-draft-edit-kind-marka',
  narration: 'assistant-draft-edit-kind-narration',
  staff: 'assistant-draft-edit-kind-staff',
  commission_rule: 'assistant-draft-edit-kind-rule',
};

/** The Fluent id of what a saved entry or record of the action is called, for everything an edit says. */
export function savedTitleIdOf(action: DraftAction): string {
  return SAVED_RECORDS[action] ?? titleIdOf(action);
}

/** The backend's text for a field, or empty. Empty text means missing. */
export function textOf(card: DraftCard, key: string): string {
  return card.fields.find((field) => field.key === key)?.text ?? '';
}

/**
 * The question to show: the card's own, as long as the box it asks about is still empty. The Owner may
 * ignore it and type straight into the card (plan 113 Section 8.1); then it goes away.
 */
export function openQuestionOf(card: DraftCard): DraftCard['question'] {
  const { question } = card;
  if (question === null) return null;
  return textOf(card, question.key) === '' ? question : null;
}
