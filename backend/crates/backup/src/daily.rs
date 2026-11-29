//! One cloud copy a shop day (PRD FR-20.3 v1.62, plan 104): what the copies already made go up to,
//! the label of a new copy, which cloud copies may be deleted, the safety net of the upload queue,
//! and what the status bar says.
//!
//! The rules of plan 104 Sections 9 and 15 live here and in `label.rs`: a copy goes only when a
//! copy whose books hold all of it stays, a day never loses its only copy, a listing that is cut short deletes nothing, and a
//! queued copy survives a crash.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use mandi_core::hours::{DEFAULT_OPENING_TIME, minutes_of};
use mandi_db::backup_marks::{self, Marks};
use mandi_db::rusqlite::{Connection, OpenFlags};

use crate::api::{CloudFailure, CloudLevel, CloudState};
use crate::cloud::{CloudError, CloudStore};
use crate::error::{BackupCode, BackupError, CloudReason};
use crate::io::remove_quietly;
use crate::label::{CopyLabel, HighWater, may_replace, shop_day_of};
use crate::model::{BackupKind, Manifest};
use crate::names::{BUNDLE_EXT, is_copy_name, manifest_name, parse_stamp};
use crate::pack::open;
use crate::retention::{cloud_day, cloud_delete};
use crate::service::{BackupService, CLOUD_ALERT_HOURS, CLOUD_DIR, CLOUD_RED_HOURS};
use crate::settings::BackupSettings;
use crate::state::{Mark, Queued, Stamp, State};

/// What the copies already made go up to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Coverage {
    /// No copy of these books.
    Nothing,
    /// Every change up to this audit row.
    Mark(i64),
    /// Every change made up to this time (a state written before plan 104).
    Since(String),
}

fn coverage(mark: Option<Mark>, generation: i64, legacy_at: Option<String>) -> Coverage {
    match mark {
        Some(m) if m.generation == generation => Coverage::Mark(m.data_mark),
        Some(_) => Coverage::Nothing,
        None => legacy_at.map_or(Coverage::Nothing, Coverage::Since),
    }
}

/// What every copy already made, waiting or uploaded, goes up to.
pub(crate) fn covered_by_any(state: &State, generation: i64) -> Coverage {
    let legacy = state
        .queue
        .iter()
        .map(|q| q.queued_at.clone())
        .chain(state.last_cloud.iter().map(|s| s.at.clone()))
        .max();
    coverage(state.covered, generation, legacy)
}

/// What the uploaded and checked copies go up to.
pub(crate) fn covered_by_upload(state: &State, generation: i64) -> Coverage {
    coverage(
        state.uploaded,
        generation,
        state.last_cloud.as_ref().map(|s| s.at.clone()),
    )
}

/// When the oldest change that `covered` misses was made, or `None` when it misses nothing.
pub(crate) fn first_missing(
    conn: &Connection,
    covered: &Coverage,
) -> mandi_db::rusqlite::Result<Option<String>> {
    match covered {
        Coverage::Nothing => backup_marks::first_change_after(conn, 0),
        Coverage::Mark(mark) => backup_marks::first_change_after(conn, *mark),
        Coverage::Since(at) => backup_marks::first_change_since(conn, at),
    }
}

fn time_of(text: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|t| t.with_timezone(&Utc))
}

/// The opening time of the shop in minutes after midnight (PRD FR-21.5).
pub(crate) fn opening_minutes(conn: &Connection) -> u32 {
    let stored = mandi_db::hours::stored_times(conn)
        .ok()
        .and_then(|(opening, _)| opening);
    stored
        .as_deref()
        .and_then(minutes_of)
        .or_else(|| minutes_of(DEFAULT_OPENING_TIME))
        .unwrap_or(0)
}

/// What a snapshot file holds, for its label.
#[derive(Debug, Clone)]
pub(crate) struct SnapshotBooks {
    pub marks: Marks,
    pub opening: u32,
}

/// Which shop day a copy is (PRD FR-20.3 v1.62).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CopyDay {
    /// The day it is made: before the opening time, still the previous day.
    Made,
    /// A catch-up: the last day that has entries (plan 104 rule 7).
    LastEntry,
}

impl SnapshotBooks {
    /// The shop day of a copy made at `made`. While the clock is behind (the newest change in
    /// the books was saved later than `made`), it is the shop day of that change (plan 104
    /// Section 15.3, NFR-REL-11). An entry's business date never counts.
    pub fn shop_day(&self, made: DateTime<Utc>, which: CopyDay) -> NaiveDate {
        let newest = self.marks.data_at.as_deref().and_then(time_of);
        if let Some(newest) = newest.filter(|newest| *newest > made) {
            let day = shop_day_of(newest, self.opening);
            tracing::warn!(
                "the computer's clock is behind the newest change in the books, so the copy takes \
                 the day of that change, {day} (NFR-REL-11)"
            );
            return day;
        }
        let at = match which {
            CopyDay::Made => made,
            CopyDay::LastEntry => newest.unwrap_or(made),
        };
        shop_day_of(at, self.opening)
    }
}

/// True when the newest change in the books was saved later than `now`: the computer's clock is
/// behind (plan 104 Section 15.3).
fn clock_is_behind(newest_change: Option<&str>, now: DateTime<Utc>) -> bool {
    newest_change.and_then(time_of).is_some_and(|at| at > now)
}

/// True when the books of `conn` hold the newest journal entry and audit row of the copy
/// labelled `label`, with the same chain hashes: they then hold everything that copy holds.
pub(crate) fn books_hold(conn: &Connection, label: &CopyLabel) -> bool {
    let marks = &label.high_water;
    backup_marks::holds_rows(
        conn,
        marks.journal_id,
        marks.journal_hash.as_deref(),
        marks.audit_id,
        marks.audit_hash.as_deref(),
    )
    .unwrap_or_else(|error| {
        tracing::warn!("cannot compare a copy with the books: {error}");
        false
    })
}

pub(crate) fn read_snapshot_books(path: &Path) -> Result<SnapshotBooks, BackupError> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    Ok(SnapshotBooks {
        marks: backup_marks::marks(&conn)?,
        opening: opening_minutes(&conn),
    })
}

/// What the status bar and the dashboard say about the cloud copy.
#[derive(Debug, Clone)]
pub(crate) struct CloudView {
    pub state: CloudState,
    pub level: CloudLevel,
    pub failure: Option<CloudFailure>,
    pub behind_hours: Option<i64>,
    /// The books hold an entry dated after today: the computer's clock is behind.
    pub clock_behind: bool,
}

/// The problem of the cloud copy to show: the newest one the user must fix, whatever came after
/// it ("no internet" never hides a full disk, plan 104 Section 15 #9), else the newest. A drive
/// that is not plugged in is not a problem.
fn cloud_problem(state: &State) -> Option<CloudFailure> {
    let problems =
        || {
            state.failures.iter().rev().filter(|f| {
                f.kind == BackupKind::Cloud && f.code != BackupCode::ErrBackupUsbNotPresent
            })
        };
    problems()
        .find(|f| f.reason != Some(CloudReason::Offline))
        .or_else(|| problems().next())
        .map(|f| CloudFailure {
            code: f.code,
            reason: f.reason,
        })
}

/// A label read from the cloud, to judge whether a copy may be deleted.
enum LabelRead {
    Found(Box<Manifest>),
    /// No `.json` next to it: its upload was never confirmed.
    Missing,
    /// It could not be read now; the copy is kept.
    Unreadable,
}

/// Reads the `.json` of the cloud copy `name` through a file in `work`.
pub(crate) fn cloud_label(store: &dyn CloudStore, name: &str, work: &Path) -> Option<Manifest> {
    match read_label(store, name, work) {
        LabelRead::Found(manifest) => Some(*manifest),
        _ => None,
    }
}

fn read_label(store: &dyn CloudStore, name: &str, work: &Path) -> LabelRead {
    let file = work.join(format!("label-{}", manifest_name(name)));
    let read = store.get_file(&format!("{CLOUD_DIR}{}", manifest_name(name)), &file);
    let found = match read {
        Ok(()) => match fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Manifest>(&bytes).ok())
        {
            Some(manifest) => LabelRead::Found(Box::new(manifest)),
            None => LabelRead::Unreadable,
        },
        Err(CloudError::NotFound) => LabelRead::Missing,
        Err(error) => {
            tracing::warn!(
                "cannot read the label of {name}: {}",
                error.into_backup_error()
            );
            LabelRead::Unreadable
        }
    };
    remove_quietly(&file);
    found
}

/// True when the cloud copy `old` may go because `keeper`, which stays, covers it:
/// `keeper_holds` says whether the keeper's books hold the rows of a label.
fn may_go(
    store: &dyn CloudStore,
    old: &str,
    keeper_name: &str,
    keeper: &Manifest,
    keeper_holds: &dyn Fn(&CopyLabel) -> bool,
    work: &Path,
) -> bool {
    match read_label(store, old, work) {
        LabelRead::Found(label) => may_replace(&label, keeper, keeper_holds),
        // A bundle whose upload was never confirmed: it goes only for a copy made after it.
        LabelRead::Missing => parse_stamp(old) <= parse_stamp(keeper_name),
        LabelRead::Unreadable => false,
    }
}

fn delete_copy(store: &dyn CloudStore, name: &str) -> Result<(), BackupError> {
    store
        .delete(&format!("{CLOUD_DIR}{name}"))
        .map_err(CloudError::into_backup_error)?;
    store
        .delete(&format!("{CLOUD_DIR}{}", manifest_name(name)))
        .map_err(CloudError::into_backup_error)?;
    Ok(())
}

impl BackupService {
    /// The id of this install, made once (plan 104 rule 1).
    pub(crate) fn install_id(&self) -> Result<String, BackupError> {
        if let Some(id) = self.state_copy().install_id {
            return Ok(id);
        }
        let mut bytes = [0_u8; 16];
        getrandom::fill(&mut bytes)
            .map_err(|e| BackupError::internal(format!("no random source: {e}")))?;
        let id: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        Ok(self.update_state(|s| s.install_id.get_or_insert(id).clone()))
    }

    /// The label of a new copy of `books` of the shop day `day`.
    pub(crate) fn label_for(
        &self,
        books: &SnapshotBooks,
        day: NaiveDate,
    ) -> Result<CopyLabel, BackupError> {
        Ok(CopyLabel {
            shop_day: day.format("%Y-%m-%d").to_string(),
            install_id: self.install_id()?,
            restore_generation: self.state_copy().restore_generation,
            high_water: HighWater {
                journal_id: books.marks.journal_id,
                audit_id: books.marks.audit_id,
                at: books.marks.audit_at.clone(),
                journal_hash: books.marks.journal_hash.clone(),
                audit_hash: books.marks.audit_hash.clone(),
            },
            data_mark: books.marks.data_mark,
            data_at: books.marks.data_at.clone(),
            latest_change_day: books
                .marks
                .latest_change_at
                .as_deref()
                .and_then(time_of)
                .map(|at| {
                    shop_day_of(at, books.opening)
                        .format("%Y-%m-%d")
                        .to_string()
                }),
        })
    }

    /// True when a cloud copy already made holds every change of `books`: a day with no new entry
    /// needs no new copy (plan 104 Section 6).
    pub(crate) fn cloud_already_covers(&self, books: &SnapshotBooks) -> bool {
        let state = self.state_copy();
        match covered_by_any(&state, state.restore_generation) {
            Coverage::Nothing => false,
            Coverage::Mark(mark) => books.marks.data_mark <= mark,
            Coverage::Since(at) => books
                .marks
                .data_at
                .as_deref()
                .is_none_or(|changed| changed <= at.as_str()),
        }
    }

    /// Makes the queue agree with the outbox folder (plan 104 rule 3): a copy left by a crash, or
    /// by a state file that could not be written, is queued again; an entry whose file is gone is
    /// dropped, and its books are copied again at the next chance.
    pub(crate) fn reconcile_queue(&self) {
        let outbox = self.outbox_dir();
        let mut bundles = BTreeMap::new();
        // A label that cannot be read now keeps its copy for a later look.
        let mut unread = BTreeSet::new();
        let entries = match fs::read_dir(&outbox) {
            Ok(entries) => Some(entries),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                tracing::warn!("cannot look at the waiting copies now: {error}");
                return;
            }
        };
        for entry in entries.into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_copy_name(BackupKind::Cloud, &name) {
                let manifest = match fs::read(outbox.join(manifest_name(&name))) {
                    Ok(bytes) => serde_json::from_slice::<Manifest>(&bytes).ok(),
                    Err(error) => {
                        if error.kind() != std::io::ErrorKind::NotFound {
                            unread.insert(name.clone());
                        }
                        None
                    }
                };
                bundles.insert(name, manifest);
            }
        }
        let state = self.state_copy();
        let queued: BTreeSet<&str> = state.queue.iter().map(|q| q.file.as_str()).collect();
        let mut adopted = Vec::new();
        for (name, manifest) in &bundles {
            if queued.contains(name.as_str()) {
                continue;
            }
            match manifest {
                Some(manifest) => adopted.push((name.clone(), manifest.clone())),
                None if unread.contains(name) => {}
                // Without its label it was never queued: a new copy is made instead.
                None => remove_quietly(&outbox.join(name)),
            }
        }
        let lost: Vec<String> = state
            .queue
            .iter()
            .filter(|q| !bundles.contains_key(&q.file))
            .map(|q| q.file.clone())
            .collect();
        if adopted.is_empty() && lost.is_empty() {
            return;
        }
        self.update_state(|s| {
            for (file, manifest) in adopted {
                if let Some(label) = &manifest.label {
                    s.covered = Some(Mark::furthest(
                        s.covered,
                        Mark {
                            generation: label.restore_generation,
                            data_mark: label.data_mark,
                        },
                    ));
                }
                s.queue.push(Queued {
                    file,
                    queued_at: manifest.created_at.clone(),
                    attempts: 0,
                    last_reason: String::new(),
                    last_code: None,
                    damaged: false,
                    shop_day: manifest.label.map(|l| l.shop_day),
                });
            }
            if !lost.is_empty() {
                tracing::warn!("queued copies are missing from the outbox: {lost:?}");
                s.queue.retain(|q| !lost.contains(&q.file));
                s.covered = s.uploaded;
            }
            s.queue.sort_by(|a, b| a.queued_at.cmp(&b.queued_at));
        });
    }

    /// A waiting copy whose file is damaged: it is never sent, the others go on, and its books
    /// are copied again at the next chance (plan 104 Section 15 #10).
    pub(crate) fn mark_damaged(&self, name: &str) {
        let outbox = self.outbox_dir();
        let others: Vec<Mark> = self
            .state_copy()
            .queue
            .iter()
            .filter(|q| q.file != name && !q.damaged)
            .filter_map(|q| outbox_mark(&outbox, &q.file))
            .collect();
        self.update_state(|s| {
            if let Some(item) = s.queue.iter_mut().find(|q| q.file == name) {
                item.damaged = true;
                item.last_code = Some(BackupCode::ErrBackupCheckFailed);
                item.last_reason = "failed".to_owned();
            }
            s.covered = others
                .into_iter()
                .fold(s.uploaded, |best, mark| Some(Mark::furthest(best, mark)));
        });
    }

    /// A damaged waiting copy goes once an upload holds its books.
    pub(crate) fn drop_covered_damaged(&self) {
        let outbox = self.outbox_dir();
        let state = self.state_copy();
        let covered: Vec<String> = state
            .queue
            .iter()
            .filter(|q| q.damaged)
            .filter(|q| {
                let theirs = outbox_mark(&outbox, &q.file);
                theirs.zip(state.uploaded).is_some_and(|(theirs, up)| {
                    theirs.generation == up.generation && theirs.data_mark <= up.data_mark
                })
            })
            .map(|q| q.file.clone())
            .collect();
        if covered.is_empty() {
            return;
        }
        self.update_state(|s| {
            s.queue.retain(|q| !covered.contains(&q.file));
            s.failures
                .retain(|f| f.file.as_ref().is_none_or(|name| !covered.contains(name)));
        });
        for name in covered {
            remove_quietly(&outbox.join(&name));
            remove_quietly(&outbox.join(manifest_name(&name)));
        }
    }

    /// True when the books now hold the rows of `label`.
    pub(crate) fn live_holds(&self, label: &CopyLabel) -> bool {
        self.db
            .read(|conn| Ok::<_, BackupError>(books_hold(conn, label)))
            .unwrap_or(false)
    }

    /// True when the copy `new` may replace `old` as far as the books of today can tell: when
    /// today's books hold `new`'s rows, they hold everything `new` holds up to them (the chain
    /// hashes), so what they hold of `old` is in `new`. For copies that are not being sent: the
    /// list a screen shows, and old days past the retention.
    pub(crate) fn covers_by_the_books(&self, old: &Manifest, new: &Manifest) -> bool {
        let new_is_ours = new.label.as_ref().is_some_and(|n| self.live_holds(n));
        may_replace(old, new, &|theirs| new_is_ours && self.live_holds(theirs))
    }

    /// True when the upload leaves no entry that is in no uploaded copy.
    pub(crate) fn everything_uploaded(&self) -> bool {
        let state = self.state_copy();
        let covered = covered_by_upload(&state, state.restore_generation);
        self.db
            .read(|conn| -> Result<bool, BackupError> {
                Ok(first_missing(conn, &covered)?.is_none())
            })
            .unwrap_or(false)
    }

    /// The books were replaced by a restore (plan 104 rule 1): the restore generation goes up past
    /// this computer's and the restored copy's (`copy_generation`, from its label), so the new
    /// copies may replace the earlier ones. Nothing is copied by itself until a new entry is made,
    /// so a restored older copy never replaces a newer cloud copy on its own. `in_cloud` is the
    /// copy when it came from the cloud. Nothing is written into the books.
    pub(crate) fn begin_new_generation(&self, copy_generation: i64, in_cloud: Option<Stamp>) {
        // A catch-up snapshot of the books before the restore must not go out as the new ones.
        self.drop_catch_up();
        let data_mark = self
            .db
            .read(|conn| backup_marks::marks(conn).map_err(BackupError::from))
            .map_or(0, |marks| marks.data_mark);
        self.update_state(|s| {
            let generation = s.restore_generation.max(copy_generation).saturating_add(1);
            s.restore_generation = generation;
            s.covered = Some(Mark {
                generation,
                data_mark,
            });
            s.uploaded = Some(Mark {
                generation,
                data_mark: in_cloud.as_ref().map_or(0, |_| data_mark),
            });
            if let Some(stamp) = in_cloud {
                s.last_cloud = Some(stamp);
            }
        });
    }

    /// What the status bar says (plan 104 Section 6 and 9).
    pub(crate) fn cloud_view(
        &self,
        settings: &BackupSettings,
        state: &State,
    ) -> Result<CloudView, BackupError> {
        let now = self.now();
        let covered = covered_by_upload(state, state.restore_generation);
        let (missing, newest_change) = self.db.read(
            |conn| -> Result<(Option<String>, Option<String>), BackupError> {
                Ok((
                    first_missing(conn, &covered)?,
                    backup_marks::newest_change_at(conn)?,
                ))
            },
        )?;
        let clock_behind = clock_is_behind(newest_change.as_deref(), now);
        let behind = missing
            .as_deref()
            .and_then(time_of)
            .map(|at| (now - at).max(Duration::zero()).num_hours());
        let failure = cloud_problem(state);
        if !settings.cloud_enabled {
            return Ok(CloudView {
                state: CloudState::Off,
                level: CloudLevel::Off,
                failure: None,
                behind_hours: behind,
                clock_behind,
            });
        }
        let level = if state.last_cloud.is_none() {
            CloudLevel::Red
        } else {
            match behind {
                Some(hours) if hours > CLOUD_ALERT_HOURS => CloudLevel::Alert,
                Some(hours) if hours > CLOUD_RED_HOURS => CloudLevel::Red,
                _ => CloudLevel::Green,
            }
        };
        let waiting = !state.queue.is_empty();
        let nothing_at_all = state.last_cloud.is_none() && !waiting && failure.is_none();
        let offline = failure.is_some_and(|f| f.reason == Some(CloudReason::Offline));
        let cloud_state = if behind.is_some_and(|hours| hours > CLOUD_RED_HOURS) || nothing_at_all {
            CloudState::Old
        } else if failure.is_some() && !(offline && waiting) {
            // No internet while a copy waits is "waiting" (PRD FR-20.3: amber).
            CloudState::Failed
        } else if waiting {
            CloudState::Waiting
        } else if behind.is_some() {
            CloudState::NewEntries
        } else {
            CloudState::Uploaded
        };
        // A failure only the user can fix (keys, Keychain, disk, bucket) is red at once; no
        // internet stays amber while a copy waits, until 24 hours (plan 104 Section 12).
        let level = match (cloud_state, level) {
            (CloudState::Failed, CloudLevel::Green) => CloudLevel::Red,
            (_, level) => level,
        };
        Ok(CloudView {
            state: cloud_state,
            level,
            failure,
            behind_hours: behind,
            clock_behind,
        })
    }

    /// Deletes the cloud copies that may go after `just` was uploaded and checked (plan 104
    /// rules 1, 2 and 6; NFR-BAK-8). A copy goes only when a copy that stays covers it, or when
    /// its whole day is past the retention. A listing that does not show `just` is cut short, and
    /// nothing is deleted.
    pub(crate) fn prune_cloud(
        &self,
        store: &dyn CloudStore,
        just: &str,
        just_label: &Manifest,
    ) -> Result<(), BackupError> {
        let objects = store
            .list(CLOUD_DIR)
            .map_err(CloudError::into_backup_error)?;
        let mut names: Vec<String> = objects
            .iter()
            .filter_map(|o| o.key.strip_prefix(CLOUD_DIR))
            .filter(|name| is_copy_name(BackupKind::Cloud, name) && name.ends_with(BUNDLE_EXT))
            .map(str::to_owned)
            .collect();
        if !names.iter().any(|name| name == just) {
            tracing::warn!("the cloud listing does not show {just}: nothing is deleted");
            return Ok(());
        }
        let work = self.work_dir("labels")?;
        // Whether the copy just uploaded holds the rows of another copy is read from the rows of
        // that copy itself, in its own bundle (still waiting in the outbox), not from today's
        // books: a copy that waited may go up after newer entries or a restore. The bundle is
        // opened only when there is a copy to compare.
        let bundle: OnceCell<Option<Connection>> = OnceCell::new();
        let just_holds = |theirs: &CopyLabel| -> bool {
            bundle
                .get_or_init(|| self.open_waiting_bundle(just, &work))
                .as_ref()
                .is_some_and(|conn| books_hold(conn, theirs))
        };

        // The older copies of the same shop day go first.
        let day = cloud_day(just);
        let mut conflict = false;
        let mut gone = BTreeSet::new();
        for other in names.iter().filter(|n| *n != just && cloud_day(n) == day) {
            if may_go(store, other, just, just_label, &just_holds, &work) {
                delete_copy(store, other)?;
                gone.insert(other.clone());
            } else {
                conflict = true;
                tracing::warn!(
                    "{just} does not hold everything {other} holds (a restore, another computer, \
                     or a clock gone wrong): both are kept"
                );
            }
        }
        names.retain(|n| !gone.contains(n));
        if let Some(day) = day {
            let day = day.format("%Y-%m-%d").to_string();
            self.update_state(|s| {
                s.conflict_days.retain(|d| *d != day);
                if conflict {
                    s.conflict_days.push(day);
                    s.conflict_days.sort();
                }
            });
        }

        // Then the retention of the other days.
        let doomed: BTreeSet<String> = cloud_delete(&names).into_iter().collect();
        for name in &doomed {
            if name == just {
                continue;
            }
            let keeper = names
                .iter()
                .find(|k| !doomed.contains(*k) && cloud_day(k) == cloud_day(name));
            let allowed = match keeper {
                // The day goes as a whole.
                None => true,
                Some(keeper) if keeper == just => {
                    may_go(store, name, just, just_label, &just_holds, &work)
                }
                Some(keeper) => cloud_label(store, keeper, &work).is_some_and(|label| {
                    let ours = label.label.as_ref().is_some_and(|k| self.live_holds(k));
                    let holds = |theirs: &CopyLabel| ours && self.live_holds(theirs);
                    may_go(store, name, keeper, &label, &holds, &work)
                }),
            };
            if allowed {
                delete_copy(store, name)?;
            }
        }
        drop(bundle);
        let _ = fs::remove_dir_all(&work);
        Ok(())
    }

    /// The books inside the waiting bundle `name`, opened in `work`.
    fn open_waiting_bundle(&self, name: &str, work: &Path) -> Option<Connection> {
        let key = self.key().ok().flatten()?;
        let plain = work.join("bundle.db");
        if let Err(error) = open(&self.outbox_dir().join(name), &key, &plain) {
            tracing::warn!("cannot open {name} to compare it: {error}");
            return None;
        }
        Connection::open_with_flags(
            &plain,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .ok()
    }
}

/// How far the waiting copy `name` in the outbox goes, from its label.
fn outbox_mark(outbox: &Path, name: &str) -> Option<Mark> {
    let bytes = fs::read(outbox.join(manifest_name(name))).ok()?;
    let label = serde_json::from_slice::<Manifest>(&bytes).ok()?.label?;
    Some(Mark {
        generation: label.restore_generation,
        data_mark: label.data_mark,
    })
}
