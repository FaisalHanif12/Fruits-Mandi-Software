// The words about the cloud copy (PRD FR-20.3, FR-20.6, NFR-BAK-10, plan 104): which message says its
// state, in which colour, up to which day it is fresh, and why it is not up to date. The state, the day,
// the time and the reason are the backend's; this file only chooses the words.

import { isoDayToDisplay, utcToLocalTime } from '../../shared/format';
import { clockPartsOf, clockVars } from '../../shared/edit';
import type { BackupStatus, CloudFailure, CloudState } from './types';

/** Green, amber, red, or nothing to say (the cloud copy is off). */
export type CloudTone = 'good' | 'warn' | 'bad' | 'quiet';

/** The text colour of each tone; the words and an icon always go with it (NFR-USE-12). */
export const TONE_CLASS: Record<CloudTone, string> = {
  good: 'text-money-in',
  warn: 'text-warn',
  bad: 'text-due',
  quiet: 'text-ink-muted',
};

const TONES: Record<CloudState, CloudTone> = {
  off: 'quiet',
  uploaded: 'good',
  uploading: 'quiet',
  waiting: 'warn',
  new_entries: 'warn',
  failed: 'bad',
  old: 'bad',
};

/**
 * Why a copy is not up to date: a reason of a failed upload or an error code, as the backend sends
 * them (`offline`, `ERR_DISK_FULL`). Every one has its own short words, with no technical terms.
 */
const PROBLEM_IDS: Partial<Record<string, string>> = {
  offline: 'backup-problem-offline',
  refused: 'backup-problem-refused',
  not_found: 'backup-problem-not-found',
  ERR_BACKUP_CLOUD_NOT_CONFIGURED: 'backup-problem-not-set-up',
  ERR_BACKUP_CLOUD_FAILED: 'backup-problem-cloud',
  ERR_BACKUP_KEY_NOT_SET: 'backup-problem-no-key',
  ERR_KEYSTORE_DENIED: 'backup-problem-keychain',
  ERR_DISK_FULL: 'backup-problem-disk-full',
  ERR_BACKUP_CHECK_FAILED: 'backup-problem-check',
  ERR_BACKUP_LOCAL_FAILED: 'backup-problem-local',
  ERR_BACKUP_USB_FAILED: 'backup-problem-usb',
};

/** The message that says a problem; one it does not know is still said to be a problem. */
export function problemMessageId(problem: string): string {
  return PROBLEM_IDS[problem] ?? 'backup-problem-other';
}

/** The problem of a failure: why the upload failed, else the code. */
export function failureProblem(failure: CloudFailure): string {
  return failure.reason ?? failure.code;
}

/**
 * The view of the cloud card (plan 111 I3). A copy being made and sent wins over the older state (the
 * screen knows it asked for one before the backend starts sending). No internet is not a failure,
 * because the copy is sent by itself when the internet is back; a copy that is already old stays red,
 * because 24 hours without a copy is a real problem (NFR-BAK-10).
 */
export function cardViewOf(status: BackupStatus, sending: boolean): CloudState {
  if (status.cloud_state === 'off') return 'off';
  if (sending) return 'uploading';
  if (status.cloud_state === 'failed' && status.cloud_failure?.reason === 'offline') {
    return 'waiting';
  }
  return status.cloud_state;
}

export interface CloudWords {
  tone: CloudTone;
  /** The words of the state (`backup-cloud-*`). */
  messageId: string;
  /** The day the cloud copy is fresh up to, DD-MM-YYYY, or empty. */
  day: string;
  /** When the upload was confirmed, as `edit-time` values ("1:08", the part of the day), or null. */
  time: Record<string, string> | null;
  /** The message of why the copy is not up to date, or null. */
  problemId: string | null;
}

/** The words of the cloud copy's state (the status bar and the backup screen say the same). */
export function cloudWords(status: BackupStatus): CloudWords {
  const day = status.cloud_fresh_day === null ? '' : isoDayToDisplay(status.cloud_fresh_day);
  const parts =
    status.last_cloud_at === null ? null : clockPartsOf(utcToLocalTime(status.last_cloud_at));
  const time = parts === null ? null : clockVars(parts);
  const problemId =
    status.cloud_failure === null ? null : problemMessageId(failureProblem(status.cloud_failure));
  const words = (messageId: string): CloudWords => ({
    tone: TONES[status.cloud_state],
    messageId,
    day,
    time,
    problemId,
  });
  switch (status.cloud_state) {
    case 'off':
      return { ...words('backup-state-off'), problemId: null };
    case 'uploaded':
      return words(
        day === '' || time === null ? 'backup-cloud-fresh-undated' : 'backup-cloud-fresh',
      );
    case 'uploading':
      return { ...words('backup-cloud-uploading'), problemId: null };
    case 'waiting':
      return words('backup-cloud-waiting');
    case 'new_entries':
      return words('backup-cloud-new-entries');
    case 'failed':
      return words('backup-cloud-failed');
    case 'old':
      return words(day === '' ? 'backup-cloud-never' : 'backup-cloud-old');
  }
}
