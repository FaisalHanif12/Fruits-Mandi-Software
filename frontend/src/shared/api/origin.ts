// Who is saving (plan 113 Section 17, PRD FR-7.94): an entry the Owner made on its own screen, or an entry
// the question panel prepared and the Owner saved with one press on its card. The backend takes it as an
// optional argument beside `input`: `invoke(command, { input, origin })`. A screen leaves it out. It is
// only an audit mark and a guard (a draft saves once, a cancel is refused); it never changes a number.

import type { Origin } from '../../bindings/Origin';

export type { Origin };

/** The origin of an entry saved from a card of the question panel. */
export function assistantOrigin(draftId: string): Origin {
  return { kind: 'assistant', draft_id: draftId };
}

/**
 * The argument to put beside `input`: nothing for the screen's own save (so every screen call and every
 * test stays exactly as it was), `{ origin }` for the card's.
 */
export function originArg(origin: Origin | undefined): { origin?: Origin } {
  return origin === undefined || origin.kind === 'screen' ? {} : { origin };
}
