// What other modules may use from the backup module (Tech Stack 5.3): the status bar item and its
// words, the state of the backups, the window-close overlay, and the key card of the first-run
// wizard's key step, and the books table the restore pages of a new computer reuse (plan 56).
export { BackupExitOverlay } from './components/BackupExitOverlay';
export { problemMessageId } from './cloud-words';
export { BackupKeyCard } from './components/BackupKeyCard';
export { CatchUpNotice } from './components/CatchUpNotice';
export { BackupStatusItem, statusBarWords } from './components/BackupStatusItem';
export { TotalsTable } from './components/TotalsTable';
export { sizeText } from './format';
export { ClockBehindLine } from './components/ClockBehindLine';
export { BACKUP_LIST_KEY, BACKUP_STATUS_KEY, useBackupNow, useBackupStatus } from './hooks';
export { useBackupKeyStore } from './key-store';
