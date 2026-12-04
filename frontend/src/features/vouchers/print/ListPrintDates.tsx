// The two days of a printed list (plan 112, PRD FR-19.10, FR-19.2, FR-7.19): the shortcuts of the date
// filters (today, this week, this month, last month) fill both, and each day can also be typed with the
// shortcuts of a date field. They start as the window on screen. The backend reads and checks the text.

import { Localized, useLocalization } from '@fluent/react';
import type { UiError } from '../../../bindings/UiError';
import {
  periodMessageId,
  periodRange,
  type PeriodKind,
  type PeriodRange,
} from '../../../shared/format';
import { DateInput, Field, SegmentedControl, fieldError } from '../../../shared/ui';

/** The shortcuts offered, in the order of the date filters. */
const SHORTCUT_KINDS: readonly PeriodKind[] = ['today', 'week', 'month', 'last_month'];

interface ListPrintDatesProps {
  dates: PeriodRange;
  onChange: (next: PeriodRange) => void;
  /** Today, `YYYY-MM-DD`, from the day status; the shortcuts wait until it is known. */
  today: string | undefined;
  /** What the backend refused, shown at the day it names. */
  error: UiError | null;
}

export function ListPrintDates({ dates, onChange, today, error }: ListPrintDatesProps) {
  const { l10n } = useLocalization();
  // The shortcut that gives exactly these days is shown pressed; none for days typed by hand.
  const pressed =
    SHORTCUT_KINDS.find((kind) => {
      const range = periodRange(kind, today ?? '');
      return range.from !== '' && range.from === dates.from && range.to === dates.to;
    }) ?? 'custom';
  return (
    <div className="flex flex-col gap-3">
      <div>
        <SegmentedControl<PeriodKind>
          groupLabel={l10n.getString('vouchers-list-print-shortcuts')}
          value={pressed}
          disabled={today === undefined}
          onChange={(kind) => {
            onChange(periodRange(kind, today ?? ''));
          }}
          options={SHORTCUT_KINDS.map((kind) => ({
            value: kind,
            label: <Localized id={periodMessageId(kind)} />,
          }))}
        />
      </div>
      <div className="grid grid-cols-2 gap-4">
        <Field label={<Localized id="common-period-from" />} error={fieldError(error, 'from')}>
          {(control) => (
            <DateInput
              {...control}
              value={dates.from}
              onChange={(from) => {
                onChange({ ...dates, from });
              }}
            />
          )}
        </Field>
        <Field label={<Localized id="common-period-to" />} error={fieldError(error, 'to')}>
          {(control) => (
            <DateInput
              {...control}
              value={dates.to}
              onChange={(to) => {
                onChange({ ...dates, to });
              }}
            />
          )}
        </Field>
      </div>
    </div>
  );
}
