// The columns of the list of backups (PRD FR-20.8, plan 104): the shop day of a USB or cloud copy
// (the cloud keeps one a day), when it was made, where, how big, whether it needs the key, and its
// state. A copy that waits for the cloud says its tries and the last reason, with a button to try again
// now. Times are shown in Pakistan time (Code Standards G9). The state is written in words, because
// colour is never the only signal (NFR-USE-12). Less used columns come with the wider layout steps, so
// the list never scrolls sideways (NFR-USE-15, Code Standards F22).

import { createElement } from 'react';
import { isoDayToDisplay, utcToLocalDisplay } from '../../shared/format';
import type { ListColumn, ListContext } from '../../shared/grid';
import { WaitingCell } from './components/WaitingCell';
import { problemMessageId } from './cloud-words';
import { kindId, sizeText } from './format';
import type { BackupRow } from './types';

/** The ID of a row: a file name can be the same in two places (USB and cloud). */
export function backupRowId(row: Pick<BackupRow, 'kind' | 'name'>): string {
  return `${row.kind}:${row.name}`;
}

/**
 * A waiting copy whose file is damaged: the backend skips it, and it leaves by itself once a later
 * upload holds its data. Trying again cannot send it (plan 104).
 */
function isDamaged(row: BackupRow): boolean {
  return row.status === 'waiting' && row.last_code === 'ERR_BACKUP_CHECK_FAILED';
}

/** "3 tries: no internet" for a copy that waits, with the last reason when there is one. */
export function waitingText(row: BackupRow, text: ListContext['text']): string {
  if (row.status !== 'waiting') return '';
  if (isDamaged(row)) return text('backup-waiting-damaged');
  const tries = text('backup-waiting-tries', { count: row.attempts ?? 0 });
  const problem = row.last_reason ?? row.last_code;
  return problem === null ? tries : `${tries} · ${text(problemMessageId(problem))}`;
}

/** The place of a copy, with whose it is when it is not this shop's (plan 105 4.10). */
export function placeText(row: BackupRow, text: ListContext['text']): string {
  const place = text(kindId(row.kind));
  return row.shop === 'this' ? place : `${place} · ${text(`backup-row-shop-${row.shop}`)}`;
}

/** The columns; `onRetry` tries the waiting copies again now (plan 104). Their widths fit 1024. */
export function backupColumns(onRetry: () => void): readonly ListColumn<BackupRow>[] {
  return [
    {
      field: 'day',
      type: 'date',
      headerId: 'backup-col-day',
      value: (row) => (row.shop_day === null ? '' : isoDayToDisplay(row.shop_day)),
    },
    {
      field: 'created',
      type: 'datetime',
      headerId: 'backup-col-created',
      value: (row) => utcToLocalDisplay(row.created_at),
    },
    {
      field: 'kind',
      type: 'short',
      headerId: 'backup-col-place',
      wrap: true,
      value: (row, { text }) => placeText(row, text),
    },
    {
      field: 'size',
      type: 'count',
      headerId: 'backup-col-size',
      value: (row, { text }) => sizeText(row.size_bytes, text),
    },
    {
      field: 'status',
      type: 'status',
      headerId: 'backup-col-status',
      wrap: true,
      value: (row, { text }) => text(`backup-status-${row.status}`),
    },
    {
      field: 'waiting',
      type: 'text',
      headerId: 'backup-col-waiting',
      grow: true,
      wrap: true,
      value: (row, { text }) => waitingText(row, text),
      // Only a waiting copy has the detail, with its button unless its file is damaged; the cell of any
      // other copy is empty.
      control: {
        render: (row, { text }) =>
          row.status === 'waiting'
            ? createElement(WaitingCell, {
                text: waitingText(row, text),
                onRetry: isDamaged(row) ? null : onRetry,
              })
            : null,
        onSpace: (row) => {
          if (row.status === 'waiting' && !isDamaged(row)) onRetry();
        },
      },
    },
    {
      field: 'locked',
      type: 'status',
      headerId: 'backup-col-locked',
      from: 'normal',
      value: (row, { text }) => text(row.encrypted ? 'backup-locked-yes' : 'backup-locked-no'),
    },
    {
      field: 'name',
      type: 'code',
      headerId: 'backup-col-name',
      from: 'wide',
      grow: true,
      value: (row) => row.name,
    },
  ];
}
