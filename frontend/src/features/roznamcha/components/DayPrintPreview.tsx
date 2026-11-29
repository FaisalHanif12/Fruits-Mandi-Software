// The print preview of the day book (PRD FR-19.18, FR-19.3, FR-7.36): the same page that is printed,
// in the print language and on the paper chosen in the frame, with every entry of the day and the
// filters on screen (not one page of them). The backend sends it ready; this reads it again when the
// language or the paper changes. It is the shared preview frame of every print (Print, Save as PDF,
// back). Four states: loading, an error with a retry, nothing to print (Print stays dimmed), the page.

import { Localized } from '@fluent/react';
import { useQuery } from '@tanstack/react-query';
import { FileX } from 'lucide-react';
import { useState } from 'react';
import type { Language } from '../../../bindings/Language';
import type { Paper } from '../../../bindings/Paper';
import { uiErrorOf } from '../../../shared/api';
import { ExcelExportButton, ExcelExportNotices, type ExcelExporter } from '../../../shared/export';
import { useLanguage } from '../../../shared/i18n';
import { EmptyState, ErrorState, LoadingState } from '../../../shared/ui';
import { PrintPreviewFrame, usePrintJob } from '../../reports';
import { roznamchaPrint, roznamchaPrintData } from '../api';
import { RoznamchaPrintDocument } from '../print/RoznamchaPrintDocument';
import type { RoznamchaPrintInput } from '../types';

/** What the day on screen is: the day, the filters and the history switch. */
export type DayPrintScope = Pick<RoznamchaPrintInput, 'date' | 'filters' | 'show_history'>;

interface DayPrintPreviewProps {
  scope: DayPrintScope;
  /** The day's Excel sheet: its button sits in the frame, in the language chosen there. */
  exporter: ExcelExporter;
  onBack: () => void;
}

export function DayPrintPreview({ scope, exporter, onBack }: DayPrintPreviewProps) {
  const appLanguage = useLanguage();
  const [language, setLanguage] = useState<Language>(appLanguage);
  const [paper, setPaper] = useState<Paper>('a4');
  const input: RoznamchaPrintInput = { ...scope, language, paper };
  // A print is a snapshot of the day on screen: it is read again for a new language or paper only.
  const query = useQuery({
    queryKey: ['roznamcha', 'print', input],
    queryFn: () => roznamchaPrintData(input),
    staleTime: Infinity,
    gcTime: 0,
  });
  const job = usePrintJob((to) => roznamchaPrint({ print: input, to, copies: null }));

  let body;
  if (query.isError) {
    body = (
      <ErrorState
        title={<Localized id="report-print-failed" />}
        error={uiErrorOf(query.error)}
        onRetry={() => {
          void query.refetch();
        }}
      />
    );
  } else if (query.data === undefined) {
    body = <LoadingState rows={8} />;
  } else if (query.data.entries.length === 0) {
    body = (
      <EmptyState
        icon={FileX}
        title={<Localized id="report-print-empty" />}
        help={<Localized id="report-empty-help" />}
      />
    );
  } else {
    body = <RoznamchaPrintDocument data={query.data} />;
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <ExcelExportNotices exporter={exporter} />
      <PrintPreviewFrame
        language={language}
        paper={paper}
        onLanguageChange={setLanguage}
        onPaperChange={setPaper}
        onBack={onBack}
        excel={<ExcelExportButton exporter={exporter} language={language} />}
        job={job}
        canPrint={query.data !== undefined && query.data.entries.length > 0}
        title={<Localized id="roznamcha-print-preview-title" />}
      >
        {body}
      </PrintPreviewFrame>
    </div>
  );
}
