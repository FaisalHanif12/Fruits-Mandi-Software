// What opens, waits or goes when a card and a list meet (plan 113 Section 6, finding 12): one is open at a time; a second
// waits. "Back" ends the WAITING draft on the backend and keeps the first; "Leave it" ends the FIRST and shows the
// waiting one. A list drafts one card per row, so every row of a list that ends is told to the backend.

import { beforeEach, describe, expect, it, vi } from 'vitest';
import * as assistantApi from '../../src/features/assistant/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { useListStore } from '../../src/features/assistant/draft/list/list-store';
import type { AskReply } from '../../src/bindings/AskReply';
import type { DraftList } from '../../src/bindings/DraftList';
import {
  keepFirst,
  leaveAllDrafts,
  leaveFirst,
  openFromReply,
} from '../../src/features/assistant/draft/open-draft';
import { cardOf } from '../helpers/draft-forms';

vi.mock('../../src/features/assistant/api');

const card = (id: string) => ({
  ...cardOf('receipt', { party: { text: 'a1', required: true } }),
  draft_id: id,
});

function list(id: string, drafts: string[]): DraftList {
  return {
    list_id: id,
    rows: drafts.map((draft, index) => ({
      number: index + 1,
      card: card(draft),
      name: null,
      amount: null,
      state: 'ready',
      unknown_name: null,
    })),
    totals: { count: drafts.length, money_in: 0, money_out: 0, cash_after: 0 },
    unread: [],
    too_many: false,
  } as unknown as DraftList;
}

const cardReply = (id: string): AskReply =>
  ({ outcome: 'draft', draft: card(id) }) as unknown as AskReply;
const listReply = (id: string, drafts: string[]): AskReply =>
  ({ outcome: 'draft', list: list(id, drafts) }) as unknown as AskReply;

const closed = () => vi.mocked(assistantApi.assistantDraftClose).mock.calls.map((call) => call[0]);

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue({} as never);
  useCardStore.getState().close();
  useListStore.getState().close();
  useListStore.getState().dropWaiting();
});

describe('a card and a list in one panel', () => {
  it('opens a list, and changes it in place when the same list comes again', () => {
    openFromReply(1, listReply('l1', ['r1', 'r2']));
    openFromReply(2, listReply('l1', ['r1', 'r2']));

    expect(useListStore.getState().open?.listId).toBe('l1');
    expect(useListStore.getState().open?.entryId).toBe(1);
    expect(useListStore.getState().waiting).toBeNull();
  });

  it('makes a list wait while a card is open, and "back" ends every row of the waiting list', () => {
    openFromReply(1, cardReply('c1'));
    openFromReply(2, listReply('l1', ['r1', 'r2']));
    expect(useListStore.getState().waiting?.list.list_id).toBe('l1');
    expect(useListStore.getState().open).toBeNull();

    keepFirst();

    expect(closed()).toEqual([
      { draft_id: 'r1', outcome: 'left' },
      { draft_id: 'r2', outcome: 'left' },
    ]);
    expect(useCardStore.getState().open?.card.draft_id).toBe('c1');
    expect(useListStore.getState().waiting).toBeNull();
  });

  it('makes a card wait while a list is open, and "back" ends only the waiting card', () => {
    openFromReply(1, listReply('l1', ['r1', 'r2']));
    openFromReply(2, cardReply('c1'));
    expect(useCardStore.getState().waiting?.card.draft_id).toBe('c1');

    keepFirst();

    expect(closed()).toEqual([{ draft_id: 'c1', outcome: 'left' }]);
    expect(useListStore.getState().open?.listId).toBe('l1');
  });

  it('ends the first card on "leave it" and shows the waiting list', () => {
    openFromReply(1, cardReply('c1'));
    openFromReply(2, listReply('l1', ['r1']));

    leaveFirst();

    expect(closed()).toEqual([{ draft_id: 'c1', outcome: 'left' }]);
    expect(useCardStore.getState().open).toBeNull();
    expect(useListStore.getState().open?.listId).toBe('l1');
  });

  it('ends only the rows not saved of the first list on "leave it", and shows the waiting card', () => {
    openFromReply(1, listReply('l1', ['r1', 'r2']));
    useListStore.getState().markSaved('r1', { number: 4 } as never);
    openFromReply(2, cardReply('c1'));

    leaveFirst();

    expect(closed()).toEqual([{ draft_id: 'r2', outcome: 'left' }]);
    expect(useListStore.getState().open).toBeNull();
    expect(useCardStore.getState().open?.card.draft_id).toBe('c1');
  });

  it('lets a finished list give way to a card without asking', () => {
    openFromReply(1, listReply('l1', ['r1']));
    useListStore.getState().markSaved('r1', { number: 4 } as never);

    openFromReply(2, cardReply('c1'));

    expect(useCardStore.getState().open?.card.draft_id).toBe('c1');
    expect(useCardStore.getState().waiting).toBeNull();
  });

  it('ends everything with the conversation', () => {
    openFromReply(1, listReply('l1', ['r1', 'r2']));
    openFromReply(2, cardReply('c1'));

    leaveAllDrafts('expired');

    expect(closed()).toEqual([
      { draft_id: 'c1', outcome: 'expired' },
      { draft_id: 'r1', outcome: 'expired' },
      { draft_id: 'r2', outcome: 'expired' },
    ]);
    expect(useListStore.getState().open).toBeNull();
    expect(useCardStore.getState().waiting).toBeNull();
  });
});
