// Which card a form is drawn from (plan 114 Section 20). The form's report carries it, so the shell knows whether
// what the form says is about the card as it is now, before a press that waited for it saves.

import { createContext } from 'react';

/** The signature of the card (`signatureOf`), or undefined when a form is drawn with no card shell around it. */
export const CardOf = createContext<string | undefined>(undefined);
