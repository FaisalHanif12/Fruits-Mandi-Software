// The one print of an answer (plan 108 3b, PRD FR-7.74, FR-19.3): the screens' own print box, with its
// language, paper, Print and Save as PDF, opened over the panel with exactly the filters the answer was
// read with. R5 prints its ادھاری تفصیل sheet and a day's sale its whole sale print, as their screens
// do. The backend chose what to print; the panel only draws that screen's preview.

import { Localized } from '@fluent/react';
import type { AnswerPrint } from '../../../bindings/AnswerPrint';
import { FormDialog } from '../../../shared/ui';
import { AnalyticsPreview } from '../../analytics';
import {
  DaySlipsPreview,
  ReportPreview,
  TablePrintPreview,
  reportsAdhariSheetPrint,
  reportsAdhariSheetPrintData,
} from '../../reports';
import { analyticsFiltersOf, reportFiltersOf } from '../addresses';

function PrintBody({ print, onClose }: { print: AnswerPrint; onClose: () => void }) {
  if (print.kind === 'sale_print') {
    return (
      <DaySlipsPreview
        variant="sale"
        scope={{ date: print.date, bikri_id: print.bikri_id, bikri_ids: null, buyer_ids: null }}
        onBack={onClose}
      />
    );
  }
  const source = print.source;
  if (source.kind === 'analytics') {
    return (
      <AnalyticsPreview
        view={source.view}
        filters={analyticsFiltersOf(source.filters)}
        sort={null}
        onBack={onClose}
      />
    );
  }
  if (source.kind !== 'report') return null;
  // The ادھاری تفصیل sheet is of one day; an empty day is today. A shortcut such as "yesterday" with no
  // day of its own goes to the report, which reads the shortcut.
  const { from, as_of: asOf, shortcut } = source.filters;
  const day = from !== '' ? from : asOf;
  if (source.id === 'R5' && (day !== '' || shortcut === null || shortcut === 'today')) {
    return (
      <TablePrintPreview
        scope={['adhari-sheet', day]}
        report="R5"
        read={(language, paper) => reportsAdhariSheetPrintData({ date: day, language, paper })}
        send={(to, language, paper) =>
          reportsAdhariSheetPrint({ sheet: { date: day, language, paper }, to, copies: null })
        }
        onBack={onClose}
      />
    );
  }
  return (
    <ReportPreview
      id={source.id}
      filters={reportFiltersOf(source.filters)}
      sort={null}
      groupByMonth={false}
      onBack={onClose}
    />
  );
}

export function AnswerPrintBox({ print, onClose }: { print: AnswerPrint; onClose: () => void }) {
  return (
    <FormDialog
      open
      layout="screen"
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      title={<Localized id="assistant-print" />}
    >
      <PrintBody print={print} onClose={onClose} />
    </FormDialog>
  );
}
