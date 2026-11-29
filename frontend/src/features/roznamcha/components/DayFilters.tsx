// What narrows the day (PRD FR-19.18): "تاریخ پر جائیں" for any day (with the shortcuts of FR-7.19),
// a box to find an entry by its number, a party or account, and the switch "show old and cancelled
// too". The picker searches the text as typed (no English-to-Urdu typing, Code Standards F41) and
// starts at All (PRD FR-19.1). These only change what the backend is asked for.

import { Localized, useLocalization } from '@fluent/react';
import { formNavigationProps } from '../../../shared/keyboard';
import {
  AccountPicker,
  Checkbox,
  CodeInput,
  Field,
  FilterBar,
  FilterCard,
  GoToDate,
  type PickerValue,
} from '../../../shared/ui';

interface DayFiltersProps {
  /** Today, `YYYY-MM-DD`. */
  today: string;
  onGoToDay: (day: string) => void;
  number: string;
  /** The typed number has something other than digits: it is told under the box and not sent. */
  numberRefused: boolean;
  onNumber: (text: string) => void;
  account: PickerValue | null;
  onAccount: (account: PickerValue | null) => void;
  history: boolean;
  onHistory: (history: boolean) => void;
}

export function DayFilters({
  today,
  onGoToDay,
  number,
  numberRefused,
  onNumber,
  account,
  onAccount,
  history,
  onHistory,
}: DayFiltersProps) {
  const { l10n } = useLocalization();
  return (
    <FilterCard {...formNavigationProps} className="py-2 shortest:py-1">
      <FilterBar
        screen="roznamcha.day"
        extra={
          <Checkbox
            checked={history}
            onChange={onHistory}
            label={<Localized id="roznamcha-show-history" />}
          />
        }
      >
        <GoToDate
          today={today}
          onGo={onGoToDay}
          label={<Localized id="common-goto-day" />}
          placeholder={l10n.getString('common-goto-day-placeholder')}
        />
        <Field
          label={<Localized id="roznamcha-filter-number" />}
          error={numberRefused ? <Localized id="err-not-a-number" /> : undefined}
        >
          {(control) => (
            <CodeInput
              {...control}
              value={number}
              placeholder={l10n.getString('roznamcha-filter-number-hint')}
              onChange={onNumber}
            />
          )}
        </Field>
        <Field label={<Localized id="roznamcha-filter-account" />}>
          {(control) => (
            <AccountPicker
              {...control}
              scope="any"
              canAdd={false}
              allChoice
              showCard={false}
              value={account}
              onChange={(hit) => {
                onAccount(
                  hit === null
                    ? null
                    : {
                        id: hit.id,
                        name_ur: hit.name_ur,
                        name_en: hit.name_en,
                        code: hit.code,
                      },
                );
              }}
            />
          )}
        </Field>
      </FilterBar>
    </FilterCard>
  );
}
