// Every cash row of a بکری is its own row with its بکری number (plan 113 B1, PRD FR-16.14): the money paid on the
// spot, the cash paid to a seller and the پیشگی of a lot. The row says "Sale 7, Paid on the Spot, Anas": the number
// of the بکری first, then what the row is, then the party. Umar looked for بکری 7's 47,900 and could not see it.
// The words are the screen's own (`cashRowText`, the same function the list calls); nothing is worked out here.

import { describe, expect, it } from 'vitest';
import type { CashbookRow } from '../../src/bindings/CashbookRow';
import type { CashKind } from '../../src/bindings/CashKind';
import { cashRowText } from '../../src/features/cashbook/row-text';
import { LANGUAGES } from '../../src/i18n';
import { paisaForTest } from '../helpers/paisa';
import { message, visible } from '../helpers/render';

const ANAS = { id: 40, code: '0040', name_ur: 'انس', name_en: 'Anas' };

/** One cash row of بکری 7 of the kind given: money in for what buyers paid, money out for what a seller took. */
function bikriRow(kind: CashKind, group: CashbookRow['group']): CashbookRow {
  const incoming = kind === 'bikri_paid';
  return {
    entry_id: 67,
    entry_date: '2026-12-06',
    posting_type: kind === 'bikri_advance' ? 'bikri_advance' : 'bikri_first',
    kind,
    group,
    status: 'live',
    number: 7,
    refs: {
      parties: [ANAS],
      party_count: 1,
      partner: null,
      garden: null,
      trip: null,
      expense_head: null,
    },
    narration: '',
    in_paisa: paisaForTest(incoming ? 2_100_000 : 0),
    out_paisa: paisaForTest(incoming ? 0 : 2_100_000),
    running_paisa: paisaForTest(91_636_000),
    source: null,
  };
}

const KINDS: readonly CashKind[] = ['bikri_paid', 'bikri_seller_cash', 'bikri_advance'];

describe.each(LANGUAGES)('the cash rows of a بکری (%s)', (language) => {
  const say = (id: string, vars?: Record<string, string>) => message(language, id, vars);

  it.each(KINDS)('%s shows with the number of the بکری, what it is and the party', (kind) => {
    const text = visible(cashRowText(bikriRow(kind, 'bikri'), say, language));
    // "Sale 7" (or its Urdu words) comes first, then what the row is, then the party.
    const sale = say('cashbook-row-bikri', { number: '7' });
    expect(text.startsWith(sale)).toBe(true);
    expect(text).toContain(say(`cashbook-row-kind-${kind.replaceAll('_', '-')}`));
    expect(text).toContain(language === 'ur' ? 'انس' : 'Anas');
  });

  it('the three rows of one بکری are told apart by what they are', () => {
    const texts = KINDS.map((kind) => visible(cashRowText(bikriRow(kind, 'bikri'), say, language)));
    expect(new Set(texts).size).toBe(3);
  });
});
