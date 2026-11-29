// بیک اپ (route /backup; PRD Section 20, FR-20.8, NFR-BAK-1 to NFR-BAK-15): the state of the
// backups, "back up now", the list of copies, restore with its confirm box, test restore, the
// backup key and the settings. Backups happen by themselves (FR-20.1); this screen is for looking,
// for a copy before something risky, and for getting the data back.
//
// Four states: loading, an error with a retry, and the screen (the list has its own empty state).
// Nothing here is worked out on the screen: every time, size and total is the backend's.

import { Localized, useLocalization } from '@fluent/react';
import { DatabaseBackup, FlaskConical } from 'lucide-react';
import { useCallback, useState } from 'react';
import { uiErrorOf } from '../../../shared/api';
import { useSingleFlight } from '../../../shared/hooks';
import {
  Button,
  ErrorNotice,
  ErrorState,
  ListPage,
  LoadingState,
  showToast,
} from '../../../shared/ui';
import { BackupListSection } from '../components/BackupListSection';
import { KeyPanel } from '../components/KeyPanel';
import { RestoreDialog } from '../components/RestoreDialog';
import { RunReportNotices } from '../components/RunReportNotices';
import { SettingsCard } from '../components/SettingsCard';
import { StatusCard } from '../components/StatusCard';
import { TestRestoreDialog } from '../components/TestRestoreDialog';
import { useBackupNow, useBackupStatus, useRetryBackups } from '../hooks';
import type { BackupRef, BackupRow, RunReport } from '../types';

export function BackupPage() {
  const { l10n } = useLocalization();
  const status = useBackupStatus();
  const now = useBackupNow();
  const retry = useRetryBackups();
  const flight = useSingleFlight();
  const [report, setReport] = useState<RunReport | null>(null);
  // Sends the copies that wait for the cloud now (plan 104); the result shows as for "back up now".
  // It stays the same function, so the list's columns, which hold its button, are made once.
  const { run } = flight;
  const { mutateAsync: sendWaiting } = retry;
  const retryNow = useCallback(() => {
    void run(
      () =>
        sendWaiting()
          .then(setReport)
          .catch(() => undefined),
      undefined,
    );
  }, [run, sendWaiting]);
  const [restoreRow, setRestoreRow] = useState<BackupRow | null>(null);
  // `undefined`: no test restore is open. `null`: test the newest copy.
  const [testTarget, setTestTarget] = useState<BackupRef | null | undefined>(undefined);

  if (status.isPending) return <LoadingState />;
  if (status.isError) {
    return (
      <ErrorState
        title={<Localized id="backup-load-failed" />}
        error={uiErrorOf(status.error)}
        onRetry={() => {
          void status.refetch();
        }}
      />
    );
  }
  const state = status.data;
  const busy = flight.busy || now.isPending || retry.isPending || state.running;
  const failed = now.error ?? retry.error;
  const nowError = failed === null ? null : uiErrorOf(failed);

  const backUpNow = () => {
    void flight.run(
      () =>
        now
          .mutateAsync({
            local: true,
            usb: state.usb_enabled,
            cloud: state.cloud_enabled,
          })
          .then((done) => {
            setReport(done);
            if (done.results.every((result) => result.ok)) {
              showToast('success', l10n.getString('backup-now-done'));
            }
          })
          // The refusal (a copy is already running) is shown on the screen.
          .catch(() => undefined),
      undefined,
    );
  };

  return (
    <ListPage
      titleId="backup-title"
      icon={DatabaseBackup}
      help={
        <Localized id="backup-help">
          <p />
        </Localized>
      }
      actions={
        <>
          <Button
            onClick={() => {
              setTestTarget(null);
            }}
          >
            <FlaskConical aria-hidden="true" className="size-icon-md" />
            <Localized id="backup-test-now" />
          </Button>
          <Button variant="primary" busy={busy} onClick={backUpNow}>
            <DatabaseBackup aria-hidden="true" className="size-icon-md" />
            <Localized id="backup-now" />
          </Button>
        </>
      }
    >
      {/* The screen scrolls in this area. The state is one row of chips, the copies fill the room
          that is left with their page buttons under them, and the settings come last. */}
      <div className="no-scrollbar flex min-h-0 flex-1 flex-col gap-3 overflow-auto">
        {nowError === null ? null : <ErrorNotice error={nowError} />}
        {report === null ? null : <RunReportNotices report={report} />}
        <KeyPanel status={state} />
        <StatusCard
          status={state}
          onTest={() => {
            setTestTarget(null);
          }}
        />
        <BackupListSection
          onRestore={setRestoreRow}
          onTest={(row) => {
            setTestTarget({ kind: row.kind, name: row.name });
          }}
          onBackupNow={backUpNow}
          onRetry={retryNow}
        />
        <SettingsCard />
      </div>
      {restoreRow === null ? null : (
        <RestoreDialog
          key={`${restoreRow.kind}:${restoreRow.name}`}
          row={restoreRow}
          keySet={state.key_set}
          onClose={() => {
            setRestoreRow(null);
          }}
        />
      )}
      {testTarget === undefined ? null : (
        <TestRestoreDialog
          key={testTarget === null ? 'newest' : `${testTarget.kind}:${testTarget.name}`}
          backup={testTarget}
          onClose={() => {
            setTestTarget(undefined);
          }}
        />
      )}
    </ListPage>
  );
}
