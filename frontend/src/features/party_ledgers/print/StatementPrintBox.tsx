// The box of "اسٹیٹمنٹ پرنٹ" (plan 74 T3, plan 78 A7, plan 109, PRD FR-12.47), opened from the top of a
// party's statement. It asks which period: the period on the screen (the default: its 30 days or its از / تا
// range, so the print holds the rows on the page), the last 10 days, the last 30 days, the last 6 months, or
// two dates the user types (FR-7.19 shortcuts: "10" is the 10th of this month, `+` and `-` move a day), and
// one choice: the entries an edit or a cancel replaced, which starts as the screen shows them. The items of
// each entry are always printed, each as "item qty . rate". Then it is the statement's own print preview
// (print language, paper, Print and Save PDF), so what is previewed is what is printed. The period is only
// dates as typed; the backend reads and checks them and builds every figure.

import { Localized, useLocalization } from '@fluent/react';
import { useState } from 'react';
import { useDayStatus } from '../../../app/use-day-status';
import { isoToDisplayDate } from '../../../shared/format';
import { useDebouncedValue } from '../../../shared/hooks';
import {
  Checkbox,
  DateInput,
  ErrorState,
  Field,
  FormDialog,
  LoadingState,
  SegmentedControl,
  type SegmentedOption,
} from '../../../shared/ui';
import { Num } from '../../../shared/ui/Num';
import { uiErrorOf } from '../../../shared/api';
import { StatementPreview } from './StatementPreview';
import {
  DEFAULT_STATEMENT_PERIOD,
  STATEMENT_PERIODS,
  STATEMENT_PERIOD_MESSAGE,
  statementRange,
  type BoxPeriod,
  type StatementPage,
  type StatementRange,
} from './statement-period';

/** A typed date is sent after the user stops typing for this long (G8). */
const DATE_DELAY_MS = 400;

interface StatementPrintBoxProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  accountId: number;
  page?: StatementPage | undefined;
}

/**
 * The page's period as the backend reads typed dates. No first day means from the first entry (empty); no
 * last day means up to today, because no entry is dated after today.
 */
function pageRange(page: StatementPage, today: string): StatementRange {
  return {
    from: page.from === null ? '' : isoToDisplayDate(page.from),
    to: isoToDisplayDate(page.to ?? today),
  };
}

/** The dates the print is for, written out under the choice of the period. */
function RangeLine({ range }: { range: StatementRange }) {
  return (
    <Localized
      id={range.from === '' ? 'statement-print-range-from-start' : 'statement-print-range'}
      vars={{ from: range.from, to: range.to }}
      elems={{ num: <Num inherit /> }}
    >
      <p className="type-body text-ink" />
    </Localized>
  );
}

function BoxBody({
  accountId,
  page,
  onClose,
}: {
  accountId: number;
  page?: StatementPage | undefined;
  onClose: () => void;
}) {
  const { l10n } = useLocalization();
  const today = useDayStatus();
  // The page is the one on screen when the box opens: it stays the same while the box is open.
  const [opened] = useState(page);
  const [period, setPeriod] = useState<BoxPeriod>(
    opened === undefined ? DEFAULT_STATEMENT_PERIOD : 'page',
  );
  const [typedFrom, setTypedFrom] = useState('');
  const [typedTo, setTypedTo] = useState('');
  const [history, setHistory] = useState(opened?.history ?? false);
  const from = useDebouncedValue(typedFrom.trim(), DATE_DELAY_MS);
  const to = useDebouncedValue(typedTo.trim(), DATE_DELAY_MS);

  if (today.isPending) return <LoadingState />;
  if (today.isError) {
    return (
      <ErrorState
        title={<Localized id="print-preview-failed" />}
        error={uiErrorOf(today.error)}
        onRetry={() => {
          void today.refetch();
        }}
      />
    );
  }
  const todayIso = today.data.today;
  const fromPage = opened === undefined ? null : pageRange(opened, todayIso);
  const range = period === 'page' ? fromPage : statementRange(period, todayIso);
  const kinds: readonly BoxPeriod[] =
    opened === undefined ? STATEMENT_PERIODS : ['page', ...STATEMENT_PERIODS];
  const options: readonly SegmentedOption<BoxPeriod>[] = kinds.map((kind) => ({
    value: kind,
    label: (
      <Localized id={STATEMENT_PERIOD_MESSAGE[kind]} elems={{ num: <Num inherit /> }}>
        <span />
      </Localized>
    ),
  }));
  // The dates the print is for: the page's or a preset's days, or what the user typed (once both are there).
  const shown = range ?? { from, to };
  const ready = shown.to !== '' && (shown.from !== '' || period === 'page');
  return (
    <div className="flex flex-col gap-3">
      <Localized id="statement-print-help">
        <p className="type-body text-ink-muted" />
      </Localized>
      <Field label={<Localized id="statement-print-period" />}>
        {() => (
          <div>
            <SegmentedControl
              options={options}
              value={period}
              groupLabel={l10n.getString('statement-print-period')}
              onChange={(next) => {
                // Own dates start from the page's days, or the last 30 days, so the user changes what is there.
                if (next === 'custom' && typedFrom === '' && typedTo === '') {
                  const start =
                    fromPage !== null && fromPage.from !== ''
                      ? fromPage
                      : statementRange(DEFAULT_STATEMENT_PERIOD, todayIso);
                  setTypedFrom(start?.from ?? '');
                  setTypedTo(start?.to ?? '');
                }
                setPeriod(next);
              }}
            />
          </div>
        )}
      </Field>
      {period === 'custom' ? (
        <div className="grid grid-cols-2 gap-4">
          <Field label={<Localized id="statement-print-from" />}>
            {(control) => <DateInput {...control} value={typedFrom} onChange={setTypedFrom} />}
          </Field>
          <Field label={<Localized id="statement-print-to" />}>
            {(control) => <DateInput {...control} value={typedTo} onChange={setTypedTo} />}
          </Field>
        </div>
      ) : (
        <RangeLine range={shown} />
      )}
      <Checkbox
        checked={history}
        onChange={setHistory}
        label={<Localized id="statement-print-history" />}
      />
      {/* A new period is a new page: the preview starts again, with no old notice about the other page. */}
      {ready ? (
        <StatementPreview
          key={`${shown.from}|${shown.to}`}
          accountId={accountId}
          from={shown.from}
          to={shown.to}
          history={history}
          onBack={onClose}
        />
      ) : null}
    </div>
  );
}

export function StatementPrintBox({ open, onOpenChange, accountId, page }: StatementPrintBoxProps) {
  return (
    <FormDialog
      open={open}
      onOpenChange={onOpenChange}
      title={<Localized id="statement-print-title" />}
    >
      {/* The body is made when the box opens, so every opening starts from the page's period. */}
      {open ? (
        <BoxBody
          accountId={accountId}
          page={page}
          onClose={() => {
            onOpenChange(false);
          }}
        />
      ) : null}
    </FormDialog>
  );
}
