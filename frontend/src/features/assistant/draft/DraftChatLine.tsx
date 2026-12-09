// The line of the conversation for a reply that opened an entry card (plan 113 Section 6): the card itself is
// pinned above the question box, so the chat only says what was opened. The words are the panel's own. A reply to
// a message that changed the card already open says so instead (PRD FR-7.102).

import { Localized, useLocalization } from '@fluent/react';
import type { AnswerName } from '../../../bindings/AnswerName';
import type { DraftCard } from '../../../bindings/DraftCard';
import { displayName, useLanguage } from '../../../shared/i18n';
import { Code, ScriptText } from '../../../shared/ui';
import { useCardStore } from './card-store';
import { savedTitleIdOf, titleIdOf } from './model';

export function DraftChatLine({ draft, entryId }: { draft: DraftCard; entryId: number }) {
  const { l10n } = useLocalization();
  // The card was opened by an earlier entry of the chat: this one only changed it.
  const changed = useCardStore(
    (state) => state.open?.card.draft_id === draft.draft_id && state.open.entryId !== entryId,
  );
  if (changed) {
    return (
      <Localized id="assistant-draft-chat-updated">
        <p className="type-lead text-ink" />
      </Localized>
    );
  }
  return (
    <Localized
      id="assistant-draft-chat-line"
      vars={{
        kind: l10n.getString(
          draft.mode === 'edit' ? savedTitleIdOf(draft.action) : titleIdOf(draft.action),
        ),
      }}
    >
      <p className="type-lead text-ink" />
    </Localized>
  );
}

/** "A new account was made: 0022 Tariq Mehmood": the account just saved, with its code and its name (FR-7.94). */
export function AccountMadeLine({ name }: { name: AnswerName }) {
  const language = useLanguage();
  return (
    <p className="type-lead text-ink">
      <Localized id="assistant-account-made">
        <span />
      </Localized>{' '}
      {name.code === null ? null : (
        <>
          <Code>{name.code}</Code>{' '}
        </>
      )}
      <ScriptText>{displayName(name, language)}</ScriptText>
    </p>
  );
}
