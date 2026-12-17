// Which actions the card draws, and what the card is called (plan 113 Section 13, task T3). The
// forms are in `forms/` (one per kind of entry, each with its own boxes, preview and save); the shell
// (DraftCardView) only picks one. An action with no form yet (the rest of the catalogue arrives with tasks
// T4 to T6) is told to the Owner in words; nothing is drawn from a guess.

import type { DraftAction } from '../../../bindings/DraftAction';
import type { DraftCard } from '../../../bindings/DraftCard';
import type { DraftQuestion } from '../../../bindings/DraftQuestion';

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

/** True for a new record (an account, an item, a garden), whose title already says "new". */
export function isRecordAction(action: DraftAction): boolean {
  return SAVED_RECORDS[action] !== undefined || action === 'garden_new' || action === 'trip_new';
}

/** The Fluent id of what a saved entry or record of the action is called, for everything an edit says. */
export function savedTitleIdOf(action: DraftAction): string {
  return SAVED_RECORDS[action] ?? titleIdOf(action);
}

/** The backend's text for a field, or empty. Empty text means missing. */
export function textOf(card: DraftCard, key: string): string {
  return card.fields.find((field) => field.key === key)?.text ?? '';
}

/**
 * Every question the card asks now, one under the other (plan 114 Section 16 D8), each as long as the box it asks about
 * is still empty or still missing: the Owner may type straight into a box, and its question then goes away (plan 113
 * Section 8.1). A stopped box of a list line keeps what it holds and is asked again (plan 114 17.6).
 */
export function openQuestionsOf(card: DraftCard): DraftQuestion[] {
  return card.questions.filter(
    (question) => textOf(card, question.key) === '' || card.missing.includes(question.key),
  );
}

/** The key of the one "is this amount right?" question (plan 114 17.6). */
export const AMOUNT_CHECK = 'amount_check';

/** The voucher form's own warning: a receipt above what the party owes (PRD FR-15.9). */
export const EXTRA_CREDIT = 'extra_credit';

/** The warnings about the size of the amount: the amount check's one "yes" answers them too (plan 114 17.6). */
export const AMOUNT_WARNINGS: ReadonlySet<string> = new Set([
  EXTRA_CREDIT,
  'ERR_RECEIPT_ABOVE_DUES',
  'ERR_AMOUNT_FAR_ABOVE_USUAL',
]);

const STOPS: ReadonlySet<string> = new Set([
  'ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT',
  // One amount above 5 crore (PRD FR-6.4): the backend says it with the largest amount allowed, and no yes helps.
  'ERR_AMOUNT_TOO_LARGE',
  'ERR_DATE_IN_FUTURE',
  'ERR_DATE_CLOSED',
]);

/** True for a warning that stops the entry (plan 114 17.6 F2): the box must change, saying yes does not help. */
export function isStop(code: string): boolean {
  return STOPS.has(code);
}

/** A garden or a market trip entry: a message with several of these shows one card at a time. */
function isVenture(action: DraftAction): boolean {
  return action.startsWith('garden_') || action.startsWith('trip_');
}

/**
 * The next entry of the same message, when the Owner leaves a card that has one waiting (plan 114 batch 3). He may not
 * want this entry, but the second one is still his: it is never lost with the first. Only garden and trip entries chain
 * like this. An account that a voucher waits for does not: leaving it means there is no account to book the voucher to.
 */
export function nextOnLeave(card: DraftCard): DraftAction | null {
  return card.then !== undefined && isVenture(card.action) && isVenture(card.then)
    ? card.then
    : null;
}

/**
 * A question no box on the card can answer ("نیا خرچہ یا پچھلا بدلنا ہے؟", the key `mode`): only its buttons do, so the
 * entry is not ready to save whatever its form says (plan 114 E6). A missing key that has a box is the form's own to
 * judge: a reason typed on an edit line does not come back from the backend.
 */
export function waitsOnChoice(card: DraftCard): boolean {
  return card.missing.some((key) => !card.fields.some((field) => field.key === key));
}

/** The figure a question says: the amount it checks, or the opening amount of a new account. */
export function figureOf(card: DraftCard, key: string): string {
  const opening = textOf(card, 'opening_amount');
  return key === 'amount_check' ? textOf(card, 'amount') || opening : opening;
}

/** The two boxes of a name are `<stem>_ur` and `<stem>_en`: of an account or a garden, and of a master's own text. */
export type NameStem = 'name' | 'text';

/** The stem of a name box, or null for any other box. */
export function nameStemOf(key: string): NameStem | null {
  const stem = /^(name|text)_(ur|en)$/.exec(key)?.[1];
  return stem === 'name' || stem === 'text' ? stem : null;
}

/**
 * The questions as the card draws them: a name is asked once, whichever of its two spellings is missing (plan 114
 * Section 17 W4).
 */
export function drawnQuestions(questions: DraftQuestion[]): DraftQuestion[] {
  const first = questions.findIndex((question) => nameStemOf(question.key) !== null);
  return questions.filter(
    (question, index) => nameStemOf(question.key) === null || index === first,
  );
}
