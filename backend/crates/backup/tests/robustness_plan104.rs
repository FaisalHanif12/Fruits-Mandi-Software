//! Robustness: fault injection on the one-cloud-copy-a-day backup (plan 104 Sections 6 to 12,
//! PRD FR-20.3 v1.62, FR-20.6, FR-20.9, FR-20.11, NFR-BAK-2 to BAK-12, NFR-REL-1, NFR-REL-11).
//! Each test tries to make the backup lose, corrupt or hide a day. The process-kill tests are in
//! `robustness_plan104_kill.rs`. No test calls the real network or the real Keychain.
//!
//! Run: `cargo test -p mandi-backup --test robustness_plan104`. The same file is also run with
//! `TZ=UTC` and `TZ=America/New_York`. The real full-disk test mounts a small disk image and is
//! ignored by default: add `-- --ignored` on a Mac.
#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
mod harness;
mod new_computer;
mod robustness_plan104_support;
#[allow(dead_code)]
#[path = "../../services/tests/bikri_preview/support.rs"]
mod support;

use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use harness::{fingerprint, first_ok, rupees_input};
use mandi_backup::api::{
    BackupRef, CloudAccountInput, CloudLevel, CloudState, FirstRunListInput, FirstRunRestoreInput,
    RestoreInput, RestoreSource, RowStatus, TestRestoreInput,
};
use mandi_backup::cloud::{CloudStore, ObjectStoreCloud};
use mandi_backup::error::{BackupCode, CloudReason};
use mandi_backup::model::{BackupKind, Manifest};
use mandi_backup::run::Scope;
use mandi_backup::secrets::{SecretName, SecretStore};
use mandi_backup::service::{BackupConfig, BackupParts, BackupService};
use mandi_db::audit::{AuditKey, MemoryKeyStore};
use mandi_db::clock::{Clock, ManualClock};
use mandi_db::{Db, DbOptions};
use mandi_services::{Secret, auth, vouchers};
use robustness_plan104_support::*;

const OCT10: &str = "10-10-2026";
const OCT11: &str = "11-10-2026";

fn cloud_ref(name: &str) -> BackupRef {
    BackupRef {
        kind: BackupKind::Cloud,
        name: name.to_owned(),
    }
}

/// A shop with one good cloud copy of 10-10 that holds the receipt of 100. The clock is then at
/// 11:00 UTC (16:00 in Pakistan) with a second receipt of 250 not yet copied.
fn shop_with_one_copy_and_a_new_entry() -> (Shop, String) {
    let s = shop();
    s.receive(OCT10, "100");
    s.back_up();
    let first = s.cloud_names()[0].clone();
    s.set_clock(oct(10, 11, 0));
    s.receive(OCT10, "250");
    (s, first)
}

// ================================================================================================
// 1. Network cut mid-upload and mid-delete
// ================================================================================================

/// Rule 2: whatever step the connection drops at, the day keeps a whole copy with at least what
/// it had before; once the connection is back there is one whole copy with everything.
#[test]
fn network_cut_at_every_cloud_step_never_loses_the_day() {
    for step in [
        Break::PutBundle,
        Break::VerifyDownload,
        Break::VerifyGarbage,
        Break::PutManifest,
        Break::List,
        Break::DeleteBundle,
        Break::DeleteManifest,
    ] {
        let (s, _first) = shop_with_one_copy_and_a_new_entry();
        s.cloud.break_at(Some(step));
        s.back_up();
        assert!(
            s.cloud_holds(100),
            "{step:?}: the day must keep a whole copy, got {:?}",
            s.cloud_names()
        );
        s.rig.fault.disarm();
        s.cloud.break_at(None);
        // The app retries every 10 minutes.
        for minute in [11, 22, 33] {
            s.set_clock(oct(10, 11, minute));
            s.service.tick().unwrap();
        }
        s.service.run_on_exit().unwrap();
        assert!(
            s.cloud_holds(250),
            "{step:?}: the new entry must reach the cloud, {:?}",
            s.cloud_names()
        );
        // A later upload of the day removes anything a failed delete left behind.
        s.set_clock(oct(10, 12, 0));
        s.receive(OCT10, "300");
        s.back_up();
        let good = s.good_copies();
        assert_eq!(
            s.cloud_names(),
            good,
            "{step:?}: no broken or unlabelled bundle stays"
        );
        assert_eq!(good.len(), 1, "{step:?}: one copy a day, {good:?}");
        assert_eq!(s.receipts_in(&good[0]), [100, 250, 300], "{step:?}");
        let status = s.status();
        assert_eq!(
            status.cloud_state,
            CloudState::Uploaded,
            "{step:?}: {status:?}"
        );
        assert_eq!(status.queue_len, 0, "{step:?}");
        assert!(s.partials().is_empty(), "{step:?}: {:?}", s.partials());
        assert_eq!(s.live_receipts(), [100, 250, 300], "{step:?}: the books");
    }
}

/// An upload cut half way through the bytes leaves no object under a real name.
#[test]
fn network_cut_in_the_middle_of_the_bytes_leaves_the_old_copy() {
    let (s, first) = shop_with_one_copy_and_a_new_entry();
    s.rig.fault.arm(BackupKind::Cloud, 0);
    let report = s.back_up();
    s.rig.fault.disarm();
    assert!(
        report
            .results
            .iter()
            .any(|r| r.kind == BackupKind::Cloud && r.queued),
        "{report:?}"
    );
    assert_eq!(s.cloud_names(), std::slice::from_ref(&first));
    assert_eq!(s.good_copies(), [first]);
    assert!(s.partials().is_empty(), "{:?}", s.partials());
}

// ================================================================================================
// 2. Disk full before and during a snapshot
// ================================================================================================

#[test]
fn disk_full_before_the_snapshot_writes_nothing_and_recovers() {
    let (s, first) = shop_with_one_copy_and_a_new_entry();
    s.disk.set(1_000);
    let report = s.back_up();
    assert!(
        report
            .results
            .iter()
            .all(|r| !r.ok && r.code == Some(BackupCode::ErrDiskFull)),
        "{report:?}"
    );
    assert_eq!(s.good_copies(), [first]);
    assert!(s.partials().is_empty());
    let status = s.status();
    assert_eq!(status.cloud_state, CloudState::Failed, "{status:?}");
    assert_eq!(status.cloud_level, CloudLevel::Red);
    assert_eq!(status.cloud_failure.unwrap().code, BackupCode::ErrDiskFull);
    s.disk.set(PLENTY);
    s.set_clock(oct(10, 11, 30));
    s.back_up();
    assert_eq!(s.good_copies().len(), 1);
    assert!(s.cloud_holds(250));
    assert_eq!(s.status().cloud_state, CloudState::Uploaded);
}

/// A real full disk (ENOSPC) while the snapshot and the other copies are written. The backups
/// folder is on a small mounted disk image filled to the brim; the free-space check is told there
/// is room, so the write itself meets the full disk.
#[cfg(target_os = "macos")]
#[test]
#[ignore = "mounts a small disk image with hdiutil; run on request on a Mac"]
fn a_real_full_disk_during_the_copy_leaves_the_books_and_the_old_copy() {
    use std::process::Command;
    let tmp = tempfile::tempdir().unwrap();
    let image = tmp.path().join("full.dmg");
    let mount = tmp.path().join("vol");
    fs::create_dir_all(&mount).unwrap();
    let run = |cmd: &mut Command| {
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{cmd:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run(Command::new("hdiutil")
        .args([
            "create",
            "-size",
            "24m",
            "-fs",
            "HFS+",
            "-volname",
            "MandiFull",
        ])
        .arg(&image));
    run(Command::new("hdiutil")
        .args(["attach", "-nobrowse", "-mountpoint"])
        .arg(&mount)
        .arg(&image));
    struct Detach(std::path::PathBuf);
    impl Drop for Detach {
        fn drop(&mut self) {
            let _ = Command::new("hdiutil")
                .args(["detach", "-force"])
                .arg(&self.0)
                .output();
        }
    }
    let _detach = Detach(mount.clone());

    let (mut s, first) = shop_with_one_copy_and_a_new_entry();
    // Move the backups onto the small disk and use the real free-space numbers only when told.
    let backups = mount.join("backups");
    fs::create_dir_all(&backups).unwrap();
    for entry in fs::read_dir(&s.rig.backups).unwrap().flatten() {
        if entry.file_name() == "backup_state.json" {
            fs::copy(entry.path(), backups.join(entry.file_name())).unwrap();
        }
    }
    s.rig.backups = backups.clone();
    s.service = s.restarted();
    // Fill the disk, leaving 64 KiB.
    let filler = mount.join("filler.bin");
    let mut file = fs::File::create(&filler).unwrap();
    let block = vec![0_u8; 64 * 1024];
    while file.write_all(&block).is_ok() && file.sync_data().is_ok() {}
    drop(file);
    let len = fs::metadata(&filler).unwrap().len();
    fs::OpenOptions::new()
        .write(true)
        .open(&filler)
        .unwrap()
        .set_len(len.saturating_sub(64 * 1024))
        .unwrap();
    let live_before = fingerprint(&s.rig);
    let report = s.back_up();
    eprintln!("full disk report: {report:?}");
    assert!(report.results.iter().all(|r| !r.ok), "{report:?}");
    assert_eq!(s.good_copies(), [first], "the old cloud copy stays");
    let leftovers: Vec<_> = {
        let mut all = Vec::new();
        walk(&backups, &mut all);
        all.into_iter()
            .filter(|p| {
                let n = p.to_string_lossy().into_owned();
                n.ends_with(".db") || n.ends_with(".mbk")
            })
            .collect()
    };
    assert!(
        leftovers.is_empty(),
        "no half copy under a real name: {leftovers:?}"
    );
    let live_after = fingerprint(&s.rig);
    assert_eq!(live_before.balances, live_after.balances);
    assert_eq!(live_before.journal, live_after.journal);
    let status = s.status();
    eprintln!("full disk status: {status:?}");
    assert_eq!(status.cloud_level, CloudLevel::Red, "{status:?}");
    assert_eq!(
        status.cloud_failure.map(|f| f.code),
        Some(BackupCode::ErrDiskFull),
        "plan 104 rule 4: red WITH ITS REASON (disk full)"
    );
    fs::remove_file(&filler).unwrap();
    s.set_clock(oct(10, 12, 0));
    s.back_up();
    assert!(s.cloud_holds(250));
    assert_eq!(s.status().cloud_state, CloudState::Uploaded);
}

// ================================================================================================
// 3. The catch-up: a failure after the snapshot (Keychain refused, no key, disk full)
// ================================================================================================

/// FR-20.3: "If a day with entries has no daily copy ... the app makes that day's copy first,
/// before the first save of the new day." Here the catch-up takes its snapshot, then the copy
/// fails (a Keychain refusal, the error seen on 29-11). A save of the new day goes on (rule 5).
/// When the problem is fixed, 10-10 must still get its copy.
fn a_failed_catch_up_still_copies_the_missed_day(what: &str, fail: &dyn Fn(&Shop, bool)) {
    let s = shop();
    s.receive(OCT10, "100"); // The laptop is then shut: no copy of 10-10.
    s.set_clock(oct(11, 4, 0));
    let app = s.restarted();
    let pending = app.catch_up_snapshot().unwrap().expect("10-10 is due");
    s.receive(OCT11, "700"); // The save goes on once the snapshot is taken.
    fail(&s, true);
    let report = app.finish_catch_up(pending);
    assert!(!first_ok(&report, BackupKind::Cloud), "{what}: {report:?}");
    fail(&s, false);
    // The app goes on all day: every 10 minutes for 3 hours, then it is closed.
    for step in 1..=18 {
        s.set_clock(oct(11, 4, 0) + chrono::Duration::minutes(11 * step));
        app.tick().unwrap();
    }
    app.run_on_exit().unwrap();
    let days = s.good_days();
    let of_10: Vec<Vec<i64>> = s
        .good_copies()
        .iter()
        .filter(|n| day_of(n) == "20261010")
        .map(|n| s.receipts_in(n))
        .collect();
    assert_eq!(
        of_10,
        [vec![100]],
        "{what}: 10-10 lost its cloud copy for ever. Cloud days now: {days:?}"
    );
}

#[test]
fn catch_up_with_the_keychain_refused_still_copies_the_missed_day() {
    a_failed_catch_up_still_copies_the_missed_day("keychain refused", &|s, on| {
        s.secrets.refused.store(on, Ordering::SeqCst)
    });
}

#[test]
fn catch_up_with_no_backup_key_still_copies_the_missed_day() {
    a_failed_catch_up_still_copies_the_missed_day("no backup key", &|s, on| {
        if on {
            s.secrets.delete(SecretName::BackupKey).unwrap();
        } else {
            s.secrets
                .set(SecretName::BackupKey, &s.printed_key)
                .unwrap();
        }
    });
}

#[test]
fn catch_up_with_a_full_disk_after_the_snapshot_still_copies_the_missed_day() {
    a_failed_catch_up_still_copies_the_missed_day("disk full after the snapshot", &|s, on| {
        s.disk.set(if on { 1_000 } else { PLENTY })
    });
}

// ================================================================================================
// 4. Saves racing the catch-up
// ================================================================================================

/// While the snapshot is being copied, a save waits for it (this part works).
#[test]
fn a_save_waits_while_the_catch_up_snapshot_is_copied() {
    let s = shop();
    s.receive(OCT10, "100");
    s.set_clock(oct(11, 4, 0));
    let app = s.restarted();
    let (entered_tx, entered) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    s.disk.pause_next(entered_tx, release_rx);
    let first = {
        let app = Arc::clone(&app);
        thread::spawn(move || app.catch_up_snapshot())
    };
    entered.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(app.catch_up_due(), "a save must wait now");
    let done = Arc::new(AtomicBool::new(false));
    let second = {
        let app = Arc::clone(&app);
        let done = Arc::clone(&done);
        thread::spawn(move || {
            let result = app.catch_up_snapshot();
            done.store(true, Ordering::SeqCst);
            result
        })
    };
    thread::sleep(Duration::from_millis(300));
    assert!(!done.load(Ordering::SeqCst), "the save waits on the gate");
    release.send(()).unwrap();
    let pending = first.join().unwrap().unwrap().expect("due");
    assert!(second.join().unwrap().unwrap().is_none(), "nothing twice");
    s.receive(OCT11, "700");
    app.finish_catch_up(pending);
    let names = s.good_copies();
    assert_eq!(names.len(), 1);
    assert_eq!(s.receipts_in(&names[0]), [100]);
}

/// A clock that can hold one named thread the first time it asks the time, and tells the test.
struct HoldingClock {
    inner: Arc<ManualClock>,
    thread: &'static str,
    gate: Mutex<Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>>,
}

impl Clock for HoldingClock {
    fn now_utc(&self) -> DateTime<Utc> {
        if thread::current().name() == Some(self.thread) {
            let waiting = lock(&self.gate).take();
            if let Some((entered, release)) = waiting {
                entered.send(()).ok();
                release.recv().ok();
            }
        }
        self.inner.now_utc()
    }
}

/// The app's save wrapper (`BackupRuntime::catch_up` in `app/src/backup_runtime.rs`): if
/// `catch_up_due()` says no, the save goes on at once. While one thread (the start-up thread, the
/// scheduler or a first save) is still deciding whether a catch-up is due, `catch_up_due()` must
/// not say no: a save let through then lands in the snapshot of the earlier day.
#[test]
fn a_save_never_slips_in_while_the_catch_up_is_still_being_decided() {
    let s = shop();
    s.receive(OCT10, "100");
    s.set_clock(oct(11, 4, 0));
    let clock = Arc::new(HoldingClock {
        inner: Arc::clone(&s.rig.w.env.clock),
        thread: "catch-up-start",
        gate: Mutex::new(None),
    });
    // The same data file, opened with the holding clock, for the backup of this run of the app.
    let db_path = s.rig.w.dir.path().join("data").join("mandi.db");
    let options = DbOptions {
        clock: clock.clone(),
        key_store: Arc::new(MemoryKeyStore::new(AuditKey::from_bytes([7; 32]))),
        ..DbOptions::new(s.rig.root.path().join("pre-migration"))
    };
    let db = Arc::new(Db::open_checked(&db_path, options).unwrap());
    let app = Arc::new(BackupService::new(
        db,
        BackupConfig {
            backups_dir: s.rig.backups.clone(),
            app_version: "0.0.0-test".to_owned(),
        },
        BackupParts {
            secrets: s.secrets.clone(),
            cloud: Arc::new(mandi_backup::cloud::FixedCloud(s.cloud.clone())),
            disk: s.disk.clone(),
            hook: s.rig.fault.clone(),
            pack: Arc::new(mandi_backup::daily_pack::PendingPack),
        },
    ));
    let (entered_tx, entered) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    *lock(&clock.gate) = Some((entered_tx, release_rx));
    let start = {
        let app = Arc::clone(&app);
        thread::Builder::new()
            .name("catch-up-start".into())
            .spawn(move || app.catch_up_snapshot())
            .unwrap()
    };
    entered.recv_timeout(Duration::from_secs(10)).unwrap();
    // The first save of the day, as the app does it.
    let due = app.catch_up_due();
    if !due {
        s.receive(OCT11, "700");
    }
    release.send(()).unwrap();
    let pending = start.join().unwrap().unwrap().expect("10-10 is due");
    if due {
        s.receive(OCT11, "700");
    }
    app.finish_catch_up(pending);
    let copies: Vec<(String, Vec<i64>)> = s
        .good_copies()
        .iter()
        .map(|n| (day_of(n), s.receipts_in(n)))
        .collect();
    assert!(
        due,
        "catch_up_due() said no while the catch-up was being decided, so the save of 11-10 went \
         first. Cloud copies after the catch-up: {copies:?}"
    );
    assert_eq!(copies, [("20261010".to_owned(), vec![100])]);
}

// ================================================================================================
// 5. A closing-time copy that fails before it is queued
// ================================================================================================

/// FR-20.3 and rule 4: the closing time makes the day's copy; a failure "is retried every 10
/// minutes while the app is open" (FR-20.3, plan 104 Section 12 rule 6). Here the Keychain (or the
/// key) fails at 21:00 and is fixed a few minutes later; the app stays open until 04:30.
fn a_failed_closing_copy_is_retried(what: &str, fail: &dyn Fn(&Shop, bool)) {
    let s = shop();
    s.receive(OCT10, "100");
    s.set_clock(oct(10, 16, 0)); // 21:00 in Pakistan.
    fail(&s, true);
    s.service.tick().unwrap();
    assert!(s.cloud_names().is_empty(), "{what}");
    assert_eq!(s.status().cloud_level, CloudLevel::Red, "{what}");
    fail(&s, false);
    for step in 1..=40 {
        s.set_clock(oct(10, 16, 0) + chrono::Duration::minutes(11 * step));
        s.service.tick().unwrap();
    }
    assert_eq!(
        s.good_days(),
        ["20261010"],
        "{what}: fixed at 21:11, the app ran until 04:20, and the day's copy was never tried \
         again. Status: {:?}",
        s.status().cloud_state
    );
}

#[test]
fn a_closing_copy_with_the_keychain_refused_is_retried_while_the_app_is_open() {
    a_failed_closing_copy_is_retried("keychain refused", &|s, on| {
        s.secrets.refused.store(on, Ordering::SeqCst)
    });
}

#[test]
fn a_closing_copy_with_no_backup_key_is_retried_while_the_app_is_open() {
    a_failed_closing_copy_is_retried("no backup key", &|s, on| {
        if on {
            s.secrets.delete(SecretName::BackupKey).unwrap();
        } else {
            s.secrets
                .set(SecretName::BackupKey, &s.printed_key)
                .unwrap();
        }
    });
}

// ================================================================================================
// 6. Wrong or expired cloud keys, the bucket missing: through the real S3 adapter
// ================================================================================================

/// A tiny S3 on 127.0.0.1 that refuses every request the way R2 does. No real network.
fn s3_refusing(status: &'static str, code: &'static str) -> Arc<dyn CloudStore> {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            thread::spawn(move || {
                stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
                let mut request = Vec::new();
                let mut buffer = [0_u8; 65536];
                let (head_end, length) = loop {
                    let Ok(n) = stream.read(&mut buffer) else {
                        return;
                    };
                    if n == 0 {
                        return;
                    }
                    request.extend_from_slice(&buffer[..n]);
                    if let Some(at) = request.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&request[..at]).to_lowercase();
                        let length = head
                            .lines()
                            .find_map(|l| l.strip_prefix("content-length:"))
                            .and_then(|v| v.trim().parse::<usize>().ok())
                            .unwrap_or(0);
                        break (at + 4, length);
                    }
                };
                while request.len() < head_end + length {
                    let Ok(n) = stream.read(&mut buffer) else {
                        return;
                    };
                    if n == 0 {
                        break;
                    }
                    request.extend_from_slice(&buffer[..n]);
                }
                let body = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Error><Code>{code}</Code>\
                     <Message>{code}</Message></Error>"
                );
                let sent = if request.starts_with(b"HEAD") {
                    String::new()
                } else {
                    body.clone()
                };
                let answer = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/xml\r\nContent-Length: {}\r\n\
                     Connection: close\r\n\r\n{sent}",
                    body.len()
                );
                stream.write_all(answer.as_bytes()).ok();
            });
        }
    });
    // The same builder as `cloud::build_s3`, only allowed to talk plain HTTP to this machine.
    let store = object_store::aws::AmazonS3Builder::new()
        .with_client_options(
            object_store::ClientOptions::new()
                .with_allow_http(true)
                .with_timeout(Duration::from_secs(10)),
        )
        .with_retry(object_store::RetryConfig {
            backoff: object_store::BackoffConfig::default(),
            max_retries: 0,
            retry_timeout: Duration::from_secs(10),
        })
        .with_endpoint(format!("http://{address}"))
        .with_bucket_name("mandi")
        .with_region("auto")
        .with_access_key_id("AKIAWRONG")
        .with_secret_access_key("wrong-secret")
        .build()
        .unwrap();
    Arc::new(ObjectStoreCloud::new(Arc::new(store), "mandi").unwrap())
}

/// Control: the download path of the adapter does tell a refusal from "no internet".
#[test]
fn the_s3_download_path_reports_refused_keys_as_refused() {
    let store = s3_refusing("403 Forbidden", "InvalidAccessKeyId");
    let dir = tempfile::tempdir().unwrap();
    let error = store
        .get_file("backups/x.mbk", &dir.path().join("x"))
        .unwrap_err();
    assert!(
        matches!(error, mandi_backup::cloud::CloudError::Refused(_)),
        "{error:?}"
    );
    // The upload reaches the same server and gets the same answer (printed for the report).
    let file = dir.path().join("up.bin");
    fs::write(&file, b"bundle").unwrap();
    let upload = store
        .put_file("backups/x.mbk", &file, &mandi_backup::io::NoHook)
        .unwrap_err();
    eprintln!("upload error: {upload:?}");
    assert!(format!("{upload:?}").contains("403"), "{upload:?}");
}

/// Plan 104 Section 12 rule 6: wrong or expired keys and a missing bucket turn the status red at
/// once, with their reason. This goes through the real `ObjectStoreCloud` upload, which the
/// plan104 test replaces with a fake store.
fn the_upload_says_why(status: &'static str, code: &'static str, expected: CloudReason) {
    let s = shop();
    s.receive(OCT10, "100");
    s.back_up();
    assert_eq!(s.status().cloud_state, CloudState::Uploaded);
    *lock(&s.cloud.other) = Some(s3_refusing(status, code));
    s.set_clock(oct(10, 11, 0));
    s.receive(OCT10, "250");
    s.back_up();
    let now = s.status();
    let failure = now.cloud_failure.expect("a failure is shown");
    assert_eq!(
        (now.cloud_state, now.cloud_level, failure.reason),
        (CloudState::Failed, CloudLevel::Red, Some(expected)),
        "{status} {code}: the status says {:?} {:?} with reason {:?} (amber 'no internet' for a \
         problem only the Owner can fix)",
        now.cloud_state,
        now.cloud_level,
        failure.reason
    );
}

#[test]
fn wrong_cloud_keys_are_red_at_once_through_the_real_s3_adapter() {
    the_upload_says_why("403 Forbidden", "InvalidAccessKeyId", CloudReason::Refused);
}

#[test]
fn an_expired_cloud_token_is_red_at_once_through_the_real_s3_adapter() {
    the_upload_says_why("403 Forbidden", "AccessDenied", CloudReason::Refused);
}

#[test]
fn a_missing_bucket_is_red_at_once_through_the_real_s3_adapter() {
    the_upload_says_why("404 Not Found", "NoSuchBucket", CloudReason::NotFound);
}

// ================================================================================================
// 7. The clock moved forward and backward (NFR-REL-11, plan 104 rule 8)
// ================================================================================================

/// The laptop shows a wrong date one evening (2027 for 2026), then it is put right. The app is
/// started again the next morning and stays open all day. The 15-minute local copies (NFR-BAK-2) and the closing-time cloud
/// copy (FR-20.3) must go on.
#[test]
fn local_and_closing_copies_go_on_after_a_wrong_future_date_is_put_right() {
    let s = shop();
    s.receive(OCT10, "100");
    s.back_up();
    s.set_clock(utc(2027, 10, 10, 16, 0)); // Wrong year, 21:00.
    s.service.tick().unwrap();
    s.set_clock(oct(11, 4, 0)); // Put right the next morning, 09:00.
    // The app is started again that morning: a restart does not help.
    let app = s.restarted();
    let local_before = s.local_count();
    for step in 0..52 {
        // 09:00 to 21:45 every 15 minutes, with a new receipt every hour.
        s.set_clock(oct(11, 4, 0) + chrono::Duration::minutes(15 * step));
        if step % 4 == 0 && step < 48 {
            s.receive(OCT11, &(500 + step).to_string());
        }
        app.tick().unwrap();
    }
    let local_made = s.local_count() - local_before;
    let days = s.good_days();
    assert!(
        local_made > 0 && days.contains(&"20261011".to_owned()),
        "after the date was put right: {local_made} local copies all day (NFR-BAK-2 wants one \
         every 15 minutes), cloud days {days:?} (no closing-time copy of 11-10)"
    );
}

/// The same, for a cloud copy that waits: it is retried every 10 minutes (NFR-BAK-9).
#[test]
fn the_queue_is_retried_after_a_wrong_future_date_is_put_right() {
    let s = shop();
    s.receive(OCT10, "100");
    s.set_clock(utc(2027, 10, 10, 9, 0));
    s.cloud.inner.set_offline(true);
    s.back_up();
    s.service.tick().unwrap(); // A retry in the wrong year.
    s.set_clock(oct(11, 4, 0));
    s.cloud.inner.set_offline(false);
    for step in 1..=24 {
        s.set_clock(oct(11, 4, 0) + chrono::Duration::minutes(11 * step));
        s.service.tick().unwrap();
    }
    assert_eq!(
        s.status().queue_len,
        0,
        "online for 4 hours and the waiting copy was never tried again"
    );
}

/// The status bar says the day the cloud is fresh up to and when (FR-20.3). After the wrong date
/// is put right and a new copy is uploaded, it must show that copy, and a new laptop must offer the
/// newest books first.
#[test]
fn the_status_and_the_new_laptop_show_the_real_newest_copy_after_a_wrong_date() {
    let s = shop();
    s.receive(OCT10, "100");
    s.set_clock(utc(2027, 10, 10, 9, 0));
    s.back_up(); // Uploaded while the date was wrong.
    s.set_clock(oct(11, 4, 0));
    s.receive(OCT11, "700");
    s.back_up();
    let status = s.status();
    let new = new_computer::new_computer(s.cloud.clone());
    let list = new
        .service
        .first_run_list(&FirstRunListInput {
            source: new_account(),
        })
        .unwrap();
    let first = list.rows[0].name.clone();
    let first_holds = s.receipts_in(&first);
    assert!(
        status.cloud_fresh_day.as_deref() == Some("2026-10-11") && first_holds.contains(&700),
        "status says fresh up to {:?}, uploaded at {:?}; the new laptop offers {first} first, \
         which holds receipts {first_holds:?} (the newest books hold 700)",
        status.cloud_fresh_day,
        status.last_cloud_at,
    );
}

/// Plan 104 Section 15, decision 11: a copy's day is never earlier than the newest entry date in
/// its books. When the clock is behind, the copy is labelled with that date, it never replaces an
/// earlier day's copy, and the clock is logged as behind (NFR-REL-11). The warning on the screen is
/// checked by hand at the recheck.
///
/// Plan 104 15.3 (replaces the entry-date wording): the clock is behind only when the newest data
/// change was saved later than now, and the copy takes the shop day of that change.
fn a_copy_made_with_the_clock_behind(behind: DateTime<Utc>) {
    let s = shop();
    s.receive(OCT10, "100");
    s.back_up();
    let of_10 = s.cloud_names()[0].clone();
    s.set_clock(oct(12, 9, 0));
    s.receive("12-10-2026", "200");
    s.back_up();
    s.set_clock(behind);
    assert!(s.status().clock_behind, "the screen's warning field");
    let (report, lines) = logged(|| s.back_up());
    assert!(
        s.cloud_names().contains(&of_10),
        "the real copy of 10-10 (receipts [100]) is gone; cloud {:?}",
        s.cloud_names()
    );
    assert_eq!(s.receipts_in(&of_10), [100]);
    let made = report
        .results
        .iter()
        .find(|r| r.kind == BackupKind::Cloud && r.ok)
        .and_then(|r| r.file.clone())
        .expect("the copy made with the clock behind");
    assert_eq!(
        day_of(&made),
        "20261012",
        "labelled by its newest entry date"
    );
    if s.cloud_names().contains(&made) {
        assert_eq!(s.label(&made).label.unwrap().shop_day, "2026-10-12");
    }
    let of_10_now: Vec<String> = s
        .good_copies()
        .into_iter()
        .filter(|n| day_of(n) == "20261010")
        .collect();
    assert_eq!(of_10_now, [of_10]);
    assert!(s.cloud_holds(200));
    assert!(
        lines.iter().any(|l| l.to_lowercase().contains("clock")),
        "the clock behind is not logged: {lines:?}"
    );
    // The clock put right: no warning any more.
    s.set_clock(oct(12, 10, 0));
    assert!(!s.status().clock_behind);
}

#[test]
fn a_clock_moved_back_does_not_replace_an_earlier_days_copy() {
    a_copy_made_with_the_clock_behind(oct(10, 15, 0)); // Two days back.
}

/// The boundary: 23:59 in Pakistan on 11-10, one minute short of the newest entry's date.
#[test]
fn a_clock_one_minute_short_of_the_newest_entry_date_is_behind() {
    a_copy_made_with_the_clock_behind(oct(11, 18, 59));
}

/// Plan 104 15.3 #1, second half: a save made WHILE the clock is behind must not let that copy
/// replace the earlier day's own record.
#[test]
fn a_save_under_a_clock_moved_back_does_not_replace_that_days_copy() {
    let s = shop();
    s.receive(OCT10, "100");
    s.back_up();
    let of_10 = s.cloud_names()[0].clone();
    s.set_clock(oct(12, 9, 0));
    s.receive("12-10-2026", "200");
    s.back_up();
    s.set_clock(oct(10, 15, 0)); // Two days back, and one entry is saved like that.
    s.receive(OCT10, "40");
    s.back_up();
    assert!(
        s.cloud_names().contains(&of_10),
        "the real copy of 10-10 was replaced; cloud {:?}",
        s.cloud_names()
    );
    assert_eq!(s.receipts_in(&of_10), [100]);
    assert!(s.cloud_holds(40) && s.cloud_holds(200));
}

/// The guard for decision 11 (FR-20.3: "a copy at 01:08 on 29-11 is the copy of 28-11"). After
/// midnight an entry is dated the new calendar day while the shop day is still the old one. That is
/// not a clock behind: the copy stays the old day's copy, and nothing says the clock is wrong.
#[test]
fn a_copy_at_0108_with_an_entry_after_midnight_is_still_yesterdays_copy() {
    let s = shop();
    s.receive(OCT10, "100");
    s.set_clock(oct(10, 16, 0));
    s.service.tick().unwrap();
    s.set_clock(oct(10, 20, 0)); // 01:00 in Pakistan on 11-10.
    s.receive_late(OCT11, "40");
    // Plan 104 15.3, no margin: the clock set back to 00:00, before the 01:00 save, is behind.
    s.set_clock(oct(10, 19, 0));
    assert!(s.status().clock_behind, "00:00, before the 01:00 save");
    s.set_clock(oct(10, 20, 0));
    assert!(!s.status().clock_behind, "01:00 again");
    s.set_clock(oct(10, 20, 8));
    assert!(!s.status().clock_behind, "01:08 on 11-10");
    let (_, lines) = logged(|| s.service.run_on_exit().unwrap());
    let good = s.good_copies();
    assert_eq!(good.len(), 1, "{good:?}");
    assert_eq!(day_of(&good[0]), "20261010");
    assert_eq!(s.receipts_in(&good[0]), [100, 40]);
    assert!(
        !lines.iter().any(|l| l.to_lowercase().contains("clock")),
        "a correct clock was called wrong: {lines:?}"
    );
}

// ================================================================================================
// 8. A restore of an older copy, then new saves; two installs on one bucket (rule 1)
// ================================================================================================

/// On one laptop: today's cloud copy holds 100 and 250. The Owner restores an older local copy
/// (before 250), saves `new_entries` receipts and backs up. Plan 104 Section 15, decision 6: a copy
/// replaces another only when its books hold the old copy's newest rows with the same chain hashes.
/// These books do not, even when their row numbers go further, so BOTH copies stay, the day shows a
/// conflict and it is logged.
fn a_restored_older_copy_keeps_both(new_entries: &[&str]) {
    let s = shop();
    s.receive(OCT10, "100");
    s.back_up();
    let before_250 = s.rows(BackupKind::Local)[0].name.clone();
    s.set_clock(oct(10, 10, 0));
    s.receive(OCT10, "250");
    s.back_up();
    let with_250 = s.cloud_names()[0].clone();
    s.set_clock(oct(10, 11, 0));
    s.restore_local(&before_250);
    assert_eq!(s.live_receipts(), [100]);
    s.set_clock(oct(10, 11, 30));
    for rupees in new_entries {
        s.receive(OCT10, rupees);
    }
    let (_, lines) = logged(|| s.back_up());
    assert!(
        s.cloud_names().contains(&with_250),
        "the copy holding 250 was deleted; cloud: {:?} {:?}; conflict days {:?}",
        s.cloud_names(),
        s.good_copies()
            .iter()
            .map(|n| s.receipts_in(n))
            .collect::<Vec<_>>(),
        s.status().cloud_conflict_days
    );
    assert_eq!(s.receipts_in(&with_250), [100, 250]);
    assert_eq!(s.good_copies().len(), 2, "{:?}", s.cloud_names());
    assert!(s.cloud_holds(40));
    assert_eq!(s.status().cloud_conflict_days, ["2026-10-10"]);
    assert!(
        s.rows(BackupKind::Cloud)
            .iter()
            .all(|r| r.status == RowStatus::Conflict),
        "{:?}",
        s.rows(BackupKind::Cloud)
    );
    let stem = with_250.trim_end_matches(".mbk");
    assert!(
        lines.iter().any(|l| l.contains(stem) || l.contains("both")),
        "the kept conflict is not logged: {lines:?}"
    );
}

#[test]
fn a_restore_of_an_older_copy_never_deletes_the_only_cloud_copy_of_an_entry() {
    a_restored_older_copy_keeps_both(&["40"]);
}

/// The same, with enough new entries that the new row numbers go past the old copy's: only the
/// chain hashes can tell the two apart.
#[test]
fn a_restored_older_copy_with_more_new_entries_still_keeps_both() {
    a_restored_older_copy_keeps_both(&["40", "41", "42", "43", "44"]);
}

/// The same through the queue. A copy holding 250 waits to upload. After the restore the internet
/// is back and the newer books (without 250) are uploaded first. The waiting copy is not dropped,
/// and when it goes up later it does not delete the newer one either: the check must look inside
/// the copy being sent, not at the live books.
#[test]
fn a_waiting_copy_is_never_dropped_for_books_that_do_not_hold_it() {
    let s = shop();
    s.receive(OCT10, "100");
    s.back_up();
    let before_250 = s.rows(BackupKind::Local)[0].name.clone();
    s.set_clock(oct(10, 10, 0));
    s.receive(OCT10, "250");
    s.cloud.inner.set_offline(true);
    s.back_up();
    assert_eq!(s.status().queue_len, 1);
    s.set_clock(oct(10, 11, 0));
    s.restore_local(&before_250);
    s.set_clock(oct(10, 11, 30));
    for rupees in ["40", "41", "42", "43", "44"] {
        s.receive(OCT10, rupees);
    }
    s.cloud.inner.set_offline(false);
    s.back_up();
    assert_eq!(
        s.status().queue_len,
        1,
        "the waiting copy with 250 was dropped from the queue; cloud: {:?}",
        s.cloud_names()
    );
    assert!(s.cloud_holds(44));
    for minute in [41, 52] {
        s.set_clock(oct(10, 11, minute));
        s.service.tick().unwrap();
    }
    assert_eq!(s.status().queue_len, 0);
    assert!(
        s.cloud_holds(250) && s.cloud_holds(44),
        "cloud: {:?}",
        s.good_copies()
            .iter()
            .map(|n| s.receipts_in(n))
            .collect::<Vec<_>>()
    );
    assert_eq!(s.status().cloud_conflict_days, ["2026-10-10"]);
}

/// The other side of decision 6 (lead, 29-11-2026): restoring the NEWEST copy and then saving
/// MUST replace that copy, because the new books hold its newest rows with the same hashes. One copy
/// a day (FR-20.3), no conflict.
fn restoring_the_newest_copy_replaces_it(from_cloud: bool) {
    let s = shop();
    s.receive(OCT10, "100");
    s.back_up();
    s.set_clock(oct(10, 10, 0));
    s.receive(OCT10, "250");
    s.back_up();
    let newest = s.cloud_names()[0].clone();
    let local = s.rows(BackupKind::Local)[0].name.clone();
    s.set_clock(oct(10, 11, 0));
    if from_cloud {
        s.service
            .restore(
                Some(s.rig.w.owner.user_id),
                &RestoreInput {
                    backup: cloud_ref(&newest),
                    key: None,
                    confirmed: true,
                },
            )
            .unwrap();
    } else {
        s.restore_local(&local);
    }
    assert_eq!(s.live_receipts(), [100, 250]);
    s.set_clock(oct(10, 11, 30));
    s.receive(OCT10, "40");
    s.back_up();
    let good = s.good_copies();
    assert_eq!(s.cloud_names(), good);
    assert_eq!(good.len(), 1, "one copy a day: {good:?}");
    assert_ne!(good[0], newest, "the restored copy is replaced");
    assert_eq!(s.receipts_in(&good[0]), [100, 250, 40]);
    let status = s.status();
    assert!(
        status.cloud_conflict_days.is_empty(),
        "no conflict: {status:?}"
    );
    assert_eq!(status.cloud_state, CloudState::Uploaded, "{status:?}");
}

#[test]
fn restoring_the_newest_local_copy_then_saving_replaces_it() {
    restoring_the_newest_copy_replaces_it(false);
}

#[test]
fn restoring_the_newest_cloud_copy_then_saving_replaces_it() {
    restoring_the_newest_copy_replaces_it(true);
}

fn new_account() -> RestoreSource {
    RestoreSource::Cloud(CloudAccountInput {
        endpoint: "https://new.example.invalid".into(),
        bucket: "new-bucket".into(),
        region: "auto".into(),
        prefix: "mandi".into(),
        key_id: "AKIANEWKEYID".into(),
        secret: "new-secret-value-2".into(),
    })
}

/// Two laptops: the shop's laptop A made today's copy (with 250). A new laptop B is set up from an
/// OLDER day's copy and saves one entry. B must not delete A's copy of today: A's copy is the only
/// off-site record of 250.
#[test]
fn a_new_laptop_from_an_older_day_never_deletes_the_old_laptops_copy_of_today() {
    use new_computer::*;
    let old = old_computer(); // Clock: 10-10-2026.
    old.back_up();
    let older = old.latest(BackupKind::Cloud);
    // 30 days later, the day the new laptop's clock shows.
    old.rig.w.env.clock.set(utc(2026, 11, 9, 8, 0));
    let mut input = rupees_input(old.rig.w.arshad, "250");
    input.date = "09-11-2026".into();
    vouchers::save_receipt(&old.rig.w.env.ctx, &old.rig.w.owner, &input).unwrap();
    old.back_up();
    let todays = old.latest(BackupKind::Cloud);

    let new = new_computer(old.cloud.clone());
    new.service
        .first_run_restore(
            &FirstRunRestoreInput {
                source: new_account(),
                copy: older,
                key: old.printed_key.clone(),
            },
            &|_| {},
        )
        .unwrap();
    auth::login(&new.ctx, "owner", &Secret::new(common::OWNER_PASSWORD)).unwrap();
    let actor = auth::require(&new.ctx).unwrap();
    let mut input = rupees_input(old.rig.w.arshad, "40");
    input.date = "09-11-2026".into();
    vouchers::save_receipt(&new.ctx, &actor, &input).unwrap();
    new.service.run_on_exit().unwrap();

    let names: Vec<String> = old
        .cloud
        .list("backups/")
        .unwrap()
        .into_iter()
        .filter_map(|o| o.key.strip_prefix("backups/").map(str::to_owned))
        .filter(|n| n.ends_with(".mbk"))
        .collect();
    let holds_250 = names.iter().any(|name| {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(name);
        old.cloud
            .get_file(&format!("backups/{name}"), &file)
            .unwrap();
        receipts_in_bundle(&file, &old.printed_key).contains(&250)
    });
    assert!(
        holds_250 && names.contains(&todays),
        "the new laptop deleted {todays} (the old laptop's copy of today). Cloud now: {names:?}"
    );
    assert_eq!(
        new.service.status().unwrap().cloud_conflict_days,
        ["2026-11-09"]
    );
}

/// The other side: the old laptop turning up again never deletes the new laptop's copy. A real
/// pair: the new laptop restores today's copy and saves 40; then the old laptop saves 250 and backs
/// up. Neither holds the other's entry, so both stay.
#[test]
fn the_old_laptop_turning_up_again_deletes_nothing_of_the_new_one() {
    use new_computer::*;
    let old = old_computer();
    old.rig.w.env.clock.set(utc(2026, 11, 9, 8, 0));
    let mut input = rupees_input(old.rig.w.arshad, "100");
    input.date = "09-11-2026".into();
    vouchers::save_receipt(&old.rig.w.env.ctx, &old.rig.w.owner, &input).unwrap();
    old.back_up();
    let first_name = old.latest(BackupKind::Cloud);

    let new = new_computer(old.cloud.clone());
    new.service
        .first_run_restore(
            &FirstRunRestoreInput {
                source: new_account(),
                copy: first_name.clone(),
                key: old.printed_key.clone(),
            },
            &|_| {},
        )
        .unwrap();
    auth::login(&new.ctx, "owner", &Secret::new(common::OWNER_PASSWORD)).unwrap();
    let actor = auth::require(&new.ctx).unwrap();
    let mut input = rupees_input(old.rig.w.arshad, "40");
    input.date = "09-11-2026".into();
    vouchers::save_receipt(&new.ctx, &actor, &input).unwrap();
    new.service.run_on_exit().unwrap();
    let new_laptops: Vec<String> = cloud_with(&old, 40);
    assert_eq!(new_laptops.len(), 1, "{new_laptops:?}");
    // The new laptop restored the NEWEST copy, so its books hold it: it replaces it (decision 6).
    assert!(
        !cloud_with(&old, 100).contains(&first_name),
        "the newest copy the new laptop restored is replaced"
    );
    assert!(new.service.status().unwrap().cloud_conflict_days.is_empty());

    old.rig.w.env.clock.set(utc(2026, 11, 9, 10, 0));
    let mut input = rupees_input(old.rig.w.arshad, "250");
    input.date = "09-11-2026".into();
    vouchers::save_receipt(&old.rig.w.env.ctx, &old.rig.w.owner, &input).unwrap();
    old.back_up();
    assert_eq!(
        cloud_with(&old, 40),
        new_laptops,
        "the new laptop's copy went"
    );
    assert_eq!(cloud_with(&old, 250).len(), 1);
    assert_eq!(
        old.service.status().unwrap().cloud_conflict_days,
        ["2026-11-09"]
    );
}

/// The cloud copies of the old laptop's cloud that hold a receipt of `rupees`.
fn cloud_with(old: &new_computer::Old, rupees: i64) -> Vec<String> {
    old.cloud
        .list("backups/")
        .unwrap()
        .into_iter()
        .filter_map(|o| o.key.strip_prefix("backups/").map(str::to_owned))
        .filter(|n| n.ends_with(".mbk"))
        .filter(|name| {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join(name);
            old.cloud
                .get_file(&format!("backups/{name}"), &file)
                .unwrap();
            receipts_in_bundle(&file, &old.printed_key).contains(&rupees)
        })
        .collect()
}

// ================================================================================================
// 9. A catch-up and a restore
// ================================================================================================

/// A restore while a catch-up snapshot waits: the old books are not sent out afterwards, nothing
/// panics, and the next copy works.
#[test]
fn a_restore_while_a_catch_up_waits_drops_it_cleanly() {
    let s = shop();
    s.receive(OCT10, "100");
    s.service.run(Scope::LOCAL_ONLY).unwrap();
    let local = s.rows(BackupKind::Local)[0].name.clone();
    s.set_clock(oct(11, 4, 0));
    let app = s.restarted();
    let pending = app.catch_up_snapshot().unwrap().expect("due");
    app.restore(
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
    app.finish_catch_up(pending);
    assert!(s.cloud_names().is_empty(), "{:?}", s.cloud_names());
    assert!(!app.status().unwrap().catch_up_running);
    assert!(!app.catch_up_due());
    s.receive(OCT11, "700");
    app.run(Scope::ALL).unwrap();
    assert_eq!(s.good_days(), ["20261011"]);
    assert_eq!(s.receipts_in(&s.good_copies()[0]), [100, 700]);
}

// ================================================================================================
// 10. A damaged cloud copy, and restore with a wrong key
// ================================================================================================

/// A way a cloud copy can be damaged: its name, and what does it.
type Damage<'a> = (&'a str, Box<dyn Fn() + 'a>);

#[test]
fn a_damaged_cloud_copy_is_never_restored() {
    let (s, _) = shop_with_one_copy_and_a_new_entry();
    s.back_up();
    let name = s.good_copies()[0].clone();
    let bundle = s.cloud_dir().join(&name);
    let manifest = s.cloud_dir().join(name.replace(".mbk", ".json"));
    let whole = fs::read(&bundle).unwrap();
    let label = fs::read(&manifest).unwrap();
    s.set_clock(oct(10, 12, 0));
    s.receive(OCT10, "300");
    let live = fingerprint(&s.rig);

    let damage: [Damage<'_>; 4] = [
        (
            "truncated, with its label",
            Box::new(|| fs::write(&bundle, &whole[..whole.len() / 2]).unwrap()),
        ),
        (
            "one byte changed, with its label",
            Box::new(|| {
                fs::write(&bundle, &whole).unwrap();
                flip_byte(&bundle);
            }),
        ),
        (
            "truncated, no label",
            Box::new(|| {
                fs::write(&bundle, &whole[..whole.len() - 100]).unwrap();
                fs::remove_file(&manifest).unwrap();
            }),
        ),
        (
            "one byte changed, no label",
            Box::new(|| {
                fs::write(&bundle, &whole).unwrap();
                flip_byte(&bundle);
                let _ = fs::remove_file(&manifest);
            }),
        ),
    ];
    for (what, apply) in damage {
        fs::write(&manifest, &label).unwrap();
        apply();
        let restored = s.service.restore(
            Some(s.rig.w.owner.user_id),
            &RestoreInput {
                backup: cloud_ref(&name),
                key: None,
                confirmed: true,
            },
        );
        assert!(restored.is_err(), "{what}: restored a damaged copy");
        assert_eq!(fingerprint(&s.rig), live, "{what}: the books changed");
        match s.service.test_restore(&TestRestoreInput {
            backup: Some(cloud_ref(&name)),
            key: None,
        }) {
            Ok(result) => assert!(!result.ok, "{what}: test restore says good"),
            Err(error) => assert!(
                matches!(
                    error.code,
                    BackupCode::ErrBackupCorrupt | BackupCode::ErrBackupKeyWrong
                ),
                "{what}: {error:?}"
            ),
        }
        // A new laptop refuses it too and stays new.
        let new = new_computer::new_computer(s.cloud.clone());
        let before = new.fingerprint();
        let first = new.service.first_run_restore(
            &FirstRunRestoreInput {
                source: new_account(),
                copy: name.clone(),
                key: s.printed_key.clone(),
            },
            &|_| {},
        );
        assert!(first.is_err(), "{what}: first run restored a damaged copy");
        assert_eq!(new.fingerprint(), before, "{what}");
        assert!(new.is_fresh(), "{what}");
    }
}

/// A new laptop from a `.mbk` file: a wrong key, a damaged file and a non-bundle are refused and
/// the laptop stays new.
#[test]
fn a_new_laptop_refuses_a_wrong_key_or_a_damaged_file() {
    let s = shop();
    s.receive(OCT10, "100");
    s.back_up();
    let name = s.good_copies()[0].clone();
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join(&name);
    fs::copy(s.cloud_dir().join(&name), &file).unwrap();
    let whole = fs::read(&file).unwrap();
    let wrong = mandi_backup::key::BackupKey::generate().unwrap().display();
    let cases: [(&str, Vec<u8>, String); 4] = [
        ("wrong key", whole.clone(), wrong),
        (
            "truncated",
            whole[..whole.len() / 3].to_vec(),
            s.printed_key.clone(),
        ),
        ("empty", Vec::new(), s.printed_key.clone()),
        ("not a bundle", b"hello".to_vec(), s.printed_key.clone()),
    ];
    for (what, bytes, key) in cases {
        fs::write(&file, bytes).unwrap();
        let new = new_computer::new_computer(s.cloud.clone());
        let before = new.fingerprint();
        let result = new.service.first_run_restore(
            &FirstRunRestoreInput {
                source: RestoreSource::File(file.display().to_string()),
                copy: name.clone(),
                key,
            },
            &|_| {},
        );
        assert!(result.is_err(), "{what} was restored");
        assert_eq!(new.fingerprint(), before, "{what}");
        assert!(new.is_fresh(), "{what}");
    }
}

// ================================================================================================
// 11. Prune with a short listing; 45 real days; 400 days of history (rule 6, NFR-BAK-8)
// ================================================================================================

/// Writes a fake whole copy of `day` into the cloud, made at 11:00 UTC, labelled like `template`.
fn plant(cloud: &Path, template: &Manifest, day: NaiveDate, install: Option<&str>, old: bool) {
    let stamp = format!("{}T110000000Z", day.format("%Y%m%d"));
    let name = if old {
        format!("mandi-{stamp}.mbk")
    } else {
        format!("mandi-{stamp}_{}.mbk", day.format("%Y%m%d"))
    };
    fs::write(cloud.join(&name), b"planted").unwrap();
    let mut manifest = template.clone();
    manifest.file = name.clone();
    manifest.created_at = format!("{}T11:00:00.000Z", day.format("%Y-%m-%d"));
    if old {
        manifest.label = None;
    } else if let Some(label) = manifest.label.as_mut() {
        // The high water stays the template's: real rows of these books with their chain hashes,
        // so the clean-up's check "my books hold it" passes (plan 105 4.5 item 3). The install
        // and computer ids stay the template's too, so it is this shop's own copy.
        label.shop_day = day.format("%Y-%m-%d").to_string();
        label.latest_change_day = Some(label.shop_day.clone());
        if let Some(install) = install {
            label.install_id = install.to_owned();
        }
    }
    fs::write(
        cloud.join(name.replace(".mbk", ".json")),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
}

/// NFR-BAK-8: the 30 newest days, the newest day of each of the 12 newest months, and the newest
/// day of every year.
fn expected_keep(days: &BTreeSet<NaiveDate>) -> BTreeSet<NaiveDate> {
    let newest_first: Vec<NaiveDate> = days.iter().rev().copied().collect();
    let mut keep: BTreeSet<NaiveDate> = newest_first.iter().take(30).copied().collect();
    let mut months = Vec::new();
    let mut years = BTreeSet::new();
    for day in &newest_first {
        let month = (day.year(), day.month());
        if !months.contains(&month) && months.len() < 12 {
            months.push(month);
            keep.insert(*day);
        }
        if years.insert(day.year()) {
            keep.insert(*day);
        }
    }
    keep
}

/// 800 days of this shop's labelled copies follow the retention exactly. Copies without a label
/// (made before plan 104, or never confirmed by this computer) and another install's copy are
/// never deleted by the clean-up (plan 105 4.1, 4.5 item 1, 4.8 item 2).
#[test]
fn two_years_of_history_keep_exactly_30_days_12_months_and_a_copy_a_year() {
    let s = shop();
    s.receive(OCT10, "100");
    s.back_up();
    let template = s.label(&s.cloud_names()[0]);
    let today = NaiveDate::from_ymd_opt(2026, 10, 10).unwrap();
    let mut days = BTreeSet::from([today]);
    for back in 1..=800_i64 {
        // Gaps: every 7th day has no copy (a closed Friday).
        if back % 7 == 3 {
            continue;
        }
        let day = today - chrono::Duration::days(back);
        plant(&s.cloud_dir(), &template, day, None, false);
        days.insert(day);
    }
    // Old copies without a label: some older than the history, some on gap days of it (also
    // inside the 30 days), named the old way. One bundle with no label file at all.
    let mut unlabelled = BTreeSet::new();
    for back in (3..=800_i64)
        .step_by(70)
        .chain([3, 10, 17])
        .chain(820..=860)
    {
        if back % 7 != 3 && back <= 800 {
            continue;
        }
        let day = today - chrono::Duration::days(back);
        plant(&s.cloud_dir(), &template, day, None, true);
        unlabelled.insert(format!("mandi-{}T110000000Z.mbk", day.format("%Y%m%d")));
    }
    let bare_day = today - chrono::Duration::days(900);
    let bare = format!("mandi-{}T110000000Z.mbk", bare_day.format("%Y%m%d"));
    fs::write(s.cloud_dir().join(&bare), b"someone else's").unwrap();
    // A conflict inside the 30 days: another install's copy of the same day.
    let conflict = today - chrono::Duration::days(5);
    let stamp = format!("{}T120000000Z", conflict.format("%Y%m%d"));
    let other = format!("mandi-{stamp}_{}.mbk", conflict.format("%Y%m%d"));
    fs::write(s.cloud_dir().join(&other), b"planted").unwrap();
    let mut m = template.clone();
    m.created_at = format!("{}T12:00:00.000Z", conflict.format("%Y-%m-%d"));
    if let Some(l) = m.label.as_mut() {
        l.install_id = "another".into();
        l.shop_day = conflict.format("%Y-%m-%d").to_string();
        l.latest_change_day = Some(l.shop_day.clone());
    }
    fs::write(
        s.cloud_dir().join(other.replace(".mbk", ".json")),
        serde_json::to_vec(&m).unwrap(),
    )
    .unwrap();

    s.set_clock(oct(11, 6, 0));
    s.receive(OCT11, "250");
    days.insert(NaiveDate::from_ymd_opt(2026, 10, 11).unwrap());
    let report = s.back_up();
    assert!(first_ok(&report, BackupKind::Cloud), "{report:?}");

    let names = s.cloud_names();
    let gone: Vec<&String> = unlabelled.iter().filter(|n| !names.contains(n)).collect();
    assert!(
        gone.is_empty(),
        "unlabelled old copies were deleted: {gone:?}"
    );
    assert!(names.contains(&bare), "a bundle with no label was deleted");
    assert!(names.contains(&other), "another install's copy was deleted");
    // This shop's own labelled copies follow the retention exactly.
    let ours: Vec<String> = names
        .iter()
        .filter(|n| !unlabelled.contains(*n) && **n != bare && **n != other)
        .cloned()
        .collect();
    let kept: BTreeSet<NaiveDate> = ours
        .iter()
        .map(|n| NaiveDate::parse_from_str(&day_of(n), "%Y%m%d").unwrap())
        .collect();
    let expected = expected_keep(&days);
    let lost: Vec<_> = expected.difference(&kept).collect();
    let extra: Vec<_> = kept.difference(&expected).collect();
    assert!(lost.is_empty(), "days lost that must be kept: {lost:?}");
    assert!(extra.is_empty(), "days kept past retention: {extra:?}");
    assert!(expected.len() >= 30 + 11, "{}", expected.len());
    assert_eq!(ours.len(), expected.len(), "one copy a day of this shop");
}

/// 45 real days, one or two copies a day: the cloud keeps one whole copy of each of the 30 newest
/// days (31-10, October's last day, is one of them).
#[test]
fn forty_five_real_days_keep_thirty_whole_daily_copies() {
    let s = shop();
    let start = NaiveDate::from_ymd_opt(2026, 10, 10).unwrap();
    for n in 0..45_i64 {
        let day = start + chrono::Duration::days(n);
        let at = oct(10, 8, 0) + chrono::Duration::days(n);
        s.set_clock(at);
        s.receive(&day.format("%d-%m-%Y").to_string(), &(1000 + n).to_string());
        s.back_up();
        if n % 5 == 0 {
            s.set_clock(at + chrono::Duration::hours(3));
            s.receive(&day.format("%d-%m-%Y").to_string(), &(5000 + n).to_string());
            s.service.run_on_exit().unwrap();
        }
    }
    let good = s.good_copies();
    assert_eq!(s.cloud_names(), good, "every kept copy is whole");
    let days: BTreeSet<String> = good.iter().map(|n| day_of(n)).collect();
    let want: BTreeSet<String> = (15..45)
        .map(|n| {
            (start + chrono::Duration::days(n))
                .format("%Y%m%d")
                .to_string()
        })
        .collect();
    assert_eq!(days, want);
    assert_eq!(good.len(), 30, "{good:?}");
    let newest = good.last().unwrap();
    assert!(s.receipts_in(newest).contains(&1044));
    // The copy of 29-10 (n = 19 is not doubled, n = 20 is) holds its later receipt.
    let doubled = good.iter().find(|n| day_of(n) == "20261030").unwrap();
    assert!(s.receipts_in(doubled).contains(&5020), "{doubled}");
    assert!(s.status().cloud_conflict_days.is_empty());
}

#[test]
fn failed_and_short_listings_delete_nothing_that_matters() {
    let s = shop();
    s.receive(OCT10, "100");
    s.back_up();
    let template = s.label(&s.cloud_names()[0]);
    let today = NaiveDate::from_ymd_opt(2026, 10, 10).unwrap();
    for back in 1..=45_i64 {
        plant(
            &s.cloud_dir(),
            &template,
            today - chrono::Duration::days(back),
            None,
            false,
        );
    }
    let all_before: BTreeSet<String> = s.cloud_names().into_iter().collect();
    // The listing gives back only the new copy and six old days.
    let few: Vec<String> = (38..=43)
        .map(|b| {
            (today - chrono::Duration::days(b))
                .format("_%Y%m%d")
                .to_string()
        })
        .collect();
    for (n, shape) in [
        ListShape::Empty,
        ListShape::Without("20261010T11".into()),
        ListShape::Only(
            few.iter()
                .cloned()
                .chain(["20261010T12".to_owned()])
                .collect(),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let hour = 10 + u32::try_from(n).unwrap();
        s.set_clock(oct(10, hour, 0));
        s.receive(OCT10, &(200 + hour).to_string());
        *lock(&s.cloud.shape) = shape.clone();
        s.back_up();
        *lock(&s.cloud.shape) = ListShape::Whole;
        let now: BTreeSet<String> = s.cloud_names().into_iter().collect();
        let lost: Vec<_> = all_before
            .difference(&now)
            .filter(|name| day_of(name) != "20261010")
            .collect();
        assert!(lost.is_empty(), "{shape:?}: other days deleted {lost:?}");
        assert!(s.cloud_holds(100), "{shape:?}");
    }
    // A listing that fails half way deletes nothing at all.
    let before: BTreeSet<String> = s.cloud_names().into_iter().collect();
    s.set_clock(oct(10, 14, 0));
    s.receive(OCT10, "999");
    s.cloud.break_at(Some(Break::List));
    s.back_up();
    s.cloud.break_at(None);
    let now: BTreeSet<String> = s.cloud_names().into_iter().collect();
    assert!(before.is_subset(&now));
}

// ================================================================================================
// 12. A damaged or stuck copy in the queue
// ================================================================================================

/// FR-20.3: "A failed upload is retried until it is uploaded." One damaged copy in the outbox must
/// not stop the copies of other days behind it.
#[test]
fn one_damaged_waiting_copy_never_blocks_the_other_days() {
    let s = shop();
    s.cloud.inner.set_offline(true);
    s.receive(OCT10, "100");
    s.back_up();
    s.set_clock(oct(11, 5, 0));
    s.receive(OCT11, "200");
    s.back_up();
    assert_eq!(s.status().queue_len, 2);
    let outbox = s.rig.backups.join("outbox");
    let damaged = bundle_names(&outbox)
        .into_iter()
        .find(|n| day_of(n) == "20261010")
        .unwrap();
    let bytes = fs::read(outbox.join(&damaged)).unwrap();
    fs::write(outbox.join(&damaged), &bytes[..bytes.len() / 2]).unwrap();
    s.cloud.inner.set_offline(false);
    for step in 1..=12 {
        s.set_clock(oct(11, 5, 0) + chrono::Duration::minutes(11 * step));
        s.service.tick().unwrap();
    }
    assert!(
        s.good_days().contains(&"20261011".to_owned()),
        "12 retries: the damaged 10-10 copy failed every time and the 11-10 copy behind it was \
         never sent. Cloud days: {:?}",
        s.good_days()
    );
}

// ================================================================================================
// 13. Entries after the day's copy
// ================================================================================================

/// A 21:00 copy, a late entry, an exit with no internet: the next start uploads one copy of the
/// day that holds the late entry.
#[test]
fn a_late_entry_copied_at_an_offline_exit_reaches_the_cloud_next_start() {
    let s = shop();
    s.receive(OCT10, "100");
    s.set_clock(oct(10, 16, 0));
    s.service.tick().unwrap();
    s.set_clock(oct(10, 16, 40));
    s.receive_late(OCT10, "40");
    assert_eq!(s.status().cloud_state, CloudState::NewEntries);
    s.cloud.inner.set_offline(true);
    s.service.run_on_exit().unwrap();
    assert_eq!(s.status().cloud_state, CloudState::Waiting);
    s.cloud.inner.set_offline(false);
    s.set_clock(oct(11, 3, 0));
    let app = s.restarted();
    app.tick().unwrap();
    let good = s.good_copies();
    assert_eq!(good.len(), 1, "{good:?}");
    assert_eq!(day_of(&good[0]), "20261010");
    assert_eq!(s.receipts_in(&good[0]), [100, 40]);
}

/// The app left open all night: the first tick after 05:00 copies yesterday with its late entry.
#[test]
fn an_app_left_open_overnight_copies_yesterday_before_todays_first_save() {
    let s = shop();
    s.receive(OCT10, "100");
    s.set_clock(oct(10, 16, 0));
    s.service.tick().unwrap();
    s.set_clock(oct(10, 20, 0)); // 01:00 in Pakistan, still the shop day of the 10th.
    s.receive_late(OCT11, "40");
    s.set_clock(oct(11, 0, 5)); // 05:05: the new shop day.
    s.service.tick().unwrap();
    s.receive(OCT11, "700");
    let good = s.good_copies();
    assert_eq!(good.len(), 1, "{good:?}");
    assert_eq!(day_of(&good[0]), "20261010");
    assert_eq!(s.receipts_in(&good[0]), [100, 40]);
}

// ================================================================================================
// 14. Status colours (FR-20.6, NFR-BAK-10, plan 104 Section 12 rule 6)
// ================================================================================================

#[test]
fn no_internet_is_amber_for_24_hours_then_red_then_green_again() {
    let (s, _) = shop_with_one_copy_and_a_new_entry(); // 250 saved at 11:00 UTC.
    s.cloud.inner.set_offline(true);
    s.back_up();
    for (hours, state, level_red) in [
        (1, CloudState::Waiting, false),
        (23, CloudState::Waiting, false),
        (26, CloudState::Old, true),
        (50, CloudState::Old, true),
    ] {
        s.set_clock(oct(10, 11, 0) + chrono::Duration::hours(hours));
        s.service.tick().unwrap();
        let status = s.status();
        assert_eq!(status.cloud_state, state, "{hours} h: {status:?}");
        assert_eq!(
            matches!(status.cloud_level, CloudLevel::Red | CloudLevel::Alert),
            level_red,
            "{hours} h: {status:?}"
        );
        assert_eq!(
            status.cloud_failure.unwrap().reason,
            Some(CloudReason::Offline)
        );
    }
    s.cloud.inner.set_offline(false);
    s.set_clock(oct(12, 14, 0));
    s.service.tick().unwrap();
    let status = s.status();
    assert_eq!(status.cloud_state, CloudState::Uploaded, "{status:?}");
    assert_eq!(status.cloud_level, CloudLevel::Green);
    assert!(status.cloud_failure.is_none());
}

/// Rule 4: a problem only the Owner can fix stays red while it lasts. An older waiting copy
/// uploading must not clear the "no backup key" of the newer books.
#[test]
fn an_old_waiting_upload_does_not_clear_a_problem_that_still_lasts() {
    let s = shop();
    s.receive(OCT10, "100");
    s.cloud.inner.set_offline(true);
    s.back_up();
    s.set_clock(oct(10, 10, 0));
    s.receive(OCT10, "250");
    s.secrets.delete(SecretName::BackupKey).unwrap();
    s.back_up();
    assert_eq!(s.status().cloud_state, CloudState::Failed);
    s.cloud.inner.set_offline(false);
    s.set_clock(oct(10, 10, 15));
    s.service.tick().unwrap();
    let status = s.status();
    assert_eq!(
        (status.cloud_state, status.cloud_failure.map(|f| f.code)),
        (CloudState::Failed, Some(BackupCode::ErrBackupKeyNotSet)),
        "the key is still missing and 250 is in no cloud copy: {status:?}"
    );
}

/// Rule 4: a full disk (red) must not turn amber because a later retry of an old copy found no
/// internet.
#[test]
fn a_later_offline_retry_does_not_hide_a_full_disk() {
    let s = shop();
    s.receive(OCT10, "100");
    s.cloud.inner.set_offline(true);
    s.back_up();
    s.set_clock(oct(10, 10, 0));
    s.receive(OCT10, "250");
    s.disk.set(1_000);
    s.back_up();
    assert_eq!(s.status().cloud_level, CloudLevel::Red);
    s.set_clock(oct(10, 10, 15));
    s.service.retry_queue().unwrap();
    let status = s.status();
    assert_eq!(
        status.cloud_state,
        CloudState::Failed,
        "the disk is still full, but the status says {:?} with {:?}",
        status.cloud_state,
        status.cloud_failure
    );
}

// ================================================================================================
// 15. The list the screen shows
// ================================================================================================

/// One row a day, and a copy whose upload was never confirmed is not shown as good.
#[test]
fn an_unconfirmed_upload_is_never_shown_as_a_good_row() {
    let (s, first) = shop_with_one_copy_and_a_new_entry();
    s.cloud.break_at(Some(Break::PutManifest));
    s.back_up();
    s.cloud.break_at(None);
    let rows = s.rows(BackupKind::Cloud);
    let good: Vec<_> = rows
        .iter()
        .filter(|r| r.status == RowStatus::Good)
        .collect();
    assert_eq!(good.len(), 1, "{rows:?}");
    assert_eq!(good[0].name, first);
    let tested = s
        .service
        .test_restore(&TestRestoreInput {
            backup: None,
            key: None,
        })
        .unwrap();
    assert!(tested.ok);
    assert_eq!(tested.backup.name, first);
}

// ================================================================================================
// 16. Recheck (30-11-2026): risks of the new rules
// ================================================================================================

/// The copies in the cloud as `(day, receipts)`.
fn day_copies(s: &Shop) -> Vec<(String, Vec<i64>)> {
    s.good_copies()
        .iter()
        .map(|n| (day_of(n), s.receipts_in(n)))
        .collect()
}

/// The first form of decision 11 named a copy after the newest entry date when that date was after
/// today. One entry saved while the laptop showed next year stays in the books for ever (a cancel
/// keeps its date). After the clock is put right, every day must still keep its own cloud copy (FR-20.3,
/// NFR-BAK-8), and the screen must not call a right clock behind.
#[test]
fn an_entry_saved_with_a_wrong_future_date_never_collapses_the_daily_copies() {
    let s = shop();
    s.receive(OCT10, "100");
    s.back_up();
    // One evening the laptop shows 2027, and one entry is saved before anyone notices.
    s.set_clock(utc(2027, 10, 10, 9, 0));
    s.receive("10-10-2027", "5");
    // The clock is put right. Four normal days, each with an entry and its closing-time copy.
    for day in 11..=14_u32 {
        s.set_clock(oct(day, 6, 0));
        s.receive(&format!("{day}-10-2026"), &(1000 + day).to_string());
        s.set_clock(oct(day, 16, 0));
        s.service.tick().unwrap();
    }
    let copies = day_copies(&s);
    let lost: Vec<u32> = (11..=14_u32)
        .filter(|day| {
            !copies
                .iter()
                .any(|(_, r)| r.last() == Some(&i64::from(1000 + day)))
        })
        .collect();
    assert!(
        lost.is_empty() && !s.status().clock_behind,
        "after the clock was put right the daily copies of days {lost:?} were each deleted by the \
         next day's copy. Cloud now: {copies:?}; the screen says clock_behind = {}",
        s.status().clock_behind
    );
}

/// "The newest day is chosen first" on a new laptop (FR-20.11), also when a second laptop once
/// wrote to the same cloud. A restore count means something only on one laptop.
#[test]
fn a_new_laptop_offers_the_newest_books_first_when_two_laptops_share_the_cloud() {
    use new_computer::*;
    let old = old_computer();
    let receive = |date: &str, rupees: &str| {
        let mut input = rupees_input(old.rig.w.arshad, rupees);
        input.date = date.to_owned();
        vouchers::save_receipt(&old.rig.w.env.ctx, &old.rig.w.owner, &input).unwrap();
    };
    old.rig.w.env.clock.set(utc(2026, 11, 9, 8, 0));
    receive("09-11-2026", "100");
    old.back_up();
    let first = old.latest(BackupKind::Cloud);

    // A second laptop is set up from that copy as a trial, saves once and is put away.
    let trial = new_computer(old.cloud.clone());
    trial
        .service
        .first_run_restore(
            &FirstRunRestoreInput {
                source: new_account(),
                copy: first,
                key: old.printed_key.clone(),
            },
            &|_| {},
        )
        .unwrap();
    auth::login(&trial.ctx, "owner", &Secret::new(common::OWNER_PASSWORD)).unwrap();
    let actor = auth::require(&trial.ctx).unwrap();
    let mut input = rupees_input(old.rig.w.arshad, "40");
    input.date = "09-11-2026".into();
    vouchers::save_receipt(&trial.ctx, &actor, &input).unwrap();
    trial.service.run_on_exit().unwrap();

    // The shop goes on with its own laptop for two more days.
    for (day, rupees) in [(10_u32, "200"), (11, "300")] {
        old.rig.w.env.clock.set(utc(2026, 11, day, 10, 0));
        receive(&format!("{day}-11-2026"), rupees);
        old.back_up();
    }

    // The shop laptop dies. A third laptop asks the cloud.
    let third = new_computer(old.cloud.clone());
    let rows = third
        .service
        .first_run_list(&FirstRunListInput {
            source: new_account(),
        })
        .unwrap()
        .rows;
    let top = rows[0].name.clone();
    assert!(
        cloud_with(&old, 300).contains(&top),
        "the new laptop offers {top} first, which lacks the newest receipt (300). List: {:?}",
        rows.iter()
            .map(|r| (r.name.clone(), r.shop_day.clone()))
            .collect::<Vec<_>>()
    );
}

/// "Failed is never final": a waiting copy that could not be read once (on Windows a virus scanner
/// can hold a file for a moment) is uploaded later, not marked damaged for ever.
#[cfg(unix)]
#[test]
fn a_waiting_copy_that_could_not_be_read_once_is_still_uploaded() {
    use std::os::unix::fs::PermissionsExt;
    let s = shop();
    s.cloud.inner.set_offline(true);
    s.receive(OCT10, "100");
    s.back_up();
    s.set_clock(oct(11, 5, 0));
    s.receive(OCT11, "200"); // So the copy of 10-10 can only come from the queue.
    let outbox = s.rig.backups.join("outbox");
    let waiting = outbox.join(&bundle_names(&outbox)[0]);
    let set_mode = |mode: u32| {
        fs::set_permissions(&waiting, fs::Permissions::from_mode(mode)).unwrap();
    };
    set_mode(0o000);
    s.cloud.inner.set_offline(false);
    s.service.retry_queue().unwrap(); // One read fails.
    if waiting.exists() {
        set_mode(0o600);
    }
    for step in 1..=12 {
        s.set_clock(oct(11, 5, 0) + chrono::Duration::minutes(11 * step));
        s.service.tick().unwrap();
    }
    s.service.run_on_exit().unwrap();
    let copies = day_copies(&s);
    assert!(
        copies
            .iter()
            .any(|(day, r)| day == "20261010" && r == &[100]),
        "one failed read: the 10-10 copy was never uploaded. Cloud: {copies:?}"
    );
}

/// A catch-up that stays stuck into the next day (the Keychain refused for two days) must not cost
/// the day in between its copy: before the first save of 12-10, 11-10 is also kept.
#[test]
fn a_catch_up_stuck_into_the_next_day_still_copies_the_day_between() {
    let s = shop();
    s.receive(OCT10, "100");
    s.set_clock(oct(11, 4, 0));
    let app = s.restarted();
    s.secrets.refused.store(true, Ordering::SeqCst);
    app.tick().unwrap(); // 10-10 fails; its snapshot is kept.
    s.receive(OCT11, "200");
    s.set_clock(oct(11, 16, 0));
    app.tick().unwrap(); // The closing copy fails too.
    s.set_clock(oct(12, 4, 0));
    app.tick().unwrap();
    // As the app does before the first save of 12-10.
    if app.catch_up_due()
        && let Ok(Some(pending)) = app.catch_up_snapshot()
    {
        app.finish_catch_up(pending);
    }
    s.receive("12-10-2026", "300");
    s.secrets.refused.store(false, Ordering::SeqCst);
    for step in 1..=18 {
        s.set_clock(oct(12, 4, 0) + chrono::Duration::minutes(11 * step));
        app.tick().unwrap();
    }
    app.run_on_exit().unwrap();
    let copies = day_copies(&s);
    let has = |day: &str, r: &[i64]| copies.iter().any(|(d, got)| d == day && got == r);
    assert!(
        has("20261010", &[100]) && has("20261011", &[100, 200]),
        "11-10 got no copy of its own. Cloud: {copies:?}"
    );
}

/// What `BackupRuntime::watch` does in the app: every write first makes the missed copy of an
/// earlier day, whatever command writes (plan 104 Section 15 #12). The upload goes on a thread.
fn wire_like_the_app(
    db: &Arc<Db>,
    app: &Arc<BackupService>,
) -> Arc<Mutex<Vec<thread::JoinHandle<()>>>> {
    let threads = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&threads);
    let app = Arc::downgrade(app);
    db.set_before_write(move || {
        let Some(service) = app.upgrade() else { return };
        if !service.catch_up_due() {
            return;
        }
        if let Ok(Some(pending)) = service.catch_up_snapshot() {
            let finisher = Arc::clone(&service);
            lock(&kept).push(thread::spawn(move || {
                finisher.finish_catch_up(pending);
            }));
        }
    });
    threads
}

fn join_all(threads: &Mutex<Vec<thread::JoinHandle<()>>>) {
    loop {
        let next = lock(threads).pop();
        match next {
            Some(t) => t.join().unwrap(),
            None => break,
        }
    }
}

/// A cancel is a write too: as the first write of a new day it must come after yesterday's copy.
#[test]
fn a_cancel_as_the_first_write_of_a_day_comes_after_yesterdays_copy() {
    let s = shop();
    let mut input = rupees_input(s.rig.w.arshad, "100");
    input.date = OCT10.to_owned();
    let saved = vouchers::save_receipt(&s.rig.w.env.ctx, &s.rig.w.owner, &input).unwrap();
    let version: i64 = harness::raw(&s.rig)
        .query_row(
            "SELECT version FROM vouchers WHERE id = ?1",
            [saved.voucher_id],
            |r| r.get(0),
        )
        .unwrap();
    s.set_clock(oct(11, 4, 0));
    let app = s.restarted();
    let threads = wire_like_the_app(s.rig.w.env.ctx.db(), &app);
    vouchers::cancel(
        &s.rig.w.env.ctx,
        &s.rig.w.owner,
        &mandi_services::core::vouchers::VoucherCancelInput {
            id: saved.voucher_id,
            version,
            reason: "غلط".into(),
            confirm_cash_below_zero: true,
        },
    )
    .unwrap();
    join_all(&threads);
    let copies = s.good_copies();
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert_eq!(day_of(&copies[0]), "20261010");
    let dir = tempfile::tempdir().unwrap();
    let plain = dir.path().join("p.db");
    mandi_backup::pack::open(
        &s.cloud_dir().join(&copies[0]),
        &mandi_backup::key::BackupKey::parse(&s.printed_key).unwrap(),
        &plain,
    )
    .unwrap();
    let status: String = mandi_services::db::rusqlite::Connection::open(plain)
        .unwrap()
        .query_row(
            "SELECT status FROM vouchers WHERE id = ?1",
            [saved.voucher_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status, "saved", "yesterday's copy holds today's cancel");
}

/// The hook runs inside every write, also the backup's own. Saves, the scheduler, "backup now" and
/// the status screen all at once over five day changes (each morning catches up the day before): nothing deadlocks, and no day's copy holds
/// a later day's entry.
#[test]
fn saves_the_scheduler_and_backup_now_at_once_never_deadlock_or_mix_days() {
    let s = shop();
    let app = s.restarted();
    let threads = wire_like_the_app(s.rig.w.env.ctx.db(), &app);
    s.receive(OCT10, "1000");
    for day in 11..=15_u32 {
        s.set_clock(oct(day, 4, 0));
        let (done_tx, done) = mpsc::channel();
        let ctx = Arc::clone(&s.rig.w.env.ctx);
        let owner = s.rig.w.owner.clone();
        let arshad = s.rig.w.arshad;
        let service = Arc::clone(&app);
        thread::spawn(move || {
            thread::scope(|scope| {
                for saver in 0..3_u32 {
                    let (ctx, owner) = (&ctx, &owner);
                    scope.spawn(move || {
                        for k in 0..4_u32 {
                            let rupees = (day * 100 + saver * 10 + k).to_string();
                            let mut input = rupees_input(arshad, &rupees);
                            input.date = format!("{day}-10-2026");
                            vouchers::save_receipt(ctx, owner, &input).unwrap();
                        }
                    });
                }
                scope.spawn(|| {
                    for _ in 0..6 {
                        service.tick().unwrap();
                    }
                });
                scope.spawn(|| {
                    // A click on "backup now" comes after the missed day was taken.
                    for _ in 0..500 {
                        if !service.catch_up_due() {
                            break;
                        }
                        thread::sleep(Duration::from_millis(10));
                    }
                    for _ in 0..2 {
                        let _ = service.run(Scope::ALL);
                    }
                });
                scope.spawn(|| {
                    for _ in 0..20 {
                        let _ = service.status().unwrap();
                        let _ = service.catch_up_due();
                    }
                });
            });
            done_tx.send(()).ok();
        });
        done.recv_timeout(Duration::from_secs(120))
            .unwrap_or_else(|_| panic!("day {day}: a deadlock or a hang"));
        join_all(&threads);
    }
    // No closing copy until the last day: every morning must catch up the day before.
    s.set_clock(oct(15, 16, 0));
    app.tick().unwrap();
    app.run_on_exit().unwrap();
    join_all(&threads);
    for (name_day, receipts) in day_copies(&s) {
        let day: i64 = name_day[6..].parse().unwrap();
        let later: Vec<_> = receipts
            .iter()
            .filter(|r| **r / 100 > day && **r != 1000)
            .collect();
        assert!(
            later.is_empty(),
            "the copy of {name_day} holds later days' entries {later:?}"
        );
    }
    let days: BTreeSet<String> = s.good_days().into_iter().collect();
    for day in 10..=15 {
        assert!(
            days.contains(&format!("202610{day}")),
            "day {day} has no copy: {days:?}"
        );
    }
}

/// The realistic form of the wrong-date evening: one entry is saved, and the app is CLOSED while
/// the date is still wrong, so a copy goes up. After the clock is put right and two more days are
/// copied, a new laptop must still offer the newest books first (FR-20.11).
#[test]
fn a_copy_uploaded_while_the_date_was_wrong_is_never_offered_first_on_a_new_laptop() {
    let s = shop();
    s.receive(OCT10, "100");
    s.back_up();
    s.set_clock(utc(2027, 10, 10, 9, 0));
    s.receive("10-10-2027", "5");
    s.service.run_on_exit().unwrap();
    // The next morning, with the date put right, the app is started again.
    s.set_clock(oct(11, 5, 0));
    let app = s.restarted();
    for day in 11..=12_u32 {
        s.set_clock(oct(day, 6, 0));
        s.receive(&format!("{day}-10-2026"), &(1000 + day).to_string());
        s.set_clock(oct(day, 16, 0));
        app.tick().unwrap();
    }
    let fresh = app.status().unwrap().cloud_fresh_day;
    let new = new_computer::new_computer(s.cloud.clone());
    let rows = new
        .service
        .first_run_list(&FirstRunListInput {
            source: new_account(),
        })
        .unwrap()
        .rows;
    let top = rows[0].name.clone();
    let holds = s.receipts_in(&top);
    assert!(
        holds.contains(&1012),
        "the new laptop offers {top} first, which holds {holds:?} and lacks the newest entry \
         (1012). Status says fresh up to {fresh:?}. Cloud: {:?}",
        day_copies(&s)
    );
    assert_eq!(fresh.as_deref(), Some("2026-10-12"));
}
