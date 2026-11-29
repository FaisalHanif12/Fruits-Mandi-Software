//! Robustness: the app process is KILLED at every step of a cloud copy (plan 104 Section 9 rules
//! 2, 3, 6 and 9; NFR-REL-1; NFR-BAK-4, NFR-BAK-9). A child copy of this test binary runs the
//! backup and calls `std::process::abort()` at one exact step: no destructor runs, nothing is
//! flushed by us. The parent then opens the same data file, backups folder and cloud folder, as
//! the next start of the app would, and checks:
//!
//! 1. right after the kill the day still has a whole cloud copy with what it had before;
//! 2. both hash chains of the books verify and no saved receipt is lost;
//! 3. after the app runs again: one whole copy of the day with every receipt of that day, an
//!    empty queue and outbox, and a green status.
//!
//! Two more cases lose or damage `backup_state.json` after the outbox was written (a crash between
//! the two writes). No network and no real Keychain.
//!
//! Run: `cargo test -p mandi-backup --test robustness_plan104_kill`.
#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
mod harness;
mod new_computer;
mod robustness_plan104_support;
#[allow(dead_code)]
#[path = "../../services/tests/bikri_preview/support.rs"]
mod support;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use mandi_backup::api::CloudState;
use mandi_backup::cloud::{
    CloudAccount, CloudError, CloudFactory, CloudObject, CloudStore, LocalFolderCloud,
};
use mandi_backup::daily_pack::{PackFile, PackSource};
use mandi_backup::error::BackupError;
use mandi_backup::io::IoHook;
use mandi_backup::model::BackupKind;
use mandi_backup::run::Scope;
use mandi_backup::secrets::{SecretName, SecretStore};
use mandi_backup::service::{BackupConfig, BackupParts, BackupService};
use mandi_backup::settings::BackupSettings;
use mandi_db::audit::{AuditKey, MemoryKeyStore, verify_audit_chain};
use mandi_db::clock::ManualClock;
use mandi_db::disk::DiskProbe;
use mandi_db::{Db, DbOptions};
use mandi_services::db::rusqlite::Connection;
use robustness_plan104_support::*;
use serde::{Deserialize, Serialize};

const STEP_VAR: &str = "ROBUST_KILL_STEP";
const DIR_VAR: &str = "ROBUST_KILL_DIR";

#[derive(Serialize, Deserialize)]
struct Info {
    db: PathBuf,
    backups: PathBuf,
    cloud: PathBuf,
    printed_key: String,
}

/// Which step to die at, and the switch that arms it.
struct Killer {
    step: String,
    dir: PathBuf,
    backups: PathBuf,
    armed: AtomicBool,
    disk_calls: AtomicUsize,
}

impl Killer {
    fn hit(&self, step: &str) {
        if self.armed.load(Ordering::SeqCst) && self.step == step {
            fs::write(self.dir.join("killed"), step).unwrap();
            std::process::abort();
        }
    }

    fn sealing(&self) -> bool {
        fs::read_dir(self.backups.join("tmp")).is_ok_and(|d| {
            d.flatten()
                .any(|e| e.file_name().to_string_lossy().ends_with(".mbk.partial"))
        })
    }
}

struct KillDisk(Arc<Killer>);

impl DiskProbe for KillDisk {
    fn available_bytes(&self, _: &Path) -> io::Result<u64> {
        if self.0.armed.load(Ordering::SeqCst)
            && self.0.disk_calls.fetch_add(1, Ordering::SeqCst) == 1
        {
            // The second question of a run comes after the snapshot is taken and checked.
            self.0.hit("after-snapshot");
        }
        Ok(PLENTY)
    }
}

struct KillHook(Arc<Killer>);

impl IoHook for KillHook {
    fn before_write(&self, target: BackupKind, _: u64) -> io::Result<()> {
        if target == BackupKind::Local && self.0.sealing() {
            self.0.hit("mid-seal");
        }
        if target == BackupKind::Cloud {
            self.0.hit("mid-upload");
        }
        Ok(())
    }
}

struct KillStore {
    inner: LocalFolderCloud,
    killer: Arc<Killer>,
}

impl CloudStore for KillStore {
    fn put_file(&self, key: &str, source: &Path, hook: &dyn IoHook) -> Result<(), CloudError> {
        if key.ends_with(".json") {
            self.killer.hit("checked-no-label");
        }
        self.inner.put_file(key, source, hook)
    }
    fn get_file(&self, key: &str, dest: &Path) -> Result<(), CloudError> {
        if key.ends_with(".mbk") {
            self.killer.hit("uploaded-unchecked");
        }
        self.inner.get_file(key, dest)
    }
    fn list(&self, prefix: &str) -> Result<Vec<CloudObject>, CloudError> {
        self.killer.hit("labelled-not-pruned");
        self.inner.list(prefix)
    }
    fn delete(&self, key: &str) -> Result<(), CloudError> {
        self.inner.delete(key)?;
        if key.ends_with(".mbk") {
            self.killer.hit("mid-delete");
        }
        Ok(())
    }
}

struct KillFactory {
    store: Arc<KillStore>,
    killer: Arc<Killer>,
}

impl CloudFactory for KillFactory {
    fn open(
        &self,
        _: &BackupSettings,
        _: &dyn SecretStore,
    ) -> Result<Arc<dyn CloudStore>, BackupError> {
        // Opened right after the copy is queued and before the first byte goes up.
        self.killer.hit("queued");
        Ok(self.store.clone())
    }
    fn open_account(&self, _: &CloudAccount) -> Result<Arc<dyn CloudStore>, BackupError> {
        Ok(self.store.clone())
    }
    fn ready(&self, _: &BackupSettings, _: &dyn SecretStore) -> bool {
        true
    }
}

/// The readable pack is built after the prune and before the upload is remembered.
struct KillPack(Arc<Killer>);

impl PackSource for KillPack {
    fn build(&self, _: &str, _: &Path, _: &Path) -> Result<Vec<PackFile>, BackupError> {
        self.0.hit("pruned-not-saved");
        Ok(Vec::new())
    }
    fn pending(&self) -> bool {
        true
    }
}

/// The child: sets the shop up, then dies at the step named in the environment.
#[test]
fn kill_child() {
    let Ok(step) = std::env::var(STEP_VAR) else {
        return;
    };
    let dir = PathBuf::from(std::env::var(DIR_VAR).unwrap());
    let s = shop();
    let info = Info {
        db: s.rig.w.dir.path().join("data").join("mandi.db"),
        backups: s.rig.backups.clone(),
        cloud: s.rig.root.path().join("cloud"),
        printed_key: s.printed_key.clone(),
    };
    fs::write(dir.join("info.json"), serde_json::to_vec(&info).unwrap()).unwrap();
    let killer = Arc::new(Killer {
        step: step.trim_start_matches("catch-up:").to_owned(),
        dir: dir.clone(),
        backups: s.rig.backups.clone(),
        armed: AtomicBool::new(false),
        disk_calls: AtomicUsize::new(0),
    });
    let service = || {
        Arc::new(BackupService::new(
            Arc::clone(s.rig.w.env.ctx.db()),
            BackupConfig {
                backups_dir: s.rig.backups.clone(),
                app_version: "0.0.0-test".to_owned(),
            },
            BackupParts {
                secrets: s.secrets.clone(),
                cloud: Arc::new(KillFactory {
                    store: Arc::new(KillStore {
                        inner: s.rig.cloud.clone(),
                        killer: killer.clone(),
                    }),
                    killer: killer.clone(),
                }),
                disk: Arc::new(KillDisk(killer.clone())),
                hook: Arc::new(KillHook(killer.clone())),
                pack: Arc::new(KillPack(killer.clone())),
            },
        ))
    };
    if step.starts_with("catch-up:") {
        s.receive("10-10-2026", "100"); // The laptop is shut: no copy of 10-10.
        s.set_clock(oct(11, 4, 0));
        let app = service();
        let pending = app.catch_up_snapshot().unwrap().unwrap();
        if killer.step == "snapshot-waiting" {
            killer.armed.store(true, Ordering::SeqCst);
            killer.hit("snapshot-waiting");
        }
        s.receive("11-10-2026", "700");
        killer.armed.store(true, Ordering::SeqCst);
        app.finish_catch_up(pending);
    } else {
        s.receive("10-10-2026", "100");
        s.back_up();
        s.set_clock(oct(10, 11, 0));
        s.receive("10-10-2026", "250");
        fs::copy(
            s.rig.backups.join("backup_state.json"),
            dir.join("state-before.json"),
        )
        .unwrap();
        let app = service();
        killer.armed.store(true, Ordering::SeqCst);
        app.run(Scope::ALL).unwrap();
    }
    panic!("the step {step} was never reached");
}

/// Runs the child until it dies at `step`. Returns what it left behind.
fn kill_at(step: &str) -> (tempfile::TempDir, Info) {
    let dir = tempfile::tempdir().unwrap();
    let scratch = dir.path().join("tmp");
    fs::create_dir_all(&scratch).unwrap();
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["kill_child", "--exact", "--nocapture", "--test-threads=1"])
        .env(STEP_VAR, step)
        .env(DIR_VAR, dir.path())
        .env("TMPDIR", &scratch)
        .output()
        .unwrap();
    assert!(!out.status.success(), "{step}: the child did not die");
    let wanted = step.trim_start_matches("catch-up:");
    assert_eq!(
        fs::read_to_string(dir.path().join("killed")).unwrap_or_default(),
        wanted,
        "{step}: died somewhere else:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(out.status.signal(), Some(6), "{step}: SIGABRT");
    }
    let info: Info =
        serde_json::from_slice(&fs::read(dir.path().join("info.json")).unwrap()).unwrap();
    (dir, info)
}

/// The next start of the app on what the killed process left.
struct Next {
    clock: Arc<ManualClock>,
    db: Arc<Db>,
    secrets: Arc<Keyring>,
    info: Info,
}

impl Next {
    fn new(info: Info, at: chrono::DateTime<chrono::Utc>) -> Self {
        let clock = Arc::new(ManualClock::new(at));
        let options = DbOptions {
            clock: clock.clone(),
            key_store: Arc::new(MemoryKeyStore::new(AuditKey::from_bytes([7; 32]))),
            ..DbOptions::new(info.backups.join("pre-migration"))
        };
        let db = Arc::new(Db::open_checked(&info.db, options).unwrap());
        let secrets = Arc::new(Keyring::default());
        secrets
            .set(SecretName::BackupKey, &info.printed_key)
            .unwrap();
        secrets
            .set(SecretName::CloudAccessKeyId, "AKIATEST")
            .unwrap();
        secrets.set(SecretName::CloudSecretAccessKey, "x").unwrap();
        Self {
            clock,
            db,
            secrets,
            info,
        }
    }

    fn app(&self) -> Arc<BackupService> {
        Arc::new(BackupService::new(
            Arc::clone(&self.db),
            BackupConfig {
                backups_dir: self.info.backups.clone(),
                app_version: "0.0.0-test".to_owned(),
            },
            BackupParts {
                secrets: self.secrets.clone(),
                cloud: Arc::new(mandi_backup::cloud::FixedCloud(Arc::new(
                    LocalFolderCloud::new(&self.info.cloud),
                ))),
                disk: Arc::new(mandi_db::disk::FixedDiskProbe(PLENTY)),
                hook: Arc::new(mandi_backup::io::NoHook),
                pack: Arc::new(mandi_backup::daily_pack::PendingPack),
            },
        ))
    }

    fn cloud(&self) -> PathBuf {
        self.info.cloud.join("backups")
    }

    fn copies_of(&self, day: &str) -> Vec<Vec<i64>> {
        good_copies(&self.cloud())
            .iter()
            .filter(|n| day_of(n) == day)
            .map(|n| receipts_in_bundle(&self.cloud().join(n), &self.info.printed_key))
            .collect()
    }

    fn check_books(&self, receipts_wanted: &[i64]) {
        let conn = Connection::open(&self.info.db).unwrap();
        let key = AuditKey::from_bytes([7; 32]);
        verify_audit_chain(&conn, &key).unwrap();
        mandi_db::ledger::verify_journal_chain(&conn, &key).unwrap();
        assert_eq!(robustness_plan104_support::receipts(&conn), receipts_wanted);
    }
}

/// The app after a restart: ticks every 11 minutes, then is closed.
fn run_again(next: &Next) -> Arc<BackupService> {
    let app = next.app();
    for _ in 0..4 {
        app.tick().unwrap();
        next.clock.advance_seconds(11 * 60);
    }
    app.run_on_exit().unwrap();
    app
}

fn outbox_bundles(info: &Info) -> Vec<String> {
    bundle_names(&info.backups.join("outbox"))
}

fn partials_in(info: &Info) -> Vec<PathBuf> {
    let mut found = Vec::new();
    walk(&info.backups, &mut found);
    walk(&info.cloud, &mut found);
    found.retain(|p| p.to_string_lossy().ends_with(".partial"));
    found
}

enum State {
    AsLeft,
    BeforeTheRun,
    Garbage,
}

fn check_a_kill_during_a_copy(step: &str, state: State) {
    let (dir, info) = kill_at(step);
    match state {
        State::AsLeft => {}
        State::BeforeTheRun => {
            fs::copy(
                dir.path().join("state-before.json"),
                info.backups.join("backup_state.json"),
            )
            .unwrap();
        }
        State::Garbage => {
            fs::write(info.backups.join("backup_state.json"), b"{ half writ").unwrap();
        }
    }
    let next = Next::new(info, oct(10, 11, 30));
    // 1. The day still has a whole copy with what it had before.
    let before = next.copies_of("20261010");
    assert!(
        before.iter().any(|r| r.contains(&100)),
        "{step}: right after the kill the day has no whole copy: {before:?}, cloud {:?}",
        bundle_names(&next.cloud())
    );
    // 2. The books.
    next.check_books(&[100, 250]);
    // 3. The app runs again.
    let app = run_again(&next);
    let after = next.copies_of("20261010");
    assert_eq!(after, [vec![100, 250]], "{step}: after the restart");
    assert_eq!(
        bundle_names(&next.cloud()),
        good_copies(&next.cloud()),
        "{step}: no half or unlabelled copy stays"
    );
    assert!(outbox_bundles(&next.info).is_empty(), "{step}: outbox");
    assert!(
        partials_in(&next.info).is_empty(),
        "{step}: {:?}",
        partials_in(&next.info)
    );
    let status = app.status().unwrap();
    assert_eq!(status.queue_len, 0, "{step}");
    assert_eq!(
        status.cloud_state,
        CloudState::Uploaded,
        "{step}: {status:?}"
    );
}

fn check_a_kill_during_a_catch_up(step: &str) {
    let (_dir, info) = kill_at(step);
    let next = Next::new(info, oct(11, 4, 30));
    next.check_books(if step.ends_with("snapshot-waiting") {
        &[100]
    } else {
        &[100, 700]
    });
    let app = next.app();
    for _ in 0..4 {
        app.tick().unwrap();
        next.clock.advance_seconds(11 * 60);
    }
    assert_eq!(
        next.copies_of("20261010"),
        [vec![100]],
        "{step}: 10-10 must get its copy, with nothing of 11-10"
    );
    assert!(outbox_bundles(&next.info).is_empty(), "{step}: outbox");
    app.run_on_exit().unwrap();
    assert_eq!(next.copies_of("20261010"), [vec![100]], "{step}");
}

#[test]
fn killed_after_the_snapshot() {
    check_a_kill_during_a_copy("after-snapshot", State::AsLeft);
}

#[test]
fn killed_while_the_bundle_is_sealed() {
    check_a_kill_during_a_copy("mid-seal", State::AsLeft);
}

#[test]
fn killed_after_the_queue_is_written() {
    check_a_kill_during_a_copy("queued", State::AsLeft);
}

#[test]
fn killed_between_the_outbox_and_the_state_file() {
    check_a_kill_during_a_copy("queued", State::BeforeTheRun);
}

#[test]
fn killed_with_the_state_file_half_written() {
    check_a_kill_during_a_copy("queued", State::Garbage);
}

#[test]
fn killed_in_the_middle_of_the_upload() {
    check_a_kill_during_a_copy("mid-upload", State::AsLeft);
}

#[test]
fn killed_after_the_upload_before_the_checksum() {
    check_a_kill_during_a_copy("uploaded-unchecked", State::AsLeft);
}

#[test]
fn killed_after_the_checksum_before_the_label() {
    check_a_kill_during_a_copy("checked-no-label", State::AsLeft);
}

#[test]
fn killed_after_the_label_before_the_prune() {
    check_a_kill_during_a_copy("labelled-not-pruned", State::AsLeft);
}

#[test]
fn killed_in_the_middle_of_a_delete() {
    check_a_kill_during_a_copy("mid-delete", State::AsLeft);
}

#[test]
fn killed_after_the_prune_before_the_state_is_saved() {
    check_a_kill_during_a_copy("pruned-not-saved", State::AsLeft);
}

#[test]
fn killed_after_the_catch_up_snapshot() {
    check_a_kill_during_a_catch_up("catch-up:snapshot-waiting");
}

#[test]
fn killed_while_the_catch_up_is_sealed() {
    check_a_kill_during_a_catch_up("catch-up:mid-seal");
}

#[test]
fn killed_after_the_catch_up_is_queued() {
    check_a_kill_during_a_catch_up("catch-up:queued");
}

#[test]
fn killed_in_the_middle_of_the_catch_up_upload() {
    check_a_kill_during_a_catch_up("catch-up:mid-upload");
}

#[test]
fn killed_before_the_catch_up_label() {
    check_a_kill_during_a_catch_up("catch-up:checked-no-label");
}
