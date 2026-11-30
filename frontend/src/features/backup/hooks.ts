// The backup commands as hooks (Code Standards F6). The state of the backups is read about once a
// minute, every two seconds while a copy or a restore runs, and again after each action that
// changes it (plan 18: there is no progress event).

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { usePagedQuery } from '../../shared/hooks';
import {
  backupCloudCheck,
  backupKeyConfirm,
  backupKeyReveal,
  backupKeySetup,
  backupList,
  backupNow,
  backupRetryNow,
  backupRestore,
  backupRestorePreview,
  backupSettingsGet,
  backupSettingsSet,
  backupStatus,
  backupTestRestore,
} from './api';
import type {
  BackupCloudCheckInput,
  BackupKind,
  BackupNowInput,
  BackupRef,
  BackupSettingsInput,
  BackupStatus,
  KeyRevealInput,
  RestoreInput,
  TestRestoreInput,
} from './types';

export const BACKUP_STATUS_KEY = ['backup_status'] as const;
export const BACKUP_LIST_KEY = ['backup_list'] as const;
const SETTINGS_KEY = ['backup_settings'] as const;

/** How often the state is read: the status bar needs a fresh time about once a minute. */
export const STATUS_POLL_MS = 60_000;
/** While a copy or a restore runs, the screen follows it closely. */
export const STATUS_POLL_RUNNING_MS = 2_000;

/** How long to wait before the state is read again: sooner while a copy or a restore runs. */
export function statusPollMs(status: BackupStatus | undefined): number {
  return status?.running === true ? STATUS_POLL_RUNNING_MS : STATUS_POLL_MS;
}

/** The state of the backups. The status bar and the backup screen share this one query. */
export function useBackupStatus() {
  return useQuery({
    queryKey: BACKUP_STATUS_KEY,
    queryFn: backupStatus,
    refetchInterval: (query) => statusPollMs(query.state.data),
  });
}

/** The copies, one page at a time (Code Standards B31). `kind` null is all places. */
/** `showOthers` also lists the previous shop's and old copies (plan 105 4.10). */
export function useBackupList(kind: BackupKind | null, showOthers: boolean) {
  return usePagedQuery({
    screen: 'backup.list',
    queryKey: [...BACKUP_LIST_KEY, kind, showOthers],
    fetchPage: (offset, limit) => backupList({ kind, show_other_shops: showOthers, offset, limit }),
    rowsIn: (page) => page.rows.length,
    totalOf: (page) => page.total_count,
    keepPrevious: true,
  });
}

function useRefreshBackups() {
  const queryClient = useQueryClient();
  return async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: BACKUP_STATUS_KEY }),
      queryClient.invalidateQueries({ queryKey: BACKUP_LIST_KEY }),
    ]);
  };
}

export function useBackupNow() {
  const refresh = useRefreshBackups();
  return useMutation({
    mutationFn: (input: BackupNowInput) => backupNow(input),
    onSettled: refresh,
  });
}

/** Tries the copies that wait for the cloud again now (plan 104). */
export function useRetryBackups() {
  const refresh = useRefreshBackups();
  return useMutation({ mutationFn: backupRetryNow, onSettled: refresh });
}

/**
 * What a restore of one copy would do. Asked only while `ref` is set. The key is sent as typed, or
 * null. Nothing is kept: a preview is always read fresh.
 */
export function useRestorePreview(ref: BackupRef | null, key: string | null) {
  return useQuery({
    queryKey: ['backup_restore_preview', ref?.kind, ref?.name, key],
    queryFn: () => {
      if (ref === null) throw new Error('No copy chosen.');
      return backupRestorePreview({ backup: ref, key });
    },
    enabled: ref !== null,
    staleTime: 0,
    gcTime: 0,
  });
}

/**
 * Restores a copy. The Owner is signed out by the backend, and every cached answer belongs to the
 * old data, so everything is read again: who is signed in comes first, and the gate then shows the
 * sign-in screen.
 */
export function useRestore() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: RestoreInput) => backupRestore(input),
    onSuccess: () => queryClient.invalidateQueries(),
  });
}

export function useTestRestore() {
  const refresh = useRefreshBackups();
  return useMutation({
    mutationFn: (input: TestRestoreInput) => backupTestRestore(input),
    onSettled: refresh,
  });
}

export function useBackupSettings() {
  return useQuery({ queryKey: SETTINGS_KEY, queryFn: backupSettingsGet });
}

/** Looks into a cloud place before it is saved (plan 105). */
export function useCloudCheck() {
  return useMutation({ mutationFn: (input: BackupCloudCheckInput) => backupCloudCheck(input) });
}

export function useSaveBackupSettings() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ input, password }: { input: BackupSettingsInput; password: string | null }) =>
      backupSettingsSet(input, password),
    onSuccess: async (view) => {
      queryClient.setQueryData(SETTINGS_KEY, view);
      // The closing time is one of the shop hours (PRD FR-21.5).
      void queryClient.invalidateQueries({ queryKey: ['day_status'] });
      // New cloud details show the copies of that place.
      void queryClient.invalidateQueries({ queryKey: BACKUP_LIST_KEY });
      await queryClient.invalidateQueries({ queryKey: BACKUP_STATUS_KEY });
    },
  });
}

export function useMakeBackupKey() {
  const refresh = useRefreshBackups();
  return useMutation({ mutationFn: backupKeySetup, onSettled: refresh });
}

export function useConfirmBackupKey() {
  const refresh = useRefreshBackups();
  return useMutation({
    mutationFn: (key: string) => backupKeyConfirm({ key }),
    onSuccess: refresh,
  });
}

/**
 * Shows the backup key again (PRD FR-20.10 v1.54). The answer holds the key, so it is not kept in the cache:
 * `gcTime: 0` drops the finished call at once, and the dialog that asked keeps the key in its own state until it
 * closes.
 */
export function useRevealBackupKey() {
  return useMutation({
    mutationFn: (input: KeyRevealInput) => backupKeyReveal(input),
    gcTime: 0,
  });
}
