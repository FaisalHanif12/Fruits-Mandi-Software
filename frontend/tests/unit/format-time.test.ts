// Every time the app shows is Pakistan time (UTC+5, no daylight saving), whatever zone the computer is
// set to (Code Standards G9, plan 101 T6, Umar 29-11-2026). The zone of the test process is changed to
// prove it. A time the backend sends with no "Z" is UTC too.

import { afterAll, describe, expect, it } from 'vitest';
import { utcToLocalDisplay, utcToLocalTime } from '../../src/shared/format';

const zoneBefore = process.env['TZ'];

afterAll(() => {
  if (zoneBefore === undefined) delete process.env['TZ'];
  else process.env['TZ'] = zoneBefore;
});

describe.each(['UTC', 'America/New_York', 'Asia/Karachi'])(
  'times shown on a computer set to %s',
  (zone) => {
    it('are Pakistan time', () => {
      process.env['TZ'] = zone;
      // The zone really changed: otherwise this test would prove nothing.
      const offsets: Record<string, number> = {
        UTC: 0,
        'America/New_York': 300,
        'Asia/Karachi': -300,
      };
      expect(new Date('2026-11-28T00:36:12Z').getTimezoneOffset()).toBe(offsets[zone]);
      expect(utcToLocalDisplay('2026-11-28T00:36:12Z')).toBe('28-11-2026 05:36');
      expect(utcToLocalTime('2026-11-28T00:36:12Z')).toBe('05:36');
      // The audit row of Umar's screenshot: closed just after midnight in Pakistan.
      expect(utcToLocalDisplay('2026-11-27T19:36:12Z')).toBe('28-11-2026 00:36');
    });

    it('read a time with no zone as UTC, and a written zone as it says', () => {
      process.env['TZ'] = zone;
      expect(utcToLocalDisplay('2026-11-28T00:36:12')).toBe('28-11-2026 05:36');
      expect(utcToLocalDisplay('2026-11-28 00:36:12.345')).toBe('28-11-2026 05:36');
      expect(utcToLocalDisplay('2026-11-28T05:36:12+05:00')).toBe('28-11-2026 05:36');
      expect(utcToLocalDisplay('2026-12-31T21:10:00Z')).toBe('01-01-2027 02:10');
    });
  },
);

describe('text that is not a time', () => {
  it.each(['not a time', '2026-11-28', '21:00', ''])('is shown as it is: %s', (text) => {
    expect(utcToLocalTime(text)).toBe(text);
    expect(utcToLocalDisplay(text)).toBe(text);
  });
});
