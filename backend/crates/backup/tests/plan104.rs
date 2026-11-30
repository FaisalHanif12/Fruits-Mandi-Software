//! Plan 104 (PRD FR-20.3 v1.62): one cloud copy a day. The tests of the plan's Sections 6 to 9:
//! the shop day of a copy, the catch-up before the first save of a new day, entries after the
//! day's copy, retry until uploaded, and the lead's fail-safe rules: newer books are never
//! replaced by older ones, upload then verify then delete, the queue survives a crash, failures
//! are loud, a snapshot failure never stops saving, pruning never loses a day, one catch-up after
//! a long gap, Pakistan time, the exit copy and the test restore of the newest day. The new
//! laptop end to end is `a_new_laptop_gets_back_the_newest_day_and_carries_on`.
//!
//! The test clock starts at 10-10-2026 09:00 UTC, which is 14:00 in Pakistan.
#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
mod harness;
mod new_computer;
#[allow(dead_code)]
#[path = "../../services/tests/bikri_preview/support.rs"]
mod support;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use chrono::{DateTime, TimeZone, Utc};
use harness::*;
use mandi_backup::api::{
    BackupListInput, BackupRef, BackupSettingsInput, CloudLevel, CloudState, FirstRunPreviewInput,
    FirstRunRestoreInput, RestoreInput, RowStatus, TestRestoreInput,
};
use mandi_backup::cloud::{CloudError, CloudObject, CloudStore, FixedCloud, LocalFolderCloud};
use mandi_backup::error::{BackupCode, BackupError, CloudReason};
use mandi_backup::io::IoHook;
use mandi_backup::key::BackupKey;
use mandi_backup::model::{BackupKind, Manifest};
use mandi_backup::pack::open;
use mandi_backup::run::Scope;
use mandi_backup::secrets::{MemorySecretStore, SecretName, SecretStore};
use mandi_backup::service::{BackupConfig, BackupParts, BackupService};
use mandi_services::core::hours::AfterHoursPass;
use mandi_services::db::rusqlite::Connection;
use mandi_services::hours;
use mandi_services::{Secret, auth, day, vouchers};

/// A cloud that can refuse uploads, lose deletes or give back a short list.
struct Chaos {
    inner: LocalFolderCloud,
    put_error: Mutex<Option<CloudError>>,
    deletes_fail: AtomicBool,
    hidden_from_list: Mutex<Option<String>>,
    list_fails: AtomicBool,
}

impl CloudStore for Chaos {
    fn put_file(&self, key: &str, source: &Path, hook: &dyn IoHook) -> Result<(), CloudError> {
        if let Some(error) = self
            .put_error
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        {
            return Err(error);
        }
        self.inner.put_file(key, source, hook)
    }
    fn get_file(&self, key: &str, dest: &Path) -> Result<(), CloudError> {
        self.inner.get_file(key, dest)
    }
    fn list(&self, prefix: &str) -> Result<Vec<CloudObject>, CloudError> {
        if self.list_fails.load(Ordering::SeqCst) {
            return Err(CloudError::Offline("the listing stopped half way".into()));
        }
        let mut found = self.inner.list(prefix)?;
        if let Some(hidden) = self
            .hidden_from_list
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        {
            found.retain(|object| !object.key.contains(&hidden));
        }
        Ok(found)
    }
    fn delete(&self, key: &str) -> Result<(), CloudError> {
        if self.deletes_fail.load(Ordering::SeqCst) {
            return Err(CloudError::Offline("delete failed".into()));
        }
        self.inner.delete(key)
    }
}

/// The Keychain, which can refuse.
#[derive(Default)]
struct Keyring {
    inner: MemorySecretStore,
    refused: AtomicBool,
}

impl SecretStore for Keyring {
    fn get(&self, name: SecretName) -> Result<Option<String>, BackupError> {
        if self.refused.load(Ordering::SeqCst) {
            return Err(BackupError::new(
                BackupCode::ErrKeystoreDenied,
                "keychain refused",
            ));
        }
        self.inner.get(name)
    }
    fn set(&self, name: SecretName, value: &str) -> Result<(), BackupError> {
        self.inner.set(name, value)
    }
    fn delete(&self, name: SecretName) -> Result<(), BackupError> {
        self.inner.delete(name)
    }
}

/// A shop with the cloud on (no USB), whose cloud and Keychain can be broken.
struct Shop {
    rig: Rig,
    service: Arc<BackupService>,
    cloud: Arc<Chaos>,
    secrets: Arc<Keyring>,
    printed_key: String,
}

fn service_on(
    rig: &Rig,
    cloud: &Arc<Chaos>,
    secrets: &Arc<Keyring>,
    backups: &Path,
) -> Arc<BackupService> {
    Arc::new(BackupService::new(
        Arc::clone(rig.w.env.ctx.db()),
        BackupConfig {
            backups_dir: backups.to_path_buf(),
            app_version: "0.0.0-test".to_owned(),
        },
        BackupParts {
            secrets: secrets.clone(),
            cloud: Arc::new(FixedCloud(cloud.clone())),
            disk: rig.disk.clone(),
            hook: rig.fault.clone(),
            pack: Arc::new(mandi_backup::daily_pack::PendingPack),
        },
    ))
}

fn shop() -> Shop {
    let rig = rig_for(support::world(), None);
    let cloud = Arc::new(Chaos {
        inner: rig.cloud.clone(),
        put_error: Mutex::new(None),
        deletes_fail: AtomicBool::new(false),
        hidden_from_list: Mutex::new(None),
        list_fails: AtomicBool::new(false),
    });
    let secrets = Arc::new(Keyring::default());
    let service = service_on(&rig, &cloud, &secrets, &rig.backups);
    let mut settings = settings_on(&rig);
    settings.usb_enabled = false;
    service
        .settings_set(
            Some(rig.w.owner.user_id),
            &BackupSettingsInput {
                settings,
                cloud_access_key_id: Some("AKIATEST".into()),
                cloud_secret_access_key: Some("secret-test-value".into()),
            },
        )
        .unwrap();
    let printed_key = service.key_setup(Some(rig.w.owner.user_id)).unwrap().key;
    Shop {
        rig,
        service,
        cloud,
        secrets,
        printed_key,
    }
}

impl Shop {
    /// The app started again: a new service on the same folders and data.
    fn restarted(&self) -> Arc<BackupService> {
        service_on(&self.rig, &self.cloud, &self.secrets, &self.rig.backups)
    }

    /// Moves the clock to a UTC moment of October 2026.
    fn at(&self, day: u32, hour: u32, minute: u32) {
        self.rig.w.env.clock.set(utc(day, hour, minute));
    }

    /// A وصولی of `rupees` from ارشد, dated today in Pakistan.
    fn receive(&self, date: &str, rupees: &str) {
        let mut input = rupees_input(self.rig.w.arshad, rupees);
        input.date = date.to_owned();
        vouchers::save_receipt(&self.rig.w.env.ctx, &self.rig.w.owner, &input).unwrap();
    }

    /// A وصولی outside the shop hours, with the reason and the sign (PRD FR-21.5).
    fn receive_late(&self, date: &str, rupees: &str) {
        let _pass = hours::enter(
            &self.rig.w.env.ctx,
            Some(AfterHoursPass {
                reason: "رات کی وصولی".into(),
                sign: "adnan".into(),
            }),
        )
        .unwrap();
        self.receive(date, rupees);
    }

    fn back_up(&self) -> mandi_backup::api::RunReport {
        self.service.run(Scope::ALL).unwrap()
    }

    /// The names of the copies in the cloud, oldest first.
    fn cloud_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .cloud
            .inner
            .list("backups/")
            .unwrap()
            .into_iter()
            .filter_map(|o| o.key.strip_prefix("backups/").map(str::to_owned))
            .filter(|n| n.ends_with(".mbk"))
            .collect();
        names.sort();
        names
    }

    fn manifest_path(&self, bundle: &str) -> PathBuf {
        self.rig
            .root
            .path()
            .join("cloud")
            .join("backups")
            .join(bundle.replace(".mbk", ".json"))
    }

    fn cloud_label(&self, bundle: &str) -> Manifest {
        serde_json::from_slice(&fs::read(self.manifest_path(bundle)).unwrap()).unwrap()
    }

    fn change_label(&self, bundle: &str, change: impl FnOnce(&mut Manifest)) {
        let mut manifest = self.cloud_label(bundle);
        change(&mut manifest);
        fs::write(
            self.manifest_path(bundle),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
    }

    /// The receipts inside a cloud copy, as `(date, rupees)`.
    fn receipts_in_cloud(&self, bundle: &str) -> Vec<(String, i64)> {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(bundle);
        self.cloud
            .get_file(&format!("backups/{bundle}"), &file)
            .unwrap();
        let plain = dir.path().join("plain.db");
        open(&file, &BackupKey::parse(&self.printed_key).unwrap(), &plain).unwrap();
        receipts(&Connection::open(plain).unwrap())
    }

    fn state(&self) -> CloudState {
        self.service.status().unwrap().cloud_state
    }

    /// The `at` of the newest cloud row of the backup log.
    fn newest_cloud_log(&self) -> String {
        raw(&self.rig)
            .query_row(
                "SELECT at FROM backup_log WHERE kind = 'cloud' AND error IS NULL ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap()
    }
}

fn receipts(conn: &Connection) -> Vec<(String, i64)> {
    conn.prepare(
        "SELECT entry_date, amount_paisa / 100 FROM vouchers WHERE type = 'receipt' ORDER BY id",
    )
    .unwrap()
    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

fn utc(day: u32, hour: u32, minute: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, day, hour, minute, 0)
        .unwrap()
}

/// The books of a restore equal the copy's: only the restore's own audit rows are new.
fn assert_same_books(
    restored: &mandi_backup::model::BackupTotals,
    copy: &mandi_backup::model::BackupTotals,
) {
    let mut restored = restored.clone();
    assert!(restored.audit_rows >= copy.audit_rows);
    restored.audit_rows = copy.audit_rows;
    assert_eq!(&restored, copy);
}

fn cloud_result(report: &mandi_backup::api::RunReport) -> Option<&mandi_backup::api::TargetResult> {
    report.results.iter().find(|r| r.kind == BackupKind::Cloud)
}

fn day_of(name: &str) -> String {
    name.rsplit('_')
        .next()
        .unwrap()
        .trim_end_matches(".mbk")
        .to_owned()
}

// ------------------------------------------------------------------------------------------------
// Section 6: the day of a copy, the catch-up, a day with no entries, one copy a day
// ------------------------------------------------------------------------------------------------

/// "A copy at 01:08 is labelled with the previous day": 20:08 UTC on 10-10 is 01:08 on 11-10 in
/// Pakistan, before the 05:00 opening. Rule 8: 19:30 UTC is 00:30 in Pakistan, still the 10th.
#[test]
fn a_copy_before_the_opening_time_belongs_to_the_previous_day() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.at(10, 20, 8);
    s.back_up();
    let names = s.cloud_names();
    assert_eq!(names.len(), 1);
    assert_eq!(day_of(&names[0]), "20261010");
    assert_eq!(
        s.cloud_label(&names[0]).label.unwrap().shop_day,
        "2026-10-10"
    );
    assert_eq!(
        s.service.status().unwrap().cloud_fresh_day.as_deref(),
        Some("2026-10-10")
    );
}

/// "A day with no entries makes no copy": the closing time of the next day, with nothing saved,
/// makes no cloud copy, and the status stays green.
#[test]
fn a_day_with_no_entries_makes_no_new_copy_and_stays_green() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.at(10, 16, 0); // 21:00 in Pakistan: the closing time.
    s.service.tick().unwrap();
    let first = s.cloud_names();
    assert_eq!(first.len(), 1);
    s.at(11, 16, 0);
    s.service.tick().unwrap();
    s.service.run_on_exit().unwrap();
    assert_eq!(s.cloud_names(), first, "no new copy without an entry");
    assert_eq!(s.state(), CloudState::Uploaded);
    s.at(14, 9, 0);
    assert_eq!(
        s.state(),
        CloudState::Uploaded,
        "days with no entry stay green"
    );
}

/// "Two copies on one day leave one": the later one, with both receipts.
#[test]
fn two_copies_on_one_day_leave_the_later_one() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    s.at(10, 11, 0);
    s.receive("10-10-2026", "250");
    assert_eq!(s.state(), CloudState::NewEntries, "amber until copied");
    s.back_up();
    let names = s.cloud_names();
    assert_eq!(names.len(), 1, "{names:?}");
    assert_eq!(
        s.receipts_in_cloud(&names[0]),
        [
            ("2026-10-10".to_owned(), 100),
            ("2026-10-10".to_owned(), 250)
        ]
    );
    assert!(s.service.status().unwrap().cloud_conflict_days.is_empty());
    assert_eq!(s.state(), CloudState::Uploaded);
}

/// "A failed replacement keeps the old copy", and "with no internet the copy is queued and the
/// status is amber" with the reason.
#[test]
fn a_failed_replacement_keeps_the_old_copy_and_waits_in_amber() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let old = s.cloud_names();
    s.at(10, 10, 0);
    s.receive("10-10-2026", "250");
    s.cloud.inner.set_offline(true);
    let report = s.back_up();
    assert!(cloud_result(&report).unwrap().queued);
    let status = s.service.status().unwrap();
    assert_eq!(status.cloud_state, CloudState::Waiting);
    assert_eq!(
        status.cloud_failure.unwrap().reason,
        Some(CloudReason::Offline)
    );
    assert_eq!(status.queue_len, 1);
    s.cloud.inner.set_offline(false);
    assert_eq!(s.cloud_names(), old, "the old copy stays");
    // An upload that breaks half way keeps it too.
    s.rig.fault.arm(BackupKind::Cloud, 0);
    s.service.retry_queue().unwrap();
    s.rig.fault.disarm();
    assert_eq!(s.cloud_names(), old);
    s.service.retry_queue().unwrap();
    assert_eq!(s.cloud_names().len(), 1);
    assert_ne!(s.cloud_names(), old);
    assert_eq!(s.state(), CloudState::Uploaded);
}

/// Section 6 and plan 104 Section 1: the status bar shows when the upload was confirmed (the same
/// time as its backup log row), a retried upload writes a row too, and a later local copy does
/// not move it.
#[test]
fn the_status_bar_time_is_the_confirmed_cloud_upload() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.cloud.inner.set_offline(true);
    s.back_up();
    assert_eq!(s.service.status().unwrap().last_cloud_at, None);
    s.at(10, 11, 30);
    s.cloud.inner.set_offline(false);
    s.service.retry_queue().unwrap();
    let uploaded = s.service.status().unwrap().last_cloud_at.unwrap();
    assert_eq!(uploaded, s.newest_cloud_log());
    assert!(uploaded.starts_with("2026-10-10T11:30"), "{uploaded}");
    s.at(10, 12, 0);
    s.service.run(Scope::LOCAL_ONLY).unwrap();
    assert_eq!(s.service.status().unwrap().last_cloud_at.unwrap(), uploaded);
}

/// "When the app opens with yesterday missing, yesterday's copy is made before today's first save
/// is written, and the snapshot holds no row of today."
#[test]
fn a_missing_day_is_copied_before_the_first_save_of_the_new_day() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.at(11, 4, 0); // 09:00 on 11-10 in Pakistan.
    let app = s.restarted();
    assert!(app.catch_up_due());
    let pending = app.catch_up_snapshot().unwrap().expect("a copy is due");
    assert!(app.status().unwrap().catch_up_running);
    // The save goes on as soon as the snapshot is taken.
    assert!(!app.catch_up_due());
    s.receive("11-10-2026", "700");
    let report = app.finish_catch_up(pending);
    assert!(first_ok(&report, BackupKind::Cloud), "{report:?}");
    let names = s.cloud_names();
    assert_eq!(names.len(), 1);
    assert_eq!(day_of(&names[0]), "20261010", "the copy of the missed day");
    assert_eq!(
        s.receipts_in_cloud(&names[0]),
        [("2026-10-10".to_owned(), 100)]
    );
    assert!(!app.catch_up_due(), "nothing more is due today");
    assert_eq!(app.status().unwrap().cloud_state, CloudState::NewEntries);
}

// ------------------------------------------------------------------------------------------------
// Section 7: retry until uploaded; a newer copy replaces the one waiting
// ------------------------------------------------------------------------------------------------

/// "An upload fails three times, then succeeds, and its state goes from waiting to ✓. A restart
/// keeps the queue." After the restart it is tried at once, without waiting 10 minutes.
#[test]
fn an_upload_that_fails_three_times_waits_across_a_restart_and_then_succeeds() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.cloud.inner.set_offline(true);
    s.back_up();
    s.service.retry_queue().unwrap();
    s.service.retry_queue().unwrap();
    let rows = s
        .service
        .list(&BackupListInput {
            show_other_shops: true,
            kind: Some(BackupKind::Cloud),
            offset: 0,
            limit: 10,
        })
        .unwrap()
        .rows;
    let waiting = rows
        .iter()
        .find(|r| r.status == RowStatus::Waiting)
        .unwrap();
    assert_eq!(waiting.attempts, Some(3));
    assert_eq!(waiting.last_reason, Some(CloudReason::Offline));
    assert_eq!(waiting.last_code, Some(BackupCode::ErrBackupCloudFailed));
    assert_eq!(waiting.shop_day.as_deref(), Some("2026-10-10"));
    s.cloud.inner.set_offline(false);
    let app = s.restarted();
    assert_eq!(
        app.status().unwrap().queue_len,
        1,
        "the restart keeps the queue"
    );
    app.tick().unwrap();
    assert_eq!(app.status().unwrap().queue_len, 0);
    assert_eq!(app.status().unwrap().cloud_state, CloudState::Uploaded);
    assert_eq!(s.cloud_names().len(), 1);
}

/// "A newer copy of the same day replaces the older one in the queue", and "retry now" sends it.
#[test]
fn a_newer_copy_of_the_same_day_replaces_the_one_waiting() {
    let s = shop();
    s.cloud.inner.set_offline(true);
    s.receive("10-10-2026", "100");
    s.back_up();
    s.at(10, 10, 0);
    s.receive("10-10-2026", "250");
    s.back_up();
    assert_eq!(s.service.status().unwrap().queue_len, 1);
    s.cloud.inner.set_offline(false);
    let report = s.service.retry_now().unwrap();
    assert!(first_ok(&report, BackupKind::Cloud), "{report:?}");
    let names = s.cloud_names();
    assert_eq!(names.len(), 1);
    assert_eq!(s.receipts_in_cloud(&names[0]).len(), 2);
}

// ------------------------------------------------------------------------------------------------
// Section 8: entries after the day's copy
// ------------------------------------------------------------------------------------------------

/// "A copy at 21:00, a save at 21:40, then app exit: the cloud has one copy for the day, and it
/// holds the 21:40 entry."
#[test]
fn an_entry_after_the_closing_copy_reaches_the_cloud_at_exit() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.at(10, 16, 0);
    s.service.tick().unwrap();
    s.at(10, 16, 40);
    s.receive_late("10-10-2026", "40");
    assert_eq!(s.state(), CloudState::NewEntries);
    s.service.run_on_exit().unwrap();
    let names = s.cloud_names();
    assert_eq!(names.len(), 1, "{names:?}");
    assert_eq!(day_of(&names[0]), "20261010");
    assert!(
        s.receipts_in_cloud(&names[0])
            .contains(&("2026-10-10".to_owned(), 40))
    );
    assert_eq!(s.state(), CloudState::Uploaded);
}

/// "The same, but the laptop dies with no exit: the next start makes the copy before the first
/// save, and it holds the 21:40 entry and nothing of the new day."
#[test]
fn an_entry_after_the_closing_copy_is_caught_up_at_the_next_start() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.at(10, 16, 0);
    s.service.tick().unwrap();
    s.at(10, 16, 40);
    s.receive_late("10-10-2026", "40");
    // No exit: the next morning the app starts again.
    s.at(11, 3, 0);
    let app = s.restarted();
    let pending = app
        .catch_up_snapshot()
        .unwrap()
        .expect("the changed day is due");
    s.receive("11-10-2026", "700");
    app.finish_catch_up(pending);
    let names = s.cloud_names();
    assert_eq!(names.len(), 1, "{names:?}");
    assert_eq!(day_of(&names[0]), "20261010");
    assert_eq!(
        s.receipts_in_cloud(&names[0]),
        [
            ("2026-10-10".to_owned(), 100),
            ("2026-10-10".to_owned(), 40)
        ]
    );
}

// ------------------------------------------------------------------------------------------------
// Section 9: the fail-safe rules
// ------------------------------------------------------------------------------------------------

/// Rule 1, first case: a copy whose books go less far than the one in the cloud (here the cloud
/// copy's high-water mark is further on, as after a clock or an old copy gone wrong) never
/// replaces it. Both are kept, the day shows as a conflict.
#[test]
fn rule_1_books_that_go_less_far_never_replace_a_copy() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let first = s.cloud_names()[0].clone();
    s.change_label(&first, |m| {
        m.label.as_mut().unwrap().high_water.audit_id += 1_000;
    });
    s.at(10, 10, 0);
    s.receive("10-10-2026", "250");
    s.back_up();
    assert_eq!(s.cloud_names().len(), 2);
    assert!(s.cloud_names().contains(&first));
    assert_eq!(
        s.service.status().unwrap().cloud_conflict_days,
        ["2026-10-10"]
    );
    let rows = s
        .service
        .list(&BackupListInput {
            show_other_shops: true,
            kind: Some(BackupKind::Cloud),
            offset: 0,
            limit: 10,
        })
        .unwrap()
        .rows;
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter().all(|r| r.status == RowStatus::Conflict),
        "{rows:?}"
    );
}

/// Rule 1, second case: a copy with another history (another laptop's books) is kept: this
/// laptop's books do not hold its newest audit row with the same chain hash (Section 15).
#[test]
fn rule_1_a_copy_with_another_history_is_kept() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let first = s.cloud_names()[0].clone();
    s.change_label(&first, |m| {
        let label = m.label.as_mut().unwrap();
        label.install_id = "another-laptop".into();
        label.high_water.audit_hash = Some("0".repeat(64));
    });
    s.at(10, 10, 0);
    s.receive("10-10-2026", "250");
    s.back_up();
    assert_eq!(s.cloud_names().len(), 2);
    assert!(s.cloud_names().contains(&first));
}

/// Rule 1, third case: after a restore of books that still hold everything in the cloud copy, the
/// new copy replaces it (Section 15: a newer restore alone never replaces).
/// Right after the restore nothing is copied by itself.
#[test]
fn rule_1_a_newer_restore_generation_replaces_the_copy() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let first = s.cloud_names()[0].clone();
    let local = s.service.list(&BackupListInput {
        show_other_shops: true,
        kind: Some(BackupKind::Local),
        offset: 0,
        limit: 1,
    });
    let local = local.unwrap().rows[0].name.clone();
    s.service
        .restore(
            Some(s.rig.w.owner.user_id),
            &RestoreInput {
                backup: BackupRef {
                    kind: BackupKind::Local,
                    name: local,
                },
                key: None,
                confirmed: true,
            },
        )
        .unwrap();
    s.at(10, 11, 0);
    s.service.run_on_exit().unwrap();
    assert_eq!(
        s.cloud_names(),
        std::slice::from_ref(&first),
        "nothing copied by itself"
    );
    s.back_up();
    let names = s.cloud_names();
    assert_eq!(names.len(), 1, "{names:?}");
    assert_ne!(names[0], first);
    assert_eq!(
        s.cloud_label(&names[0]).label.unwrap().restore_generation,
        1
    );
}

/// Rule 2: a delete that fails leaves two copies, never none; the next upload removes the extra.
#[test]
fn rule_2_a_failed_delete_leaves_two_copies_until_the_next_prune() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    s.cloud.deletes_fail.store(true, Ordering::SeqCst);
    s.at(10, 10, 0);
    s.receive("10-10-2026", "250");
    let report = s.back_up();
    assert!(
        first_ok(&report, BackupKind::Cloud),
        "the new copy is safe: {report:?}"
    );
    assert_eq!(s.cloud_names().len(), 2);
    s.cloud.deletes_fail.store(false, Ordering::SeqCst);
    s.at(10, 11, 0);
    s.receive("10-10-2026", "300");
    s.back_up();
    assert_eq!(s.cloud_names().len(), 1, "{:?}", s.cloud_names());
}

/// Rule 3: a crash after the snapshot resumes at the next start. The copy is in the outbox but
/// the state file never got it (or was lost): it is queued again and uploaded.
#[test]
fn rule_3_a_copy_left_in_the_outbox_is_uploaded_after_a_crash() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.cloud.inner.set_offline(true);
    s.back_up();
    fs::remove_file(s.rig.backups.join("backup_state.json")).unwrap();
    s.cloud.inner.set_offline(false);
    let app = s.restarted();
    assert_eq!(
        app.status().unwrap().queue_len,
        1,
        "adopted from the outbox"
    );
    app.tick().unwrap();
    assert_eq!(s.cloud_names().len(), 1);
}

/// Rule 3: a catch-up cut short after its snapshot is finished at the next start, with the books
/// of the snapshot.
#[test]
fn rule_3_a_catch_up_cut_short_is_finished_at_the_next_start() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.at(11, 4, 0);
    let app = s.restarted();
    let pending = app.catch_up_snapshot().unwrap().unwrap();
    drop(pending);
    drop(app);
    s.receive("11-10-2026", "700");
    let app = s.restarted();
    let report = app.catch_up().expect("the snapshot waits");
    assert!(first_ok(&report, BackupKind::Cloud), "{report:?}");
    let names = s.cloud_names();
    assert_eq!(names.len(), 1);
    assert_eq!(
        s.receipts_in_cloud(&names[0]),
        [("2026-10-10".to_owned(), 100)]
    );
}

/// Rule 4: each failure shows red with its reason (no internet: amber, PRD FR-20.3), and once it
/// is fixed the status goes green again.
#[test]
fn rule_4_every_failure_is_loud_and_recovers_to_green() {
    type Break = fn(&Shop, bool);
    let cases: [(&str, Break, CloudState, BackupCode, Option<CloudReason>); 6] = [
        (
            "keychain refused",
            |s, on| s.secrets.refused.store(on, Ordering::SeqCst),
            CloudState::Failed,
            BackupCode::ErrKeystoreDenied,
            None,
        ),
        (
            "no backup key",
            |s, on| {
                if on {
                    s.secrets.delete(SecretName::BackupKey).unwrap();
                } else {
                    s.secrets
                        .set(SecretName::BackupKey, &s.printed_key)
                        .unwrap();
                }
            },
            CloudState::Failed,
            BackupCode::ErrBackupKeyNotSet,
            None,
        ),
        (
            "disk full",
            |s, on| {
                s.rig
                    .disk
                    .set(if on { 1_000 } else { 10 * 1024 * 1024 * 1024 })
            },
            CloudState::Failed,
            BackupCode::ErrDiskFull,
            None,
        ),
        (
            "wrong or expired keys",
            |s, on| {
                *s.cloud.put_error.lock().unwrap() =
                    on.then(|| CloudError::Refused("InvalidAccessKeyId".into()));
            },
            CloudState::Failed,
            BackupCode::ErrBackupCloudFailed,
            Some(CloudReason::Refused),
        ),
        (
            "the bucket is missing",
            |s, on| {
                *s.cloud.put_error.lock().unwrap() = on.then_some(CloudError::NotFound);
            },
            CloudState::Failed,
            BackupCode::ErrBackupCloudFailed,
            Some(CloudReason::NotFound),
        ),
        (
            "no internet",
            |s, on| s.cloud.inner.set_offline(on),
            CloudState::Waiting,
            BackupCode::ErrBackupCloudFailed,
            Some(CloudReason::Offline),
        ),
    ];
    for (what, fail, expected, code, reason) in cases {
        let s = shop();
        s.receive("10-10-2026", "100");
        s.back_up();
        s.at(10, 10, 0);
        s.receive("10-10-2026", "250");
        fail(&s, true);
        s.back_up();
        let status = s.service.status().unwrap();
        assert_eq!(status.cloud_state, expected, "{what}: {status:?}");
        let red = expected == CloudState::Failed;
        assert_eq!(
            status.cloud_level == CloudLevel::Red,
            red,
            "{what}: red at once only for what the user must fix"
        );
        let failure = status
            .cloud_failure
            .unwrap_or_else(|| panic!("{what}: no reason"));
        assert_eq!((failure.code, failure.reason), (code, reason), "{what}");
        assert!(
            status
                .errors
                .iter()
                .any(|e| e.kind == BackupKind::Cloud && e.code == code),
            "{what}: the attention list reads these: {:?}",
            status.errors
        );
        fail(&s, false);
        s.at(10, 11, 0);
        s.service.retry_queue().unwrap();
        s.service.run_automatic(Scope::ALL).unwrap();
        let status = s.service.status().unwrap();
        assert_eq!(
            status.cloud_state,
            CloudState::Uploaded,
            "{what}: {status:?}"
        );
        assert!(status.cloud_failure.is_none(), "{what}");
        assert_eq!(s.cloud_names().len(), 1, "{what}");
    }
}

/// Rule 5: a catch-up snapshot that fails lets the save go on; the failure shows, saves do not
/// wait again for 10 minutes, and the retry succeeds.
#[test]
fn rule_5_a_failed_catch_up_never_holds_the_save() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.at(11, 4, 0);
    s.rig.disk.set(1_000);
    let app = s.restarted();
    let error = app.catch_up_snapshot().unwrap_err();
    assert_eq!(error.code, BackupCode::ErrDiskFull);
    s.receive("11-10-2026", "700");
    let status = app.status().unwrap();
    assert!(
        matches!(status.cloud_state, CloudState::Failed | CloudState::Old),
        "red: {status:?}"
    );
    assert_eq!(status.cloud_failure.unwrap().code, BackupCode::ErrDiskFull);
    assert!(!app.catch_up_due(), "the next save does not wait again");
    s.at(11, 4, 11);
    s.rig.disk.set(10 * 1024 * 1024 * 1024);
    assert!(app.catch_up_due());
    let report = app.catch_up().unwrap();
    assert!(first_ok(&report, BackupKind::Cloud), "{report:?}");
    assert!(app.status().unwrap().cloud_failure.is_none());
}

/// Rule 6: a listing that fails or is cut short deletes nothing.
#[test]
fn rule_6_a_failed_or_short_listing_deletes_nothing() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    s.at(10, 10, 0);
    s.receive("10-10-2026", "250");
    s.cloud.list_fails.store(true, Ordering::SeqCst);
    let report = s.back_up();
    assert!(first_ok(&report, BackupKind::Cloud), "{report:?}");
    assert_eq!(
        s.cloud_names().len(),
        2,
        "nothing deleted after a failed listing"
    );
    s.cloud.list_fails.store(false, Ordering::SeqCst);

    s.at(10, 11, 0);
    s.receive("10-10-2026", "300");
    // The list comes back without the copy just uploaded: it is cut short.
    *s.cloud.hidden_from_list.lock().unwrap() = Some("20261010T110000".into());
    let report = s.back_up();
    assert!(first_ok(&report, BackupKind::Cloud), "{report:?}");
    assert_eq!(s.cloud_names().len(), 3, "{:?}", s.cloud_names());
}

/// Rule 6 with plan 104's names: the day's older copy goes, other days stay; a copy named the
/// old way counts for its day.
#[test]
fn rule_6_pruning_never_takes_a_days_only_copy() {
    let s = shop();
    for date in ["10-10-2026", "11-10-2026", "12-10-2026"] {
        let day: u32 = date[..2].parse().unwrap();
        s.at(day, 9, 0);
        s.receive(date, "100");
        s.back_up();
        s.at(day, 10, 0);
        s.receive(date, "200");
        s.back_up();
    }
    let days: BTreeSet<String> = s.cloud_names().iter().map(|n| day_of(n)).collect();
    assert_eq!(s.cloud_names().len(), 3);
    assert_eq!(days.len(), 3);
}

/// Rule 7: after a long gap, one catch-up copy, labelled with the last day that has entries.
#[test]
fn rule_7_a_long_gap_makes_one_copy_of_the_last_day_with_entries() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.at(15, 6, 0);
    let app = s.restarted();
    app.tick().unwrap();
    app.tick().unwrap();
    let names = s.cloud_names();
    assert_eq!(names.len(), 1, "{names:?}");
    assert_eq!(day_of(&names[0]), "20261010");
    assert_eq!(
        app.status().unwrap().cloud_fresh_day.as_deref(),
        Some("2026-10-10")
    );
}

/// Plan 104 Section 15.3: an entry saved while the laptop showed next year is the first change in
/// no copy. It must not hide the days saved after it: before the first save of 12-10, 11-10 still
/// gets its copy.
#[test]
fn an_entry_saved_in_a_wrong_year_does_not_hide_a_missed_day() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let wrong = Utc.with_ymd_and_hms(2027, 10, 10, 9, 0, 0).unwrap();
    s.rig.w.env.clock.set(wrong);
    s.receive("10-10-2027", "5");
    s.at(11, 6, 0); // The clock is put right.
    s.receive("11-10-2026", "700");
    s.at(12, 4, 0);
    let app = s.restarted();
    assert!(app.catch_up_due(), "11-10 is in no copy");
    let report = app.catch_up().expect("a copy is due");
    assert!(first_ok(&report, BackupKind::Cloud), "{report:?}");
    let names = s.cloud_names();
    assert_eq!(
        names.iter().map(|n| day_of(n)).collect::<Vec<_>>(),
        ["20261010", "20261011"],
        "{names:?}"
    );
    assert_eq!(
        s.receipts_in_cloud(&names[1]),
        [
            ("2026-10-10".to_owned(), 100),
            ("2027-10-10".to_owned(), 5),
            ("2026-10-11".to_owned(), 700),
        ]
    );
    assert!(!app.status().unwrap().clock_behind, "the clock is right");
    assert!(!app.catch_up_due(), "nothing more is due today");
}

/// Rule 9: at exit the snapshot is taken first; if the upload cannot finish, it goes on at the
/// next start.
#[test]
fn rule_9_the_exit_copy_goes_on_at_the_next_start() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.cloud.inner.set_offline(true);
    s.service.run_on_exit().unwrap();
    s.cloud.inner.set_offline(false);
    assert!(s.cloud_names().is_empty(), "nothing reached the cloud");
    let app = s.restarted();
    app.tick().unwrap();
    assert_eq!(s.cloud_names().len(), 1);
    assert_eq!(s.receipts_in_cloud(&s.cloud_names()[0]).len(), 1);
}

/// Rule 10: the test restore reads the newest day and clears the monthly reminder.
#[test]
fn rule_10_the_test_restore_reads_the_newest_day() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    s.at(11, 9, 0);
    s.receive("11-10-2026", "200");
    s.back_up();
    assert!(s.service.status().unwrap().test_restore_due);
    let result = s
        .service
        .test_restore(&TestRestoreInput {
            backup: None,
            key: None,
        })
        .unwrap();
    assert!(result.ok, "{result:?}");
    assert_eq!(result.backup.name, s.cloud_names()[1]);
    assert!(!s.service.status().unwrap().test_restore_due);
}

/// Rule 3: a state file that cannot be saved shows red until a save works again.
#[test]
fn rule_3_a_state_file_that_cannot_be_saved_is_loud() {
    let s = shop();
    s.receive("10-10-2026", "100");
    let state_file = s.rig.backups.join("backup_state.json");
    fs::remove_file(&state_file).unwrap();
    // A folder where the file should be: every save of it fails.
    fs::create_dir_all(state_file.join("in-the-way")).unwrap();
    s.back_up();
    let status = s.service.status().unwrap();
    assert!(
        matches!(status.cloud_state, CloudState::Failed | CloudState::Old),
        "{status:?}"
    );
    assert!(
        status
            .errors
            .iter()
            .any(|e| e.file.as_deref() == Some("backup_state.json")),
        "{:?}",
        status.errors
    );
    fs::remove_dir_all(&state_file).unwrap();
    s.at(10, 10, 0);
    s.receive("10-10-2026", "250");
    s.back_up();
    let status = s.service.status().unwrap();
    assert_eq!(status.cloud_state, CloudState::Uploaded, "{status:?}");
    assert!(status.errors.is_empty(), "{:?}", status.errors);
}

/// Section 10: a change is announced on upload success, on failure and when a copy is queued.
#[test]
fn every_change_of_the_backups_is_announced() {
    let s = shop();
    s.receive("10-10-2026", "100");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let heard = Arc::clone(&seen);
    let service = Arc::downgrade(&s.service);
    s.service.on_change(move || {
        if let Some(service) = service.upgrade() {
            let status = service.status().unwrap();
            heard
                .lock()
                .unwrap()
                .push((status.cloud_state, status.queue_len, status.running));
        }
    });
    let take = || std::mem::take(&mut *seen.lock().unwrap());

    s.back_up();
    let changes = take();
    assert!(
        changes.contains(&(CloudState::Uploaded, 0, true)),
        "success: {changes:?}"
    );
    assert_eq!(
        changes.last(),
        Some(&(CloudState::Uploaded, 0, false)),
        "the run ended"
    );

    s.at(10, 10, 0);
    s.receive("10-10-2026", "250");
    s.cloud.inner.set_offline(true);
    s.back_up();
    let changes = take();
    assert!(
        changes.iter().any(|c| c.1 == 1),
        "a new queue entry: {changes:?}"
    );
    assert_eq!(
        changes.last(),
        Some(&(CloudState::Waiting, 1, false)),
        "the failure"
    );

    s.cloud.inner.set_offline(false);
    s.service.retry_queue().unwrap();
    assert_eq!(take().last(), Some(&(CloudState::Uploaded, 0, false)));
}

// ------------------------------------------------------------------------------------------------
// Section 7: a new laptop (PRD FR-20.11)
// ------------------------------------------------------------------------------------------------

/// Daily copies over three days, with days closed; a fresh laptop lists them (newest day first),
/// refuses a wrong key with nothing changed, restores the newest day with the printed key, and
/// gets back the same totals, chains and closed days. The same from the .mbk file. Its next daily
/// copy goes to the same cloud, beside the old laptop's, and covers the new day.
#[test]
fn a_new_laptop_gets_back_the_newest_day_and_carries_on() {
    use new_computer::*;

    let old = old_computer();
    let ctx = &old.rig.w.env.ctx;
    let clock = &old.rig.w.env.clock;
    let owner = &old.rig.w.owner;
    for date in [10, 11, 12] {
        clock.set(utc(date, 9, 0));
        let mut input = rupees_input(old.rig.w.arshad, "100");
        input.date = format!("{date}-10-2026");
        vouchers::save_receipt(ctx, owner, &input).unwrap();
        old.back_up();
    }
    clock.set(utc(12, 10, 0));
    day::close(
        ctx,
        owner,
        &mandi_services::core::vouchers::DayCloseInput {
            up_to: "11-10-2026".into(),
        },
    )
    .unwrap();
    clock.set(utc(12, 11, 0));
    let mut input = rupees_input(old.rig.w.arshad, "300");
    input.date = "12-10-2026".into();
    vouchers::save_receipt(ctx, owner, &input).unwrap();
    old.back_up();
    let newest = old.latest(BackupKind::Cloud);
    let (_keep, plain) = old.unpack_cloud(&newest);
    let source_totals = mandi_backup::snapshot::inspect(&plain).unwrap().totals;
    let closed = day::status(ctx).unwrap().closed_up_to;

    let new = new_computer(old.cloud.clone());
    let copies = new
        .service
        .first_run_list(&list_input(cloud_source(&old)))
        .unwrap();
    let days: Vec<_> = copies
        .rows
        .iter()
        .map(|r| r.shop_day.clone().unwrap())
        .collect();
    assert_eq!(
        days,
        ["2026-10-12", "2026-10-11", "2026-10-10"],
        "one a day, newest first"
    );

    // A wrong key changes nothing.
    let before = new.fingerprint();
    let wrong = BackupKey::generate().unwrap().display();
    let refused = new.service.first_run_restore(
        &FirstRunRestoreInput {
            source: cloud_source(&old),
            copy: newest.clone(),
            key: wrong,
        },
        &|_| {},
    );
    assert_eq!(refused.unwrap_err().code, BackupCode::ErrBackupKeyWrong);
    assert_eq!(new.fingerprint(), before);
    assert!(new.is_fresh());

    let preview = new
        .service
        .first_run_preview(
            &FirstRunPreviewInput {
                source: cloud_source(&old),
                copy: None,
                key: old.printed_key.clone(),
            },
            &|_| {},
        )
        .unwrap();
    assert_eq!(preview.copy.name, newest, "the newest day is chosen first");
    let done = new
        .service
        .first_run_restore(
            &FirstRunRestoreInput {
                source: cloud_source(&old),
                copy: newest.clone(),
                key: old.printed_key.clone(),
            },
            &|_| {},
        )
        .unwrap();
    assert_same_books(&done.totals, &source_totals);
    mandi_services::ledger::verify_journal_chain(&new.ctx).unwrap();
    let health = mandi_services::health::check_books(&new.ctx).unwrap();
    assert_eq!(health.difference.rupees(), 0);
    assert_eq!(day::status(&new.ctx).unwrap().closed_up_to, closed);
    assert_eq!(closed.as_deref(), Some("2026-10-11"));

    // The same from the .mbk file on another new laptop.
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join(&newest);
    old.cloud
        .get_file(&format!("backups/{newest}"), &file)
        .unwrap();
    let other = new_computer(old.cloud.clone());
    let from_file = other
        .service
        .first_run_restore(
            &FirstRunRestoreInput {
                source: mandi_backup::api::RestoreSource::File(file.display().to_string()),
                copy: newest.clone(),
                key: old.printed_key.clone(),
            },
            &|_| {},
        )
        .unwrap();
    assert_same_books(&from_file.totals, &source_totals);

    // The daily copy goes on to the same place. The old laptop's copies stay: the new laptop's
    // copy of its own day sits beside them.
    auth::login(&new.ctx, "owner", &Secret::new(common::OWNER_PASSWORD)).unwrap();
    let actor = auth::require(&new.ctx).unwrap();
    let mut input = rupees_input(old.rig.w.arshad, "50");
    input.date = "09-11-2026".into();
    vouchers::save_receipt(&new.ctx, &actor, &input).unwrap();
    assert_eq!(
        new.service.status().unwrap().cloud_state,
        CloudState::NewEntries
    );
    new.service.run_on_exit().unwrap();
    assert_eq!(
        new.service.status().unwrap().cloud_state,
        CloudState::Uploaded
    );
    let listed = new
        .service
        .list(&BackupListInput {
            show_other_shops: true,
            kind: Some(BackupKind::Cloud),
            offset: 0,
            limit: 20,
        })
        .unwrap();
    assert!(listed.cloud_reachable);
    let days: Vec<_> = listed
        .rows
        .iter()
        .map(|r| r.shop_day.clone().unwrap())
        .collect();
    assert_eq!(
        days,
        ["2026-11-09", "2026-10-12", "2026-10-11", "2026-10-10"],
        "{:?}",
        listed.rows
    );
    assert!(listed.rows.iter().all(|r| r.status == RowStatus::Good));
}
