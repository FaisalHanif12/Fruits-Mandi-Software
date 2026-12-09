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
import { isPicking } from './edit/model';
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
  /** The card as it is now: the backend's, with the Owner's typing in its fields (source `card`). */
  card: DraftCard;
  /** The card exactly as the backend sent it last, so a reply can tell what the backend itself just changed. */
  backend: DraftCard;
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
  /**
   * The backend sent the card again. `reply`: an answer or a correction from the chat: what the backend just changed
   * wins (the Owner said "6000" after typing 5000), and a box it did not touch keeps what the Owner typed.
   * `sync`: only the backend's reading of what the Owner typed in the card (the warnings, the next question): his
   * typing always stays, because he may have typed on while the reply was on its way.
   */
  updateCard: (card: DraftCard, now: number, mode: 'reply' | 'sync') => void;
  /** The entry of a "which one?" card was picked: the backend's new card takes its place. */
  replaceCard: (card: DraftCard, now: number) => void;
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
  return {
    entryId,
    card,
    backend: card,
    stage: 'open',
    ended: null,
    form: null,
    saved: null,
    touchedAt: now,
  };
}

/** The text of one box of a card, or null when the card has no such box. */
function textIn(card: DraftCard, key: string): string | null {
  return card.fields.find((field) => field.key === key)?.text ?? null;
}

/**
 * The card after the backend sent it again. Every box the Owner typed (`source: 'card'`) keeps his text, unless the
 * reply is not a `sync` and the backend itself changed that box (its text now differs from the last backend card).
 */
function merged(open: OpenCard, reply: DraftCard, mode: 'reply' | 'sync'): DraftCard {
  const typed = open.card.fields.filter((field) => field.source === 'card');
  const changed = (key: string) => textIn(open.backend, key) !== textIn(reply, key);
  const keep = typed.filter(
    // A rule's value written with "%" also sets its method, so the method follows the backend when it changed it.
    (field) => !changed(field.key) || (mode === 'sync' && field.key !== 'method'),
  );
  return keep.reduce((next, field) => withField(next, field.key, field.text), reply);
}

/** The card with one field's text changed and marked as typed on the card. A field the card lacks is added. */
function withField(card: DraftCard, key: string, text: string): DraftCard {
  const before = card.fields.find((field) => field.key === key);
  // What else the field carries (the saved text of an edit card) stays with it.
  const typed: DraftField = {
    ...before,
    key,
    text,
    source: 'card',
    required: before?.required ?? false,
  };
  const known = before !== undefined;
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
    // A "which one?" card holds nothing of the Owner's, so the card it was about takes its place without a question.
    if (open?.stage === 'open' && isPicking(open.card)) {
      set({ open: fresh(entryId, card, now), waiting: null });
      return;
    }
    if (open?.stage === 'open' && open.card.draft_id !== card.draft_id) {
      set({ waiting: { entryId, card } });
      return;
    }
    // The same card again (the Owner corrected it in the chat): it changes in place, nothing he typed is lost.
    if (open?.stage === 'open') {
      set({
        open: { ...open, card: merged(open, card, 'reply'), backend: card, touchedAt: now },
        waiting: null,
      });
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
  updateCard: (card, now, mode) => {
    const { open } = get();
    if (open?.card.draft_id !== card.draft_id) return;
    // What the app read from a typed box is not the Owner touching the card: the 30 minutes do not restart.
    set({
      open: {
        ...open,
        card: merged(open, card, mode),
        backend: card,
        touchedAt: mode === 'reply' ? now : open.touchedAt,
      },
    });
  },
  replaceCard: (card, now) => {
    const { open } = get();
    if (open === null) return;
    set({ open: fresh(open.entryId, card, now), waiting: null });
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
