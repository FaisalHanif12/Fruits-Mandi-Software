// The bidi isolation marks of Fluent in Urdu text (NFR-URD-10, NFR-URD-13, plan 101 T5, Umar 29-11-2026).
// WebKit, which draws the Mac app, breaks a Gulzar line where an isolate around Urdu words ends before a
// space: after a word such as "باغ" the rest of the label was drawn higher and cut off by the table row. So
// the Urdu bundle leaves out the marks around Urdu words only. Marks around figures, English words and
// mixed text stay, so numbers never flip inside Urdu.

import { describe, expect, it } from 'vitest';
import { bundles, withoutUrduIsolates, type Language } from '../../src/i18n';

const FSI = '⁨';
const PDI = '⁩';
const iso = (text: string) => `${FSI}${text}${PDI}`;

function format(language: Language, id: string, args: Record<string, string> = {}): string {
  const bundle = bundles[language];
  const value = bundle.getMessage(id)?.value;
  if (value === undefined || value === null) throw new Error(`no message ${id}`);
  return bundle.formatPattern(value, args);
}

describe('the isolation marks of Urdu text', () => {
  it('are left out around Urdu words, also when one term holds another', () => {
    expect(withoutUrduIsolates(`${iso('باغ')} کی وہ رقم`)).toBe('باغ کی وہ رقم');
    expect(
      withoutUrduIsolates(`${iso('مزدوری')}، ${iso('کرایہ سٹور')} اور ${iso('منشیانہ')}`),
    ).toBe('مزدوری، کرایہ سٹور اور منشیانہ');
    expect(withoutUrduIsolates(iso(`${iso('الگ کھاتہ')} (${iso('پرانا')})`))).toBe(
      'الگ کھاتہ (پرانا)',
    );
  });

  it('stay around figures, dates, English words and mixed text', () => {
    for (const kept of ['15,000', '29-11-2026', 'Ehsan', 'احسان، آم-2', 'AR', '', ' - ']) {
      expect(withoutUrduIsolates(`رقم ${iso(kept)} ہے`)).toBe(`رقم ${iso(kept)} ہے`);
    }
  });

  it('are gone from the Urdu label that was cut off on کل مالیت', () => {
    const text = format('ur', 'total-worth-source-garden-plus');
    expect(text).toBe('باغ کی وہ رقم جو بندش پر دینی ہے');
  });

  it('are kept around a figure an Urdu message writes', () => {
    const text = format('ur', 'assist-advance-covered', { amount: '100,000' });
    expect(text).toContain(`${FSI}100,000${PDI}`);
    expect(text).not.toContain(iso('پیشگی'));
  });

  it('are not touched in the English app, which has no Gulzar words to break', () => {
    expect(format('en', 'assist-advance-covered', { amount: '100,000' })).toContain(FSI);
  });
});
