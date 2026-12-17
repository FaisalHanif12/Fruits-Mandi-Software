// The edit cards of gardens and market trips (plan 113 D5, PRD FR-7.70, FR-7.95): the screen's own command gets the
// saved entry with only the changed box on it, the card's version, and the origin `assistant` with the reason and the
// sign. The split of goods and their day to sell have commands of their own, one change at a time.

import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { DraftAction } from '../../src/bindings/DraftAction';
import type { DraftCard } from '../../src/bindings/DraftCard';
import { EDIT_FORMS } from '../../src/features/assistant/draft/edit/forms';
import { headingOf } from '../../src/features/assistant/draft/edit/heading';
import * as gardensApi from '../../src/features/gardens/api';
import * as purchasesApi from '../../src/features/purchases/api';
import * as tripsApi from '../../src/features/trips/api';
import { useLanguageStore } from '../../src/shared/i18n';
import * as urduApi from '../../src/shared/urdu/api';
import arrivalSaved from '../fixtures/gardens_arrival_get_after_a_sale.json';
import purchaseSaved from '../fixtures/purchases_get_after_sales.json';
import { press } from '../helpers/app';
import { CardShell, DRAFT_ID, cardOf, fakeWords, newProbe } from '../helpers/draft-forms';
import { GARDENS_ENTRY_EDIT_PREVIEW_32000 } from '../helpers/edit-real';
import { GARDENS_GET_OPEN } from '../helpers/gardens-real';
import { message, renderIn, visible } from '../helpers/render';
import { suggestionsFor } from '../helpers/translit';

vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/gardens/api');
vi.mock('../../src/features/trips/api');
vi.mock('../../src/features/purchases/api');
vi.mock('../../src/features/assistant/draft/forms/api');

const ORIGIN = { kind: 'assistant', draft_id: DRAFT_ID, reason: 'ghalti', sign: 'adnan' };

/** An edit card: record 1 at version 4. `boxes` are `[saved text, text now]`. */
function editCard(action: DraftAction, boxes: Record<string, [string, string]>): DraftCard {
  const base = cardOf(
    action,
    Object.fromEntries(Object.entries(boxes).map(([key, [, now]]) => [key, now])),
  );
  return {
    ...base,
    mode: 'edit',
    entity_id: 1,
    fields: base.fields.map((field) => ({
      ...field,
      source: boxes[field.key]?.[0] === field.text ? ('saved' as const) : ('question' as const),
      old: boxes[field.key]?.[0],
    })),
    edit: { entry: null, version: 4, needs_reopen: false },
  } as DraftCard;
}

const same = (text: string): [string, string] => [text, text];

function show(card: DraftCard) {
  const Form = EDIT_FORMS[card.action];
  if (Form === undefined) throw new Error('The action has an edit form.');
  const probe = newProbe();
  const user = userEvent.setup();
  renderIn('en', <CardShell Form={Form} probe={probe} card={card} />);
  return { probe, user };
}

async function sign(user: ReturnType<typeof userEvent.setup>) {
  await user.type(screen.getByLabelText(message('en', 'assistant-draft-edit-reason')), 'ghalti');
  await user.type(
    screen.getByLabelText(
      (content) => visible(content) === visible(message('en', 'assistant-draft-form-sign')),
    ),
    'adnan',
  );
}

async function save(card: DraftCard) {
  const { probe, user } = show(card);
  await sign(user);
  await waitFor(() => {
    expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
  });
  press('F10');
  await waitFor(() => {
    expect(probe.saved).toHaveLength(1);
  });
  expect(probe.saved[0]).toMatchObject({ edited: true });
}

const goods = {
  garden: same('g1'),
  l1_item: same('i1'),
  l1_packing: same('p1'),
  l1_qty: same('100'),
  sell_date: same('2026-10-10'),
};

beforeEach(() => {
  vi.clearAllMocks();
  useLanguageStore.setState({ language: 'en' });
  fakeWords();
  vi.mocked(urduApi.translitSuggest).mockImplementation(({ text, direction }) =>
    Promise.resolve(suggestionsFor({}, text, direction)),
  );
  vi.mocked(gardensApi.gardensArrivalGet).mockResolvedValue({
    ...(arrivalSaved as unknown as Awaited<ReturnType<typeof gardensApi.gardensArrivalGet>>),
    can_edit: true,
    locked_reason: null,
  });
});

describe('the edit card of a garden or trip entry', () => {
  // The money entries have no garden or trip box, so the fixed header is where it is named. The goods entries are named by
  // their item (what the backend sends), and their garden or trip stands under the heading.
  it('names the garden in the heading of a money entry, and the item of goods', () => {
    const named = (action: DraftAction) => {
      const card = {
        ...editCard(action, { amount: same('1') }),
        edit: {
          entry: {
            key: 'e1',
            action,
            id: 1,
            number: 3,
            date: '2026-10-10',
            name: { name_ur: 'شاہ پور باغ', name_en: 'Shahpur Garden', tag: null, code: '0080' },
            amount: null,
          },
          version: 4,
          needs_reopen: false,
        },
      } as DraftCard;
      const l10n = {
        getString: (id: string, vars?: Record<string, string>) => `${id} ${vars?.['name'] ?? ''}`,
      } as unknown as Parameters<typeof headingOf>[1];
      return headingOf(card, l10n, 'en');
    };

    expect(named('garden_cost')).toContain('Shahpur Garden');
    // The name of a مال آیا and of a خریداری is its item, and it is in the heading now.
    expect(named('garden_arrival')).toContain('Shahpur Garden');
    expect(named('trip_purchase')).toContain('Shahpur Garden');
  });

  it('changes only the amount of an installment, and keeps its reason and day', async () => {
    vi.mocked(gardensApi.gardensGet).mockResolvedValue({
      ...GARDENS_GET_OPEN,
      history: GARDENS_GET_OPEN.history.map((row) => ({
        ...row,
        can_edit: true,
        locked_reason: null,
      })),
      history_count: GARDENS_GET_OPEN.history.length,
    });
    vi.mocked(gardensApi.gardensEntryEditPreview).mockResolvedValue({
      ...GARDENS_ENTRY_EDIT_PREVIEW_32000,
      review: { ...GARDENS_ENTRY_EDIT_PREVIEW_32000.review, needs_reopen: false },
    });
    vi.mocked(gardensApi.gardensEntryEditSave).mockResolvedValue({
      id: 1,
      number: 1,
    } as Awaited<ReturnType<typeof gardensApi.gardensEntryEditSave>>);
    const saved = GARDENS_GET_OPEN.history.find((row) => row.entry_id === 1);

    await save(
      editCard('garden_installment', {
        garden: same('g1'),
        amount: ['30000', '32000'],
        reason: same('first'),
        date: same('2026-10-10'),
      }),
    );

    // The review is asked with no reason: the reason and the sign go only to the save.
    expect(vi.mocked(gardensApi.gardensEntryEditPreview).mock.calls[0]?.[0].reason).toBe('');
    const [input, origin] = vi.mocked(gardensApi.gardensEntryEditSave).mock.calls[0] ?? [];
    expect(origin).toEqual(ORIGIN);
    expect(input).toMatchObject({ id: 1, version: 4, reason: 'ghalti' });
    expect(input?.entry).toMatchObject({ garden_id: 1, amount: '32000' });
    // The saved reason and day stay, though the card writes the reason in its own words.
    expect(input?.entry).toMatchObject({ reason: saved?.reason });
    expect(input?.entry.date).toBe('10-10-2026');
  });

  it('saves a changed split of an arrival by its own command, not as an edit', async () => {
    vi.mocked(gardensApi.gardensArrivalChangeSplit).mockResolvedValue({
      id: 1,
    } as Awaited<ReturnType<typeof gardensApi.gardensArrivalChangeSplit>>);

    await save(
      editCard('garden_arrival', {
        ...goods,
        l1_other_qty: ['0', '40'],
        l1_shop_name: ['', 'Haji'],
      }),
    );

    expect(gardensApi.gardensArrivalChangeSplit).toHaveBeenCalledWith(
      { id: 1, version: 4, other_qty: '40', shop_name: 'Haji' },
      ORIGIN,
    );
    expect(gardensApi.gardensArrivalEditSave).not.toHaveBeenCalled();
  });

  it('waits when the split and the goods are both changed', async () => {
    vi.mocked(gardensApi.gardensArrivalEditPreview).mockResolvedValue(
      GARDENS_ENTRY_EDIT_PREVIEW_32000,
    );
    const { user } = show(
      editCard('garden_arrival', {
        ...goods,
        l1_qty: ['100', '120'],
        l1_other_qty: ['0', '40'],
        l1_shop_name: same(''),
      }),
    );
    await sign(user);

    await screen.findByText(
      (content) =>
        visible(content) === visible(message('en', 'assistant-draft-edit-one-at-a-time')),
    );
    expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'waiting');
  });

  it('sets only the day to sell of a purchase whose goods have moved on', async () => {
    vi.mocked(purchasesApi.purchasesGet).mockResolvedValue({
      ...(purchaseSaved as unknown as Awaited<ReturnType<typeof purchasesApi.purchasesGet>>),
      can_edit: false,
    });
    vi.mocked(tripsApi.tripsGet).mockResolvedValue({
      row: { id: 1, partners: [] },
      entries: [],
      entries_count: 0,
    } as unknown as Awaited<ReturnType<typeof tripsApi.tripsGet>>);
    vi.mocked(purchasesApi.purchasesSetSellDate).mockResolvedValue({
      id: 1,
    } as Awaited<ReturnType<typeof purchasesApi.purchasesSetSellDate>>);

    await save(
      editCard('trip_purchase', {
        trip: same('r1'),
        sell_date: ['2026-10-10', '2026-10-12'],
        l1_other_qty: same('0'),
        l1_shop_name: same(''),
      }),
    );

    expect(purchasesApi.purchasesSetSellDate).toHaveBeenCalledWith(
      { id: 1, version: 4, sell_date: '12-10-2026' },
      ORIGIN,
    );
    expect(purchasesApi.purchasesEditSave).not.toHaveBeenCalled();
    // Old and new are shown as days are written everywhere, never as the card keeps them.
    const review = visible(document.querySelector('[data-edit-review]')?.textContent ?? '');
    expect(review).toContain('12-10-2026');
    expect(review).not.toContain('2026-10-12');
  });
});
