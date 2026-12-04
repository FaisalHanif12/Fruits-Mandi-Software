// The part of the print box that prints a whole list (plan 112, PRD FR-19.10, FR-19.3): the print
// language (the app language to start), where it goes (printer or PDF), the copies and a preview. The
// preview and the paper are the one table layout of the app (`ReportPrintDocument`), drawn from what the
// backend wrote: every row of the days and filters, and its totals over all of them. Nothing is added
// up here (CLAUDE.md rule 1). The language switch of the box changes only the print, never the app.

import { Localized } from '@fluent/react';
import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import type { Language } from '../../../bindings/Language';
import type { PrintOutcome } from '../../../bindings/PrintOutcome';
import type { PrintTo } from '../../../bindings/PrintTo';
import type { UiError } from '../../../bindings/UiError';
import { uiErrorOf } from '../../../shared/api';
import type { PeriodRange } from '../../../shared/format';
import { useSingleFlight } from '../../../shared/hooks';
import { useLanguage } from '../../../shared/i18n';
import { useFormNavigation } from '../../../shared/keyboard';
import {
  PrintDialogHint,
  PrintLanguageTo,
  PrintView,
  opensSystemPrintWindow,
} from '../../../shared/print';
import {
  Button,
  Code,
  ErrorNotice,
  Field,
  QtyInput,
  RUNNING_NUMBER,
  fieldError,
} from '../../../shared/ui';
import { ReportPrintDocument, printTableOf } from '../../reports';
import { usePrintingSettings } from '../../settings';
import { ListPrintDates } from './ListPrintDates';
import type { ListPrintSource } from './list-print';

/** The days the user chooses himself, when he picked "choose dates". */
export interface ChosenDates {
  value: PeriodRange;
  onChange: (next: PeriodRange) => void;
  /** Today, `YYYY-MM-DD`, for the shortcuts. */
  today: string | undefined;
}

interface ListPrintFormProps {
  source: ListPrintSource;
  /** Null prints the days on screen. */
  dates: ChosenDates | null;
  onClose: () => void;
}

/** The preview of every row, drawn in the print language. */
function ListPreview({ source, range, language }: PreviewProps) {
  const query = useQuery({
    queryKey: ['list-print', ...source.scope, range.from, range.to, language],
    queryFn: () => source.read(range, language),
    select: (data) => ({ ...data, language: data.frame.language }),
    staleTime: Infinity,
    gcTime: 0,
  });
  return (
    <PrintView
      query={query}
      describe={(data) => ({ empty: data.rows.length === 0, sample: data.frame.header.firm.name })}
      render={(data, ref) => (
        <div className="min-w-0 overflow-auto rounded-3 border border-border" data-report-preview>
          <ReportPrintDocument data={printTableOf(data)} frame={data.frame} ref={ref} />
        </div>
      )}
    />
  );
}

interface PreviewProps {
  source: ListPrintSource;
  range: PeriodRange;
  language: Language;
}

/** What the last print did: the PDF files, the system print window, or sent to the printer. */
function Sent({ outcome }: { outcome: PrintOutcome }) {
  return (
    <div role="status" className="type-body flex flex-col gap-1 text-money-in">
      {opensSystemPrintWindow() ? (
        <Localized id="report-print-dialog-opened" />
      ) : outcome.pdf_paths === null ? (
        <Localized id="report-print-sent" />
      ) : (
        <>
          <Localized id="print-box-done-pdf" />
          {outcome.pdf_paths.map((path) => (
            <Code key={path}>{path}</Code>
          ))}
        </>
      )}
    </div>
  );
}

/** The state of the form: where the print goes, what it did and what was refused. */
function useListPrint({ source, range }: { source: ListPrintSource; range: PeriodRange }) {
  const appLanguage = useLanguage();
  const [language, setLanguage] = useState<Language>(appLanguage);
  const [to, setTo] = useState<PrintTo>('printer');
  const [copies, setCopies] = useState('');
  const [outcome, setOutcome] = useState<PrintOutcome | null>(null);
  const [error, setError] = useState<UiError | null>(null);
  const flight = useSingleFlight();
  const run = () => {
    void flight.run(async () => {
      setError(null);
      setOutcome(null);
      try {
        const count = copies.trim() === '' ? null : copies;
        setOutcome(await source.send(range, language, to, count));
        return true;
      } catch (failure: unknown) {
        setError(uiErrorOf(failure));
        return false;
      }
    }, false);
  };
  return {
    language,
    to,
    setTo,
    copies,
    setCopies,
    outcome,
    error,
    busy: flight.busy,
    run,
    setLanguage: (next: Language) => {
      setLanguage(next);
      setOutcome(null);
    },
  };
}

export function ListPrintForm({ source, dates, onClose }: ListPrintFormProps) {
  const settings = usePrintingSettings();
  const range = dates === null ? source.range : dates.value;
  const print = useListPrint({ source, range });
  const [preview, setPreview] = useState(false);
  const navigation = useFormNavigation(print.run);

  if (preview) {
    return (
      <div className="flex flex-col gap-3">
        <Localized id="print-preview-title">
          <h3 className="type-section" />
        </Localized>
        <ListPreview source={source} range={range} language={print.language} />
        <div className="flex flex-wrap justify-end gap-2">
          <Button
            onClick={() => {
              setPreview(false);
            }}
          >
            <Localized id="common-back" />
          </Button>
        </div>
      </div>
    );
  }
  return (
    <form
      {...navigation}
      onSubmit={(event) => {
        event.preventDefault();
      }}
      className="flex flex-col gap-4"
    >
      {print.error === null ? null : (
        <ErrorNotice
          error={print.error}
          fieldsShown={dates === null ? ['copies'] : ['copies', 'from', 'to']}
        />
      )}
      {print.outcome === null ? null : <Sent outcome={print.outcome} />}
      {dates === null ? (
        <Localized
          id="vouchers-list-print-help-screen"
          vars={{ from: source.range.from, to: source.range.to }}
          elems={RUNNING_NUMBER}
        >
          <p className="type-body text-ink-muted" />
        </Localized>
      ) : (
        <>
          <ListPrintDates
            dates={dates.value}
            onChange={dates.onChange}
            today={dates.today}
            error={print.error}
          />
          <Localized id="vouchers-list-print-help-dates">
            <p className="type-body text-ink-muted" />
          </Localized>
        </>
      )}
      <PrintLanguageTo
        language={print.language}
        onLanguage={print.setLanguage}
        to={print.to}
        onTo={print.setTo}
      />
      <PrintDialogHint />
      <Field
        label={<Localized id="print-box-copies" />}
        hint={<Localized id="print-box-copies-hint" />}
        error={fieldError(print.error, 'copies')}
      >
        {(control) => (
          <QtyInput
            {...control}
            value={print.copies}
            placeholder={settings.data === undefined ? '' : String(settings.data.copies)}
            onChange={print.setCopies}
          />
        )}
      </Field>
      <div className="flex flex-wrap justify-end gap-2">
        <Button onClick={onClose}>
          <Localized id="print-box-close" />
        </Button>
        <Button
          onClick={() => {
            setPreview(true);
          }}
        >
          <Localized id="print-box-preview" />
        </Button>
        <Button variant="primary" busy={print.busy} onClick={print.run}>
          <Localized id={print.to === 'pdf' ? 'print-box-save-pdf' : 'print-box-print'} />
        </Button>
      </div>
    </form>
  );
}
