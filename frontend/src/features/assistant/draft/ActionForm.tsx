// The small form of an action inside the card (plan 113 Section 13, task T3): one form per kind of entry, in
// `forms/`, each with its own boxes, preview and save, and its edit form in `edit/`. A card with no form yet is told
// to the Owner in words by the shell (see `hasForm`).

import { signatureOf } from './card-fields';
import { formsOf } from './form-of';
import { CardOf } from './forms/card-of';
import type { DraftFormProps } from './forms/types';

export function ActionForm(props: DraftFormProps) {
  const forms = formsOf(props.card);
  const Form = forms[props.card.action];
  return Form === undefined ? null : (
    <CardOf.Provider value={signatureOf(props.card)}>
      <Form {...props} />
    </CardOf.Provider>
  );
}
