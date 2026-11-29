// The frame of every screen after login (PRD FR-5.2 to FR-5.6): the main menu on the start side,
// the top bar, the screen and the status bar. The second menu of an area (بکری, روکڑ) is not a panel of the
// frame: it is the row of tabs in the title row of the screen (PRD FR-5.3, v1.56, plan 93), given to the screen
// here with `sectionTabs`. The shell registers the menu and the screen for the arrow keys (PRD FR-7.17), and
// mounts the text size keys once.

import type { ReactNode } from 'react';
import { AssistantButton, AssistantDock } from '../../features/assistant';
import { PartyReportLinks } from '../../features/reports';
import type { VoucherSearchHit } from '../../shared/accounts';
import { useFocusRegion } from '../../shared/keyboard';
import { SectionTabsProvider, useWorkAreaStore } from '../../shared/ui';
import { StatusBar, type DayState, type ShopHoursOver } from './StatusBar';
import { TopBar } from './TopBar';
import { useTextSize } from './text-size';

interface AppShellProps {
  /** The main menu, the top bar's neighbour on the start side. */
  nav: ReactNode;
  /** The row of tabs of the area the screen belongs to (بکری, روکڑ), drawn in the title row of the screen. */
  sectionTabs?: ReactNode;
  userName: string;
  onLock: () => void;
  /** The user menu's "show the guide" (PRD FR-7.12). */
  onGuide: () => void;
  /** A result of the top bar's search was chosen: open that account. */
  onOpenAccount: (id: number) => void;
  /** A result of the top bar's search was chosen: open that بکری. */
  onOpenBikri: (id: number) => void;
  /** A result of the top bar's search was chosen: open that voucher. */
  onOpenVoucher: (hit: VoucherSearchHit) => void;
  date: string;
  day: DayState | null;
  /** The last closed day as DD-MM-YYYY, or null (PRD FR-21.1). */
  closedUpTo?: string | null;
  /** The state of the day opens the screen where days are closed and reopened. */
  onOpenDay?: () => void;
  /** The shop hours while it is outside them (PRD FR-21.5): the status bar says so. */
  shopHoursOver?: ShopHoursOver | null;
  /** The warning that the computer's clock is behind, above the status bar (NFR-REL-11). */
  clockNotice?: ReactNode;
  /** The last good cloud backup for the status bar (PRD NFR-BAK-10). */
  backup?: ReactNode;
  /** The Back button for a page that was opened from another page (plan 78 F1); the top bar shows it. */
  back?: ReactNode;
  children: ReactNode;
}

export function AppShell({
  nav,
  sectionTabs = null,
  userName,
  onLock,
  onGuide,
  onOpenAccount,
  onOpenBikri,
  onOpenVoucher,
  date,
  day,
  closedUpTo = null,
  onOpenDay,
  shopHoursOver = null,
  clockNotice,
  backup,
  back,
  children,
}: AppShellProps) {
  useTextSize();
  const screen = useFocusRegion<HTMLElement>('screen');
  // The Index form a picker opens is drawn over the screen, in this slot (shared/ui/work-area.ts).
  const setSlot = useWorkAreaStore((state) => state.setSlot);
  // The shell is exactly as tall as the window and never scrolls itself; each screen scrolls in
  // its own area. Without the clip, Gulzar's tall letter metrics in the status bar pushed the page
  // 8 px past the window (D1+D2 review, finding 29).
  return (
    <div className="flex h-screen flex-col overflow-hidden bg-bg text-ink">
      <div className="flex min-h-0 flex-1">
        {nav}
        <div className="flex min-w-0 flex-1 flex-col">
          <TopBar
            userName={userName}
            onLock={onLock}
            onGuide={onGuide}
            onOpenAccount={onOpenAccount}
            onOpenBikri={onOpenBikri}
            onOpenVoucher={onOpenVoucher}
            back={back}
          />
          {/* The Index form of a picker's "add" button is drawn over the screen, in the slot below
              (shared/ui/work-area.ts). */}
          <div className="relative flex min-h-0 flex-1 flex-col">
            {/* The screen runs down to the status bar. The round launcher floats over its end corner, so the
                bottom padding of the screen is as tall as the launcher and its gaps (`pb-corner`): the last
                row of any screen can scroll clear of it and nothing is left under it (plan 52, changed
                after Umar's own test: no empty band under the content). */}
            {/* `relative` makes the screen the containing block of the hidden native <select> that
                Radix Select keeps beside each drop-down. Without it that element sits against the
                window, outside this scroll area, and the whole page scrolled (finding 29). */}
            <main
              ref={screen}
              className="no-scrollbar relative min-h-0 flex-1 scroll-pb-strip overflow-auto px-6 pt-6 pb-corner short:pt-2 wide:mx-auto wide:w-full wide:max-w-page"
            >
              {/* Run B, plan 20 (FR-7.65): the party card's ledger and statement buttons open here. */}
              <SectionTabsProvider value={sectionTabs}>
                <PartyReportLinks>{children}</PartyReportLinks>
              </SectionTabsProvider>
            </main>
            <div ref={setSlot} className="pointer-events-none absolute inset-0 z-40" />
          </div>
        </div>
      </div>
      {/* Plans 49 and 51 (ask the app): the round launcher and its chat window. This wrapper is as tall as
          nothing and sits on the top edge of the status bar; the launcher and the window are placed
          from that edge at the end side and grow upward over the screen. They are mounted once so they
          stay across screens (PRD FR-7.73). */}
      <div className="relative z-20 h-0 shrink-0">
        <AssistantDock />
      </div>
      <StatusBar
        userName={userName}
        date={date}
        day={day}
        closedUpTo={closedUpTo}
        shopHoursOver={shopHoursOver}
        clockNotice={clockNotice}
        {...(onOpenDay === undefined ? {} : { onOpenDay })}
        backup={backup}
        assistant={<AssistantButton />}
      />
    </div>
  );
}
