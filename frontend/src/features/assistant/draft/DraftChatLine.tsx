// The one line the conversation says beside an entry card (plan 113 Section 6): the card itself is the reply, so nothing
// announces it (plan 114 Section 16 D3). Only a new account made on the way is told (PRD FR-7.94).

import { Localized } from '@fluent/react';
import type { AnswerName } from '../../../bindings/AnswerName';
import { displayName, useLanguage } from '../../../shared/i18n';
import { Code, ScriptText } from '../../../shared/ui';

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
