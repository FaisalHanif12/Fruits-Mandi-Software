// How an edit card's boxes go over the saved record (plan 113 D4, PRD FR-7.70): only a changed box replaces what is
// saved, the day never moves, and nothing the card does not show is dropped. A box is changed when its text differs
// from the saved text (`old`), or the Owner typed in it. Money stays text.

import { describe, expect, it } from 'vitest';
import type { DraftCard } from '../../src/bindings/DraftCard';
import type { VoucherEntry } from '../../src/bindings/VoucherEntry';
import {
  accountOver,
  masterOver,
  ruleOver,
} from '../../src/features/assistant/draft/edit/over-record';
import { fruitOver, voucherOver } from '../../src/features/assistant/draft/edit/over-voucher';
import type { AccountDraft } from '../../src/shared/accounts';
import type { FruitInput } from '../../src/bindings/FruitInput';
import type { MasterDraft } from '../../src/features/masters';
import type { RuleDraft } from '../../src/features/rules/types';
import { cardOf } from '../helpers/draft-forms';

/** An edit card: each box with its saved text; `changed` holds the new texts the backend read from the Owner. */
function editCard(old: Record<string, string>, changed: Record<string, string> = {}): DraftCard {
  const base = cardOf('receipt', { ...old, ...changed });
  return {
    ...base,
    mode: 'edit',
    fields: base.fields.map((field) => ({ ...field, old: old[field.key] ?? '' })),
  };
}

const RECEIPT: VoucherEntry = {
  type: 'receipt',
  date: '07-12-2026',
  account_id: 21,
  amount: '10000',
  collector_staff_id: 4,
  narration: 'pehli qist',
};

describe('a saved voucher with the card over it', () => {
  const saved = { party: 'a21', amount: '10000', date: '2026-12-07', narration: 'pehli qist' };

  it('is the saved entry when nothing changed, with the collector the card does not show', () => {
    expect(voucherOver(RECEIPT, editCard(saved))).toEqual(RECEIPT);
  });

  it('changes only the changed box, and never the day', () => {
    const card = editCard(saved, { amount: '9000', date: '2026-12-01' });
    expect(voucherOver(RECEIPT, card)).toEqual({ ...RECEIPT, amount: '9000' });
  });

  it('never keeps the old party when the party box was emptied', () => {
    expect(voucherOver(RECEIPT, editCard(saved, { party: '' }))).toMatchObject({ account_id: 0 });
  });

  it('keeps the saved جنرل lines until a line box changes, then takes the lines of the card', () => {
    const general: VoucherEntry = {
      type: 'general',
      date: '07-12-2026',
      narration: null,
      lines: [
        { account_id: 21, dr: '5000', cr: '', narration: null },
        { account_id: 1, dr: '', cr: '5000', narration: null },
      ],
      confirm_cash_below_zero: false,
    };
    const old = {
      l1_account: 'a21',
      l1_side: 'dr',
      l1_amount: '5000',
      l2_account: 'a1',
      l2_side: 'cr',
      l2_amount: '5000',
      l3_account: '',
      l3_amount: '',
    };
    expect(voucherOver(general, editCard(old))).toEqual(general);
    expect(voucherOver(general, editCard(old, { l1_amount: '6000', l2_amount: '6000' }))).toEqual({
      ...general,
      lines: [
        { account_id: 21, dr: '6000', cr: '', narration: null },
        { account_id: 1, dr: '', cr: '6000', narration: null },
      ],
    });
  });

  it('drops the salary head of a return that is changed to cash', () => {
    const back: VoucherEntry = {
      type: 'money_lent_return',
      date: '07-12-2026',
      person_account_id: 30,
      amount: '2000',
      mode: 'salary',
      salary_head_id: 6,
      narration: null,
    };
    const card = editCard({ person: 'a30', mode: 'salary', salary_head: 'h6' }, { mode: 'cash' });
    expect(voucherOver(back, card)).toEqual({ ...back, mode: 'cash', salary_head_id: null });
  });

  it('sends no lot for another shop’s fruit', () => {
    const fruit: FruitInput = {
      for_guests: false,
      partner_id: 1,
      date: '07-12-2026',
      source: 'shop',
      lot_id: 12,
      agent_account_id: null,
      item_id: 2,
      packing_id: 3,
      qty: '2',
      weight: null,
      rate: '600',
      deduction: null,
      note: null,
      editing_id: null,
    };
    const card = editCard(
      { for: 'partner', source: 'shop', lot: 'l12', agent: '' },
      { source: 'other_shop', agent: 'a44' },
    );
    expect(fruitOver(fruit, card)).toMatchObject({
      source: 'other_shop',
      lot_id: null,
      agent_account_id: 44,
    });
  });
});

describe('a saved record with the card over it', () => {
  const account: AccountDraft = {
    id: 21,
    version: 2,
    account_type: 'buyer',
    control_id: 5,
    code: '0020',
    names: { urdu: 'اکرم', english: 'Akram' },
    tag: '',
    father: { urdu: '', english: '' },
    city: null,
    adda: null,
    phone1: '0300',
    phone2: '',
    address: '',
    linked_account: null,
    opening_date: '01-12-2026',
    opening_dr: '3,000',
    opening_cr: '',
    opening_is_advance: false,
    credit_allowed: true,
    credit_limit: '',
    default_marka: null,
    collector: null,
    is_active: true,
    note: '',
  };

  it('keeps the code, the type and every field not changed, and sends the card’s version', () => {
    const card = editCard(
      { name_ur: 'اکرم', name_en: 'Akram', phone1: '0300' },
      { phone1: '0301' },
    );
    expect(accountOver(account, card, 3)).toEqual({ ...account, version: 3, phone1: '0301' });
  });

  it('moves the opening to the other side with the same amount', () => {
    const card = editCard({ opening_side: 'dr', opening_amount: '3000' }, { opening_side: 'cr' });
    expect(accountOver(account, card, 2)).toMatchObject({ opening_dr: '', opening_cr: '3,000' });
  });

  it('reads a تفصیل by its two texts', () => {
    const narration: MasterDraft = {
      id: 4,
      version: 1,
      code: '',
      names: { urdu: 'بجلی', english: 'Bijli' },
      text: {},
      refs: {},
      lists: { used_in: ['receipt'] },
    };
    const card = editCard({ text_ur: 'بجلی', text_en: 'Bijli' }, { text_en: 'Electricity' });
    expect(masterOver(narration, card, 1)).toEqual({
      ...narration,
      names: { urdu: 'بجلی', english: 'Electricity' },
    });
  });

  it('writes a rule’s new date as the screen does', () => {
    const rule: RuleDraft = {
      id: 2,
      version: 1,
      side: 'seller',
      charge_type: 'commission',
      account: null,
      item: null,
      item_group: '',
      method: 'percent',
      value: '6',
      from_date: '01-12-2026',
      to_date: '',
      is_active: true,
      note: '',
    };
    const card = editCard({ value: '6', to_date: '' }, { to_date: '2026-12-31' });
    expect(ruleOver(rule, card, 1)).toEqual({ ...rule, to_date: '31-12-2026' });
  });
});
