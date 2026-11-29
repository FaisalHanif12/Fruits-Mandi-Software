// The day of the day book (PRD FR-19.18), as one slim row: "پچھلا دن", the date as the heading with
// whether the day is open or closed (and a button back to today), and "اگلا دن". The next button stops
// at today and the previous one at the first day with an entry; each says why when it is off (its tip
// and its description). With focus on the row the arrow keys move a day the way the text reads
// (PRD FR-7.13); Page Up and Page Down are the page's own. A day and its state come from the backend.

import { Localized, useLocalization } from '@fluent/react';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useId, type KeyboardEvent } from 'react';
import { addDays, isoToDisplayDate } from '../../../shared/format';
import { SHORTCUTS, elementDirection, readingStep } from '../../../shared/keyboard';
import { Button, RUNNING_NUMBER, STATUS_CLOSED, STATUS_OPEN, StatusChip } from '../../../shared/ui';

interface DayBarProps {
  /** The day shown, `YYYY-MM-DD`. */
  day: string;
  /** Today, `YYYY-MM-DD`. */
  today: string;
  /** The first day with an entry, or null while it is not known (or there is none). */
  first: string | null;
  /** Open or closed, or null while the day is on its way. */
  dayOpen: boolean | null;
  onMove: (day: string) => void;
}

export function DayBar({ day, today, first, dayOpen, onMove }: DayBarProps) {
  const { l10n } = useLocalization();
  const earlierId = useId();
  const laterId = useId();
  const canNearer = day < today;
  const canBack = first === null || day > first;
  const state = dayOpen === true ? STATUS_OPEN : STATUS_CLOSED;
  const earlier = () => {
    if (canBack) onMove(addDays(day, -1));
  };
  const later = () => {
    if (canNearer) onMove(addDays(day, 1));
  };
  const onKeys = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey) return;
    const step = readingStep(event.key, elementDirection(event.currentTarget));
    if (step === null) return;
    event.preventDefault();
    if (step === 'toStart') earlier();
    else later();
  };
  return (
    <div
      role="group"
      aria-label={l10n.getString('roznamcha-day-nav-label')}
      onKeyDown={onKeys}
      className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2"
      data-day-bar=""
    >
      <Button
        shortcut={SHORTCUTS.pastEarlier}
        disabled={!canBack}
        title={
          canBack ? isoToDisplayDate(addDays(day, -1)) : l10n.getString('roznamcha-first-day-note')
        }
        {...(canBack ? {} : { describedBy: earlierId })}
        onClick={earlier}
      >
        <ChevronLeft aria-hidden="true" className="size-icon-md rtl:rotate-180" />
        <Localized id="period-date-earlier" />
      </Button>
      <div className="flex flex-wrap items-center justify-center gap-x-3">
        <h2 className="type-section text-ink">
          <Localized
            id="roznamcha-day-title"
            vars={{ date: isoToDisplayDate(day) }}
            elems={RUNNING_NUMBER}
          >
            <span />
          </Localized>
        </h2>
        {dayOpen === null ? null : (
          <StatusChip tone={state.tone} icon={state.icon}>
            <Localized id={dayOpen ? 'roznamcha-day-open' : 'roznamcha-day-closed'} />
          </StatusChip>
        )}
        {canNearer ? (
          <Button
            variant="ghost"
            onClick={() => {
              onMove(today);
            }}
          >
            <Localized id="period-date-latest-button" />
          </Button>
        ) : null}
      </div>
      <Button
        shortcut={SHORTCUTS.pastLater}
        disabled={!canNearer}
        title={
          canNearer ? isoToDisplayDate(addDays(day, 1)) : l10n.getString('period-date-latest-note')
        }
        {...(canNearer ? {} : { describedBy: laterId })}
        onClick={later}
      >
        <Localized id="period-date-later" />
        <ChevronRight aria-hidden="true" className="size-icon-md rtl:rotate-180" />
      </Button>
      {canBack ? null : (
        <span id={earlierId} className="sr-only">
          {l10n.getString('roznamcha-first-day-note')}
        </span>
      )}
      {canNearer ? null : (
        <span id={laterId} className="sr-only">
          {l10n.getString('period-date-latest-note')}
        </span>
      )}
    </div>
  );
}
