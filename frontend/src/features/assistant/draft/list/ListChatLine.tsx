// The line of the conversation under a message that made no list (plan 113 Section 5.3, PRD FR-7.101): when something was
// prepared, the list card is the reply and no line announces it (plan 114 Section 16 D3). When nothing could be made,
// the conversation says so.

import { Localized } from '@fluent/react';

export function ListChatLine() {
  return (
    <Localized id="assistant-draft-list-chat-none">
      <p className="type-lead text-ink" />
    </Localized>
  );
}
