//! Plan 105 (PRD FR-20.3, NFR-BAK-8): another shop's copies in the same cloud place. The
//! clean-up deletes only this shop's copies, never one whose label does not say whose it is, a
//! restore goes on as the restored copy's shop, and `cloud_check` warns before cloud details are
//! saved. The test clock starts at 10-10-2026 09:00 UTC, which is 14:00 in Pakistan.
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
use std::sync::{Arc, Mutex, PoisonError};

use chrono::{DateTime, Days, NaiveDate, TimeZone, Utc};
use harness::*;
use mandi_backup::api::{
    BackupCloudCheck, BackupCloudCheckInput, BackupListInput, BackupRef, BackupRow,
    BackupSettingsInput, FirstRunRestoreInput, RestoreInput, RestorePreviewInput, RowShop,
    TestRestoreInput,
};
use mandi_backup::cloud::{CloudError, CloudObject, CloudStore, FixedCloud, LocalFolderCloud};
use mandi_backup::daily_pack::{PackFile, PackPart, PackSource, PendingPack};
use mandi_backup::error::{BackupCode, BackupError};
use mandi_backup::first_run_api::RestoreSource;
use mandi_backup::io::{IoHook, NoHook};
use mandi_backup::key::BackupKey;
use mandi_backup::label::{CopyLabel, HighWater};
use mandi_backup::model::{BackupKind, MANIFEST_FORMAT, Manifest};
use mandi_backup::pack;
use mandi_backup::run::Scope;
use mandi_backup::secrets::MemorySecretStore;
use mandi_backup::service::{BackupConfig, BackupParts, BackupService};
use mandi_services::db::rusqlite::Connection;
use mandi_services::{Secret, auth, vouchers};

const CLOUD_ONLY: Scope = Scope {
    local: false,
    usb: false,
    cloud: true,
};

/// A cloud whose listing, or the reading of one object, can fail.
struct Broken {
    inner: LocalFolderCloud,
    list_error: Mutex<Option<CloudError>>,
    /// Reading a key that holds this text fails.
    deaf: Mutex<Option<String>>,
}

fn held<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl CloudStore for Broken {
    fn put_file(&self, key: &str, source: &Path, hook: &dyn IoHook) -> Result<(), CloudError> {
        self.inner.put_file(key, source, hook)
    }
    fn get_file(&self, key: &str, dest: &Path) -> Result<(), CloudError> {
        if held(&self.deaf)
            .as_ref()
            .is_some_and(|part| key.contains(part.as_str()))
        {
            return Err(CloudError::Offline("the read stopped".into()));
        }
        self.inner.get_file(key, dest)
    }
    fn list(&self, prefix: &str) -> Result<Vec<CloudObject>, CloudError> {
        if let Some(error) = held(&self.list_error).clone() {
            return Err(error);
        }
        self.inner.list(prefix)
    }
    fn delete(&self, key: &str) -> Result<(), CloudError> {
        self.inner.delete(key)
    }
}

/// A shop with the cloud on (no USB).
struct Shop {
    rig: Rig,
    service: Arc<BackupService>,
    cloud: Arc<Broken>,
    secrets: Arc<MemorySecretStore>,
    printed_key: String,
}

fn service_on(
    rig: &Rig,
    cloud: &Arc<Broken>,
    secrets: &Arc<MemorySecretStore>,
    pack: Arc<dyn PackSource>,
) -> Arc<BackupService> {
    Arc::new(BackupService::new(
        Arc::clone(rig.w.env.ctx.db()),
        BackupConfig {
            backups_dir: rig.backups.clone(),
            app_version: "0.0.0-test".to_owned(),
        },
        BackupParts {
            secrets: secrets.clone(),
            cloud: Arc::new(FixedCloud(cloud.clone())),
            disk: rig.disk.clone(),
            hook: rig.fault.clone(),
            pack,
        },
    ))
}

fn shop() -> Shop {
    let rig = rig_for(support::world(), None);
    let cloud = Arc::new(Broken {
        inner: rig.cloud.clone(),
        list_error: Mutex::new(None),
        deaf: Mutex::new(None),
    });
    let secrets = Arc::new(MemorySecretStore::default());
    let service = service_on(&rig, &cloud, &secrets, Arc::new(PendingPack));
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
    fn set_clock(&self, at: DateTime<Utc>) {
        self.rig.w.env.clock.set(at);
    }

    /// A وصولی of `rupees` from ارشد on `date`.
    fn receive(&self, date: &str, rupees: &str) {
        let mut input = rupees_input(self.rig.w.arshad, rupees);
        input.date = date.to_owned();
        vouchers::save_receipt(&self.rig.w.env.ctx, &self.rig.w.owner, &input).unwrap();
    }

    fn back_up(&self) {
        let report = self.service.run(CLOUD_ONLY).unwrap();
        assert!(report.results.iter().all(|r| r.ok), "{report:?}");
    }

    fn dir(&self) -> PathBuf {
        self.rig.root.path().join("cloud").join("backups")
    }

    /// The names of the copies in the cloud.
    fn names(&self) -> BTreeSet<String> {
        names_in(&self.dir())
    }

    fn label(&self, bundle: &str) -> CopyLabel {
        manifest_in(&self.dir(), bundle).label.unwrap()
    }

    /// The newest copy this computer's list shows.
    fn newest_row(&self, kind: BackupKind) -> String {
        self.service
            .list(&BackupListInput {
                show_other_shops: true,
                kind: Some(kind),
                offset: 0,
                limit: 1,
            })
            .unwrap()
            .rows[0]
            .name
            .clone()
    }

    fn restore(&self, kind: BackupKind, name: &str) {
        self.service
            .restore(
                Some(self.rig.w.owner.user_id),
                &RestoreInput {
                    backup: BackupRef {
                        kind,
                        name: name.to_owned(),
                    },
                    key: Some(self.printed_key.clone()),
                    confirmed: true,
                },
            )
            .unwrap();
    }

    /// The shop id the books keep.
    fn shop_in_books(&self) -> Option<String> {
        books_shop(&raw(&self.rig))
    }

    fn rows(&self, kind: Option<BackupKind>) -> Vec<BackupRow> {
        self.service
            .list(&BackupListInput {
                show_other_shops: true,
                kind,
                offset: 0,
                limit: 100,
            })
            .unwrap()
            .rows
    }

    fn check(&self) -> Result<BackupCloudCheck, BackupError> {
        self.service.cloud_check(&check_input())
    }
}

fn books_shop(conn: &Connection) -> Option<String> {
    conn.query_row(
        "SELECT value_json FROM settings WHERE key = 'backup_shop_id'",
        [],
        |r| r.get::<_, String>(0),
    )
    .ok()
    .map(|text| serde_json::from_str(&text).unwrap())
}

fn check_input() -> BackupCloudCheckInput {
    BackupCloudCheckInput {
        cloud_endpoint: "https://example.invalid".into(),
        cloud_bucket: "mandi-test".into(),
        cloud_region: "auto".into(),
        cloud_prefix: "mandi".into(),
        cloud_access_key_id: None,
        cloud_secret_access_key: Some(String::new()),
    }
}

fn names_in(dir: &Path) -> BTreeSet<String> {
    fs::read_dir(dir).map_or_else(
        |_| BTreeSet::new(),
        |entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".mbk"))
                .collect()
        },
    )
}

fn manifest_in(dir: &Path, bundle: &str) -> Manifest {
    let side = dir.join(bundle.replace(".mbk", ".json"));
    serde_json::from_slice(&fs::read(side).unwrap()).unwrap()
}

fn write_manifest(dir: &Path, bundle: &str, manifest: &Manifest) {
    let side = dir.join(bundle.replace(".mbk", ".json"));
    fs::write(side, serde_json::to_vec(manifest).unwrap()).unwrap();
}

/// Locks the books inside `bundle` again with `new_key` and `inside` as the label in the lock.
/// `beside` is the label of its new `.json`; `None` takes the `.json` away.
fn reseal(
    dir: &Path,
    bundle: &str,
    old_key: &str,
    new_key: &str,
    inside: Option<CopyLabel>,
    beside: Option<Option<CopyLabel>>,
) {
    let work = tempfile::tempdir().unwrap();
    let plain = work.path().join("plain.db");
    let old_key = BackupKey::parse(old_key).unwrap();
    let mut embedded = pack::open(&dir.join(bundle), &old_key, &plain).unwrap();
    embedded.label = inside;
    let out = work.path().join(bundle);
    let sealed = pack::seal(
        &plain,
        &embedded,
        &BackupKey::parse(new_key).unwrap(),
        &out,
        &NoHook,
        BackupKind::Cloud,
    )
    .unwrap();
    let mut manifest = manifest_in(dir, bundle);
    fs::copy(&out, dir.join(bundle)).unwrap();
    match beside {
        Some(label) => {
            manifest.file_blake3 = sealed.bundle_blake3;
            manifest.size_bytes = sealed.bundle_size;
            manifest.label = label;
            write_manifest(dir, bundle, &manifest);
        }
        None => fs::remove_file(dir.join(bundle.replace(".mbk", ".json"))).unwrap(),
    }
}

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn days_from(first: NaiveDate, count: u64) -> Vec<NaiveDate> {
    (0..count)
        .map(|n| first.checked_add_days(Days::new(n)).unwrap())
        .collect()
}

fn at(date: NaiveDate, hour: u32) -> DateTime<Utc> {
    Utc.from_utc_datetime(&date.and_hms_opt(hour, 0, 0).unwrap())
}

/// The shop day in a copy's name.
fn day_of(name: &str) -> String {
    name.rsplit('_')
        .next()
        .unwrap()
        .trim_end_matches(".mbk")
        .to_owned()
}

fn planted_name(day: NaiveDate, hour: u32) -> String {
    format!("mandi-{0}T{hour:02}0000000Z_{0}.mbk", day.format("%Y%m%d"))
}

/// The label of a planted copy of the shop `shop` on `day`.
fn planted_label(day: NaiveDate, shop: &str) -> CopyLabel {
    CopyLabel {
        shop_day: day.format("%Y-%m-%d").to_string(),
        install_id: shop.to_owned(),
        computer_id: format!("computer-of-{shop}"),
        restore_generation: 0,
        // Books with nothing in them: any books hold them.
        high_water: HighWater {
            journal_id: 0,
            audit_id: 0,
            at: None,
            journal_hash: None,
            audit_hash: None,
        },
        data_mark: 0,
        data_at: Some(format!("{}T10:00:00.000Z", day.format("%Y-%m-%d"))),
        latest_change_day: None,
    }
}

/// The label of a copy of `shop` with an entry these books do not hold.
fn branch_label(day: NaiveDate, shop: &str) -> CopyLabel {
    let mut label = planted_label(day, shop);
    label.high_water.audit_id = 1;
    label.high_water.audit_hash = Some("f".repeat(64));
    label
}

/// A cloud copy that was uploaded and checked: its bundle and its `.json` with `label`.
fn plant(dir: &Path, day: NaiveDate, label: Option<CopyLabel>) -> String {
    plant_at(dir, day, 11, label)
}

fn plant_at(dir: &Path, day: NaiveDate, hour: u32, label: Option<CopyLabel>) -> String {
    fs::create_dir_all(dir).unwrap();
    let name = planted_name(day, hour);
    fs::write(dir.join(&name), b"planted").unwrap();
    let manifest = Manifest {
        format: MANIFEST_FORMAT,
        kind: BackupKind::Cloud,
        created_at: format!("{}T{hour:02}:00:00.000Z", day.format("%Y-%m-%d")),
        app_version: "test".into(),
        schema_version: 1,
        encrypted: true,
        file: name.clone(),
        size_bytes: 7,
        file_blake3: "00".into(),
        integrity_ok: true,
        inner: None,
        label,
    };
    write_manifest(dir, &name, &manifest);
    name
}

/// The worked example of plan 105 Section 3: shop A's copies of 01-10 to 30-11 (61 days) are in
/// the bucket when the new shop B is given its details on 01-12. B copies every day for 62 days.
/// Every copy of A is still there, and B keeps its own 30 newest days, the newest of each month
/// and of each year.
#[test]
fn a_new_shop_never_deletes_the_old_shops_copies() {
    let b = shop();
    let a_days = days_from(day(2026, 10, 1), 61);
    assert_eq!(a_days.last(), Some(&day(2026, 11, 30)));
    let of_a: BTreeSet<String> = a_days
        .iter()
        .map(|d| plant(&b.dir(), *d, Some(planted_label(*d, "shop-a"))))
        .collect();

    // Saving the details on 01-12, before B has made any copy.
    b.set_clock(at(day(2026, 12, 1), 6));
    let warning = b.check().unwrap();
    assert_eq!(
        warning,
        BackupCloudCheck {
            other_shop_days: 61,
            other_shop_newest_day: Some("2026-11-30".into()),
            other_shop_newest_at: Some("2026-11-30T11:00:00.000Z".into()),
            other_shop_newest_name: Some(planted_name(day(2026, 11, 30), 11)),
            unlabelled_copies: 0,
        }
    );

    let b_days = days_from(day(2026, 12, 1), 62);
    for (n, d) in b_days.iter().enumerate() {
        b.set_clock(at(*d, 10));
        b.receive(&d.format("%d-%m-%Y").to_string(), &(100 + n).to_string());
        b.back_up();
    }

    let names = b.names();
    let lost: Vec<&String> = of_a.iter().filter(|n| !names.contains(*n)).collect();
    assert!(lost.is_empty(), "copies of shop A were deleted: {lost:?}");
    for name in &of_a {
        assert!(
            b.dir().join(name.replace(".mbk", ".json")).exists(),
            "{name}"
        );
    }
    let own: Vec<&String> = names.iter().filter(|n| !of_a.contains(*n)).collect();
    let kept: BTreeSet<String> = own.iter().map(|n| day_of(n)).collect();
    // 02-01 to 31-01 are the 30 newest days; 31-12 is December's and 2026's newest.
    let expected: BTreeSet<String> = days_from(day(2027, 1, 2), 30)
        .into_iter()
        .chain([day(2026, 12, 31)])
        .map(|d| d.format("%Y%m%d").to_string())
        .collect();
    assert_eq!(kept, expected);
    assert_eq!(own.len(), 31, "one copy a day: {own:?}");
    let ours = b.label(own[0]).install_id;
    assert!(own.iter().all(|n| b.label(n).install_id == ours));
    assert_ne!(ours, "shop-a");
    // B's own copies are never counted as another shop's.
    assert_eq!(b.check().unwrap().other_shop_days, 61);
}

/// A copy that does not say whose it is stays: no `.json`, a broken one, one from before the
/// labels, one that names no shop, and one whose label cannot be read now. Another shop's stays
/// too. This shop's own old days still go.
#[test]
fn the_clean_up_never_deletes_a_copy_that_does_not_say_it_is_ours() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let ours = s.label(s.names().first().unwrap()).install_id;
    let own_days = days_from(day(2026, 8, 1), 45);
    let own: Vec<String> = own_days
        .iter()
        .map(|d| plant(&s.dir(), *d, Some(planted_label(*d, &ours))))
        .collect();
    let old = |n: u64| day(2026, 6, 1).checked_add_days(Days::new(n)).unwrap();
    let no_side = plant(&s.dir(), old(0), None);
    fs::remove_file(s.dir().join(no_side.replace(".mbk", ".json"))).unwrap();
    let broken_side = plant(&s.dir(), old(1), None);
    fs::write(
        s.dir().join(broken_side.replace(".mbk", ".json")),
        b"{not json",
    )
    .unwrap();
    let before_labels = plant(&s.dir(), old(2), None);
    let no_shop = plant(&s.dir(), old(3), Some(planted_label(old(3), "")));
    let unreadable = plant(&s.dir(), old(4), Some(planted_label(old(4), &ours)));
    let other_shop = plant(&s.dir(), old(5), Some(planted_label(old(5), "shop-a")));
    // Of today, planted before today's copy: one from before the labels, and an upload without
    // its `.json` that this computer never sent.
    let today = day(2026, 10, 11);
    let legacy_today = plant_at(&s.dir(), today, 3, None);
    let orphan_today = plant_at(&s.dir(), today, 4, None);
    fs::remove_file(s.dir().join(orphan_today.replace(".mbk", ".json"))).unwrap();
    // May: a branch this computer's books do not hold stays (plan 105 4.5), and so does the
    // whole of a day with one such copy. A day whose copies the books hold goes. 20-05 is
    // May's newest and is kept as the month.
    let may = |d: u32| day(2026, 5, d);
    let branch = plant(&s.dir(), may(5), Some(branch_label(may(5), &ours)));
    let pair_held = plant_at(&s.dir(), may(8), 9, Some(planted_label(may(8), &ours)));
    let pair_branch = plant_at(&s.dir(), may(8), 11, Some(branch_label(may(8), &ours)));
    let held_goes = plant(&s.dir(), may(7), Some(planted_label(may(7), &ours)));
    let may_keeper = plant(&s.dir(), may(20), Some(planted_label(may(20), &ours)));
    *held(&s.cloud.deaf) = Some(unreadable.replace(".mbk", ".json"));

    s.set_clock(at(day(2026, 10, 11), 6));
    s.receive("11-10-2026", "200");
    s.back_up();

    let names = s.names();
    for kept in [
        &no_side,
        &broken_side,
        &before_labels,
        &no_shop,
        &unreadable,
        &other_shop,
        &legacy_today,
        &orphan_today,
        &branch,
        &pair_held,
        &pair_branch,
        &may_keeper,
    ] {
        assert!(names.contains(kept), "{kept} was deleted: {names:?}");
    }
    // Our own: 11-10, 10-10 and the 28 newest planted days (18-08 to 14-09, which hold
    // August's and September's newest). The 17 days before them go.
    let gone: Vec<&String> = own.iter().filter(|n| !names.contains(*n)).collect();
    assert_eq!(gone, own.iter().take(17).collect::<Vec<_>>(), "{names:?}");

    assert!(!names.contains(&held_goes), "{names:?}");

    // The check counts the six that say no shop; the one that cannot be read now fails it
    // rather than look like nothing.
    let error = s.check().unwrap_err();
    assert_eq!(error.code, BackupCode::ErrBackupCloudFailed);
    *held(&s.cloud.deaf) = None;
    let found = s.check().unwrap();
    assert_eq!(found.unlabelled_copies, 6);
    assert_eq!(found.other_shop_days, 1);
    assert_eq!(found.other_shop_newest_day.as_deref(), Some("2026-06-06"));
}

/// Plan 105 Section 4.1, the first screen: a new computer that restores shop A goes on as shop
/// A. Its copies are A's, nothing is "another shop", and A's old days follow the normal rule.
/// The computer keeps an id of its own.
#[test]
fn a_restore_on_a_new_computer_goes_on_as_the_same_shop() {
    use new_computer::{new_computer, old_computer};
    let old = old_computer();
    old.rig
        .w
        .env
        .clock
        .set(Utc.with_ymd_and_hms(2026, 11, 9, 8, 0, 0).unwrap());
    let mut input = rupees_input(old.rig.w.arshad, "100");
    input.date = "09-11-2026".into();
    vouchers::save_receipt(&old.rig.w.env.ctx, &old.rig.w.owner, &input).unwrap();
    let copy = old.back_up();
    let read = |name: &str| -> Manifest {
        let dir = tempfile::tempdir().unwrap();
        let side = dir.path().join("side.json");
        old.cloud
            .get_file(&format!("backups/{}", name.replace(".mbk", ".json")), &side)
            .unwrap();
        serde_json::from_slice(&fs::read(side).unwrap()).unwrap()
    };
    let original = read(&copy).label.unwrap();

    // 40 older days of shop A, made by the old computer.
    let scratch = tempfile::tempdir().unwrap();
    let older: Vec<String> = days_from(day(2026, 9, 1), 40)
        .into_iter()
        .map(|d| {
            let mut label = planted_label(d, &original.install_id);
            label.computer_id = original.computer_id.clone();
            let name = plant(scratch.path(), d, Some(label));
            for file in [name.clone(), name.replace(".mbk", ".json")] {
                old.cloud
                    .put_file(
                        &format!("backups/{file}"),
                        &scratch.path().join(&file),
                        &mandi_backup::io::NoHook,
                    )
                    .unwrap();
            }
            name
        })
        .collect();

    let new = new_computer(old.cloud.clone());
    new.service
        .first_run_restore(
            &FirstRunRestoreInput {
                source: RestoreSource::Cloud(old.account()),
                copy: copy.clone(),
                key: old.printed_key.clone(),
            },
            &|_| {},
        )
        .unwrap();
    auth::login(&new.ctx, "owner", &Secret::new(common::OWNER_PASSWORD)).unwrap();
    let actor = auth::require(&new.ctx).unwrap();
    let check = BackupCloudCheckInput {
        cloud_endpoint: old.account().endpoint,
        cloud_bucket: old.account().bucket,
        ..check_input()
    };
    assert_eq!(new.service.cloud_check(&check).unwrap().other_shop_days, 0);

    let mut input = rupees_input(old.rig.w.arshad, "40");
    input.date = "09-11-2026".into();
    vouchers::save_receipt(&new.ctx, &actor, &input).unwrap();
    new.service.run_on_exit().unwrap();

    let listed: BTreeSet<String> = old
        .cloud
        .list("backups/")
        .unwrap()
        .into_iter()
        .filter_map(|o| o.key.strip_prefix("backups/").map(str::to_owned))
        .filter(|n| n.ends_with(".mbk"))
        .collect();
    let made = listed
        .iter()
        .find(|n| day_of(n) == "20261109")
        .expect("today's copy");
    assert_ne!(
        *made, copy,
        "the new computer's copy replaced the restored one"
    );
    let label = read(made).label.unwrap();
    assert_eq!(label.install_id, original.install_id, "the same shop");
    assert_ne!(label.computer_id, original.computer_id, "another computer");
    assert!(!label.computer_id.is_empty());
    // 30 newest days: 09-11 and 12-09 to 10-10. The older days of A go by the normal rule.
    let gone: Vec<&String> = older.iter().filter(|n| !listed.contains(*n)).collect();
    assert_eq!(
        gone,
        older.iter().take(11).collect::<Vec<_>>(),
        "{listed:?}"
    );
}

/// Plan 105 Sections 4.1 and 4.7, the backup screen: restoring another shop's copy makes this
/// computer that shop. A plain local copy leaves the shop as it is.
#[test]
fn a_restore_on_the_backup_screen_takes_the_shop_of_the_copy() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let first = s.names().first().unwrap().clone();
    let before = s.label(&first);
    let of_a = as_shop(&s, &first, "shop-a");

    s.restore(BackupKind::Cloud, &of_a);
    assert_eq!(s.check().unwrap().other_shop_days, 0, "A is now ours");
    s.set_clock(at(day(2026, 10, 11), 6));
    s.receive("11-10-2026", "200");
    s.back_up();
    let second = s.names().last().unwrap().clone();
    let after = s.label(&second);
    assert_eq!(after.install_id, "shop-a");
    assert_eq!(after.computer_id, before.computer_id, "the same computer");
    assert_eq!(s.shop_in_books().as_deref(), Some("shop-a"));

    let report = s
        .service
        .run(Scope {
            local: true,
            usb: false,
            cloud: false,
        })
        .unwrap();
    assert!(report.results.iter().all(|r| r.ok), "{report:?}");
    let local = s.newest_row(BackupKind::Local);
    s.restore(BackupKind::Local, &local);
    s.set_clock(at(day(2026, 10, 12), 6));
    s.receive("12-10-2026", "300");
    s.back_up();
    let third = s.names().last().unwrap().clone();
    assert_eq!(s.label(&third).install_id, "shop-a");
}

/// Makes the cloud copy `bundle` a true copy of the shop `shop`: locked in and beside it.
fn as_shop(s: &Shop, bundle: &str, shop: &str) -> String {
    let mut label = s.label(bundle);
    label.install_id = shop.to_owned();
    reseal(
        &s.dir(),
        bundle,
        &s.printed_key,
        &s.printed_key,
        Some(label.clone()),
        Some(Some(label)),
    );
    bundle.to_owned()
}

/// A copy that waited since before the books became another shop's cleans nothing when it goes
/// up.
#[test]
fn a_waiting_copy_of_the_shop_before_a_restore_cleans_nothing() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let first = s.names().first().unwrap().clone();
    as_shop(&s, &first, "shop-a");

    // Offline for one copy: it waits, labelled with the shop of that moment.
    s.set_clock(at(day(2026, 10, 11), 6));
    s.receive("11-10-2026", "200");
    s.rig.fault.arm(BackupKind::Cloud, 0);
    let report = s.service.run(CLOUD_ONLY).unwrap();
    assert!(report.results.iter().any(|r| r.queued), "{report:?}");
    s.rig.fault.disarm();

    s.restore(BackupKind::Cloud, &first);
    let of_a: Vec<String> = days_from(day(2026, 8, 1), 40)
        .into_iter()
        .map(|d| plant(&s.dir(), d, Some(planted_label(d, "shop-a"))))
        .collect();
    s.service.retry_now().unwrap();
    let names = s.names();
    assert!(names.iter().any(|n| day_of(n) == "20261011"), "{names:?}");
    assert!(of_a.iter().all(|n| names.contains(n)), "{names:?}");
    assert!(names.contains(&first));
}

/// The cloud errors of the check, each on the field to fix, and nothing is written.
#[test]
fn the_check_names_the_field_to_fix_and_writes_nothing() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let settings = s.service.settings_view().unwrap();
    let state = fs::read(s.rig.backups.join("backup_state.json")).unwrap();
    let names = s.names();

    assert_eq!(s.check().unwrap().other_shop_days, 0);

    let fields = |error: BackupError| -> Vec<String> {
        error.all().into_iter().filter_map(|e| e.field).collect()
    };
    for (cloud_error, expected, reason) in [
        (
            CloudError::Offline("no route".into()),
            vec!["cloud_endpoint"],
            "offline",
        ),
        (
            CloudError::Refused("AccessDenied AKIATEST".into()),
            vec!["cloud_access_key_id", "cloud_secret_access_key"],
            "refused",
        ),
        (CloudError::NotFound, vec!["cloud_bucket"], "not_found"),
    ] {
        *held(&s.cloud.list_error) = Some(cloud_error);
        let error = s.check().unwrap_err();
        assert_eq!(error.code, BackupCode::ErrBackupCloudFailed);
        let shown = format!("{error:?}");
        assert!(shown.contains(reason), "{shown}");
        assert!(!shown.contains("AKIATEST"), "{shown}");
        assert_eq!(fields(error), expected);
    }
    *held(&s.cloud.list_error) = None;

    let mut input = check_input();
    input.cloud_endpoint = "http://example.invalid".into();
    input.cloud_bucket = String::new();
    let error = s.service.cloud_check(&input).unwrap_err();
    let found = fields(error);
    assert!(found.contains(&"cloud_endpoint".to_owned()), "{found:?}");
    assert!(found.contains(&"cloud_bucket".to_owned()), "{found:?}");

    // A typed key is used as it is; with none saved and none typed it is asked for.
    use mandi_backup::secrets::{SecretName, SecretStore};
    s.secrets.delete(SecretName::CloudAccessKeyId).unwrap();
    s.secrets.delete(SecretName::CloudSecretAccessKey).unwrap();
    let error = s.check().unwrap_err();
    assert_eq!(error.code, BackupCode::ErrRequired);
    assert_eq!(
        fields(error),
        ["cloud_access_key_id", "cloud_secret_access_key"]
    );
    let mut typed = check_input();
    typed.cloud_access_key_id = Some("AKIANEW".into());
    typed.cloud_secret_access_key = Some("new-secret".into());
    assert_eq!(s.service.cloud_check(&typed).unwrap().other_shop_days, 0);
    assert!(
        s.secrets
            .get(SecretName::CloudAccessKeyId)
            .unwrap()
            .is_none()
    );

    assert_eq!(
        s.service.settings_view().unwrap().settings,
        settings.settings
    );
    assert_eq!(
        fs::read(s.rig.backups.join("backup_state.json")).unwrap(),
        state
    );
    assert_eq!(s.names(), names);
}

/// Plan 105 Section 4.7: a `.json` that says something else than the copy holds inside is
/// refused, on the backup screen and on the first screen, and nothing changes.
#[test]
fn a_label_beside_a_copy_that_disagrees_is_refused() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    s.set_clock(at(day(2026, 10, 10), 10));
    s.receive("10-10-2026", "250");
    s.back_up();
    let copy = s.names().first().unwrap().clone();
    let good = manifest_in(&s.dir(), &copy);
    let state = fs::read(s.rig.backups.join("backup_state.json")).unwrap();
    let shop_before = s.shop_in_books();
    let books_before = receipts(&raw(&s.rig));

    let mut other_shop = good.clone();
    other_shop.label.as_mut().unwrap().install_id = "shop-a".into();
    let mut stripped = good.clone();
    stripped.label = None;
    for tampered in [other_shop, stripped] {
        write_manifest(&s.dir(), &copy, &tampered);
        let backup = BackupRef {
            kind: BackupKind::Cloud,
            name: copy.clone(),
        };
        let preview = s
            .service
            .restore_preview(&RestorePreviewInput {
                backup: backup.clone(),
                key: None,
            })
            .unwrap_err();
        assert_eq!(preview.code, BackupCode::ErrBackupLabelMismatch);
        let restore = s
            .service
            .restore(
                Some(s.rig.w.owner.user_id),
                &RestoreInput {
                    backup,
                    key: None,
                    confirmed: true,
                },
            )
            .unwrap_err();
        assert_eq!(restore.code, BackupCode::ErrBackupLabelMismatch);
        assert_eq!(receipts(&raw(&s.rig)), books_before);
        assert_eq!(s.shop_in_books(), shop_before);
        assert_eq!(
            fs::read(s.rig.backups.join("backup_state.json")).unwrap(),
            state,
            "nothing is remembered"
        );
    }

    // The first screen, with the copy picked from a folder.
    let folder = tempfile::tempdir().unwrap();
    for file in [copy.clone(), copy.replace(".mbk", ".json")] {
        fs::copy(s.dir().join(&file), folder.path().join(&file)).unwrap();
    }
    let mut tampered = good.clone();
    tampered.label.as_mut().unwrap().install_id = "shop-a".into();
    write_manifest(folder.path(), &copy, &tampered);
    let new = new_computer::new_computer(Arc::new(s.cloud.inner.clone()));
    let before = new.fingerprint();
    let error = new
        .service
        .first_run_restore(
            &FirstRunRestoreInput {
                source: RestoreSource::File(folder.path().join(&copy).display().to_string()),
                copy: copy.clone(),
                key: s.printed_key.clone(),
            },
            &|_| {},
        )
        .unwrap_err();
    assert_eq!(error.code, BackupCode::ErrBackupLabelMismatch);
    assert!(new.is_fresh());
    assert_eq!(new.fingerprint(), before);
}

/// Restores the file `bundle` in `folder` on a new computer, makes one entry and copies it to
/// its own cloud. Returns the label of that copy.
fn restored_file_goes_on_as(folder: &Path, bundle: &str, key: &str) -> CopyLabel {
    use new_computer::{new_computer, old_computer};
    let account = old_computer();
    let cloud_dir = tempfile::tempdir().unwrap();
    let cloud = LocalFolderCloud::new(cloud_dir.path().to_path_buf());
    let new = new_computer(Arc::new(cloud.clone()));
    new.service
        .first_run_restore(
            &FirstRunRestoreInput {
                source: RestoreSource::File(folder.join(bundle).display().to_string()),
                copy: bundle.to_owned(),
                key: key.to_owned(),
            },
            &|_| {},
        )
        .unwrap();
    auth::login(&new.ctx, "owner", &Secret::new(common::OWNER_PASSWORD)).unwrap();
    let actor = auth::require(&new.ctx).unwrap();
    let mut input = rupees_input(account.rig.w.arshad, "40");
    input.date = "09-11-2026".into();
    vouchers::save_receipt(&new.ctx, &actor, &input).unwrap();
    let report = new.service.run(CLOUD_ONLY).unwrap();
    assert!(report.results.iter().all(|r| r.ok), "{report:?}");
    let dir = cloud_dir.path().join("backups");
    let made = names_in(&dir).last().unwrap().clone();
    manifest_in(&dir, &made).label.unwrap()
}

/// Plan 105 Section 4.7: one `.mbk` file from a USB, with no `.json`, keeps the shop's id from
/// inside. A copy made before the id was locked in takes the `.json` id, or a new one when no
/// `.json` names one.
#[test]
fn a_picked_file_keeps_the_shop_and_an_older_copy_falls_back() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let copy = s.names().first().unwrap().clone();
    let original = s.label(&copy);

    let folder = tempfile::tempdir().unwrap();
    fs::copy(s.dir().join(&copy), folder.path().join(&copy)).unwrap();
    let label = restored_file_goes_on_as(folder.path(), &copy, &s.printed_key);
    assert_eq!(label.install_id, original.install_id, "from inside");
    assert_ne!(label.computer_id, original.computer_id);

    // An older copy: nothing inside, an id in the `.json`.
    let side = copy.replace(".mbk", ".json");
    fs::copy(s.dir().join(&side), folder.path().join(&side)).unwrap();
    let mut beside = original.clone();
    beside.install_id = "json-shop".into();
    reseal(
        folder.path(),
        &copy,
        &s.printed_key,
        &s.printed_key,
        None,
        Some(Some(beside)),
    );
    let label = restored_file_goes_on_as(folder.path(), &copy, &s.printed_key);
    assert_eq!(label.install_id, "json-shop", "from the .json");

    // An older copy with no `.json`: a new shop, so nothing in a cloud is taken for its own.
    fs::remove_file(folder.path().join(&side)).unwrap();
    let label = restored_file_goes_on_as(folder.path(), &copy, &s.printed_key);
    assert_ne!(label.install_id, "json-shop");
    assert_ne!(label.install_id, original.install_id);
    assert!(!label.install_id.is_empty());
}

/// Plan 105 Section 4.5: a bundle with no `.json` goes only when this computer uploaded that
/// exact name.
#[test]
fn a_bundle_without_its_json_goes_only_when_this_computer_sent_it() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let first = s.names().first().unwrap().clone();
    fs::remove_file(s.dir().join(first.replace(".mbk", ".json"))).unwrap();
    // Someone else's, of the same day and earlier.
    let stranger = plant_at(&s.dir(), day(2026, 10, 10), 3, None);
    fs::remove_file(s.dir().join(stranger.replace(".mbk", ".json"))).unwrap();

    s.set_clock(at(day(2026, 10, 10), 10));
    s.receive("10-10-2026", "250");
    s.back_up();

    let names = s.names();
    assert!(!names.contains(&first), "our own orphan goes: {names:?}");
    assert!(names.contains(&stranger), "{names:?}");
    assert_eq!(names.len(), 2, "{names:?}");
}

/// Plan 105 Sections 4.9: the shop id is kept in the books, so a lost state file does not make
/// a new shop: the day still has one copy.
#[test]
fn a_lost_state_file_keeps_the_same_shop() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let first = s.names().first().unwrap().clone();
    let shop_id = s.label(&first).install_id;
    assert_eq!(s.shop_in_books(), Some(shop_id.clone()));

    fs::remove_file(s.rig.backups.join("backup_state.json")).unwrap();
    let app = service_on(&s.rig, &s.cloud, &s.secrets, Arc::new(PendingPack));
    s.set_clock(at(day(2026, 10, 10), 10));
    s.receive("10-10-2026", "250");
    let report = app.run(CLOUD_ONLY).unwrap();
    assert!(report.results.iter().all(|r| r.ok), "{report:?}");
    let names = s.names();
    assert_eq!(names.len(), 1, "{names:?}");
    assert_eq!(s.label(names.first().unwrap()).install_id, shop_id);
}

/// Plan 105 Section 4.10: each cloud row says whose it is; local rows are this shop's. The test
/// restore reads this shop's own copy, even when another shop's is listed first.
#[test]
fn the_list_says_whose_each_copy_is_and_the_test_restore_takes_ours() {
    let s = shop();
    s.receive("10-10-2026", "100");
    let report = s.service.run(Scope::ALL).unwrap();
    assert!(report.results.iter().all(|r| r.ok), "{report:?}");
    let ours = s.names().first().unwrap().clone();
    let mut newer = planted_label(day(2026, 10, 1), "shop-a");
    newer.data_at = Some("2027-01-01T00:00:00.000Z".into());
    let other = plant(&s.dir(), day(2026, 10, 1), Some(newer));
    let old = plant(&s.dir(), day(2026, 10, 2), None);

    let rows = s.rows(None);
    let shop_of = |name: &str| rows.iter().find(|r| r.name == name).unwrap().shop;
    assert_eq!(shop_of(&ours), RowShop::This);
    assert_eq!(shop_of(&other), RowShop::Other);
    assert_eq!(shop_of(&old), RowShop::Unknown);
    assert!(
        rows.iter()
            .filter(|r| r.kind == BackupKind::Local)
            .all(|r| r.shop == RowShop::This)
    );
    let cloud: Vec<&str> = rows
        .iter()
        .filter(|r| r.kind == BackupKind::Cloud)
        .map(|r| r.name.as_str())
        .collect();
    assert_eq!(cloud[0], other, "listed first by its newer change");
    // By default only this shop's copies are listed, and the rest are counted.
    let page = s
        .service
        .list(&BackupListInput {
            show_other_shops: false,
            kind: Some(BackupKind::Cloud),
            offset: 0,
            limit: 100,
        })
        .unwrap();
    assert_eq!(
        page.rows
            .iter()
            .map(|r| r.name.as_str())
            .collect::<Vec<_>>(),
        [ours.as_str()]
    );
    assert_eq!((page.total_count, page.hidden_other_count), (1, 2));
    let tested = s
        .service
        .test_restore(&TestRestoreInput {
            backup: None,
            key: None,
        })
        .unwrap();
    assert_eq!(tested.backup.name, ours);
    assert!(tested.ok, "{tested:?}");
}

/// A copy locked with another key: this computer's own key does not open it (field `key`), a
/// key with one letter wrong does not, and the right printed key does.
#[test]
fn another_shops_copy_asks_for_its_own_printed_key() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let copy = s.names().first().unwrap().clone();
    let theirs = BackupKey::generate().unwrap().display();
    let label = s.label(&copy);
    reseal(
        &s.dir(),
        &copy,
        &s.printed_key,
        &theirs,
        Some(label.clone()),
        Some(Some(label)),
    );
    let preview = |key: Option<String>| {
        s.service.restore_preview(&RestorePreviewInput {
            backup: BackupRef {
                kind: BackupKind::Cloud,
                name: copy.clone(),
            },
            key,
        })
    };
    let mut one_off: Vec<char> = theirs.chars().collect();
    let last = one_off.len() - 1;
    one_off[last] = if one_off[last] == 'A' { 'B' } else { 'A' };
    for wrong in [
        None,
        Some(s.printed_key.clone()),
        Some(one_off.into_iter().collect()),
    ] {
        let error = preview(wrong).unwrap_err();
        assert_eq!(error.code, BackupCode::ErrBackupKeyWrong);
        assert_eq!(error.field.as_deref(), Some("key"));
    }
    preview(Some(theirs.to_lowercase().replace('-', " "))).unwrap();
}

/// A pack of one small file.
struct OneFilePack;

impl PackSource for OneFilePack {
    fn build(&self, day: &str, _: &Path, out_dir: &Path) -> Result<Vec<PackFile>, BackupError> {
        let name = format!("journal-{day}.pdf");
        let path = out_dir.join(&name);
        fs::write(&path, b"pack").unwrap();
        Ok(vec![PackFile {
            part: PackPart::JournalPdf,
            name,
            path,
        }])
    }

    fn pending(&self) -> bool {
        false
    }
}

/// Plan 105 Section 4.5: each shop's readable packs have their own folder.
#[test]
fn the_readable_pack_goes_into_the_shops_own_folder() {
    let s = shop();
    let app = service_on(&s.rig, &s.cloud, &s.secrets, Arc::new(OneFilePack));
    s.receive("10-10-2026", "100");
    let report = app.run(CLOUD_ONLY).unwrap();
    assert!(report.results.iter().all(|r| r.ok), "{report:?}");
    let shop_id = s.shop_in_books().unwrap();
    let folder = format!("pack/{shop_id}/2026-10-10/");
    let keys: Vec<String> = s
        .cloud
        .inner
        .list(&folder)
        .unwrap()
        .into_iter()
        .map(|o| o.key)
        .collect();
    assert_eq!(keys, [format!("{folder}journal-2026-10-10.pdf.age")]);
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
