//! The cloud clean-up after an upload (plan 104 rules 1, 2 and 6; plan 105 Sections 4.5 to 4.8;
//! PRD FR-20.3, NFR-BAK-8). Safety first: when in doubt, a copy stays. A copy is deleted only
//! when it is one of these:
//! - labelled with this shop's id, and this computer's books hold its newest rows; when another
//!   computer made it, the copy being sent must hold them too;
//! - a bundle with no `.json` whose exact name this computer uploaded.
//!
//! A copy of the same day goes only when the copy that stays also covers it (the plan 104 rule).
//! A day with no copy to keep goes only when every one of its copies may go. Another shop's
//! copy, a copy whose label names no shop, and one whose label cannot be read are never deleted.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use chrono::NaiveDate;
use mandi_db::rusqlite::{Connection, OpenFlags};

use crate::cloud::{CloudError, CloudObject, CloudStore};
use crate::daily::{LabelRead, books_hold, read_label};
use crate::error::BackupError;
use crate::label::{CopyLabel, may_replace};
use crate::model::{BackupKind, Manifest};
use crate::names::{BUNDLE_EXT, is_copy_name, manifest_name, parse_stamp};
use crate::pack::open;
use crate::retention::{cloud_day, cloud_delete};
use crate::service::{BackupService, CLOUD_DIR};
use crate::shop::shop_of;

/// The most uploaded names kept in the state.
const SENT_LIMIT: usize = 1_000;

/// Whose a cloud copy is, for the clean-up.
enum Whose {
    /// Labelled with this shop's id.
    Ours(Box<Manifest>),
    /// No `.json` next to it: its upload was never confirmed.
    NoSide,
    /// Another shop's, or one whose label names no shop (a copy from before plan 104).
    NotOurs,
    /// Its `.json` cannot be read now.
    Unreadable,
}

impl Whose {
    fn of(manifest: Manifest, shop: &str) -> Self {
        if shop_of(&manifest) == Some(shop) {
            Whose::Ours(Box::new(manifest))
        } else {
            Whose::NotOurs
        }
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
    /// Notes that this computer is about to upload the copy `name`.
    pub(crate) fn note_sent(&self, name: &str) {
        self.update_state(|s| {
            if !s.sent.iter().any(|sent| sent == name) {
                s.sent.push(name.to_owned());
                let extra = s.sent.len().saturating_sub(SENT_LIMIT);
                s.sent.drain(..extra);
            }
        });
    }

    /// The names this computer uploaded, or waits to upload.
    fn sent_names(&self) -> BTreeSet<String> {
        let state = self.state_copy();
        state
            .sent
            .into_iter()
            .chain(state.queue.into_iter().map(|waiting| waiting.file))
            .collect()
    }

    /// Whose the copy `name` is. `side` is its `.json` in the listing; one the listing does not
    /// show is asked for again, because a listing can be behind.
    fn whose(
        &self,
        store: &dyn CloudStore,
        name: &str,
        side: Option<&CloudObject>,
        shop: &str,
        work: &Path,
    ) -> Whose {
        match side {
            Some(side) => self
                .labels
                .get(store, name, side, work)
                .map_or(Whose::Unreadable, |manifest| Whose::of(manifest, shop)),
            None => match read_label(store, name, work) {
                LabelRead::Found(manifest) => Whose::of(*manifest, shop),
                LabelRead::Missing => Whose::NoSide,
                LabelRead::Unreadable => Whose::Unreadable,
            },
        }
    }

    /// Deletes the copy `name` and forgets that it was sent.
    fn delete_ours(&self, store: &dyn CloudStore, name: &str) -> Result<(), BackupError> {
        delete_copy(store, name)?;
        self.update_state(|s| s.sent.retain(|sent| sent != name));
        Ok(())
    }

    /// Deletes the cloud copies that may go after `just` was uploaded and checked: the older
    /// copies of its day that it covers, then this shop's days past the retention. A listing that
    /// does not show `just` is cut short, and nothing is deleted.
    pub(crate) fn prune_cloud(
        &self,
        store: &dyn CloudStore,
        just: &str,
        just_label: &Manifest,
    ) -> Result<(), BackupError> {
        let objects = store
            .list(CLOUD_DIR)
            .map_err(CloudError::into_backup_error)?;
        let names: Vec<String> = objects
            .iter()
            .filter_map(|o| o.key.strip_prefix(CLOUD_DIR))
            .filter(|name| is_copy_name(BackupKind::Cloud, name) && name.ends_with(BUNDLE_EXT))
            .map(str::to_owned)
            .collect();
        if !names.iter().any(|name| name == just) {
            tracing::warn!("the cloud listing does not show {just}: nothing is deleted");
            return Ok(());
        }
        let shop = self.install_id()?;
        if shop_of(just_label).is_some_and(|of_just| of_just != shop) {
            // A copy that waited since before a restore of another shop's books: it cleans
            // nothing. The next copy of this shop does.
            return Ok(());
        }
        let computer = self.computer_id()?;
        let work = self.work_dir("labels")?;
        let sides: BTreeMap<&str, &CloudObject> = objects
            .iter()
            .filter_map(|o| Some((o.key.strip_prefix(CLOUD_DIR)?, o)))
            .collect();
        let sent = self.sent_names();
        let known: BTreeMap<&str, Whose> = names
            .iter()
            .filter(|name| *name != just)
            .map(|name| {
                let side = sides.get(manifest_name(name).as_str()).copied();
                let whose = self.whose(store, name, side, &shop, &work);
                (name.as_str(), whose)
            })
            .collect();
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
        // Whether the copy may be deleted at all (plan 105 Sections 4.5 and 4.8).
        let may_go = |name: &str| -> bool {
            match known.get(name) {
                Some(Whose::Ours(manifest)) => manifest.label.as_ref().is_some_and(|label| {
                    self.live_holds(label) && (label.computer() == computer || just_holds(label))
                }),
                Some(Whose::NoSide) => sent.contains(name),
                _ => false,
            }
        };
        // Whether `keeper`, which stays, covers the copy `old` of the same day (plan 104).
        let covered = |old: &str, keeper: &str| -> bool {
            match known.get(old) {
                Some(Whose::NoSide) => parse_stamp(old) <= parse_stamp(keeper),
                Some(Whose::Ours(manifest)) if keeper == just => {
                    may_replace(manifest, just_label, &just_holds)
                }
                Some(Whose::Ours(manifest)) => match known.get(keeper) {
                    Some(Whose::Ours(kept)) => {
                        let live = kept.label.as_ref().is_some_and(|k| self.live_holds(k));
                        may_replace(manifest, kept, &|theirs| live && self.live_holds(theirs))
                    }
                    _ => false,
                },
                _ => false,
            }
        };

        // The older copies of the same shop day go first.
        let day = cloud_day(just);
        let mut conflict = false;
        let mut gone = BTreeSet::new();
        for other in names.iter().filter(|n| *n != just && cloud_day(n) == day) {
            match known.get(other.as_str()) {
                None | Some(Whose::NotOurs) => continue,
                // Someone else's upload that was never confirmed.
                Some(Whose::NoSide) if !sent.contains(other) => continue,
                Some(_) => {}
            }
            if may_go(other) && covered(other, just) {
                self.delete_ours(store, other)?;
                gone.insert(other.as_str());
            } else {
                conflict = true;
                tracing::warn!(
                    "{just} does not hold everything {other} holds (a restore, another computer, \
                     or a clock gone wrong): both are kept"
                );
            }
        }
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

        // Then the retention of the other days, over this shop's copies only: another shop's
        // are not even in the list it is given.
        let ours: Vec<String> = names
            .iter()
            .filter(|name| !gone.contains(name.as_str()))
            .filter(|name| {
                *name == just
                    || match known.get(name.as_str()) {
                        Some(Whose::Ours(_)) => true,
                        Some(Whose::NoSide) => sent.contains(*name),
                        _ => false,
                    }
            })
            .cloned()
            .collect();
        let doomed: BTreeSet<String> = cloud_delete(&ours).into_iter().collect();
        let mut doomed_days: BTreeMap<Option<NaiveDate>, Vec<&String>> = BTreeMap::new();
        for name in doomed.iter().filter(|name| *name != just) {
            doomed_days.entry(cloud_day(name)).or_default().push(name);
        }
        for (day, copies) in doomed_days {
            // The copy just sent stays, whatever the retention says.
            let keeper = if cloud_day(just) == day {
                Some(just)
            } else {
                ours.iter()
                    .find(|k| !doomed.contains(*k) && cloud_day(k) == day)
                    .map(String::as_str)
            };
            match keeper {
                // The day goes as a whole, or not at all.
                None => {
                    if copies.iter().all(|copy| may_go(copy)) {
                        for copy in copies {
                            self.delete_ours(store, copy)?;
                        }
                    }
                }
                Some(keeper) => {
                    for copy in copies {
                        if may_go(copy) && covered(copy, keeper) {
                            self.delete_ours(store, copy)?;
                        }
                    }
                }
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
