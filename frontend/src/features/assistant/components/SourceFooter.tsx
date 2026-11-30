// What stands under an answer's figures (PRD FR-7.74): the one "پرنٹ" the backend chose (plan 108 3b),
// the buttons that open each source read, with the same filters in place, and the source line with the time the
// books were read ("ماخذ: پارٹی کارڈ، R13 کھاتہ، 10-10-26 6:12 شام"). Where the books were read from is
// the backend's `sources`; the panel only names them and opens them.

import { useLocalization, type ReactLocalization } from '@fluent/react';
import { useState } from 'react';
import { FileText, Printer } from 'lucide-react';
import type { AnswerPrint } from '../../../bindings/AnswerPrint';
import type { AnswerSource } from '../../../bindings/AnswerSource';
import type { ScreenRoute } from '../../../bindings/ScreenRoute';
import { isoToDisplayDate, utcToLocalDisplay, utcToLocalTime } from '../../../shared/format';
import { Button, stampTimeText } from '../../../shared/ui';
import { useAssistantNavigation } from '../navigation';
import { AnswerPrintBox } from './AnswerPrintBox';

/** The message of the name of each screen a source can send the Owner to (the screen's own title). */
const SCREEN_LABEL_IDS: Readonly<Record<ScreenRoute, string>> = {
  dashboard: 'layout-nav-dashboard',
  commission_rules: 'masters-rules-title',
  day_close: 'day-title',
  audit: 'settings-tab-audit',
  // The overview of the partners (PRD 17.3): the screen's own title, like the other routes.
  partner_overview: 'partners-title',
};

/** The name of a source for the source line and for a button's accessible name. */
export function sourceLabel(source: AnswerSource, l10n: ReactLocalization): string {
  switch (source.kind) {
    case 'party_card':
      return l10n.getString('assistant-source-party-card');
    case 'report':
      return `${source.id} ${l10n.getString(source.label_id)}`;
    case 'analytics':
      return l10n.getString('assistant-source-analytics', {
        title: l10n.getString(source.label_id),
      });
    case 'tiles':
      return l10n.getString('layout-nav-dashboard');
    case 'commission':
      return l10n.getString('assistant-source-commission');
    case 'screen':
      return l10n.getString(SCREEN_LABEL_IDS[source.route]);
  }
}

/** The time the books were read, as the Owner's own clock shows it: "10-10-2026 6:12 pm". */
export function readTimeText(readAt: string, l10n: ReactLocalization): string {
  const date = utcToLocalDisplay(readAt).slice(0, 10);
  const time = utcToLocalTime(readAt);
  // Anything the backend sent that is not a time is shown as it is.
  if (time === readAt) return readAt;
  return `${isoToDisplayDate(date)} ${stampTimeText(time, l10n)}`;
}

/**
 * A source with no `result_id` was not read for this answer: it is only a link (the answer to "how do I
 * print this?" opens a report with its filters set, plan 54 S2). It gets its button but is not named
 * in the source line, which says where the books were read from.
 */
function wasRead(source: AnswerSource): boolean {
  return source.result_id !== '';
}

/** "ماخذ: …": every source once, then the time. */
export function SourceLine({
  sources,
  readAt,
}: {
  sources: readonly AnswerSource[];
  readAt: string;
}) {
  const { l10n } = useLocalization();
  const labels = sources
    .filter(wasRead)
    .map((source) => sourceLabel(source, l10n))
    .filter((label, index, all) => all.indexOf(label) === index);
  if (labels.length === 0) return null;
  return (
    <p className="type-body text-ink-muted">
      {l10n.getString('assistant-sources-line', {
        sources: labels.join(l10n.getString('assistant-sources-separator')),
        time: readTimeText(readAt, l10n),
      })}
    </p>
  );
}

/** The sources a button can open: a report, a view, the dashboard or a screen. A party card has none. */
function openable(sources: readonly AnswerSource[]): AnswerSource[] {
  return sources.filter((source) => source.kind !== 'party_card');
}

/**
 * The words of the button that opens a source: a screen is opened, a report is the full report, and a
 * source the answer left rows out of is "show more" (plan 108). Each opens the same way.
 */
function buttonText(
  source: AnswerSource,
  label: string,
  several: boolean,
  more: boolean,
  l10n: ReactLocalization,
): string {
  if (more) {
    return several
      ? l10n.getString('assistant-show-more-of', { source: label })
      : l10n.getString('assistant-show-more');
  }
  if (source.kind === 'tiles') return l10n.getString('assistant-open-dashboard');
  // The commission page (PRD FR-9.3, plan 77) is a screen, opened with the party and the days the answer read.
  if (source.kind === 'commission') {
    return several
      ? l10n.getString('assistant-open-screen-of', { source: label })
      : l10n.getString('assistant-open-commission');
  }
  if (source.kind === 'screen') {
    return several
      ? l10n.getString('assistant-open-screen-of', { source: label })
      : l10n.getString('assistant-open-screen');
  }
  return several
    ? l10n.getString('assistant-open-report-of', { source: label })
    : l10n.getString('assistant-open-report');
}

interface SourceButtonsProps {
  sources: readonly AnswerSource[];
  /** The result ids the answer left rows out of (plan 108). */
  showMore?: readonly string[];
  /** The one print of the answer, chosen by the backend, or null for none (plan 108 3b). */
  print?: AnswerPrint | null | undefined;
}

export function SourceButtons({ sources, showMore = [], print = null }: SourceButtonsProps) {
  const { l10n } = useLocalization();
  const navigation = useAssistantNavigation();
  const [printing, setPrinting] = useState(false);
  const buttons = openable(sources);
  if (navigation === null || (buttons.length === 0 && print === null)) return null;
  // With several sources each button says which one it opens; with one, the plain words do.
  const several = buttons.length > 1;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-2">
        {print === null ? null : (
          <Button
            variant="primary"
            onClick={() => {
              setPrinting(true);
            }}
          >
            <Printer aria-hidden="true" className="size-icon-md" />
            {l10n.getString('assistant-print')}
          </Button>
        )}
        {buttons.map((source, index) => {
          const label = sourceLabel(source, l10n);
          const more = showMore.includes(source.result_id);
          const words = buttonText(source, label, several, more, l10n);
          return (
            // Two link-only sources of one kind share an empty `result_id`, so the place is in the key.
            <Button
              key={`${source.kind}-${source.result_id}-${String(index)}`}
              {...(several
                ? {
                    // The name says what the text says (the label is in the name), whatever the source is.
                    accessibleName: words,
                  }
                : {})}
              onClick={() => {
                navigation.openSource(source);
              }}
            >
              <FileText aria-hidden="true" className="size-icon-md" />
              {words}
            </Button>
          );
        })}
      </div>
      {print !== null && printing ? (
        <AnswerPrintBox
          print={print}
          onClose={() => {
            setPrinting(false);
          }}
        />
      ) : null}
    </div>
  );
}
