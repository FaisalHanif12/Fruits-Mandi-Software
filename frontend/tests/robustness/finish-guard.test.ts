// Plan 114 Section 20, Q2: the guard. A card kind in the form registry with no finish test fails here, so a new kind of
// card cannot be added without a test that fills it with the mouse and saves it.

import { describe, expect, it } from 'vitest';
import { DRAFT_FORMS } from '../../src/features/assistant/draft/forms';
import { ALL_CASES } from './finish-cases';

describe('every kind of card has a finish test', () => {
  it('covers each action of DRAFT_FORMS', () => {
    const tested = new Set<string>(ALL_CASES.map((one) => one.action));
    const missing = Object.keys(DRAFT_FORMS).filter((action) => !tested.has(action));
    expect(missing, 'card kinds with no finish test: add them to finish-cases.ts').toEqual([]);
  });

  it('has no case for a kind the registry does not draw', () => {
    const drawn = new Set(Object.keys(DRAFT_FORMS));
    const extra = ALL_CASES.map((one) => one.action).filter((action) => !drawn.has(action));
    expect(extra).toEqual([]);
  });
});
