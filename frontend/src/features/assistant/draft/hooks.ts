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
import { useCardStore } from './card-store';
import type { DraftSaveFn } from './forms/types';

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

/**
 * A reply to the card's question: the card as it is now goes into the store (and null comes back), or it is
 * another outcome (a refusal, "not found") that the card shows as words, and the reply comes back.
 */
export function applyCardReply(reply: AskReply): AskReply | null {
  const { open, updateCard } = useCardStore.getState();
  if (reply.draft !== undefined && open !== null) {
    updateCard(reply.draft, Date.now());
    return null;
  }
  return reply;
}

/** What the shell does with the card. */
export interface CardRunner {
  /** Answers the card's question: a typed answer or a button, one of the two. */
  answer: (key: string, answer: { text: string } | { choice: string }) => Promise<AskReply | null>;
  /** The one press: the form's own save, with the Owner's yes when the form asked for one. */
  save: (save: DraftSaveFn | null, confirmed: boolean) => Promise<void>;
  /** "رہنے دیں": the card ends, nothing is saved. */
  leave: () => void;
}

export function useCardRunner(): CardRunner {
  const queryClient = useQueryClient();
  // One save at a time: a second press while one is on its way does nothing (NFR-REL-1).
  const saving = useRef(false);
  const answer = useCallback<CardRunner['answer']>(async (key, given) => {
    const { open } = useCardStore.getState();
    if (open === null) return null;
    try {
      const reply = await assistantDraftAnswer({
        conversation_id: useAssistantStore.getState().conversationId ?? '',
        draft_id: open.card.draft_id,
        key,
        text: 'text' in given ? given.text : null,
        choice: 'choice' in given ? given.choice : null,
      });
      return applyCardReply(reply);
    } catch {
      // The Owner can answer again or type into the card; nothing was changed.
      return null;
    }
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
