// What opens, waits or goes when a reply brings an entry card or a list card (plan 113 Section 6, PRD FR-7.94,
// FR-7.101): one card or list is open at a time. A second one waits and the Owner is asked "leave the first one?".
// "Back" keeps the first and closes the WAITING draft on the backend; "Leave it" closes the FIRST and shows the waiting
// one. The backend closes nothing by itself, so each answer tells it which draft is over (finding 12).

import { useCardStore } from './card-store';
import type { AskReply } from '../../../bindings/AskReply';
import type { DraftCard } from '../../../bindings/DraftCard';
import type { DraftList } from '../../../bindings/DraftList';
import { isPicking } from './edit/model';
import { closeOnBackend, leaveOpenCard } from './hooks';
import { useListStore, type OpenList } from './list/list-store';

/** A list with something the Owner could still lose: rows not saved, and not ended. */
function listIsLive(): boolean {
  const { open } = useListStore.getState();
  return open !== null && open.ended === null && open.rows.some((view) => view.saved === null);
}

/**
 * A row asked "new, or change the saved one?" and he chose to change it (plan 114 E6): the row leaves the list and the
 * saved entry comes as a card of its own. It waits while the list still has lines to save; with none left it takes the
 * list's place.
 */
export function openCardFromList(entryId: number, card: DraftCard): void {
  const cards = useCardStore.getState();
  if (listIsLive()) {
    cards.wait(entryId, card);
    return;
  }
  useListStore.getState().close();
  cards.openCard(entryId, card, Date.now());
}

/** True while the first card or list still has something that is not saved (reactive, for the waiting notice). */
export function useFirstUnsaved(): boolean {
  const list = useListStore(
    (state) =>
      state.open !== null &&
      state.open.ended === null &&
      state.open.rows.some((view) => view.saved === null),
  );
  const card = useCardStore((state) => state.open?.stage === 'open' && !isPicking(state.open.card));
  return list || card;
}

/** A card with boxes the Owner may have filled. A "which one?" card holds nothing of his. */
function cardIsLive(): boolean {
  const { open } = useCardStore.getState();
  return open?.stage === 'open' && !isPicking(open.card);
}

/** Tells the backend that the rows not saved of a list are over. */
function closeRows(
  rows: readonly { row: { card: { draft_id: string } }; saved?: unknown }[],
  outcome: 'left' | 'expired',
): void {
  for (const view of rows) {
    if (view.saved == null) closeOnBackend(view.row.card.draft_id, outcome);
  }
}

function closeWaitingList(list: DraftList): void {
  for (const row of list.rows) closeOnBackend(row.card.draft_id, 'left');
}

/** A reply of the outcome `draft` brought a card or a list. */
export function openFromReply(entryId: number, reply: AskReply): void {
  const now = Date.now();
  const cards = useCardStore.getState();
  const lists = useListStore.getState();
  if (reply.list !== undefined) {
    const { list } = reply;
    // The same list again (a correction in the chat): it changes in place.
    if (lists.open?.listId === list.list_id && lists.open.ended === null) {
      lists.show(entryId, list, now);
    } else if (cardIsLive() || listIsLive()) {
      cards.dropWaiting();
      lists.wait(entryId, list);
    } else {
      cards.close();
      lists.show(entryId, list, now);
    }
    return;
  }
  if (reply.draft === undefined) return;
  if (listIsLive()) {
    lists.dropWaiting();
    cards.wait(entryId, reply.draft);
    return;
  }
  // A list that is finished gives way to the card.
  lists.close();
  lists.dropWaiting();
  cards.openCard(entryId, reply.draft, now);
}

/** "واپس": the first card or list stays, and the WAITING draft is over. */
export function keepFirst(): void {
  const cards = useCardStore.getState();
  const lists = useListStore.getState();
  if (cards.waiting !== null) closeOnBackend(cards.waiting.card.draft_id, 'left');
  if (lists.waiting !== null) closeWaitingList(lists.waiting.list);
  cards.dropWaiting();
  lists.dropWaiting();
}

/** "چھوڑیں": the FIRST card or list is over, and the waiting one takes its place. */
export function leaveFirst(): void {
  const now = Date.now();
  const cards = useCardStore.getState();
  const lists = useListStore.getState();
  const waitingCard = cards.waiting;
  const waitingList = lists.waiting;
  if (cards.open?.stage === 'open') closeOnBackend(cards.open.card.draft_id, 'left');
  if (lists.open !== null && lists.open.ended === null) closeRows(lists.open.rows, 'left');
  lists.close();
  if (waitingCard !== null) {
    cards.swapToWaiting(now);
  } else if (waitingList !== null) {
    cards.close();
    lists.show(waitingList.entryId, waitingList.list, now);
  }
}

/** The conversation ends, the app locks or the panel goes: every card and list is over (plan 113 S14). */
export function leaveAllDrafts(outcome: 'left' | 'expired'): void {
  const lists = useListStore.getState();
  const cardWaiting = useCardStore.getState().waiting;
  if (cardWaiting !== null) closeOnBackend(cardWaiting.card.draft_id, outcome);
  if (lists.waiting !== null) closeWaitingList(lists.waiting.list);
  if (lists.open !== null && lists.open.ended === null) closeRows(lists.open.rows, outcome);
  lists.close();
  lists.dropWaiting();
  leaveOpenCard(outcome);
}

/** A card or a list is open or waits: the window takes its form size (plan 113 Section 7.1). */
export function useDraftOpen(): boolean {
  const card = useCardStore((state) => state.open !== null || state.waiting !== null);
  const list = useListStore((state) => state.open !== null || state.waiting !== null);
  return card || list;
}

/** Something waits for "leave the first one?". */
export function useDraftWaiting(): boolean {
  const card = useCardStore((state) => state.waiting !== null);
  const list = useListStore((state) => state.waiting !== null);
  return card || list;
}

export type { OpenList };
