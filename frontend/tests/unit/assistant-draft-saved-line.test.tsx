// The line after a save (plan 113 S9): one whole sentence for every kind of entry, with the Urdu verb that agrees with
// the noun ("باغ محفوظ ہو گیا" but "وصولی محفوظ ہو گئی", NFR-URD-6). The record below must name every action, so a new
// one cannot be added without its words.

import { describe, expect, it, vi } from 'vitest';
import type { DraftAction } from '../../src/bindings/DraftAction';
import { DraftSavedLine } from '../../src/features/assistant/draft/DraftSavedLine';
import { LANGUAGES } from '../../src/i18n';
import { message, renderIn, visible } from '../helpers/render';

/** The Urdu gender of the sentence: گیا (m), گئی (f). `closed` says بند ہو گیا, not محفوظ. */
type Words = 'm' | 'f' | 'closed';
/** What the sentence names: the entry's number, the record's code, or neither. */
type Shows = 'number' | 'code' | 'neither';

const KINDS: Record<DraftAction, [Words, Shows]> = {
  account: ['m', 'code'],
  money_lent_person: ['m', 'code'],
  khata: ['m', 'code'],
  item: ['f', 'code'],
  packing: ['f', 'code'],
  city: ['m', 'code'],
  store: ['m', 'code'],
  expense_head: ['f', 'code'],
  adda: ['m', 'code'],
  marka: ['m', 'code'],
  narration: ['f', 'neither'],
  staff: ['m', 'code'],
  commission_rule: ['m', 'neither'],
  agent_shop: ['f', 'code'],
  receipt: ['f', 'number'],
  payment: ['f', 'number'],
  advance: ['m', 'number'],
  shop_expense: ['m', 'number'],
  personal_expense: ['m', 'number'],
  personal_return: ['f', 'number'],
  payable_khata_payment: ['f', 'number'],
  money_lent: ['f', 'number'],
  money_lent_return: ['f', 'number'],
  khata_out: ['f', 'number'],
  khata_in: ['f', 'number'],
  general: ['m', 'number'],
  fruit: ['m', 'number'],
  capital_in: ['m', 'number'],
  capital_out: ['f', 'number'],
  garden_new: ['m', 'number'],
  garden_installment: ['f', 'number'],
  garden_cost: ['m', 'number'],
  garden_other_sale: ['f', 'number'],
  garden_arrival: ['m', 'number'],
  garden_close: ['closed', 'number'],
  trip_new: ['m', 'number'],
  trip_purchase: ['f', 'number'],
  trip_cost: ['m', 'number'],
  trip_other_sale: ['f', 'number'],
  trip_write_off: ['m', 'number'],
};

const URDU_END: Record<Words, string> = {
  m: 'محفوظ ہو گیا۔',
  f: 'محفوظ ہو گئی۔',
  closed: 'بند ہو گیا۔',
};

const ACTIONS = Object.keys(KINDS) as DraftAction[];

describe.each(LANGUAGES)('the saved line of every kind of entry (%s)', (language) => {
  it.each(ACTIONS)('%s has its own sentence', (action) => {
    const [words, shows] = KINDS[action];
    const line = message(language, 'assistant-draft-saved', {
      action,
      number: '731',
      code: '0042',
    });
    // Never the general sentence: every kind has its own words.
    expect(line).not.toBe(
      message(language, 'assistant-draft-saved', { action: 'none', number: '', code: '' }),
    );
    const end = language === 'ur' ? URDU_END[words] : words === 'closed' ? 'closed.' : 'saved.';
    expect(line.endsWith(end)).toBe(true);
    expect(line.includes('731')).toBe(shows === 'number');
    expect(line.includes('0042')).toBe(shows === 'code');
  });

  it('writes a purchase and an arrival number as their screens do', () => {
    const purchase = message(language, 'purchases-number', { number: '5' });
    const arrival = message(language, 'gardens-arrival-number', { number: '3' });
    const saved = (action: DraftAction, number: string) =>
      message(language, 'assistant-draft-saved', { action, number, code: '' });
    expect(saved('trip_purchase', '5')).toContain(purchase);
    expect(saved('trip_write_off', '5')).toContain(purchase);
    expect(saved('garden_arrival', '3')).toContain(arrival);
  });

  it('draws the sentence of a new garden with its number', () => {
    renderIn(
      language,
      <DraftSavedLine
        saved={{
          entityId: 1,
          number: 2,
          code: '0002',
          action: 'garden_new',
          balanceAfter: null,
          cashAfter: null,
        }}
        onAnother={vi.fn()}
      />,
    );
    const expected = message(language, 'assistant-draft-saved', {
      action: 'garden_new',
      number: '2',
      code: '0002',
    });
    expect(visible(document.body.textContent)).toContain(expected);
  });
});
