// Plan 115 (Umar, 18-12-2026), the faults of the بکری, day and fruit screens that a browser shows and jsdom cannot
// measure: what the source must keep. Each rule here failed before its fix.
//
// U3: the scroll area of the sale book is `overflow-auto`, so it cuts what leaves its edge. The first stroke of a
// Nastaliq «ک» (as in «کمیشن بیوپاری», the first column of the line details) leaves the box of its text by up to 7 px
// at the start edge. The area has room of its own at both inline edges (`px-2`), taken back with `-mx-2`, so the
// boxes in it stay where they were and the stroke is drawn whole.
// Day: the label of the date and its ⓘ must not be squeezed to the width of the date box (`w-date`): the label
// wrapped to two lines and the ⓘ stood alone on a third. Only the box has the date width.
// Fruit: the two-way switch of the source keeps the width of its words (a row box), it does not stretch across the form.

import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const SRC = path.resolve(__dirname, '../../src');
const read = (file: string) => readFileSync(path.join(SRC, file), 'utf8');

describe('plan 115, the screens of ui-1', () => {
  it('U3: the scroll area of the sale book has room for the ink at both inline edges', () => {
    const page = read('features/bikri/pages/BikriBookPage.tsx');
    const line = /className=\{`no-scrollbar[^`]*`/.exec(page)?.[0] ?? '';
    expect(line).toContain('overflow-auto');
    expect(line).toContain('-mx-2');
    expect(line).toContain('px-2');
  });

  it('day: only the date box has the date width, not the label with its ⓘ', () => {
    const card = read('features/day/components/CloseDayCard.tsx');
    const field = /<Field[\s\S]*?<\/Field>/.exec(card)?.[0] ?? '';
    expect(field).toContain('w-date');
    // The wrapper of the whole field is not `w-date`; the date input has its own box with it.
    const before = card.slice(0, card.indexOf('<Field'));
    expect(before.slice(before.lastIndexOf('<div'))).not.toContain('w-date');
  });

  it('fruit: the source switch sits in a row box so it keeps the width of its words', () => {
    const form = read('features/fruit/components/FruitForm.tsx');
    const at = form.indexOf('<SegmentedControl<FruitSource>');
    expect(at).toBeGreaterThan(0);
    const before = form.slice(0, at);
    expect(before.slice(before.lastIndexOf('<div'))).toContain('className="flex"');
  });
});
