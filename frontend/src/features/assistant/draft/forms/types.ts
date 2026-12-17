// What the card shell and the small forms agree on (plan 113 T3). The shell (the card, its buttons, F10, the
// saved line) owns the draft in its store, so a language switch loses nothing (Code Standards F39). A form
// shows the boxes of one action from `card.fields`, asks the screen's own preview command what the entry would
// do, and saves through the screen's own save command with the origin `assistant` (PRD FR-7.94, FR-7.97).
// Money is always text the Owner typed or the app read from his words; a form never works out an amount.

import type { AnswerName } from '../../../../bindings/AnswerName';
import type { Balance } from '../../../../bindings/Balance';
import type { DraftAction } from '../../../../bindings/DraftAction';
import type { DraftCard } from '../../../../bindings/DraftCard';
import type { Paisa } from '../../../../shared/format/money';

/** What a form tells the shell about the card now. */
export interface DraftFormState {
  /** Every compulsory box is filled and valid, and the last preview had no error. */
  ready: boolean;
  /** The codes of the amber warnings the backend's preview gave (X3, X12 ...). The words are drawn by the form. */
  warnings: string[];
  /** The save needs the Owner's yes: a warning, or cash in hand going below zero (PRD FR-6.7). */
  needsConfirm: boolean;
  /** Every yes it needs is about the size of the amount, so the amount check's yes gives it (plan 114 17.6). */
  onlyAboutAmount?: boolean;
  /** A save is on its way: nothing else can be pressed. */
  saving: boolean;
  /** The backend is still reading what is on the card: a press of Save waits for it (plan 114 Section 20). */
  reading?: boolean;
  /** The signature of the card this was worked out from (`signatureOf`), so an older report is not taken. */
  of?: string;
  /** The Fluent id of what only the form knows is missing (the proof of an edit), for the line under Save. */
  needs?: string;
}

/** What a saved entry says, for the card's saved line. Every figure is the backend's. */
export interface DraftSaved {
  /** The saved row (its id in its own table). */
  entityId: number | null;
  /** The number in its own series (a voucher). Null for an account. */
  number: number | null;
  /** The code of a new account. Null for a voucher. */
  code: string | null;
  /** The names of a new account, from the save's answer, for the chat line "a new account was made". Absent for a voucher. */
  named?: AnswerName;
  action: DraftAction;
  /** The party's balance after the entry, when the save says it. */
  balanceAfter: Balance | null;
  /** Cash in hand after the entry, when the save says it. */
  cashAfter: Paisa | null;
  /** A change of a saved entry, not a new one (plan 113 D4). */
  edited?: boolean;
}

/**
 * Saves the card. `confirmed` is the Owner's yes to the warnings and to the cash question. It rejects with the
 * backend's `CommandError` when the save is refused: the form has then shown the problem under its box (or in its
 * own line), and the card stays open with everything filled.
 */
export type DraftSaveFn = (options: { confirmed: boolean }) => Promise<DraftSaved>;

/** The props of every form. The form is controlled: the text of every box is in `card.fields`. */
export interface DraftFormProps {
  /** The card as it is now. The form reads it and never changes it. */
  card: DraftCard;
  /** The Owner typed or picked in a box. The shell sets that field's text, with the source `card`, and draws the form again. */
  onChange: (key: string, text: string) => void;
  /** Called after every change of the state. */
  onState: (state: DraftFormState) => void;
  /** The form registers its save on mount (and null on unmount). The shell calls it from its button and F10. */
  registerSave: (save: DraftSaveFn | null) => void;
  /** The first missing box: the form puts the cursor there when it opens. */
  autoFocusKey?: string | null | undefined;
}

/**
 * A save that the Owner stopped himself, with nothing refused and nothing saved: he went back to fix a spelling
 * (PRD FR-7.66). The shell keeps the card open and shows nothing.
 */
export class DraftNotSaved extends Error {
  constructor() {
    super('The Owner went back to change the card.');
    this.name = 'DraftNotSaved';
  }
}
