// What really needs the Owner's eye on the backup screen, under the cloud card (PRD FR-20.7,
// NFR-REL-11, plan 104, plan 111 I3). Nothing is drawn on a healthy page. A copy on this computer or
// the USB drive that failed, and any copy that failed its check, are red with why; a cloud upload that
// failed is said by the cloud card, not twice. The computer's clock being behind is amber. Two copies
// kept for a day is only worth knowing, so it is plain.

import { Localized } from '@fluent/react';
import { isoDayToDisplay, utcToLocalDisplay } from '../../../shared/format';
import { ErrorMessage, Notice, Num } from '../../../shared/ui';
import { kindId } from '../format';
import type { BackupStatus, StatusError } from '../types';

/** A cloud upload that failed is the card's to say; a copy that failed its check is not. */
function shownHere(problem: StatusError): boolean {
  return problem.kind !== 'cloud' || problem.check_failed;
}

export function StatusNotices({ status }: { status: BackupStatus }) {
  return (
    <>
      {status.errors.filter(shownHere).map((problem, index) => (
        <Notice key={`${problem.kind}-${problem.at}-${String(index)}`} tone="error">
          <span className="flex flex-wrap items-baseline gap-x-2">
            <Localized id={kindId(problem.kind)}>
              <span className="type-label" />
            </Localized>
            <ErrorMessage
              item={{ code: problem.code, values: { reason: problem.reason ?? 'other' } }}
            >
              <span />
            </ErrorMessage>
            <Num>{utcToLocalDisplay(problem.at)}</Num>
          </span>
        </Notice>
      ))}
      {/* The newest change was saved later than the clock shows now: the clock is behind (NFR-REL-11). */}
      {status.clock_behind ? (
        <Notice tone="warn">
          <Localized id="backup-clock-behind" />
        </Notice>
      ) : null}
      {/* Two copies kept for a day: a newer one that may not replace the older one (plan 104). */}
      {status.cloud_conflict_days.length === 0 ? null : (
        <Notice tone="info">
          <Localized
            id="backup-state-conflict"
            vars={{ days: status.cloud_conflict_days.map(isoDayToDisplay).join('، ') }}
            elems={{ num: <Num inherit /> }}
          >
            <span />
          </Localized>
        </Notice>
      )}
    </>
  );
}
