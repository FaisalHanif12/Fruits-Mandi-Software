// The cloud backup in the status bar (PRD FR-20.3, FR-20.6, NFR-BAK-10, FR-5.5, plan 104). Green with
// the day the cloud copy is fresh up to and when its upload was confirmed ("28-11-2026 تک ✓ (رات 1:08)"),
// amber while a copy waits or new entries are not backed up yet, red when the upload failed or the cloud
// copy is old, with the reason; or the words that a copy failed its check (FR-20.7). Colour always has
// an icon and words with it (NFR-USE-12). The whole item opens the backup screen. The state is the
// backend's: the screen works out nothing but which words to show.

import { Localized } from '@fluent/react';
import { CircleAlert, CircleDashed, Cloud, CloudUpload, type LucideIcon } from 'lucide-react';
import { TONE_CLASS, cloudWords, type CloudTone, type CloudWords } from '../cloud-words';
import { useBackupStatus } from '../hooks';
import type { BackupStatus } from '../types';
import { CloudStateText } from './CloudStateText';

interface BackupStatusItemProps {
  /** Opens the backup screen. */
  onOpen: () => void;
}

interface Shown {
  tone: CloudTone;
  /** The message of the whole line, when there is no state of a cloud copy to put in it. */
  messageId: string;
  /** The state of the cloud copy, put into `backup-bar-cloud`; null for the other lines. */
  words: CloudWords | null;
}

/** Which words the status bar shows for a state of the backups. */
export function statusBarWords(status: BackupStatus): Shown {
  // A copy that was made and then failed its check is the loudest thing to say (FR-20.7). The next
  // good copy of that place clears it.
  if (status.errors.some((item) => item.check_failed)) {
    return { tone: 'bad', messageId: 'backup-bar-check-failed', words: null };
  }
  if (status.cloud_state === 'off') {
    return { tone: 'quiet', messageId: 'layout-status-backup-none', words: null };
  }
  const words = cloudWords(status);
  return { tone: words.tone, messageId: 'backup-bar-cloud', words };
}

const ICONS: Record<CloudTone, LucideIcon> = {
  good: Cloud,
  warn: CloudUpload,
  bad: CircleAlert,
  quiet: CircleDashed,
};

export function BackupStatusItem({ onOpen }: BackupStatusItemProps) {
  const status = useBackupStatus();
  if (status.isPending) return null;
  const shown: Shown =
    status.data === undefined
      ? { tone: 'quiet', messageId: 'backup-bar-unknown', words: null }
      : statusBarWords(status.data);
  const Icon = ICONS[shown.tone];
  return (
    <button
      type="button"
      onClick={onOpen}
      data-cloud-state={status.data?.cloud_state ?? 'unknown'}
      data-cloud-tone={shown.tone}
      className={`flex min-h-target items-center gap-2 rounded-1 underline ${TONE_CLASS[shown.tone]}`}
    >
      <Icon aria-hidden="true" className="size-icon-sm shrink-0" />
      <Localized
        id={shown.messageId}
        {...(shown.words === null
          ? {}
          : { elems: { state: <CloudStateText words={shown.words} /> } })}
      >
        <span />
      </Localized>
    </button>
  );
}
