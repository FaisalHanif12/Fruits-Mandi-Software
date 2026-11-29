// The audit detail's times, days and field names in both languages (PRD FR-21.3, FR-7.71, plan 101 T6,
// Umar 29-11-2026). A time is on the 12 hour clock with the part of the day, in the words of an edit
// stamp, with no seconds; a stored day reads DD-MM-YYYY; a field the app has words for is named by them.
// The Urdu clock is one value, so a right-to-left line never shows 12:36 as 36:12.

import { describe, expect, it } from 'vitest';
import { whenText } from '../../src/features/audit/columns';
import { fieldName } from '../../src/features/audit/field-names';
import { storedText } from '../../src/features/audit/words';
import type { AuditRow } from '../../src/features/audit/types';
import { bundles, LANGUAGES } from '../../src/i18n';
import { message } from '../helpers/render';

const row = { date: '2026-11-28', time: '00:36:12' } as AuditRow;

describe.each(LANGUAGES)('the audit detail (%s)', (language) => {
  const say = (id: string, vars?: Record<string, string | number>) => message(language, id, vars);

  it('shows its time on the 12 hour clock with the part of the day and no seconds', () => {
    const clock = say('edit-time', { clock: '12:36', part: 'night', meridian: 'am' });
    expect(whenText(row, say)).toBe(`28-11-2026 ${clock}`);
    expect(clock).toBe(language === 'ur' ? '12:36 رات' : '12:36 am');
  });

  it('shows a stored day as DD-MM-YYYY and a stored UTC time in Pakistan time', () => {
    expect(storedText('2026-11-24', say)).toBe('24-11-2026');
    expect(storedText('2026-11-27T19:36:12Z', say)).toBe(
      `28-11-2026 ${say('edit-time', { clock: '12:36', part: 'night', meridian: 'am' })}`,
    );
    for (const kept of ['21:00', 'E-20261010-0001', '2026-02-30', 'late 2026-11-24 entry']) {
      expect(storedText(kept, say)).toBe(kept);
    }
  });

  it('names a field the app has words for, with its lot and line', () => {
    expect(fieldName('closing_time', say)).toBe(say('settings-day-closing-time'));
    expect(fieldName('firm.name_en', say)).toBe(say('settings-firm-name-en'));
    expect(fieldName('lots[0].sales[1].buyer_comm.amount_paisa', say)).toBe(
      [
        say('audit-field-lot', { number: '1' }),
        say('audit-field-line', { number: '2' }),
        say('bikri-col-buyer-comm'),
      ].join(' · '),
    );
    expect(fieldName('return_by_date', say)).toBe(say('cashbook-field-return-by'));
  });

  it('keeps the path of a field it has no words for, so it is never hidden', () => {
    for (const path of ['version', 'lots[0].sales[1].lot_counter', 'x.unknown_ur']) {
      expect(fieldName(path, say)).toBe(path);
    }
  });

  it('names the fields the lead asked words for (firm phone, first run, rates, day close, late save)', () => {
    expect(fieldName('firm.phone', say)).toBe(say('audit-field-firm-phone'));
    expect(fieldName('first_run', say)).toBe(say('audit-field-first-run'));
    expect(fieldName('closed_up_to_date', say)).toBe(say('day-closed-up-to'));
    expect(fieldName('closed_at', say)).toBe(say('audit-field-closed-at'));
    expect(fieldName('time', say)).toBe(say('audit-field-time'));
    for (const [leaf, id] of [
      ['buyer_rate_paisa', 'audit-field-buyer-rate'],
      ['seller_rate_paisa', 'audit-field-seller-rate'],
      ['buyer_value_paisa', 'audit-field-buyer-value'],
    ] as const) {
      expect(fieldName(`lots[1].sales[0].${leaf}`, say)).toBe(
        [
          say('audit-field-lot', { number: '2' }),
          say('audit-field-line', { number: '1' }),
          say(id),
        ].join(' · '),
      );
    }
  });
});

describe('the Urdu clock words', () => {
  it('keep the hour and minute in one isolate, so right to left never swaps them', () => {
    const bundle = bundles.ur;
    const value = bundle.getMessage('edit-time')?.value;
    if (value === undefined || value === null) throw new Error('no edit-time');
    const text = bundle.formatPattern(value, { clock: '12:36', part: 'night', meridian: 'am' });
    expect(text).toContain('⁨12:36⁩');
  });
});
