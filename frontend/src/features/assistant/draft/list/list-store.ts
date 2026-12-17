// What the open list card keeps (plan 113 Section 5.3, PRD FR-7.101, Code Standards F39): the rows as the backend sent
// them, with each box the Owner typed in marked `source: 'card'`, what each row's own form says about itself, and the
// rows saved so far. It lives above the screens, so a language switch or a screen change loses nothing.

import { create } from 'zustand';
import type { DraftCard } from '../../../../bindings/DraftCard';
import type { DraftList } from '../../../../bindings/DraftList';
import type { DraftListRow } from '../../../../bindings/DraftListRow';
import type { DraftListTotals } from '../../../../bindings/DraftListTotals';
import { isConfirmed, mergedCard, signatureOf, withField, yesAfterCheck } from '../card-fields';
import { isStop } from '../model';
import { forgetTyped, type Answered } from '../typed';
import type { DraftFormState, DraftSaved } from '../forms/types';

export interface ListRowView {
  /** The row as it is now: the backend's, with the Owner's typing in its card. */
  row: DraftListRow;
  /** The row's card exactly as the backend sent it last. */
  backend: DraftCard;
  /** What the row's form says: ready, the need of a yes, a save on its way. Null before it has spoken. */
  form: DraftFormState | null;
  saved: DraftSaved | null;
  /** The signature of the row he said "ہاں، پھر بھی" to, or null (plan 114 Section 5.4). */
  yes: string | null;
}

export interface OpenList {
  entryId: number;
  listId: string;
  rows: ListRowView[];
  totals: DraftListTotals;
  unread: string[];
  tooMany: boolean;
  /** The number of the row at which a save was refused: its line then shows why. */
  stoppedAt: number | null;
  /** By draft id: what came back for a row's last answer besides the list (words, or a refusal). */
  said: Readonly<Record<string, Answered>>;
  ended: 'expired' | null;
  /** When the Owner last touched it: it ends after 30 minutes untouched, as the single card does. */
  touchedAt: number;
}

/** A list that came while another card or list was open: it waits for "leave the first one?". */
export interface WaitingList {
  entryId: number;
  list: DraftList;
}

interface ListStore {
  open: OpenList | null;
  waiting: WaitingList | null;
  /** A list came while another card or list is open: it waits for the Owner's answer. */
  wait: (entryId: number, list: DraftList) => void;
  dropWaiting: () => void;
  /** A new list, or the same list again after a correction in the chat. */
  show: (entryId: number, list: DraftList, now: number) => void;
  /** The backend sent the list again: `reply` after an answer or correction, `sync` after typing or a save. */
  update: (list: DraftList, now: number, mode: 'reply' | 'sync') => void;
  setField: (draftId: string, key: string, text: string, now: number) => void;
  setForm: (draftId: string, form: DraftFormState) => void;
  markSaved: (draftId: string, saved: DraftSaved) => void;
  /** The Owner said "ہاں، پھر بھی" to the warnings of this row as it is now. */
  confirm: (draftId: string) => void;
  /** The row is gone from the screen (removed by the Owner). */
  drop: (draftId: string) => void;
  stop: (number: number | null) => void;
  say: (draftId: string, answered: Answered) => void;
  expire: () => void;
  close: () => void;
}

const fresh = (row: DraftListRow): ListRowView => ({
  row,
  backend: row.card,
  form: null,
  saved: null,
  yes: null,
});

/** The rows of a reply over the rows on screen. A row saved here stays, whether or not the reply still has it. */
function mergedRows(
  now: readonly ListRowView[],
  list: DraftList,
  mode: 'reply' | 'sync',
): ListRowView[] {
  const next = list.rows.map((row) => {
    const before = now.find((view) => view.row.card.draft_id === row.card.draft_id);
    if (before === undefined) return fresh(row);
    const card = mergedCard(before.row.card, before.backend, row.card, mode);
    return {
      ...before,
      row: { ...row, card },
      backend: row.card,
      yes: yesAfterCheck({ card: before.row.card, form: before.form, yes: before.yes }, card),
    };
  });
  const sent = new Set(next.map((view) => view.row.card.draft_id));
  const kept = now.filter((view) => view.saved !== null && !sent.has(view.row.card.draft_id));
  return [...next, ...kept].sort((a, b) => a.row.number - b.row.number);
}

export const useListStore = create<ListStore>((set, get) => {
  const change = (draftId: string, how: (view: ListRowView) => ListRowView) => {
    const { open } = get();
    if (open === null) return;
    set({
      open: {
        ...open,
        rows: open.rows.map((view) => (view.row.card.draft_id === draftId ? how(view) : view)),
      },
    });
  };
  return {
    open: null,
    waiting: null,
    wait: (entryId, list) => {
      set({ waiting: { entryId, list } });
    },
    dropWaiting: () => {
      set({ waiting: null });
    },
    show: (entryId, list, now) => {
      const { open } = get();
      if (open?.listId === list.list_id && open.ended === null) {
        get().update(list, now, 'reply');
        return;
      }
      set({
        waiting: null,
        open: {
          entryId,
          listId: list.list_id,
          rows: list.rows.map(fresh),
          totals: list.totals,
          unread: list.unread,
          tooMany: list.too_many,
          stoppedAt: null,
          said: {},
          ended: null,
          touchedAt: now,
        },
      });
    },
    update: (list, now, mode) => {
      const { open } = get();
      if (open?.listId !== list.list_id) return;
      set({
        open: {
          ...open,
          rows: mergedRows(open.rows, list, mode),
          totals: list.totals,
          unread: list.unread,
          tooMany: list.too_many,
          touchedAt: mode === 'reply' ? now : open.touchedAt,
        },
      });
    },
    setField: (draftId, key, text, now) => {
      change(draftId, (view) => ({
        ...view,
        row: { ...view.row, card: withField(view.row.card, key, text) },
      }));
      const { open } = get();
      if (open !== null) set({ open: { ...open, touchedAt: now } });
    },
    setForm: (draftId, form) => {
      const was = get().open?.rows.find((view) => view.row.card.draft_id === draftId)?.form;
      // The same report again changes nothing: a form that reports on every render must not loop the card.
      if (JSON.stringify(was) === JSON.stringify(form)) return;
      change(draftId, (view) => ({ ...view, form }));
    },
    markSaved: (draftId, saved) => {
      change(draftId, (view) => ({ ...view, saved }));
    },
    confirm: (draftId) => {
      change(draftId, (view) => ({ ...view, yes: signatureOf(view.row.card) }));
    },
    drop: (draftId) => {
      const { open } = get();
      if (open === null) return;
      set({
        open: { ...open, rows: open.rows.filter((view) => view.row.card.draft_id !== draftId) },
      });
    },
    stop: (number) => {
      const { open } = get();
      if (open !== null) set({ open: { ...open, stoppedAt: number } });
    },
    say: (draftId, answered) => {
      const { open } = get();
      if (open !== null) set({ open: { ...open, said: { ...open.said, [draftId]: answered } } });
    },
    expire: () => {
      const { open } = get();
      if (open !== null) set({ open: { ...open, ended: 'expired' } });
    },
    close: () => {
      // What he typed in a row goes with the list.
      const gone = get().open;
      for (const view of gone?.rows ?? []) forgetTyped(view.row.card.draft_id);
      if (gone !== null) forgetTyped(gone.listId);
      set({ open: null });
    },
  };
});

/** How a row stands. `waiting`: the Owner must answer. `check`: he must look before it saves. */
export type RowStanding = 'saved' | 'waiting' | 'check' | 'ready' | 'reading';

/**
 * A complete row with a warning, to which he has not yet said "ہاں، پھر بھی" (PRD FR-7.99): "save all" passes over it
 * until he does.
 */
export function waitsForYes(view: ListRowView): boolean {
  if (view.saved !== null || view.row.state !== 'ready' || view.form === null) return false;
  const warned =
    view.form.needsConfirm || (view.row.card.warnings ?? []).some((w) => !isStop(w.code));
  return warned && !isConfirmed(view.yes, view.row.card);
}

export function standingOf(view: ListRowView): RowStanding {
  if (view.saved !== null || view.row.state === 'saved') return 'saved';
  if (view.row.state !== 'ready') return 'waiting';
  if (view.form === null) return 'reading';
  return !view.form.ready || waitsForYes(view) ? 'check' : 'ready';
}
