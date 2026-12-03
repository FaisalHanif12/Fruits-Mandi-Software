// What "back up now" could not do on this computer or the USB drive (PRD FR-20.8, plan 111 I3): one
// red line for each of those places that failed, with why, in the app language. A copy that worked
// needs no line (the toast and the cloud card say it), and the cloud is said by the cloud card. A
// failure that the state already lists under the card is not said twice.

import { Localized } from '@fluent/react';
import { ErrorMessage, Notice } from '../../../shared/ui';
import { kindId } from '../format';
import type { BackupStatus, RunReport, TargetResult } from '../types';

function isListed(result: TargetResult, status: BackupStatus): boolean {
  return status.errors.some((item) => item.kind === result.kind && item.code === result.code);
}

interface RunReportNoticesProps {
  report: RunReport;
  status: BackupStatus;
}

export function RunReportNotices({ report, status }: RunReportNoticesProps) {
  const failed = report.results.filter(
    (result) => !result.ok && result.kind !== 'cloud' && !isListed(result, status),
  );
  if (failed.length === 0) return null;
  return (
    <div className="flex flex-col gap-2">
      {failed.map((result) => (
        <Notice key={result.kind} tone="error">
          <span className="flex flex-wrap items-baseline gap-x-2">
            <Localized id={kindId(result.kind)}>
              <span className="type-label" />
            </Localized>
            <Localized id="backup-run-failed">
              <span />
            </Localized>
            {result.code === null ? null : (
              <ErrorMessage
                item={{ code: result.code, values: { reason: result.reason ?? 'other' } }}
              >
                <span className="text-ink-muted" />
              </ErrorMessage>
            )}
          </span>
        </Notice>
      ))}
    </div>
  );
}
