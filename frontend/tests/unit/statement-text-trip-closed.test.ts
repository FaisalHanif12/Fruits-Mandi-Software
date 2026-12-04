// The trip sale line of a partner's statement that also closed the trip (plan 111 I7, PRD FR-17.10 v1.68), in the Urdu
// and the English app. The backend leaves the closing note out and sends `closed: 'yes'` on that sale; every other trip
// sale line has `closed: 'no'` and reads without the mark.

import { describe, expect, it } from 'vitest';
import type { StatementLine } from '../../src/bindings/StatementLine';
import { detailText, type StatementSay } from '../../src/features/partners/statement-text';
import { LANGUAGES } from '../../src/i18n';
import { paisaForTest } from '../helpers/paisa';
import { message, visible } from '../helpers/render';

function tripLine(values: StatementLine['values'], bikri: number | null): StatementLine {
  return {
    entry_date: '2026-10-10',
    heading: 'trip',
    detail: 'trip_credit',
    entry_id: 6,
    number: 1,
    venture_code: '0070',
    secondary_number: bikri,
    subject: { id: 91, code: '', name_ur: 'مالٹا', name_en: 'Orange' },
    packing: null,
    reason: '',
    amount_paisa: paisaForTest(338_400),
    running_paisa: paisaForTest(338_400),
    values,
  };
}

const BASE = {
  qty: 15,
  sales_paisa: 846_000,
  cost_paisa: 780_000,
  result_paisa: 66_000,
  share_bps: 4000,
};

describe.each(LANGUAGES)('the statement words of a sale that closed its trip (%s)', (language) => {
  const say: StatementSay = {
    language,
    grouping: 'international',
    text: (id, vars) => message(language, id, vars ?? {}),
    exists: () => true,
  };
  const mark = language === 'ur' ? '(سفر بند)' : '(trip closed)';

  describe.each([
    ['a sale in the sale book', 1, BASE],
    ['a sale in the sale book with his part', 1, { ...BASE, part_paisa: 26_400 }],
    ['a sale in another shop', null, BASE],
    ['a sale in another shop with his part', null, { ...BASE, part_paisa: 26_400 }],
  ])('%s', (_name, bikri, values) => {
    const text = (closed: 'yes' | 'no') =>
      visible(detailText(tripLine({ ...values, closed }, bikri), say));

    it('ends with the mark when it closed the trip', () => {
      expect(text('yes')).toBe(`${text('no')} ${mark}`);
    });

    it('has no mark and no trailing space otherwise', () => {
      expect(text('no')).not.toContain(mark);
      expect(text('no')).toBe(text('no').trimEnd());
    });
  });
});
