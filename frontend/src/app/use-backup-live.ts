// The backup state changes on the screen by itself (plan 104 Section 10): the backend sends
// `backup_state_changed` with the new state, and the status bar, the backup screen and the bell read it
// at once, so red turns green the moment the upload is confirmed, with no reload. The minute poll of the
// state stays as a safety net.

import { useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import type { BackupStatus } from '../bindings/BackupStatus';
import { BACKUP_LIST_KEY, BACKUP_STATUS_KEY } from '../features/backup';
import { ATTENTION_KEY, DASHBOARD_KEY } from '../features/dashboard';
import { listenEvent } from '../shared/api';

export const BACKUP_STATE_EVENT = 'backup_state_changed';

/** True when the event carries the whole state, so it can be shown as it is. */
function isBackupStatus(value: unknown): value is BackupStatus {
  return (
    typeof value === 'object' &&
    value !== null &&
    'cloud_state' in value &&
    'errors' in value &&
    'last_cloud_at' in value
  );
}

export function useBackupLive(): void {
  const queryClient = useQueryClient();
  useEffect(() => {
    let stop: (() => void) | null = null;
    let gone = false;
    void listenEvent(BACKUP_STATE_EVENT, (payload) => {
      if (isBackupStatus(payload)) queryClient.setQueryData(BACKUP_STATUS_KEY, payload);
      else void queryClient.invalidateQueries({ queryKey: BACKUP_STATUS_KEY });
      // The copies, and the old-backup line of the bell and the dashboard.
      void queryClient.invalidateQueries({ queryKey: BACKUP_LIST_KEY });
      void queryClient.invalidateQueries({ queryKey: ATTENTION_KEY });
      void queryClient.invalidateQueries({ queryKey: DASHBOARD_KEY });
    }).then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, [queryClient]);
}
