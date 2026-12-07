// The write chips (plan 113 Section 7.5, PRD FR-7.94): a second row of round chips under the quick questions. Each
// opens an EMPTY entry card of one action, with no model call, no count and no internet. They wait while a question is
// being worked on and while a card is open: one card at a time, and the Owner leaves or saves it first (Section 6).
// Only the entries the app can write today have a chip; the rest of the row of the plan arrives with the later phases.

import { Localized, useLocalization } from '@fluent/react';
import type { DraftAction } from '../../../bindings/DraftAction';
import { RoundChip } from './RoundChip';

/** The chips in the order of plan 113 Section 7.5, each with the Fluent message of its words. */
export const WRITE_CHIPS: readonly { action: DraftAction; messageId: string }[] = [
  { action: 'account', messageId: 'assistant-write-chip-account' },
  { action: 'receipt', messageId: 'assistant-write-chip-receipt' },
  { action: 'payment', messageId: 'assistant-write-chip-payment' },
  { action: 'advance', messageId: 'assistant-write-chip-advance' },
  { action: 'shop_expense', messageId: 'assistant-write-chip-shop-expense' },
  { action: 'capital_in', messageId: 'assistant-write-chip-capital' },
];

interface WriteChipsProps {
  /** A write chip was pressed. */
  onWrite: (action: DraftAction) => void;
  /** A question is being worked on, or a card is open: the chips wait. */
  disabled: boolean;
}

export function WriteChips({ onWrite, disabled }: WriteChipsProps) {
  const { l10n } = useLocalization();
  return (
    <ul
      aria-label={l10n.getString('assistant-write-chips-label')}
      className="flex list-none flex-wrap gap-2"
    >
      {WRITE_CHIPS.map(({ action, messageId }) => (
        <li key={action}>
          <RoundChip
            disabled={disabled}
            onClick={() => {
              onWrite(action);
            }}
          >
            <Localized id={messageId} />
          </RoundChip>
        </li>
      ))}
    </ul>
  );
}
