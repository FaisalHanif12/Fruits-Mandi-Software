// What the open entry card keeps (plan 113, PRD FR-7.94 to FR-7.102, Code Standards F39): the card as the
// backend sent it, with each box the Owner typed in marked `source: 'card'`, and how far it has got. It lives
// here, above the screens and above any grid, so a language switch, a screen change or closing the panel
// loses nothing. Only one card is open at a time (plan 113 Section 6). It is forgotten when the app locks,
// the Owner signs out, he starts a new question, or the card ends.
//
// The small forms (`forms/`) are controlled by `card.fields`: the text of every box is there, and a typed
// box changes it through `setField`. Money is text everywhere in this file: the text the Owner typed or the
// text the backend sent. Nothing is added up or rounded here (CLAUDE.md rule 1).

import { create } from 'zustand';
import type { DraftCard } from '../../../bindings/DraftCard';
import type { DraftField } from '../../../bindings/DraftField';
import type { DraftFormState, DraftSaved } from './forms/types';

/** How far the card has got: boxes open, saved, or ended without a save. */
export type CardStage = 'open' | 'saved' | 'ended';

/** Why a card ended without a save (plan 113 S13 and S14). */
export type CardEnd = 'left' | 'expired';

export interface OpenCard {
  /** The conversation entry whose reply opened the card; its chat line is the one above the card. */
  entryId: number;
  /** The card as the backend sent it last, with the Owner's typing in its fields (source `card`). */
  card: DraftCard;
  stage: CardStage;
  ended: CardEnd | null;
  /** What the form says about itself now: ready, warnings, the need of a yes, a save on its way. */
  form: DraftFormState | null;
  /** The saved entry, once saved: its number or code, the balance and the cash after, from the backend. */
  saved: DraftSaved | null;
  /** When the Owner last touched it, in milliseconds: a card ends after 30 minutes untouched (S14). */
  touchedAt: number;
}

/** A new write request that came while another card was open: it waits for "leave the first one?". */
export interface WaitingCard {
  entryId: number;
  card: DraftCard;
}

interface CardStore {
  open: OpenCard | null;
  waiting: WaitingCard | null;
  /**
   * Opens a card from a reply. `now` is the clock, for the 30 minutes. While another card is still open (not
   * saved, not ended) the new one waits and the Owner is asked first.
   */
  openCard: (entryId: number, card: DraftCard, now: number) => void;
  /** The Owner chose to leave the first card: the waiting one opens in its place. Returns the card left. */
  swapToWaiting: (now: number) => OpenCard | null;
  /** The Owner chose to keep the first card: the waiting one is dropped. */
  dropWaiting: () => void;
  /** The backend sent the card again (an answer, a correction): what the Owner typed stays. */
  updateCard: (card: DraftCard, now: number) => void;
  /** The Owner typed or picked in a box. */
  setField: (key: string, text: string, now: number) => void;
  /** The form reported its state. */
  setForm: (form: DraftFormState) => void;
  markSaved: (saved: DraftSaved) => void;
  /** The card ends without a save; it stays on screen with its words until the Owner closes it. */
  end: (reason: CardEnd) => void;
  /** The card is taken away. */
  close: () => void;
}

function fresh(entryId: number, card: DraftCard, now: number): OpenCard {
  return { entryId, card, stage: 'open', ended: null, form: null, saved: null, touchedAt: now };
}

/** The card with one field's text changed and marked as typed on the card. A field the card lacks is added. */
function withField(card: DraftCard, key: string, text: string): DraftCard {
  const typed: DraftField = {
    key,
    text,
    source: 'card',
    required: card.fields.find((field) => field.key === key)?.required ?? false,
  };
  const known = card.fields.some((field) => field.key === key);
  return {
    ...card,
    fields: known
      ? card.fields.map((field) => (field.key === key ? typed : field))
      : [...card.fields, typed],
  };
}

export const useCardStore = create<CardStore>((set, get) => ({
  open: null,
  waiting: null,
  openCard: (entryId, card, now) => {
    const { open } = get();
    if (open?.stage === 'open' && open.card.draft_id !== card.draft_id) {
      set({ waiting: { entryId, card } });
      return;
    }
    set({ open: fresh(entryId, card, now), waiting: null });
  },
  swapToWaiting: (now) => {
    const { open, waiting } = get();
    if (waiting === null) return null;
    set({ open: fresh(waiting.entryId, waiting.card, now), waiting: null });
    return open;
  },
  dropWaiting: () => {
    set({ waiting: null });
  },
  updateCard: (card, now) => {
    const { open } = get();
    if (open?.card.draft_id !== card.draft_id) return;
    // A box the Owner typed (source `card`) keeps his text; every other box takes the backend's.
    const typed = open.card.fields.filter((field) => field.source === 'card');
    const merged = typed.reduce((next, field) => withField(next, field.key, field.text), card);
    set({ open: { ...open, card: merged, touchedAt: now } });
  },
  setField: (key, text, now) => {
    const { open } = get();
    if (open?.stage !== 'open') return;
    set({ open: { ...open, card: withField(open.card, key, text), touchedAt: now } });
  },
  setForm: (form) => {
    const { open } = get();
    if (open === null) return;
    // The same report again changes nothing: a form that reports on every render must not loop the card.
    const was = open.form;
    if (
      was !== null &&
      was.ready === form.ready &&
      was.needsConfirm === form.needsConfirm &&
      was.saving === form.saving &&
      was.warnings.join() === form.warnings.join()
    ) {
      return;
    }
    set({ open: { ...open, form } });
  },
  markSaved: (saved) => {
    const { open } = get();
    if (open === null) return;
    set({ open: { ...open, stage: 'saved', saved } });
  },
  end: (reason) => {
    const { open } = get();
    if (open === null || open.stage === 'saved') return;
    set({ open: { ...open, stage: 'ended', ended: reason } });
  },
  close: () => {
    set({ open: null, waiting: null });
  },
}));
