// What the list card does (plan 113 Section 5.3, PRD FR-7.101): answer a row's question, save a row or all ready rows
// one after another with each row's own form (the screen's own preview and save), remove a row, and leave the list.
// A refused row stops "save all"; the rows after it stay as they are.

import { useQueryClient } from '@tanstack/react-query';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { AskReply } from '../../../../bindings/AskReply';
import { uiErrorOf } from '../../../../shared/api';
import { assistantDraftAnswer, assistantDraftClose } from '../../api';
import { useAssistantStore } from '../../store';
import { SYNCED_BOXES } from '../card-fields';
import type { DraftSaveFn } from '../forms/types';
import { CARD_SYNC_MS, closeOnBackend, DRAFT_IDLE_MS, saysMore } from '../hooks';
import { openCardFromList } from '../open-draft';
import { inTurn, unread, useTypedStore, type Answered } from '../typed';
import { assistantListRefresh } from './api';
import { standingOf, useListStore, type ListRowView } from './list-store';

const conversation = () => useAssistantStore.getState().conversationId ?? '';

const rowOf = (draftId: string): ListRowView | undefined =>
  useListStore.getState().open?.rows.find((view) => view.row.card.draft_id === draftId);

/** Lets the rows draw and report again before the next one is judged. */
const settle = () => new Promise<void>((done) => window.setTimeout(done, 0));

/** The list again, with its new totals. A failure keeps what is on screen: every save is checked again anyway. */
async function readList(): Promise<void> {
  const { open, update } = useListStore.getState();
  if (open === null) return;
  try {
    const reply = await assistantListRefresh({
      conversation_id: conversation(),
      list_id: open.listId,
    });
    if (reply.list !== undefined) update(reply.list, Date.now(), 'sync');
  } catch {
    // See above.
  }
}

export interface ListRunner {
  /** A row's form gives its save here, and null when it goes. */
  register: (draftId: string, save: DraftSaveFn | null) => void;
  saveAll: () => Promise<void>;
  answer: (
    draftId: string,
    key: string,
    given: { text: string } | { choice: string },
  ) => Promise<Answered>;
  remove: (draftId: string) => Promise<void>;
  /** "رہنے دیں": the rows not saved end; saved rows stay saved. */
  leave: () => void;
  /** A save or a removal is on its way. */
  busy: boolean;
}

export function useListRunner(): ListRunner {
  const queryClient = useQueryClient();
  const saves = useRef(new Map<string, DraftSaveFn>());
  // One thing at a time: a second press while one is on its way does nothing (NFR-REL-1).
  const running = useRef(false);
  const [busy, setBusy] = useState(false);

  const oneAtATime = useCallback(async (work: () => Promise<void>) => {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    try {
      await work();
    } finally {
      running.current = false;
      setBusy(false);
    }
  }, []);

  /** One row's own save. False when it was refused: its form then shows why. */
  const saveOne = useCallback(
    async (draftId: string, confirmed: boolean): Promise<boolean> => {
      const save = saves.current.get(draftId);
      if (save === undefined) return false;
      try {
        useListStore.getState().markSaved(draftId, await save({ confirmed }));
      } catch (failure: unknown) {
        void uiErrorOf(failure);
        return false;
      }
      await readList();
      // Every screen reads the books again, and so do the previews of the rows still open (PRD 6.2).
      await queryClient.invalidateQueries();
      await settle();
      return true;
    },
    [queryClient],
  );

  const actions = useMemo(
    () => ({
      register: (draftId: string, save: DraftSaveFn | null) => {
        if (save === null) saves.current.delete(draftId);
        else saves.current.set(draftId, save);
      },
      saveAll: () =>
        oneAtATime(async () => {
          const { open, stop } = useListStore.getState();
          if (open === null) return;
          stop(null);
          for (const draftId of open.rows.map((view) => view.row.card.draft_id)) {
            // Judged again each time: an earlier row's save can give a later one a warning.
            const view = rowOf(draftId);
            if (view === undefined || standingOf(view) !== 'ready') continue;
            // A box of the row shows something the app has not read: that row is not saved (rule 5).
            if (unread(view.row.card, useTypedStore.getState())) continue;
            if (!(await saveOne(draftId, view.form?.needsConfirm === true))) {
              useListStore.getState().stop(view.row.number);
              return;
            }
          }
        }),
      remove: (draftId: string) =>
        oneAtATime(async () => {
          try {
            await assistantDraftClose({ draft_id: draftId, outcome: 'left' });
          } catch {
            // The row is gone from the screen either way, and the backend ends a draft by itself.
          }
          useListStore.getState().drop(draftId);
          await readList();
        }),
    }),
    [oneAtATime, saveOne],
  );

  const answer = useCallback<ListRunner['answer']>((draftId, key, given) => {
    const send = async (): Promise<Answered> => {
      try {
        const reply: AskReply = await assistantDraftAnswer({
          conversation_id: conversation(),
          draft_id: draftId,
          key,
          text: 'text' in given ? given.text : null,
          choice: 'choice' in given ? given.choice : null,
        });
        if (reply.list === undefined) return { reply, error: null };
        const entryId = useListStore.getState().open?.entryId;
        useListStore.getState().update(reply.list, Date.now(), 'reply');
        // The row that asked is gone and its saved entry comes with the list (plan 114 E6): the edit card opens or
        // waits.
        if (reply.draft !== undefined && entryId !== undefined) {
          openCardFromList(entryId, reply.draft);
        }
        return { reply: saysMore(reply) ? reply : null, error: null };
      } catch (failure: unknown) {
        return { reply: null, error: uiErrorOf(failure) };
      }
    };
    // The rows of one list answer one after another, as the backend reads them.
    const listId = useListStore.getState().open?.listId ?? draftId;
    return inTurn(listId, async () => {
      const answered = await send();
      useListStore.getState().say(draftId, answered);
      return answered;
    });
  }, []);

  const leave = useCallback(() => {
    const { open, close } = useListStore.getState();
    if (open?.ended === null) {
      for (const view of open.rows) {
        if (view.saved === null) closeOnBackend(view.row.card.draft_id, 'left');
      }
    }
    close();
  }, []);

  return { ...actions, answer, leave, busy };
}

/** A list left for 30 minutes ends itself and says so, as the single card does (plan 113 S14). */
export function useListExpiry(): void {
  const waiting = useListStore((state) => state.open !== null && state.open.ended === null);
  useEffect(() => {
    if (!waiting) return undefined;
    const timer = window.setInterval(() => {
      const { open, expire } = useListStore.getState();
      if (open?.ended !== null) return;
      if (Date.now() - open.touchedAt < DRAFT_IDLE_MS) return;
      for (const view of open.rows) {
        if (view.saved === null) closeOnBackend(view.row.card.draft_id, 'expired');
      }
      expire();
    }, 30_000);
    return () => {
      window.clearInterval(timer);
    };
  }, [waiting]);
}

/** What the Owner types in a row's boxes is told to the backend a moment later, so its warnings and totals follow. */
export function useListSync(): void {
  const wanted = useListStore((state) => {
    const boxes = (state.open?.rows ?? [])
      .filter((view) => view.saved === null)
      .flatMap((view) =>
        view.row.card.fields
          .filter((field) => field.source === 'card' && SYNCED_BOXES[field.key] !== undefined)
          .filter((field) => field.text.trim() !== '')
          .map((field) => ({
            id: view.row.card.draft_id,
            key: field.key,
            text: field.text.trim(),
          })),
      );
    return boxes.length === 0 ? '' : JSON.stringify(boxes);
  });
  const told = useRef(new Map<string, string>());
  useEffect(() => {
    if (wanted === '') return undefined;
    const boxes = JSON.parse(wanted) as { id: string; key: string; text: string }[];
    const timer = window.setTimeout(() => {
      void (async () => {
        for (const box of boxes) {
          const mark = `${box.id}:${box.key}`;
          if (told.current.get(mark) === box.text) continue;
          told.current.set(mark, box.text);
          const how = SYNCED_BOXES[box.key];
          try {
            const listId = useListStore.getState().open?.listId ?? box.id;
            const reply: AskReply = await inTurn(listId, () =>
              assistantDraftAnswer({
                conversation_id: conversation(),
                draft_id: box.id,
                key: box.key,
                text: how === 'text' ? box.text : null,
                choice: how === 'choice' ? box.text : null,
              }),
            );
            if (reply.list !== undefined) {
              useListStore.getState().update(reply.list, Date.now(), 'sync');
            }
          } catch {
            // Not shown: the row's own preview says what is wrong with a box.
          }
        }
      })();
    }, CARD_SYNC_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [wanted]);
}
