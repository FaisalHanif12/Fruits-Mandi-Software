// A saved voucher or پھل entry with the card's changed boxes laid over it (plan 113 D4, PRD FR-7.70). Only a changed
// box replaces what is saved, so an edit never drops something the card does not show. The day is never taken from the
// card: it cannot change (E76). Money stays the text it is; nothing is worked out here (CLAUDE.md rule 1).

import type { DraftCard } from '../../../../bindings/DraftCard';
import type { FruitInput } from '../../../../bindings/FruitInput';
import type { GeneralLineInput } from '../../../../bindings/GeneralLineInput';
import type { VoucherEntry } from '../../../../bindings/VoucherEntry';
import { recordIdOf, textOrNull } from '../forms/fields';
import { changedText, over } from './model';

/** At most ten lines on a جنرل card (plan 113 Section 13.2). */
const MAX_LINES = 10;

const text = (typed: string) => typed.trim();
/** A record box emptied becomes 0, which the backend refuses: it is never silently the old record. */
const id = (typed: string) => recordIdOf(typed) ?? 0;
const idOrNull = (typed: string) => recordIdOf(typed);
const ticked = (typed: string) => typed === 'true';

/** The جنرل lines: the saved ones, unless any line box changed; then the lines as the card has them. */
function generalLines(card: DraftCard, saved: GeneralLineInput[]): GeneralLineInput[] {
  const value = (key: string) => card.fields.find((field) => field.key === key)?.text ?? '';
  const numbers = Array.from({ length: MAX_LINES }, (_, index) => index + 1);
  const keys = (n: number) => ({
    account: `l${String(n)}_account`,
    side: `l${String(n)}_side`,
    amount: `l${String(n)}_amount`,
    narration: `l${String(n)}_narration`,
  });
  const changed = numbers.some((n) =>
    Object.values(keys(n)).some((key) => changedText(card, key) !== undefined),
  );
  if (!changed) return saved;
  return numbers.flatMap((n) => {
    const k = keys(n);
    const account = value(k.account);
    const amount = value(k.amount).trim();
    const narration = value(k.narration);
    // A line with nothing in it is no line.
    if (account === '' && amount === '' && narration.trim() === '') return [];
    return [
      {
        account_id: recordIdOf(account),
        dr: value(k.side) === 'dr' ? amount : '',
        cr: value(k.side) === 'cr' ? amount : '',
        narration: textOrNull(narration),
      },
    ];
  });
}

export function voucherOver(saved: VoucherEntry, card: DraftCard): VoucherEntry {
  const amount = (value: string) => over(card, 'amount', value, text);
  switch (saved.type) {
    case 'receipt':
      return {
        ...saved,
        account_id: over(card, 'party', saved.account_id, id),
        amount: amount(saved.amount),
        collector_staff_id: over(card, 'collector', saved.collector_staff_id, idOrNull),
        narration: over(card, 'narration', saved.narration, text),
      };
    case 'payment':
      return {
        ...saved,
        // A payable khata's payment is a payment whose account box is `khata` (PRD FR-16.15).
        account_id: over(card, 'khata', over(card, 'party', saved.account_id, id), id),
        amount: amount(saved.amount),
        reason: over(card, 'reason', saved.reason, text),
        narration: over(card, 'narration', saved.narration, text),
      };
    case 'advance':
      return {
        ...saved,
        seller_account_id: over(card, 'party', saved.seller_account_id, id),
        amount: amount(saved.amount),
        expected_goods: over(card, 'expected_goods', saved.expected_goods, text),
        take_off_balance: over(card, 'take_off_balance', saved.take_off_balance, ticked),
        narration: over(card, 'narration', saved.narration, text),
      };
    case 'shop_expense':
      return {
        ...saved,
        expense_head_id: over(card, 'head', saved.expense_head_id, idOrNull),
        amount: amount(saved.amount),
        paid_to: over(card, 'paid_to', saved.paid_to, textOrNull),
        narration: over(card, 'narration', saved.narration, textOrNull),
      };
    case 'personal_expense':
      return {
        ...saved,
        partner_id: over(card, 'partner', saved.partner_id, idOrNull),
        amount: amount(saved.amount),
        reason: over(card, 'reason', saved.reason, text),
        return_by: over(card, 'return_by', saved.return_by, textOrNull),
        taken_by: over(card, 'taken_by', saved.taken_by, textOrNull),
        narration: over(card, 'narration', saved.narration, textOrNull),
      };
    case 'personal_return':
    case 'capital_in':
    case 'capital_out':
      return {
        ...saved,
        partner_id: over(card, 'partner', saved.partner_id, idOrNull),
        amount: amount(saved.amount),
        narration: over(card, 'narration', saved.narration, textOrNull),
      };
    case 'money_lent':
      return {
        ...saved,
        person_account_id: over(card, 'person', saved.person_account_id, idOrNull),
        amount: amount(saved.amount),
        reason: over(card, 'reason', saved.reason, text),
        return_by: over(card, 'return_by', saved.return_by, textOrNull),
        narration: over(card, 'narration', saved.narration, textOrNull),
      };
    case 'money_lent_return': {
      const mode = over(card, 'mode', saved.mode, (typed) =>
        typed === 'salary' ? 'salary' : 'cash',
      );
      return {
        ...saved,
        person_account_id: over(card, 'person', saved.person_account_id, idOrNull),
        amount: amount(saved.amount),
        mode,
        // A salary head goes only with a return through salary.
        salary_head_id:
          mode === 'salary' ? over(card, 'salary_head', saved.salary_head_id, idOrNull) : null,
        narration: over(card, 'narration', saved.narration, textOrNull),
      };
    }
    case 'khata_out':
    case 'khata_in':
      return {
        ...saved,
        khata_account_id: over(card, 'khata', saved.khata_account_id, idOrNull),
        amount: amount(saved.amount),
        reason: over(card, 'reason', saved.reason, text),
        narration: over(card, 'narration', saved.narration, textOrNull),
      };
    case 'general':
      return {
        ...saved,
        lines: generalLines(card, saved.lines),
        narration: over(card, 'narration', saved.narration, textOrNull),
      };
  }
}

/** A saved پھل entry (`fruit_get`) with the card's changes (PRD FR-16.12). */
export function fruitOver(saved: FruitInput, card: DraftCard): FruitInput {
  const forGuests = over(card, 'for', saved.for_guests, (typed) => typed === 'guests');
  const source = over(card, 'source', saved.source, (typed) =>
    typed === 'other_shop' ? 'other_shop' : 'shop',
  );
  // Only the boxes of the chosen kind are sent, as the screen does: no lot for another shop, no آڑھتی for ours.
  const ours = source === 'shop';
  return {
    ...saved,
    for_guests: forGuests,
    partner_id: forGuests ? null : over(card, 'partner', saved.partner_id, idOrNull),
    source,
    lot_id: ours ? over(card, 'lot', saved.lot_id, idOrNull) : null,
    agent_account_id: ours ? null : over(card, 'agent', saved.agent_account_id, idOrNull),
    item_id: over(card, 'item', saved.item_id, idOrNull),
    packing_id: over(card, 'packing', saved.packing_id, idOrNull),
    qty: over(card, 'qty', saved.qty, text),
    rate: over(card, 'rate', saved.rate, text),
    weight: over(card, 'weight', saved.weight, textOrNull),
    deduction: ours ? null : over(card, 'deduction', saved.deduction, textOrNull),
    note: over(card, 'note', saved.note, textOrNull),
  };
}
