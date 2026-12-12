// Where the panel draws what the assistant prepared: one entry card or list card, centred like a small dialog over the
// dimmed conversation (plan 114 Section 16, PRD FR-7.97), and the question "leave the first one?" above it when a second
// thing came (plan 113 Section 6). The question box under it never moves (PRD FR-7.73).

import { DraftCardView } from './DraftCardView';
import { ListCardView } from './list/ListCardView';
import { useDraftOpen } from './open-draft';
import { WaitingNotice } from './WaitingNotice';

const OVER =
  'absolute inset-0 flex flex-col items-center justify-center gap-3 scrim-soft p-4 short:p-2 shortest:p-1';
/** The same message also asked something: the answer stays readable above the card, so nothing dims it (S19). */
const UNDER =
  'flex min-h-0 shrink flex-col items-center gap-3 border-t border-border bg-bg p-3 short:p-2';

export function DraftArea({ answered }: { answered: boolean }) {
  const open = useDraftOpen();
  // The cards stay mounted when nothing is open: they hold the clocks that end an old draft.
  return (
    <div data-slot="assistant-draft-area" className={!open ? 'contents' : answered ? UNDER : OVER}>
      <WaitingNotice />
      <DraftCardView />
      <ListCardView />
    </div>
  );
}
