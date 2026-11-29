// The bar at the bottom of every screen (PRD FR-5.5, design system 6): the user, today's date,
// the state of the day, a notice while it is outside the shop hours (PRD FR-21.5) or while the
// computer's clock is behind (NFR-REL-11), and the last cloud backup. Colour always has a word and an icon with it (NFR-USE-12). The date arrives as DD-MM-YYYY
// text from the backend.

import { Localized } from '@fluent/react';
import { Check, Clock, Lock } from 'lucide-react';
import type { ReactNode } from 'react';
import { Num, ScriptText, useShopTimeText } from '../../shared/ui';

export type DayState = 'open' | 'closed';

/** The shop hours, `HH:MM`, given only while it is outside them. */
export interface ShopHoursOver {
  opening: string;
  closing: string;
}

interface StatusBarProps {
  userName: string;
  /** Today's date as DD-MM-YYYY, from the backend. Empty until it has arrived. */
  date: string;
  /** Null until the backend has said. */
  day: DayState | null;
  /** The last closed day as DD-MM-YYYY, or null when no day is closed (PRD FR-21.1). */
  closedUpTo?: string | null;
  /** The day state opens the screen where days are closed and reopened. */
  onOpenDay?: () => void;
  /** While it is outside the shop hours: the hours to name in the notice (PRD FR-21.5). */
  shopHoursOver?: ShopHoursOver | null;
  /** The warning that the computer's clock is behind, drawn by the backup module (NFR-REL-11). */
  clockNotice?: ReactNode;
  /**
   * The last good cloud backup, drawn by the backup module (PRD FR-20.6, NFR-BAK-10). Without it
   * (a screen with no backend, the component gallery) the bar says the backup is not set up.
   */
  backup?: ReactNode;
  /**
   * The button "سوال پوچھیں F1" that opens the question panel, with the day's count (PRD FR-5.5,
   * FR-7.73), drawn by the assistant module. Without it (a screen with no shell, the gallery) the bar
   * simply has no such button.
   */
  assistant?: ReactNode;
}

export function StatusBar({
  userName,
  date,
  day,
  closedUpTo = null,
  onOpenDay,
  shopHoursOver = null,
  clockNotice = null,
  backup,
  assistant,
}: StatusBarProps) {
  return (
    <footer
      // A dropdown list never goes under the status bar (shared/ui/dropdown-position.ts, plan 86).
      data-dropdown-avoid=""
      className="type-body shrink-0 border-t border-border bg-surface-sunken text-ink"
    >
      {/* A line of its own, so the items below keep their room at every width, in both languages. */}
      {shopHoursOver === null ? null : <ShopHoursLine hours={shopHoursOver} />}
      {clockNotice}
      {/* Each item stays on one line; only the backup words may take a second line when the window is
          narrow, so nothing else is squeezed (NFR-USE-16). */}
      <div className="flex min-h-statusbar items-center gap-3 px-4 whitespace-nowrap normal:gap-5">
        <Localized
          id="layout-status-user"
          vars={{ name: userName }}
          elems={{ name: <ScriptText /> }}
        >
          <span />
        </Localized>
        {date === '' ? null : (
          <Localized id="layout-status-date" vars={{ date }} elems={{ num: <Num /> }}>
            <span />
          </Localized>
        )}
        {day === null ? null : <DayStatusItem day={day} onOpenDay={onOpenDay} />}
        {closedUpTo === null ? null : (
          <Localized
            id="layout-status-closed-up-to"
            vars={{ date: closedUpTo }}
            elems={{ num: <Num /> }}
          >
            <span />
          </Localized>
        )}
        <span className="flex-1" />
        {assistant}
        <div className="flex min-w-0 justify-end text-end whitespace-normal">
          {backup ?? (
            <span className="flex items-center gap-2">
              <span aria-hidden="true" className="size-2 rounded-full bg-border-control" />
              <Localized id="layout-status-backup-none" />
            </span>
          )}
        </div>
      </div>
    </footer>
  );
}

/** The state of the day with its icon and word; a button when it can open the day screen. */
function DayStatusItem({ day, onOpenDay }: { day: DayState; onOpenDay: (() => void) | undefined }) {
  const content =
    day === 'open' ? (
      <>
        <Check aria-hidden="true" className="size-icon-sm" />
        <Localized id="layout-status-day-open" />
      </>
    ) : (
      <>
        <Lock aria-hidden="true" className="size-icon-sm" />
        <Localized id="layout-status-day-closed" />
      </>
    );
  const tone = day === 'open' ? 'text-money-in' : 'text-warn';
  if (onOpenDay === undefined) {
    return <span className={`flex items-center gap-1 ${tone}`}>{content}</span>;
  }
  return (
    <button
      type="button"
      onClick={onOpenDay}
      className={`flex min-h-target items-center gap-1 rounded-1 underline ${tone}`}
    >
      {content}
    </button>
  );
}

/** The amber line outside the shop hours: a save now asks for a reason and the sign (PRD FR-21.5). */
function ShopHoursLine({ hours }: { hours: ShopHoursOver }) {
  const shopTime = useShopTimeText();
  return (
    <p
      className="flex items-center justify-center gap-1 border-b border-border px-4 text-warn"
      data-shop-hours-over=""
    >
      <Clock aria-hidden="true" className="size-icon-sm" />
      <Localized
        id="common-after-hours-title"
        vars={{ opening: shopTime(hours.opening), closing: shopTime(hours.closing) }}
      >
        <span />
      </Localized>
    </p>
  );
}
