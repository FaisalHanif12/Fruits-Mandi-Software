//! The catch-up (PRD FR-20.3 v1.62, plan 104 Sections 6 and 8): when a day with entries has no
//! cloud copy, or changed after its copy, because the laptop was shut, died or was not closed
//! properly, that copy is made before the first save of the next shop day. It has two steps:
//! [`BackupService::catch_up_snapshot`], which every save waits for (a few seconds), and
//! [`BackupService::finish_catch_up`], which checks, locks and uploads while saving goes on.
//! If the snapshot fails, saves go on (the books on the laptop are safe) and it is tried again
//! every 10 minutes.

use std::fs;
use std::path::PathBuf;
use std::sync::TryLockError;
use std::sync::atomic::Ordering;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use mandi_db::clock::format_utc;

use crate::api::RunReport;
use crate::daily::{CopyDay, covered_by_any, first_missing, opening_minutes};
use crate::error::BackupError;
use crate::io::remove_quietly;
use crate::label::shop_day_of;
use crate::model::BackupKind;
use crate::names::{bundle_name, parse_stamp, stamp};
use crate::service::{BackupService, lock, usb_present};
use crate::snapshot::{inspect, snapshot_copy};

/// A catch-up that failed is tried again after this long.
pub const CATCH_UP_RETRY_MINUTES: i64 = 10;
/// Where the catch-up snapshot waits, apart from the scratch folder that every run empties.
const CATCH_UP_DIR: &str = "catchup";

/// What the saves queue on while a catch-up snapshot is taken.
#[derive(Debug, Default)]
pub(crate) struct CatchGate {
    /// The shop day already found to need no catch-up: nothing saved later today can.
    clear_day: Option<NaiveDate>,
    /// When the snapshot was last tried.
    last_try: Option<DateTime<Utc>>,
    /// A snapshot is waiting to be finished.
    pending: bool,
}

/// A catch-up snapshot waiting to be checked, locked and uploaded.
#[derive(Debug)]
pub struct CatchUp {
    path: PathBuf,
    name_stamp: String,
    created_at: String,
}

impl BackupService {
    fn catch_up_dir(&self) -> PathBuf {
        self.config.backups_dir.join(CATCH_UP_DIR)
    }

    /// A whole snapshot left by a crash before it was finished.
    fn left_over(&self) -> Option<CatchUp> {
        let mut found: Vec<CatchUp> = fs::read_dir(self.catch_up_dir())
            .ok()?
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let name_stamp = name.strip_prefix("snapshot-")?.strip_suffix(".db")?;
                let made = parse_stamp(&bundle_name(name_stamp))?;
                Some(CatchUp {
                    path: entry.path(),
                    name_stamp: name_stamp.to_owned(),
                    created_at: format_utc(made),
                })
            })
            .collect();
        found.sort_by(|a, b| a.name_stamp.cmp(&b.name_stamp));
        found.into_iter().next()
    }

    /// Today's shop day, and whether an earlier one has a change in no cloud copy. `clear` is a
    /// day already found to need none: for it the change is not looked for again.
    fn earlier_day_missing(
        &self,
        clear: Option<NaiveDate>,
    ) -> Result<(NaiveDate, bool), BackupError> {
        let state = self.state_copy();
        let now = self.now();
        self.db.read(|conn| {
            let opening = opening_minutes(conn);
            let today = shop_day_of(now, opening);
            if clear == Some(today) {
                return Ok((today, false));
            }
            let covered = covered_by_any(&state, state.restore_generation);
            let missing = first_missing(conn, &covered)?
                .and_then(|at| DateTime::parse_from_rfc3339(&at).ok())
                .is_some_and(|at| shop_day_of(at.with_timezone(&Utc), opening) < today);
            Ok((today, missing))
        })
    }

    fn catch_up_wanted(&self, gate: &mut CatchGate) -> bool {
        let tried_just_now = gate.last_try.is_some_and(|last| {
            // A last try later than now was made while the clock was wrong (plan 104 #4).
            let now = self.now();
            last <= now && now - last < Duration::minutes(CATCH_UP_RETRY_MINUTES)
        });
        if gate.pending || tried_just_now {
            return false;
        }
        if !self.settings().is_ok_and(|s| s.cloud_enabled) {
            return false;
        }
        if self.left_over().is_some() {
            return true;
        }
        match self.earlier_day_missing(gate.clear_day) {
            Ok((today, _)) if gate.clear_day == Some(today) => false,
            Ok((_, true)) => true,
            Ok((today, false)) => {
                gate.clear_day = Some(today);
                false
            }
            Err(error) => {
                tracing::warn!("cannot tell whether a catch-up is due: {error}");
                false
            }
        }
    }

    /// True when a save should wait: a catch-up is due, or another caller is deciding that or
    /// taking its snapshot now. It never waits itself.
    pub fn catch_up_due(&self) -> bool {
        match self.catch_gate.try_lock() {
            Ok(mut gate) => self.catch_up_wanted(&mut gate),
            Err(TryLockError::Poisoned(poisoned)) => {
                self.catch_up_wanted(&mut poisoned.into_inner())
            }
            // Someone is deciding or taking the snapshot: the save waits on the gate, so it
            // can never slip into the snapshot (plan 104 Section 15 #7).
            Err(TryLockError::WouldBlock) => true,
        }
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
        if !self.catch_up_wanted(&mut gate) {
            return Ok(None);
        }
        if let Some(left) = self.left_over() {
            gate.last_try = Some(self.now());
            gate.pending = true;
            self.catching_up.store(true, Ordering::SeqCst);
            return Ok(Some(left));
        }
        let made = self.now();
        gate.last_try = Some(made);
        self.catching_up.store(true, Ordering::SeqCst);
        let name_stamp = stamp(made);
        let path = self
            .catch_up_dir()
            .join(format!("snapshot-{name_stamp}.db"));
        match snapshot_copy(&self.db, &path, self.parts.disk.as_ref()) {
            Ok(_) => {
                gate.pending = true;
                Ok(Some(CatchUp {
                    path,
                    name_stamp,
                    created_at: format_utc(made),
                }))
            }
            Err(error) => {
                self.catching_up.store(false, Ordering::SeqCst);
                tracing::error!("the catch-up snapshot failed: {error}");
                self.record_failure(BackupKind::Cloud, error.code, false, None);
                Err(error)
            }
        }
    }

    /// Step 2: checks the snapshot, locks it and sends it to the USB drive (when plugged in) and
    /// the cloud, through the queue. It waits for a running backup first. The snapshot is kept,
    /// and tried again every 10 minutes, until a cloud copy of it is safe in the queue (plan 104
    /// Section 15 #2): without it the missed day would be lost.
    pub fn finish_catch_up(&self, pending: CatchUp) -> RunReport {
        let report = {
            let _busy = self.wait_busy();
            let mut report = RunReport {
                started_at: pending.created_at.clone(),
                results: Vec::new(),
                snapshot_ms: 0,
                check_ms: 0,
            };
            // A restore since the snapshot took it away: it showed the books before it.
            match self.settings() {
                Ok(settings) if pending.path.exists() => {
                    let mut wanted = Vec::new();
                    if settings.usb_enabled && usb_present(&settings.usb_folder) {
                        wanted.push(BackupKind::Usb);
                    }
                    if settings.cloud_enabled {
                        wanted.push(BackupKind::Cloud);
                    }
                    let _ = fs::create_dir_all(self.tmp_dir());
                    if !wanted.is_empty() {
                        self.deliver(
                            &settings,
                            &pending.path,
                            &pending.name_stamp,
                            &pending.created_at,
                            wanted,
                            false,
                            CopyDay::LastEntry,
                            &mut report,
                        );
                    }
                    let kept = settings.cloud_enabled
                        && !report
                            .results
                            .iter()
                            .any(|r| r.kind == BackupKind::Cloud && (r.ok || r.queued));
                    // A snapshot that fails its own check will never pass: a new one is taken.
                    if !kept || inspect(&pending.path).is_err() {
                        remove_quietly(&pending.path);
                    }
                }
                Ok(_) => tracing::info!("the missed copy was dropped by a restore"),
                Err(error) => tracing::error!("backup cannot read its settings: {error}"),
            }
            report
        };
        lock(&self.catch_gate).pending = false;
        self.catching_up.store(false, Ordering::SeqCst);
        self.announce();
        report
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
    }
}
