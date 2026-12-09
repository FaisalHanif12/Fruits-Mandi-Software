// The line of the conversation for a reply that opened a list card (plan 113 Section 5.3, PRD FR-7.101): the list is
// pinned above the question box, so the chat only says what was opened. A reply to a message that changed the list
// already open says so instead (PRD FR-7.102).

import { Localized } from '@fluent/react';
import { useListStore } from './list-store';
import type { DraftList } from '../../../../bindings/DraftList';

export function ListChatLine({ list, entryId }: { list: DraftList; entryId: number }) {
  // The list was opened by an earlier entry of the chat: this one only changed it.
  const changed = useListStore(
    (state) => state.open?.listId === list.list_id && state.open.entryId !== entryId,
  );
  if (list.rows.length === 0) {
    return (
      <Localized id="assistant-draft-list-chat-none">
        <p className="type-lead text-ink" />
      </Localized>
    );
  }
  return (
    <Localized
      id={changed ? 'assistant-draft-list-chat-updated' : 'assistant-draft-list-chat-line'}
      vars={{ count: String(list.rows.length) }}
    >
      <p className="type-lead text-ink" />
    </Localized>
  );
}
