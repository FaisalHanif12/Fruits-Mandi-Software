// The write chips (plan 113 Section 7.5, PRD FR-7.94): a second row of round chips under the quick questions. Each
// opens an EMPTY entry card of one action, with no model call, no count and no internet. They wait while a question is
// being worked on and while a card is open: one card at a time, and the Owner leaves or saves it first (Section 6).
// Only the entries the app can write today have a chip; the rest of the row of the plan arrives with the later phases.

import { Localized, useLocalization } from '@fluent/react';
import { useState } from 'react';
import type { DraftAction } from '../../../bindings/DraftAction';
import { RoundChip } from './RoundChip';

/** The chips in the order of plan 113 Section 7.5, each with the Fluent message of its words. */
export const WRITE_CHIPS: readonly { action: DraftAction; messageId: string }[] = [
  { action: 'account', messageId: 'assistant-write-chip-account' },
  { action: 'receipt', messageId: 'assistant-write-chip-receipt' },
  { action: 'payment', messageId: 'assistant-write-chip-payment' },
  { action: 'advance', messageId: 'assistant-write-chip-advance' },
  { action: 'shop_expense', messageId: 'assistant-write-chip-shop-expense' },
  { action: 'money_lent', messageId: 'assistant-write-chip-money-lent' },
  { action: 'capital_in', messageId: 'assistant-write-chip-capital' },
];

/**
 * The rest of the chips, behind one "More" chip so the row stays short (plan 113 Section 7.5): the entries used less
 * often, the commission rule and the lists. Each uses the words its own screen gives it.
 */
export const MORE_WRITE_CHIPS: readonly { action: DraftAction; messageId: string }[] = [
  { action: 'khata_out', messageId: 'assistant-write-chip-khata' },
  { action: 'general', messageId: 'assistant-write-chip-general' },
  { action: 'fruit', messageId: 'assistant-write-chip-fruit' },
  { action: 'commission_rule', messageId: 'rules-title' },
  { action: 'money_lent_person', messageId: 'cashbook-add-person-title' },
  { action: 'khata', messageId: 'cashbook-add-khata-title' },
  { action: 'agent_shop', messageId: 'agent-shop-add-title' },
  { action: 'item', messageId: 'masters-item-new' },
  { action: 'packing', messageId: 'masters-packing-new' },
  { action: 'city', messageId: 'masters-city-new' },
  { action: 'store', messageId: 'masters-store-new' },
  { action: 'expense_head', messageId: 'masters-expense-head-new' },
  { action: 'adda', messageId: 'masters-adda-new' },
  { action: 'marka', messageId: 'masters-marka-new' },
  { action: 'narration', messageId: 'masters-narration-new' },
  { action: 'staff', messageId: 'masters-staff-new' },
];

/** Every write chip, for the line that names the chip a card was opened by. */
export const ALL_WRITE_CHIPS = [...WRITE_CHIPS, ...MORE_WRITE_CHIPS];

interface WriteChipsProps {
  /** A write chip was pressed. */
  onWrite: (action: DraftAction) => void;
  /** A question is being worked on, or a card is open: the chips wait. */
  disabled: boolean;
}

export function WriteChips({ onWrite, disabled }: WriteChipsProps) {
  const { l10n } = useLocalization();
  const [more, setMore] = useState(false);
  const row = (chips: typeof WRITE_CHIPS, label: string, extra?: React.ReactNode) => (
    <ul aria-label={l10n.getString(label)} className="flex list-none flex-wrap gap-2">
      {chips.map(({ action, messageId }) => (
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
      {extra}
    </ul>
  );
  return (
    <div className="flex flex-col gap-2">
      {row(
        WRITE_CHIPS,
        'assistant-write-chips-label',
        <li>
          <RoundChip
            expanded={more}
            onClick={() => {
              setMore((open) => !open);
            }}
          >
            <Localized id="assistant-write-chip-more" />
          </RoundChip>
        </li>,
      )}
      {more ? row(MORE_WRITE_CHIPS, 'assistant-write-chip-more') : null}
    </div>
  );
}
