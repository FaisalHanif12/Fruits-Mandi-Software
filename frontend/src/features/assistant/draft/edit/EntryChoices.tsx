// "کون سا؟" for an edit (plan 113 Section 11 point 2, PRD FR-7.95): up to five saved entries, each with its number,
// day, name and amount, so the Owner sees which one he picks. The values are the backend's; the amount is its own
// text of whole rupees. Picking one answers the card's question `entry`, and the real edit card comes back.

import { Localized, useLocalization } from '@fluent/react';
import { isoToDisplayDate } from '../../../../shared/format';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { Button } from '../../../../shared/ui';
import { savedTitleIdOf } from '../model';
import type { DraftEntryRef } from './model';

export interface EntryChoice {
  value: string;
  entry: DraftEntryRef;
}

export function EntryChoices({
  choices,
  onPick,
}: {
  choices: readonly EntryChoice[];
  onPick: (value: string) => void;
}) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  return (
    <div className="flex flex-col gap-2" data-slot="assistant-edit-choices">
      <Localized id="assistant-draft-edit-which">
        <p className="type-lead text-ink" />
      </Localized>
      <ul className="flex flex-col gap-1">
        {choices.map(({ value, entry }) => {
          // Each part is shown only when the entry has it: a record has no number or day.
          const parts = [
            l10n.getString(savedTitleIdOf(entry.action)),
            entry.number === null ? '' : String(entry.number),
            entry.date === null ? '' : isoToDisplayDate(entry.date),
            entry.name === null ? '' : displayName(entry.name, language),
            entry.amount ?? '',
          ].filter((part) => part !== '');
          return (
            <li key={value}>
              <Button
                variant="secondary"
                onClick={() => {
                  onPick(value);
                }}
              >
                <span className="flex flex-wrap gap-x-3">
                  {parts.map((part, index) => (
                    <bdi key={`${String(index)}-${part}`}>{part}</bdi>
                  ))}
                </span>
              </Button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
