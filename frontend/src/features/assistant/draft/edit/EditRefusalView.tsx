// The refusal of an edit before a card (plan 113 Section 11 point 6, PRD FR-7.95): the day of an entry never changes,
// a locked entry or a used rule cannot change, or no such entry was found. The words are fixed; a button opens the
// entry the Owner meant, so he can see it.

import { Localized } from '@fluent/react';
import type { FieldError } from '../../../../bindings/FieldError';
import { ErrorMessage, Notice } from '../../../../shared/ui';
import type { EditRefusal } from './model';
import { OpenEntry } from './OpenEntry';

/** The refusals of the assistant's own edit rules, whose words the screens' error messages do not have. */
const RULES: Readonly<Record<string, string>> = {
  default_rule: 'rules-default-notice',
  system_account: 'assistant-draft-edit-system-account',
  open_on_screen: 'assistant-draft-edit-on-screen',
  locked: 'assistant-draft-edit-locked',
};

/** The words of a refusal where the code's own message does not fit; null: the error's own words. */
function wordsOf(error: FieldError): { id: string; rule?: string } | null {
  switch (error.code) {
    case 'ERR_NOT_FOUND':
      return { id: 'assistant-draft-edit-not-found' };
    case 'ERR_GARDEN_CLOSED':
      return { id: 'err-edit-not-allowed', rule: 'garden_closed' };
    // Its own message names how much can still be returned; a locked entry has no such figure.
    case 'ERR_RETURN_EXCEEDS_OPEN':
      return { id: 'err-edit-not-allowed', rule: 'returns_stand' };
    case 'ERR_EDIT_NOT_ALLOWED': {
      const id = RULES[String(error.values['rule'])];
      return id === undefined ? null : { id };
    }
    default:
      return null;
  }
}

export function EditRefusalView({ refusal }: { refusal: EditRefusal }) {
  const { error, entry } = refusal;
  const words = wordsOf(error);
  return (
    <Notice
      tone={error.code === 'ERR_NOT_FOUND' ? 'info' : 'warn'}
      action={entry === null ? undefined : <OpenEntry target={entry} />}
    >
      <span data-slot="assistant-edit-refusal">
        {words === null ? (
          <ErrorMessage item={error}>
            <span />
          </ErrorMessage>
        ) : (
          // A message with no variable ignores it.
          <Localized id={words.id} vars={{ rule: words.rule ?? '' }}>
            <span />
          </Localized>
        )}
      </span>
    </Notice>
  );
}
