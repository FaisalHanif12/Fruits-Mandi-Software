// The amber line above the status bar while this computer's clock is behind: the newest change in the
// books was saved later than the clock shows now (NFR-REL-11, plan 104 Section 15.3). The backend
// decides; the line reads the same backup state as the bar.

import { Localized } from '@fluent/react';
import { CalendarClock } from 'lucide-react';
import { useBackupStatus } from '../hooks';

export function ClockBehindLine() {
  const status = useBackupStatus();
  if (status.data?.clock_behind !== true) return null;
  return (
    <p
      className="flex items-center justify-center gap-1 border-b border-border px-4 text-warn"
      data-clock-behind=""
    >
      <CalendarClock aria-hidden="true" className="size-icon-sm" />
      <Localized id="backup-clock-behind-short">
        <span />
      </Localized>
    </p>
  );
}
