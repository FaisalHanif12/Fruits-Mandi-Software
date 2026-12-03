//! The catch-up (PRD FR-20.3 v1.62, plan 104 Sections 6 and 8): when a day with entries has no
//! cloud copy, or changed after its copy, because the laptop was shut, died or was not closed
//! properly, that copy is made before the first save of the next shop day. It has two steps:
//! [`BackupService::catch_up_snapshot`], which every save waits for (a few seconds), and
//! [`BackupService::finish_catch_up`], which checks, locks and uploads while saving goes on.
//! A snapshot is kept until its copy is queued, and each missed day with entries gets its own: a
//! catch-up stuck into the next day does not cost the day in between its copy (Section 15.3).
//! If the snapshot fails, saves go on (the books on the laptop are safe) and it is tried again
//! every 10 minutes.

use std::fs;
use std::path::PathBuf;
use std::sync::TryLockError;
use std::sync::atomic::Ordering;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use mandi_db::backup_marks;
use mandi_db::clock::format_utc;

use crate::api::RunReport;
use crate::daily::{
    CopyDay, Coverage, covered_by_any, first_missing, opening_minutes, read_snapshot_books,
};
use crate::error::BackupError;
use crate::io::remove_quietly;
use crate::label::shop_day_of;
use crate::model::BackupKind;
use crate::names::{bundle_name, parse_stamp, stamp};
use crate::service::{BackupService, lock, usb_present};
use crate::settings::BackupSettings;
use crate::snapshot::{inspect, snapshot_copy};

/// A catch-up that failed is tried again after this long.
pub const CATCH_UP_RETRY_MINUTES: i64 = 10;
/// Where the catch-up snapshot waits, apart from the scratch folder that every run empties.
const CATCH_UP_DIR: &str = "catchup";

/// What the saves queue on while a catch-up snapshot is taken.
#[derive(Debug, Default)]
pub(crate) struct CatchGate {
    /// The shop day already found to need no new snapshot: nothing saved later today can.
    clear_day: Option<NaiveDate>,
    /// When the waiting snapshots were last tried.
    last_try: Option<DateTime<Utc>>,
    /// When a snapshot last failed, or one turned out broken.
    snapshot_failed: Option<DateTime<Utc>>,
    /// The waiting snapshots are about to be finished, or are being finished.
    pending: bool,
}

/// What a catch-up has to do now.
enum Wanted {
    Nothing,
    /// A missed day is in no cloud copy and in no waiting snapshot: take one before the save.
    Snapshot,
    /// Only the waiting snapshots are to be tried again.
    Retry,
}

/// Catch-up snapshots waiting to be checked, locked and uploaded.
#[derive(Debug)]
pub struct CatchUp {
    started_at: String,
}

/// One whole snapshot on disk.
struct Waiting {
    path: PathBuf,
    name_stamp: String,
    created_at: String,
}

impl BackupService {
    fn catch_up_dir(&self) -> PathBuf {
        self.config.backups_dir.join(CATCH_UP_DIR)
    }

    /// The whole snapshots not yet queued (also those left by a crash), the oldest first.
    fn waiting_snapshots(&self) -> Vec<Waiting> {
        let Ok(entries) = fs::read_dir(self.catch_up_dir()) else {
            return Vec::new();
        };
        let mut found: Vec<Waiting> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let name_stamp = name.strip_prefix("snapshot-")?.strip_suffix(".db")?;
                let made = parse_stamp(&bundle_name(name_stamp))?;
                Some(Waiting {
                    path: entry.path(),
                    name_stamp: name_stamp.to_owned(),
                    created_at: format_utc(made),
                })
            })
            .collect();
        found.sort_by(|a, b| a.name_stamp.cmp(&b.name_stamp));
        found
    }

    /// Today's shop day, and whether an earlier one has a change that is in no cloud copy and in
    /// no waiting snapshot. `clear` is a day already found to have none: for it nothing is looked
    /// for again.
    fn earlier_day_missing(
        &self,
        clear: Option<NaiveDate>,
    ) -> Result<(NaiveDate, bool), BackupError> {
        let state = self.state_copy();
        let now = self.now();
        let (opening, today) = self.db.read(|conn| {
            let opening = opening_minutes(conn);
            Ok::<_, BackupError>((opening, shop_day_of(now, opening)))
        })?;
        if clear == Some(today) {
            return Ok((today, false));
        }
        // How far the newest waiting snapshot goes.
        let kept = self
            .waiting_snapshots()
            .iter()
            .filter_map(|w| read_snapshot_books(&w.path).ok())
            .map(|books| books.marks.data_mark)
            .max();
        let covered = covered_by_any(&state, state.restore_generation);
        let missing = self.db.read(|conn| {
            let first = match kept {
                Some(kept) => {
                    let copied = match &covered {
                        Coverage::Mark(mark) => *mark,
                        _ => 0,
                    };
                    backup_marks::first_change_after(conn, kept.max(copied))?
                }
                None => first_missing(conn, &covered)?,
            };
            Ok::<_, BackupError>(first)
        })?;
        let missing = missing
            .and_then(|at| DateTime::parse_from_rfc3339(&at).ok())
            .is_some_and(|at| shop_day_of(at.with_timezone(&Utc), opening) < today);
        Ok((today, missing))
    }

    /// True when `last` is within the last 10 minutes. A time later than now was noted while the
    /// clock was wrong (plan 104 #4), so it does not count.
    fn just_now(&self, last: Option<DateTime<Utc>>) -> bool {
        last.is_some_and(|last| {
            let now = self.now();
            last <= now && now - last < Duration::minutes(CATCH_UP_RETRY_MINUTES)
        })
    }

    fn catch_up_wanted(&self, gate: &mut CatchGate) -> Wanted {
        if !self.settings().is_ok_and(|s| s.cloud_enabled) {
            return Wanted::Nothing;
        }
        match self.earlier_day_missing(gate.clear_day) {
            // A new day's snapshot cannot wait for the retry time: the next save would be in it.
            Ok((_, true)) if !self.just_now(gate.snapshot_failed) => return Wanted::Snapshot,
            Ok((_, true)) => {}
            Ok((today, false)) => gate.clear_day = Some(today),
            Err(error) => tracing::warn!("cannot tell whether a catch-up is due: {error}"),
        }
        if gate.pending || self.just_now(gate.last_try) || self.waiting_snapshots().is_empty() {
            return Wanted::Nothing;
        }
        Wanted::Retry
    }

    /// True when a save should wait: a catch-up is due, or another caller is deciding that or
    /// taking its snapshot now. It never waits itself.
    pub fn catch_up_due(&self) -> bool {
        let wanted = match self.catch_gate.try_lock() {
            Ok(mut gate) => self.catch_up_wanted(&mut gate),
            Err(TryLockError::Poisoned(poisoned)) => {
                self.catch_up_wanted(&mut poisoned.into_inner())
            }
            // Someone is deciding or taking the snapshot: the save waits on the gate, so it
            // can never slip into the snapshot (plan 104 Section 15 #7).
            Err(TryLockError::WouldBlock) => return true,
        };
        !matches!(wanted, Wanted::Nothing)
    }

    /// Step 1: takes the snapshot of an earlier day's books, if one is due. Every save calls this
    /// before it writes, so no save of the new day is in the snapshot; a second caller waits here
    /// until the first one's snapshot is done. `Ok(None)` means nothing to do.
    ///
    /// # Errors
    /// The snapshot failed (for example a full disk). It is recorded for the status bar and the
    /// attention list; the caller's save goes on.
    pub fn catch_up_snapshot(&self) -> Result<Option<CatchUp>, BackupError> {
        let mut gate = lock(&self.catch_gate);
        let take = match self.catch_up_wanted(&mut gate) {
            Wanted::Nothing => return Ok(None),
            Wanted::Snapshot => true,
            Wanted::Retry => false,
        };
        let made = self.now();
        gate.last_try = Some(made);
        self.catching_up.store(true, Ordering::SeqCst);
        if take {
            let path = self
                .catch_up_dir()
                .join(format!("snapshot-{}.db", stamp(made)));
            if let Err(error) = snapshot_copy(&self.db, &path, self.parts.disk.as_ref()) {
                gate.snapshot_failed = Some(made);
                self.catching_up.store(false, Ordering::SeqCst);
                tracing::error!("the catch-up snapshot failed: {error}");
                self.record_failure(BackupKind::Cloud, error.code, false, None);
                return Err(error);
            }
        }
        gate.pending = true;
        Ok(Some(CatchUp {
            started_at: format_utc(made),
        }))
    }

    /// Step 2: checks each waiting snapshot, the oldest first, locks it and sends it to the USB
    /// drive (when plugged in) and the cloud, through the queue. It waits for a running backup
    /// first. A snapshot is kept, and tried again every 10 minutes, until a cloud copy of it is
    /// safe in the queue (plan 104 Section 15 #2): without it the missed day would be lost.
    pub fn finish_catch_up(&self, pending: CatchUp) -> RunReport {
        let mut broken = false;
        let report = {
            let _busy = self.wait_busy();
            let mut report = RunReport {
                started_at: pending.started_at,
                results: Vec::new(),
                cloud: None,
                snapshot_ms: 0,
                check_ms: 0,
            };
            // A restore since the snapshot took them away: they showed the books before it.
            match self.settings() {
                Ok(settings) => {
                    for waiting in self.waiting_snapshots() {
                        broken |= self.finish_one(&settings, &waiting, &mut report);
                    }
                }
                Err(error) => tracing::error!("backup cannot read its settings: {error}"),
            }
            report
        };
        {
            let mut gate = lock(&self.catch_gate);
            gate.pending = false;
            if broken {
                // Its day is looked for again, and a new snapshot taken after a while.
                gate.clear_day = None;
                gate.snapshot_failed = Some(self.now());
            }
        }
        self.catching_up.store(false, Ordering::SeqCst);
        self.announce();
        report
    }

    /// Sends one waiting snapshot. True when the snapshot itself is broken: it is removed.
    fn finish_one(
        &self,
        settings: &BackupSettings,
        waiting: &Waiting,
        report: &mut RunReport,
    ) -> bool {
        let mut wanted = Vec::new();
        if settings.usb_enabled && usb_present(&settings.usb_folder) {
            wanted.push(BackupKind::Usb);
        }
        if settings.cloud_enabled {
            wanted.push(BackupKind::Cloud);
        }
        let _ = fs::create_dir_all(self.tmp_dir());
        let before = report.results.len();
        if !wanted.is_empty() {
            self.deliver(
                settings,
                &waiting.path,
                &waiting.name_stamp,
                &waiting.created_at,
                wanted,
                false,
                CopyDay::LastEntry,
                report,
            );
        }
        let queued = report
            .results
            .iter()
            .skip(before)
            .any(|r| r.kind == BackupKind::Cloud && (r.ok || r.queued));
        // A snapshot that fails its own check will never pass: a new one is taken.
        let broken = inspect(&waiting.path).is_err();
        if broken || queued || !settings.cloud_enabled {
            remove_quietly(&waiting.path);
        }
        broken
    }

    /// Both steps at once, for the scheduler. `None` when nothing was due or the snapshot failed.
    pub fn catch_up(&self) -> Option<RunReport> {
        match self.catch_up_snapshot() {
            Ok(Some(pending)) => Some(self.finish_catch_up(pending)),
            _ => None,
        }
    }

    /// After a restore replaced the books: forgets what was checked today and drops a snapshot
    /// of the books before it.
    pub(crate) fn drop_catch_up(&self) {
        let _ = fs::remove_dir_all(self.catch_up_dir());
        let mut gate = lock(&self.catch_gate);
        gate.clear_day = None;
        gate.last_try = None;
        gate.snapshot_failed = None;
    }
}
