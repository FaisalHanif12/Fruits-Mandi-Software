// The small form of an action inside the card (plan 113 Section 13, task T3): one form per kind of entry, in
// `forms/`, each with its own boxes, preview and save. The forms are listed once, in `forms/index.ts`; an action with
// no form yet is told to the Owner in words by the shell (see `hasForm`).

import { DRAFT_FORMS } from './forms';
import type { DraftFormProps } from './forms/types';

export function ActionForm(props: DraftFormProps) {
  const Form = DRAFT_FORMS[props.card.action];
  return Form === undefined ? null : <Form {...props} />;
}
