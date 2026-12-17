// What the entry card's shell does, as hooks (Code Standards F6): answer the card's question, leave the card,
// end it after 30 minutes, and save it with the form's own save (plan 113 Section 5 to 7, PRD FR-7.94 to
// FR-7.102). The card store (card-store.ts) keeps what comes back; the components only show it. The preview
// and the save themselves are the small forms' (`forms/`), which call the screens' own commands, so a card can
// never show one thing and save another (Code Standards B5).

import { useQueryClient } from '@tanstack/react-query';
import { useCallback, useEffect, useRef } from 'react';
import type { AskReply } from '../../../bindings/AskReply';
import type { DraftCloseOutcome } from '../../../bindings/DraftCloseOutcome';
import { uiErrorOf } from '../../../shared/api';
import { assistantDraftAnswer, assistantDraftClose } from '../api';
import { useAssistantStore } from '../store';
import { SYNCED_BOXES } from './card-fields';
import { useCardStore } from './card-store';
import { isPicking } from './edit/model';
import type { DraftSaveFn } from './forms/types';
import { inTurn, type Answered } from './typed';

/** A card ends after this long untouched (plan 113 S14, PRD FR-7.94): 30 minutes. */
export const DRAFT_IDLE_MS = 30 * 60 * 1000;

/** How often the card looks at the clock for its 30 minutes. */
const IDLE_CHECK_MS = 30 * 1000;

/** Tells the backend a card ended without a save. A failure to tell it changes nothing here. */
export function closeOnBackend(draftId: string, outcome: DraftCloseOutcome): void {
  void (async () => {
    try {
      await assistantDraftClose({ draft_id: draftId, outcome });
    } catch {
      // Not shown: the card is gone from the screen either way, and the backend ends a draft by itself.
    }
  })();
}

/** Ends the open card on the backend and takes it away. A failure to tell the backend changes nothing here. */
export function leaveOpenCard(outcome: DraftCloseOutcome): void {
  const { open } = useCardStore.getState();
  if (open?.stage === 'open') closeOnBackend(open.card.draft_id, outcome);
  useCardStore.getState().close();
}

/** A card left for 30 minutes ends itself and says so (plan 113 S14). */
export function useCardExpiry(): void {
  const hasOpen = useCardStore((state) => state.open?.stage === 'open');
  useEffect(() => {
    if (!hasOpen) return undefined;
    const timer = window.setInterval(() => {
      const { open, end } = useCardStore.getState();
      if (open?.stage !== 'open') return;
      if (Date.now() - open.touchedAt < DRAFT_IDLE_MS) return;
      closeOnBackend(open.card.draft_id, 'expired');
      end('expired');
    }, IDLE_CHECK_MS);
    return () => {
      window.clearInterval(timer);
    };
  }, [hasOpen]);
}

/** True when an answer's reply says something besides the card or the list, which then shows. */
export function saysMore(reply: AskReply): boolean {
  return reply.outcome !== 'draft' || reply.edit_refusal !== undefined;
}

/**
 * A reply to the card's question: the card as it is now goes into the store. A reply that is only the card (outcome
 * `draft`) comes back as null. Another outcome that still holds the card (a name that matches nothing: `not_found`
 * with the card, plan 113 X1) comes back as the reply, so its words show, and the card stays on screen. So does a
 * refused "change the saved one" (the entry is locked by now): the card goes on asking, with the reason under it.
 */
export function applyCardReply(reply: AskReply, asked: string): AskReply | null {
  const { open, updateCard, replaceCard } = useCardStore.getState();
  if (reply.draft !== undefined && open !== null) {
    // Picking one of "which one?" gives the real edit card, a new draft. So does "change the saved one" (plan 114 E6):
    // the backend ends the card that asked and answers with another one. A late answer about a card that is no longer
    // on the screen changes nothing.
    const another = open.card.draft_id === asked && reply.draft.draft_id !== asked;
    if (isPicking(open.card) || another) replaceCard(reply.draft, Date.now());
    else updateCard(reply.draft, Date.now(), 'reply');
    return saysMore(reply) ? reply : null;
  }
  return reply;
}

/** The codes after which the backend no longer knows the card: it is over, whatever the screen shows. */
const GONE_CODES = ['ERR_DRAFT_NOT_FOUND', 'ERR_DRAFT_NOT_OPEN'];

/** What the shell does with the card. */
export interface CardRunner {
  /** Answers the card's question: a typed answer or a button, one of the two. */
  answer: (key: string, answer: { text: string } | { choice: string }) => Promise<Answered>;
  /** The one press: the form's own save, with the Owner's yes when the form asked for one. */
  save: (save: DraftSaveFn | null, confirmed: boolean) => Promise<void>;
  /** "رہنے دیں": the card ends, nothing is saved. */
  leave: () => void;
}

export function useCardRunner(): CardRunner {
  const queryClient = useQueryClient();
  // One save at a time: a second press while one is on its way does nothing (NFR-REL-1).
  const saving = useRef(false);
  const answer = useCallback<CardRunner['answer']>((key, given) => {
    const asked = useCardStore.getState().open?.card.draft_id;
    if (asked === undefined) return Promise.resolve({ reply: null, error: null });
    // One after another: the backend reads one answer at a time.
    return inTurn(asked, async (): Promise<Answered> => {
      const { open } = useCardStore.getState();
      // The card has gone, or is saved: an answer about it changes nothing.
      if (open?.card.draft_id !== asked || open.stage !== 'open') {
        return { reply: null, error: null };
      }
      try {
        const reply = await assistantDraftAnswer({
          conversation_id: useAssistantStore.getState().conversationId ?? '',
          draft_id: asked,
          key,
          text: 'text' in given ? given.text : null,
          choice: 'choice' in given ? given.choice : null,
        });
        return { reply: applyCardReply(reply, asked), error: null };
      } catch (failure: unknown) {
        const error = uiErrorOf(failure);
        // The backend no longer knows the card (the app restarted, or it ended long ago): the card says so (S14).
        if (error.errors.some((item) => GONE_CODES.includes(item.code))) {
          if (useCardStore.getState().open?.card.draft_id === asked) {
            useCardStore.getState().end('expired');
          }
          return { reply: null, error: null };
        }
        // Anything else changed nothing: the Owner reads why, and can answer again or type into the card.
        return { reply: null, error };
      }
    });
  }, []);
  const save = useCallback<CardRunner['save']>(
    async (saveFn, confirmed) => {
      const { open } = useCardStore.getState();
      if (saveFn === null || saving.current || open?.stage !== 'open') return;
      saving.current = true;
      try {
        const saved = await saveFn({ confirmed });
        useCardStore.getState().markSaved(saved);
        // Every screen and total that read the books reads them again (PRD 6.2).
        void queryClient.invalidateQueries();
      } catch (failure: unknown) {
        // Nothing was saved. The form has shown the problem under its box, and the card stays as it was (S12).
        void uiErrorOf(failure);
      } finally {
        saving.current = false;
      }
    },
    [queryClient],
  );
  const leave = useCallback(() => {
    leaveOpenCard('left');
  }, []);
  return { answer, save, leave };
}

/** How long the card waits after the last key before it tells the backend (plan 113 Section 9, FR-7.99). */
export const CARD_SYNC_MS = 500;

/**
 * The warnings of the card (a وصولی above what he owes, an amount far above the usual, the same entry today, a
 * date that is not today ...) are the backend's reading of the card (plan 113 Section 9). So what the Owner types in
 * a box that they depend on is told to the backend, the same way an answer is, a moment after he stops typing. The
 * reply only brings the new warnings and the next question: his own typing is never replaced (`sync`). A refusal
 * (a box the app cannot read yet) is not shown: the form's own preview says what is wrong with the box.
 */
export function useCardSync(): void {
  const wanted = useCardStore((state) => {
    const { open } = state;
    if (open?.stage !== 'open') return '';
    const boxes = open.card.fields
      .filter((field) => field.source === 'card' && SYNCED_BOXES[field.key] !== undefined)
      .filter((field) => field.text.trim() !== '')
      .map((field) => ({ key: field.key, text: field.text.trim() }));
    return boxes.length === 0 ? '' : JSON.stringify({ id: open.card.draft_id, boxes });
  });
  // What the backend was last told, by draft and box, so the same text is not sent twice.
  const told = useRef(new Map<string, string>());
  useEffect(() => {
    if (wanted === '') return undefined;
    const { id, boxes } = JSON.parse(wanted) as {
      id: string;
      boxes: { key: string; text: string }[];
    };
    const timer = window.setTimeout(() => {
      void (async () => {
        for (const box of boxes) {
          const mark = `${id}:${box.key}`;
          if (told.current.get(mark) === box.text) continue;
          told.current.set(mark, box.text);
          const how = SYNCED_BOXES[box.key];
          try {
            const reply = await inTurn(id, () =>
              assistantDraftAnswer({
                conversation_id: useAssistantStore.getState().conversationId ?? '',
                draft_id: id,
                key: box.key,
                text: how === 'text' ? box.text : null,
                choice: how === 'choice' ? box.text : null,
              }),
            );
            if (reply.draft !== undefined) {
              useCardStore.getState().updateCard(reply.draft, Date.now(), 'sync');
            }
          } catch {
            // Not shown: see above.
          }
        }
      })();
    }, CARD_SYNC_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [wanted]);
}
