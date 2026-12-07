// The line of the conversation for a reply that opened an entry card (plan 113 Section 6): the card itself is
// pinned above the question box, so the chat only says what was opened. The words are the panel's own.

import { Localized, useLocalization } from '@fluent/react';
import type { DraftCard } from '../../../bindings/DraftCard';
import { titleIdOf } from './model';

export function DraftChatLine({ draft }: { draft: DraftCard }) {
  const { l10n } = useLocalization();
  return (
    <Localized
      id="assistant-draft-chat-line"
      vars={{ kind: l10n.getString(titleIdOf(draft.action)) }}
    >
      <p className="type-lead text-ink" />
    </Localized>
  );
}
