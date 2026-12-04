// The list of backups (PRD FR-20.8): date, place, size, whether it needs the key, and the result of
// its check, newest first, one page at a time (Code Standards B31). Enter (or a double click) on a row
// starts a restore; the buttons below do the same for the row that has focus, and test it. Four
// states: loading, an error with a retry, nothing yet (with a button), and the rows. A cloud that
// could not be reached is said in words, not hidden (the cloud copies are missing from the list).
// The cloud is the first choice, and the one shown while the cloud copy is on; the USB drive is offered
// only while the USB copy is on (plan 111 I3). While the Owner is asked to pick a copy to bring back
// (plan 105), a note says so and the focus is on the first row. Only this shop's copies are listed until the Owner switches on the previous shop's and
// old ones; while they are left out, a line says how many (plan 105 4.10).

import { Localized, useLocalization } from '@fluent/react';
import { DatabaseBackup, HardDriveDownload, History } from 'lucide-react';
import { useMemo, useState } from 'react';
import { uiErrorOf } from '../../../shared/api';
import { ListGrid, ListRegion, Pager, listHeightMode, useListPaging } from '../../../shared/grid';
import {
  Button,
  Card,
  Checkbox,
  EmptyState,
  ErrorState,
  InfoHint,
  LoadingState,
  Notice,
  Num,
  SegmentedControl,
  type SegmentedOption,
} from '../../../shared/ui';
import { backupColumns, backupRowId } from '../list-columns';
import { useBackupList } from '../hooks';
import type { BackupKind, BackupRow } from '../types';

export type KindChoice = BackupKind | 'all';
/** The cloud first: it is the copy that survives the shop (plan 111 I3). */
const CHOICES: readonly KindChoice[] = ['cloud', 'all', 'local', 'usb'];

interface BackupListSectionProps {
  /** The place shown. The screen holds it, so it can show the cloud copies to pick from. */
  choice: KindChoice;
  onChoice: (choice: KindChoice) => void;
  /** The USB copy is on: while it is off, the USB drive is not offered (plan 111 I3). */
  usbOn: boolean;
  /** The Owner is asked to pick a copy to bring back (plan 105). */
  pick: boolean;
  /** The previous shop's and old copies are listed too. Held by the screen, never remembered. */
  showOthers: boolean;
  onShowOthers: (show: boolean) => void;
  /** A restore of this copy was asked (Enter, a double click, or the button). */
  onRestore: (row: BackupRow) => void;
  /** A test restore of this copy was asked. */
  onTest: (row: BackupRow) => void;
  /** Make a copy now, for the empty state's button. */
  onBackupNow: () => void;
  /** Try the copies that wait for the cloud again now (plan 104). */
  onRetry: () => void;
}

export function BackupListSection({
  choice,
  onChoice,
  usbOn,
  pick,
  showOthers,
  onShowOthers,
  onRestore,
  onTest,
  onBackupNow,
  onRetry,
}: BackupListSectionProps) {
  const { l10n } = useLocalization();
  const [focusId, setFocusId] = useState<string | null>(null);
  const list = useBackupList(choice === 'all' ? null : choice, showOthers);
  const rows = useMemo(() => list.data?.pages.flatMap((page) => page.rows), [list.data]);
  const paging = useListPaging(list.pager);
  const columns = useMemo(() => backupColumns(onRetry), [onRetry]);
  const first = list.data?.pages[0];
  // Asked to pick one: the focus starts on the first copy, so he can choose with the keys.
  const firstRow = rows?.[0];
  const startRow = pick && firstRow !== undefined ? backupRowId(firstRow) : null;
  const focused = rows?.find((row) => backupRowId(row) === (focusId ?? startRow));

  const options: readonly SegmentedOption<KindChoice>[] = CHOICES.filter(
    (value) => value !== 'usb' || usbOn,
  ).map((value) => ({
    value,
    label: <Localized id={`backup-filter-${value}`} />,
  }));

  let body;
  if (rows === undefined && list.isPending) {
    body = <LoadingState />;
  } else if (list.isError && rows === undefined) {
    body = (
      <ErrorState
        title={<Localized id="backup-list-failed" />}
        error={uiErrorOf(list.error)}
        onRetry={() => {
          void list.refetch();
        }}
      />
    );
  } else if (rows?.length === 0) {
    body = (
      <EmptyState
        icon={DatabaseBackup}
        title={<Localized id="backup-list-empty" />}
        help={<Localized id="backup-list-empty-help" />}
        action={
          <Button variant="primary" onClick={onBackupNow}>
            <Localized id="backup-now" />
          </Button>
        }
      />
    );
  } else if (rows !== undefined) {
    body = (
      <>
        <ListRegion rowCount={rows.length}>
          <ListGrid<BackupRow>
            columns={columns}
            rows={rows}
            getRowId={backupRowId}
            labelId="backup-list-label"
            onOpen={onRestore}
            onFocusRow={setFocusId}
            focusRowId={focusId ?? startRow}
            heightMode={listHeightMode(rows.length)}
            isInactive={(row) => row.status === 'bad'}
            paging={paging}
          />
        </ListRegion>
        <div className="shrink-0">
          <Pager pager={list.pager} />
        </div>
      </>
    );
  }

  return (
    <Card compact fill icon={History} title={<Localized id="backup-list-title" />}>
      {/* The place choice and the two actions on the copy that has focus are one row; how to
          restore with the keys is behind the ⓘ (plan 38). */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <SegmentedControl<KindChoice>
          options={options}
          value={choice}
          onChange={onChoice}
          groupLabel={l10n.getString('backup-filter-label')}
        />
        {rows === undefined || rows.length === 0 ? null : (
          <div className="flex flex-wrap items-center gap-2">
            <Button
              variant="danger"
              disabled={focused === undefined}
              onClick={() => {
                if (focused !== undefined) onRestore(focused);
              }}
            >
              <HardDriveDownload aria-hidden="true" className="size-icon-md" />
              <Localized id="backup-restore-selected" />
            </Button>
            <Button
              disabled={focused === undefined}
              onClick={() => {
                if (focused !== undefined) onTest(focused);
              }}
            >
              <Localized id="backup-test-selected" />
            </Button>
            <InfoHint>
              <Localized id="backup-list-how">
                <p />
              </Localized>
            </InfoHint>
          </div>
        )}
      </div>
      <div className="flex flex-wrap items-center justify-between gap-x-4">
        <Checkbox
          checked={showOthers}
          onChange={onShowOthers}
          label={<Localized id="backup-show-other-shops" />}
        />
        {showOthers || first === undefined || first.hidden_other_count === 0 ? null : (
          <Localized
            id="backup-hidden-others"
            vars={{ count: first.hidden_other_count, copies: String(first.hidden_other_count) }}
            elems={{ num: <Num inherit /> }}
          >
            <p className="type-body text-ink-muted" data-hidden-copies="" />
          </Localized>
        )}
      </div>
      {pick ? (
        <Notice tone="info">
          <Localized id="backup-list-pick" />
        </Notice>
      ) : null}
      {/* No internet is not a fault of any copy: said plainly. */}
      {first?.cloud_reachable === false ? (
        <Notice tone="info">
          <Localized id="backup-list-cloud-unreachable" />
        </Notice>
      ) : null}
      {body}
    </Card>
  );
}
