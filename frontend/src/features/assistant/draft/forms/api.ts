// The one command the forms ask besides the screens' own (plan 113 T3): the amount in words (PRD FR-19.7). The words come
// from the backend's own words functions, which read the text the way a save reads it (`5000+2000` gives 7,000), so
// the card never writes a number in words itself and never works out a figure. `words` is null while there is no amount.

import type { AmountWords } from '../../../../bindings/AmountWords';
import type { AmountWordsInput } from '../../../../bindings/AmountWordsInput';
import type { Language } from '../../../../i18n';
import { callCommand } from '../../../../shared/api';

/** An amount, as typed, in whole rupees in words in the app language. Read only (command `assist_amount_words`). */
export function amountWords(text: string, language: Language): Promise<AmountWords> {
  const input: AmountWordsInput = { text, language };
  return callCommand<AmountWords>('assist_amount_words', { input });
}
