// "مکمل فارم" (plan 114 U2, PRD FR-7.97): the button of a line opens the entry's own screen with every value of the
// line in it, not only the party. `fullFormOf` reads the card and says which screen, who, the type of the entry, the
// expense head with its names, and the texts of the line under the names of the screen's own boxes. Nothing here
// works out money: an amount stays the text the card holds.

import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { SearchHit } from '../../src/bindings/SearchHit';
import { fullFormOf } from '../../src/features/assistant/draft/full-form';
import { parseGardenSearch } from '../../src/features/gardens/screen-type';
import { parseTripSearch } from '../../src/features/trips/screen-type';
import * as searchApi from '../../src/shared/search/api';
import { fakeAccounts } from '../helpers/accounts';
import { cardOf } from '../helpers/draft-forms';
import { AKRAM } from '../helpers/vouchers';

vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');

const HEAD = {
  id: 12,
  kind: 'expense_head',
  code: '',
  name_ur: 'چائے',
  name_en: 'Tea',
} as unknown as SearchHit;

beforeEach(() => {
  vi.resetAllMocks();
  fakeAccounts([AKRAM]);
  vi.mocked(searchApi.findMaster).mockResolvedValue(HEAD);
});

describe('what "مکمل فارم" gives each screen', () => {
  it('a money lent that is coming back: the person with his names, the type, the amount, the day and the texts', async () => {
    const target = await fullFormOf(
      cardOf('money_lent_return', {
        person: `a${String(AKRAM.id)}`,
        amount: '5000',
        date: '2026-10-09',
        narration: 'monthly',
        reason: '',
      }),
    );
    expect(target?.route.screen).toBe('udhar_raqam');
    expect(target?.route.party).toMatchObject({ id: AKRAM.id, name_en: 'Akram Toll Tax' });
    expect(target?.fill).toEqual({
      type: 'money_lent_return',
      amount: '5000',
      date: '2026-10-09',
      narration: 'monthly',
    });
  });

  it('a shop expense: the head with its names, so the screen can show it, and the paid-to text', async () => {
    const target = await fullFormOf(
      cardOf('shop_expense', { head: 'h12', amount: '3000', paid_to: 'Bilal' }),
    );
    expect(target?.route).toEqual({ screen: 'kharcha', party: null });
    expect(target?.fill.head).toMatchObject({ id: 12, name_ur: 'چائے', name_en: 'Tea' });
    expect(target?.fill).toMatchObject({ type: 'shop_expense', amount: '3000', paidTo: 'Bilal' });
  });

  it('a capital taken out: the partner by his id, the type and the amount', async () => {
    const target = await fullFormOf(cardOf('capital_out', { partner: 's2', amount: '70000' }));
    expect(target?.route.screen).toBe('sarmaya');
    expect(target?.route.party?.id).toBe(2);
    expect(target?.fill).toEqual({ type: 'capital_out', amount: '70000' });
  });

  it('a garden installment and a trip cost: the garden or trip by its id, and the amount, day and reason', async () => {
    const garden = await fullFormOf(
      cardOf('garden_installment', {
        garden: 'g4',
        amount: '90000',
        date: '2026-10-01',
        reason: 'first',
      }),
    );
    expect(garden?.route).toMatchObject({ screen: 'garden_installment', party: { id: 4 } });
    expect(garden?.fill).toMatchObject({ amount: '90000', date: '2026-10-01', reason: 'first' });
    const trip = await fullFormOf(
      cardOf('trip_cost', { trip: 't9', amount: '1500', note: 'toll' }),
    );
    expect(trip?.route).toMatchObject({ screen: 'trip_cost', party: { id: 9 } });
    expect(trip?.fill).toMatchObject({ amount: '1500', note: 'toll' });
  });

  it('an empty box is left out, and an entry with no screen of its own opens nothing', async () => {
    const target = await fullFormOf(
      cardOf('khata_in', { khata: '', amount: '1200', reason: '  ', narration: '' }),
    );
    expect(target?.route).toEqual({ screen: 'alag_khata', party: null });
    expect(target?.fill).toEqual({ type: 'khata_in', amount: '1200' });
    expect(await fullFormOf(cardOf('entry', { amount: '10' }))).toBeNull();
  });
});

describe('the address of a garden and of a trip carries the values of the line', () => {
  it('the type and the boxes are read; a bad day or an unknown type is left out', () => {
    expect(
      parseGardenSearch({ type: 'cost', amount: 900, date: '2026-10-01', reason: 'water', day: 1 }),
    ).toEqual({ type: 'cost', amount: '900', date: '2026-10-01', reason: 'water' });
    expect(parseGardenSearch({ type: 'nope', date: '01-10-2026' })).toEqual({});
    expect(parseTripSearch({ type: 'other_sale', purchase: '7', qty: '40', shop: 'Ali' })).toEqual({
      type: 'other_sale',
      purchase: 7,
      qty: '40',
      shop: 'Ali',
    });
  });
});
