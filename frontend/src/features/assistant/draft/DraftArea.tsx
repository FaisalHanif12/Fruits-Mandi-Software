// Where the panel draws what the assistant prepared: the question "leave the first one?" when a second thing came, and
// the one open entry card or list card above the question box (plan 113 Section 6, PRD FR-7.94, FR-7.101).

import { DraftCardView } from './DraftCardView';
import { ListCardView } from './list/ListCardView';
import { WaitingNotice } from './WaitingNotice';

export function DraftArea() {
  return (
    <>
      <WaitingNotice />
      <DraftCardView />
      <ListCardView />
    </>
  );
}
