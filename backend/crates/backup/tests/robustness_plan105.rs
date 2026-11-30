//! Robustness: plan 105 (another shop's copies in one cloud bucket), the lean T4 set Umar asked
//! for. Two real shops share one cloud folder; restores go through the real first-run and
//! backup-screen paths; wrong keys, wrong cloud details and a tampered `.json` must change
//! nothing. No network, no real Keychain.
//!
//! Run: `cargo test -p mandi-backup --test robustness_plan105`.
#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
mod harness;
mod new_computer;
mod robustness_plan104_support;
#[allow(dead_code)]
#[path = "../../services/tests/bikri_preview/support.rs"]
mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

use chrono::{Datelike, NaiveDate};
use harness::fingerprint;
use mandi_backup::api::{
    BackupCloudCheckInput, BackupListInput, BackupRef, BackupSettingsInput, CloudAccountInput,
    FirstRunRestoreInput, RestoreInput, RestoreSource, RowShop,
};
use mandi_backup::cloud::{
    CloudAccount, CloudError, CloudFactory, CloudObject, CloudStore, LocalFolderCloud,
};
use mandi_backup::daily_pack::{PackFile, PackPart, PackSource};
use mandi_backup::error::{BackupCode, BackupError};
use mandi_backup::io::IoHook;
use mandi_backup::key::BackupKey;
use mandi_backup::model::{BackupKind, Manifest};
use mandi_backup::run::Scope;
use mandi_backup::secrets::{SecretName, SecretStore};
use mandi_backup::service::{BackupConfig, BackupParts, BackupService};
use mandi_backup::settings::BackupSettings;
use mandi_services::{Secret, auth, vouchers};
use robustness_plan104_support::*;

// ------------------------------------------------------------------------------------------------
// Helpers
// ------------------------------------------------------------------------------------------------

/// A second, separate shop whose cloud is `a`'s bucket. Its books differ from the first entry on.
fn second_shop(a: &Shop) -> Shop {
    let b = shop();
    *lock(&b.cloud.other) = Some(Arc::new(a.rig.cloud.clone()));
    // Real shops never copy in the same millisecond; two test clocks start at the same one.
    b.set_clock(oct(10, 9, 7));
    b.receive("10-10-2026", "777");
    b
}

/// The bytes of every cloud file whose name is in `names` (bundle and `.json`).
fn bytes_of(dir: &Path, names: &[String]) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    for name in names {
        for file in [name.clone(), name.replace(".mbk", ".json")] {
            if let Ok(bytes) = fs::read(dir.join(&file)) {
                out.insert(file, bytes);
            }
        }
    }
    out
}

/// A labelled copy of `day` planted in `dir`, made at `hour`:00 UTC, with the template's shop,
/// computer and high water (real rows of that shop's books).
fn plant(dir: &Path, template: &Manifest, day: NaiveDate, hour: u32) -> String {
    let name = format!(
        "mandi-{}T{hour:02}0000000Z_{}.mbk",
        day.format("%Y%m%d"),
        day.format("%Y%m%d")
    );
    fs::write(dir.join(&name), b"planted").unwrap();
    let mut m = template.clone();
    m.file = name.clone();
    m.created_at = format!("{}T{hour:02}:00:00.000Z", day.format("%Y-%m-%d"));
    if let Some(label) = m.label.as_mut() {
        label.shop_day = day.format("%Y-%m-%d").to_string();
        label.latest_change_day = Some(label.shop_day.clone());
    }
    fs::write(
        dir.join(name.replace(".mbk", ".json")),
        serde_json::to_vec(&m).unwrap(),
    )
    .unwrap();
    name
}

fn days_back(from: NaiveDate, range: std::ops::RangeInclusive<i64>) -> Vec<NaiveDate> {
    range.map(|n| from - chrono::Duration::days(n)).collect()
}

/// NFR-BAK-8: 30 newest days, newest day of the 12 newest months, newest day of every year.
fn expected_keep(days: &BTreeSet<NaiveDate>) -> BTreeSet<NaiveDate> {
    let newest: Vec<NaiveDate> = days.iter().rev().copied().collect();
    let mut keep: BTreeSet<NaiveDate> = newest.iter().take(30).copied().collect();
    let (mut months, mut years) = (Vec::new(), BTreeSet::new());
    for day in newest {
        if !months.contains(&(day.year(), day.month())) && months.len() < 12 {
            months.push((day.year(), day.month()));
            keep.insert(day);
        }
        if years.insert(day.year()) {
            keep.insert(day);
        }
    }
    keep
}

fn name_days(names: &[String]) -> BTreeSet<NaiveDate> {
    names
        .iter()
        .map(|n| NaiveDate::parse_from_str(&day_of(n), "%Y%m%d").unwrap())
        .collect()
}

fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn account() -> CloudAccountInput {
    CloudAccountInput {
        endpoint: "https://new.example.invalid".into(),
        bucket: "new-bucket".into(),
        region: "auto".into(),
        prefix: "mandi".into(),
        key_id: "AKIANEWKEYID".into(),
        secret: "new-secret-value-2".into(),
    }
}

fn first_run(name: &str, key: &str) -> FirstRunRestoreInput {
    FirstRunRestoreInput {
        source: RestoreSource::Cloud(account()),
        copy: name.to_owned(),
        key: key.to_owned(),
    }
}

/// The right key as typed from paper: lower case, spaces instead of dashes, extra spaces.
fn typed_loosely(printed: &str) -> String {
    format!("  {}  ", printed.to_lowercase().replace('-', "  "))
}

/// Keys that must never open a copy of the shop whose printed key is `right`.
fn wrong_keys(right: &str, other_shops: &str) -> Vec<(&'static str, String)> {
    let symbols: Vec<char> = right.chars().filter(|c| *c != '-').collect();
    // One letter changed to another symbol the key can hold, kept readable by the parser.
    let swap = other_shops
        .chars()
        .find(|c| *c != '-' && *c != symbols[5])
        .unwrap();
    let mut changed = symbols.clone();
    changed[5] = swap;
    let mut missing = symbols.clone();
    missing.remove(5);
    let mut added = symbols.clone();
    added.insert(5, swap);
    let text = |v: Vec<char>| v.into_iter().collect::<String>();
    vec![
        ("another shop's key", other_shops.to_owned()),
        ("one letter changed", text(changed)),
        ("one letter missing", text(missing)),
        ("one letter added", text(added)),
        ("empty", String::new()),
        ("only spaces", "    ".to_owned()),
        (
            "one letter changed, typed loosely",
            typed_loosely(&text({
                let mut c = symbols.clone();
                c[0] = other_shops
                    .chars()
                    .find(|x| *x != '-' && *x != symbols[0])
                    .unwrap();
                c
            })),
        ),
    ]
}

// ------------------------------------------------------------------------------------------------
// 1 + 3. Two shops in one bucket over 60+ days; unlabelled copies are never deleted
// ------------------------------------------------------------------------------------------------

/// Plan 105 Section 3: A's 65 days stay, byte for byte, while B follows 30 days, 12 months and
/// 1 a year on its own copies only. Also kept: A's same-day copy, A's same-day bundle whose
/// `.json` is not up yet, an old copy with no label, and one with an unreadable label.
#[test]
fn two_shops_in_one_bucket_keep_every_copy_of_the_other_shop() {
    let a = shop();
    a.receive("10-10-2026", "100");
    a.back_up();
    let dir = a.cloud_dir();
    let a_template = a.label(&a.cloud_names()[0]);
    let today = ymd(2026, 10, 10);
    for day in days_back(today, 1..=65) {
        plant(&dir, &a_template, day, 11);
    }
    // A's bundle of today whose label is still on its way (or failed), made before B's copy.
    let a_no_json = "mandi-20261010T080000000Z_20261010.mbk".to_owned();
    fs::write(dir.join(&a_no_json), b"A, label not up yet").unwrap();
    // A copy from before plan 104 (a .json with no label), and one whose label cannot be read.
    let old_day = ymd(2026, 7, 1);
    let unlabelled = plant(&dir, &a_template, old_day, 7).replace("_20260701", "");
    fs::rename(
        dir.join("mandi-20260701T070000000Z_20260701.mbk"),
        dir.join(&unlabelled),
    )
    .unwrap();
    let mut no_label = a_template.clone();
    no_label.label = None;
    no_label.file = unlabelled.clone();
    fs::write(
        dir.join(unlabelled.replace(".mbk", ".json")),
        serde_json::to_vec(&no_label).unwrap(),
    )
    .unwrap();
    fs::remove_file(dir.join("mandi-20260701T070000000Z_20260701.json")).unwrap();
    let garbled = "mandi-20261010T070000000Z_20261010.mbk".to_owned();
    fs::write(dir.join(&garbled), b"x").unwrap();
    fs::write(dir.join(garbled.replace(".mbk", ".json")), b"{ not a label").unwrap();

    let a_files: Vec<String> = bundle_names(&dir);
    let before = bytes_of(&dir, &a_files);

    // B: a new shop on the same bucket, with 45 days of its own history up to yesterday.
    let b = second_shop(&a);
    b.back_up();
    let b_first = bundle_names(&dir)
        .into_iter()
        .find(|n| !a_files.contains(n))
        .expect("B's first copy");
    let b_template = label_of(&dir, &b_first);
    assert_ne!(
        b_template.label.as_ref().unwrap().install_id,
        a_template.label.as_ref().unwrap().install_id,
        "two shops, two ids"
    );
    let mut b_days = BTreeSet::from([today]);
    for day in days_back(today, 1..=45) {
        plant(&dir, &b_template, day, 12);
        b_days.insert(day);
    }
    b.set_clock(oct(11, 6, 0));
    b.receive("11-10-2026", "888");
    b.back_up();
    b_days.insert(ymd(2026, 10, 11));

    let after = bytes_of(&dir, &a_files);
    let harmed: Vec<&String> = before
        .keys()
        .filter(|k| after.get(*k) != before.get(*k))
        .collect();
    assert!(
        harmed.is_empty(),
        "B deleted or changed A's files: {harmed:?}"
    );
    let ours: Vec<String> = bundle_names(&dir)
        .into_iter()
        .filter(|n| !a_files.contains(n))
        .collect();
    assert_eq!(name_days(&ours), expected_keep(&b_days), "B's retention");
    assert_eq!(ours.len(), expected_keep(&b_days).len(), "one a day for B");

    // 4.10: the backup screen marks them, and hides the others by default.
    let list = |all: bool| {
        b.service
            .list(&BackupListInput {
                kind: Some(BackupKind::Cloud),
                offset: 0,
                limit: 500,
                show_other_shops: all,
            })
            .unwrap()
    };
    let shown = list(false);
    assert!(
        shown
            .rows
            .iter()
            .all(|r| r.shop == RowShop::This && ours.contains(&r.name)),
        "{:?}",
        shown.rows
    );
    let mark: BTreeMap<String, RowShop> = list(true)
        .rows
        .into_iter()
        .map(|r| (r.name, r.shop))
        .collect();
    assert_eq!(mark.get(&unlabelled), Some(&RowShop::Unknown));
    assert!(
        a_files
            .iter()
            .filter_map(|n| mark.get(n).map(|m| (n, m)))
            .all(|(_, m)| *m != RowShop::This),
        "another shop's copy marked as this shop's: {mark:?}"
    );

    // 4.3: the check, asked from B, warns about A and counts the copies with no label.
    let found = b
        .service
        .cloud_check(&BackupCloudCheckInput {
            cloud_endpoint: "https://example.invalid".into(),
            cloud_bucket: "mandi-test".into(),
            cloud_region: "auto".into(),
            cloud_prefix: String::new(),
            cloud_access_key_id: None,
            cloud_secret_access_key: None,
        })
        .unwrap();
    assert_eq!(found.other_shop_newest_day.as_deref(), Some("2026-10-10"));
    assert!(found.other_shop_days >= 66, "{found:?}");
    assert!(found.unlabelled_copies >= 3, "{found:?}");
}

// ------------------------------------------------------------------------------------------------
// 2. A restore keeps the shop id, and the shop's own old copies are still pruned
// ------------------------------------------------------------------------------------------------

#[test]
fn a_restore_on_a_new_computer_keeps_the_shop_id_and_prunes_its_own_old_copies() {
    use new_computer::new_computer;
    let a = shop();
    a.receive("10-10-2026", "100");
    a.back_up();
    let dir = a.cloud_dir();
    let newest = a.cloud_names()[0].clone();
    let template = a.label(&newest);
    let shop_id = template.label.as_ref().unwrap().install_id.clone();
    let mut days = BTreeSet::from([ymd(2026, 10, 10)]);
    for day in days_back(ymd(2026, 10, 10), 1..=60) {
        plant(&dir, &template, day, 11);
        days.insert(day);
    }
    // A new computer (its clock: 09-11-2026) brings the shop back and goes on.
    let new = new_computer(a.cloud.clone());
    new.service
        .first_run_restore(&first_run(&newest, &typed_loosely(&a.printed_key)), &|_| {})
        .unwrap();
    auth::login(&new.ctx, "owner", &Secret::new(common::OWNER_PASSWORD)).unwrap();
    let actor = auth::require(&new.ctx).unwrap();
    let mut input = harness::rupees_input(a.rig.w.arshad, "40");
    input.date = "09-11-2026".into();
    vouchers::save_receipt(&new.ctx, &actor, &input).unwrap();
    new.service.run_on_exit().unwrap();
    days.insert(ymd(2026, 11, 9));

    let names = bundle_names(&dir);
    for name in &names {
        let m = label_of(&dir, name);
        assert_eq!(m.label.unwrap().install_id, shop_id, "{name}");
    }
    assert_eq!(
        name_days(&names),
        expected_keep(&days),
        "own old copies pruned"
    );
    let rows = new
        .service
        .list(&BackupListInput {
            kind: Some(BackupKind::Cloud),
            offset: 0,
            limit: 500,
            show_other_shops: false,
        })
        .unwrap();
    assert_eq!(
        rows.rows.len(),
        names.len(),
        "after the restore they are \"this\""
    );
    assert_eq!(rows.hidden_other_count, 0);
}

// ------------------------------------------------------------------------------------------------
// 4. The shop id survives a deleted backup_state.json
// ------------------------------------------------------------------------------------------------

#[test]
fn a_deleted_state_file_keeps_the_shop_and_its_next_copy_replaces_the_days_copy() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let first = s.cloud_names()[0].clone();
    let id = s.label(&first).label.unwrap().install_id;
    fs::remove_file(s.rig.backups.join("backup_state.json")).unwrap();
    let app = s.restarted();
    s.set_clock(oct(10, 11, 0));
    s.receive("10-10-2026", "250");
    app.run(Scope::ALL).unwrap();
    let good = s.good_copies();
    assert_eq!(s.cloud_names(), good);
    assert_eq!(good.len(), 1, "the day's copy is replaced: {good:?}");
    assert_ne!(good[0], first);
    assert_eq!(s.label(&good[0]).label.unwrap().install_id, id, "same shop");
    assert!(app.status().unwrap().cloud_conflict_days.is_empty());
    let found = app
        .cloud_check(&BackupCloudCheckInput {
            cloud_endpoint: "https://example.invalid".into(),
            cloud_bucket: "mandi-test".into(),
            cloud_region: "auto".into(),
            cloud_prefix: String::new(),
            cloud_access_key_id: None,
            cloud_secret_access_key: None,
        })
        .unwrap();
    assert_eq!(
        (found.other_shop_days, found.unlabelled_copies),
        (0, 0),
        "no warning about its own copies"
    );
}

// ------------------------------------------------------------------------------------------------
// 5. A wrong backup key never works, and changes nothing
// ------------------------------------------------------------------------------------------------

#[test]
fn a_wrong_backup_key_on_the_first_screen_changes_nothing() {
    use new_computer::new_computer;
    let a = shop();
    a.receive("10-10-2026", "100");
    a.back_up();
    let copy = a.cloud_names()[0].clone();
    let other = BackupKey::generate().unwrap().display();
    let new = new_computer(a.cloud.clone());
    let books = new.fingerprint();
    for (what, key) in wrong_keys(&a.printed_key, &other) {
        let error = new
            .service
            .first_run_restore(&first_run(&copy, &key), &|_| {})
            .expect_err(what);
        assert!(
            matches!(
                error.code,
                BackupCode::ErrBackupKeyWrong
                    | BackupCode::ErrBackupKeyFormat
                    | BackupCode::ErrBackupKeyRequired
                    | BackupCode::ErrRequired
            ),
            "{what}: {error:?}"
        );
        assert_eq!(new.fingerprint(), books, "{what}: the data changed");
        assert!(new.is_fresh(), "{what}");
        for name in [
            SecretName::BackupKey,
            SecretName::CloudAccessKeyId,
            SecretName::CloudSecretAccessKey,
        ] {
            assert_eq!(new.secrets.peek(name), None, "{what}: {name:?} was kept");
        }
        assert!(
            new.service.settings().unwrap() == BackupSettings::default(),
            "{what}: cloud settings kept"
        );
        let state = fs::read_to_string(new.root.path().join("backups/backup_state.json"))
            .unwrap_or_default();
        let theirs = a.label(&copy).label.unwrap().install_id;
        assert!(!state.contains(&theirs), "{what}: the shop id was taken");
    }
    // The right key, typed loosely from paper, still works.
    new.service
        .first_run_restore(&first_run(&copy, &typed_loosely(&a.printed_key)), &|_| {})
        .unwrap();
}

/// The backup screen of shop B ("bring back that data" of shop A): every wrong key is refused
/// and nothing changes; then A's right key works.
#[test]
fn a_wrong_backup_key_on_the_backup_screen_changes_nothing() {
    let a = shop();
    a.receive("10-10-2026", "100");
    a.back_up();
    let a_copy = a.cloud_names()[0].clone();
    let b = second_shop(&a);
    b.back_up();
    let restore = |key: Option<String>| {
        b.service.restore(
            Some(b.rig.w.owner.user_id),
            &RestoreInput {
                backup: BackupRef {
                    kind: BackupKind::Cloud,
                    name: a_copy.clone(),
                },
                key,
                confirmed: true,
            },
        )
    };
    let books = fingerprint(&b.rig);
    let settings = b.service.settings().unwrap();
    let my_key = b.secrets.get(SecretName::BackupKey).unwrap();
    let safety = || {
        let mut found = Vec::new();
        walk(&b.rig.backups.join("safety"), &mut found);
        found
    };
    let safety_before = safety();
    let state = || {
        let text = fs::read_to_string(b.rig.backups.join("backup_state.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        (v["install_id"].clone(), v["restore_generation"].clone())
    };
    let state_before = state();
    // B's own key (another shop's key) is also what an empty box falls back to.
    for (what, key) in wrong_keys(&a.printed_key, &b.printed_key) {
        let error = restore(Some(key)).expect_err(what);
        assert!(
            matches!(
                error.code,
                BackupCode::ErrBackupKeyWrong
                    | BackupCode::ErrBackupKeyFormat
                    | BackupCode::ErrBackupKeyRequired
            ),
            "{what}: {error:?}"
        );
        assert_eq!(fingerprint(&b.rig), books, "{what}: the books changed");
        assert_eq!(b.service.settings().unwrap(), settings, "{what}");
        assert_eq!(
            b.secrets.get(SecretName::BackupKey).unwrap(),
            my_key,
            "{what}"
        );
        assert_eq!(state(), state_before, "{what}: id or generation changed");
        assert_eq!(safety(), safety_before, "{what}: safety folder changed");
    }
    assert!(
        restore(None).is_err(),
        "no key typed for another shop's copy"
    );
    assert_eq!(fingerprint(&b.rig), books);
    restore(Some(typed_loosely(&a.printed_key))).unwrap();
    assert!(b.live_receipts().contains(&100) && !b.live_receipts().contains(&777));
}

// ------------------------------------------------------------------------------------------------
// 6. Wrong cloud details are refused on the right field, and nothing is saved
// ------------------------------------------------------------------------------------------------

/// A cloud that says no to every call, the way a wrong detail does.
struct SaysNo(CloudError);

impl CloudStore for SaysNo {
    fn put_file(&self, _: &str, _: &Path, _: &dyn IoHook) -> Result<(), CloudError> {
        Err(self.0.clone())
    }
    fn get_file(&self, _: &str, _: &Path) -> Result<(), CloudError> {
        Err(self.0.clone())
    }
    fn list(&self, _: &str) -> Result<Vec<CloudObject>, CloudError> {
        Err(self.0.clone())
    }
    fn delete(&self, _: &str) -> Result<(), CloudError> {
        Err(self.0.clone())
    }
}

/// The listing works, but reading a label stops half way.
struct DropsLabels(LocalFolderCloud);

impl CloudStore for DropsLabels {
    fn put_file(&self, k: &str, s: &Path, h: &dyn IoHook) -> Result<(), CloudError> {
        self.0.put_file(k, s, h)
    }
    fn get_file(&self, _: &str, _: &Path) -> Result<(), CloudError> {
        Err(CloudError::Offline("dropped".into()))
    }
    fn list(&self, p: &str) -> Result<Vec<CloudObject>, CloudError> {
        self.0.list(p)
    }
    fn delete(&self, k: &str) -> Result<(), CloudError> {
        self.0.delete(k)
    }
}

/// Answers by the typed account: only the right one reaches the folder.
struct Picky {
    good: LocalFolderCloud,
    drop_labels: std::sync::atomic::AtomicBool,
}

impl CloudFactory for Picky {
    fn open(
        &self,
        _: &BackupSettings,
        _: &dyn SecretStore,
    ) -> Result<Arc<dyn CloudStore>, BackupError> {
        Ok(Arc::new(self.good.clone()))
    }
    fn open_account(&self, a: &CloudAccount) -> Result<Arc<dyn CloudStore>, BackupError> {
        let no = |e| Ok(Arc::new(SaysNo(e)) as Arc<dyn CloudStore>);
        if a.endpoint != "https://example.invalid" {
            return no(CloudError::Offline("unknown host".into()));
        }
        if a.bucket != "mandi-test" {
            return no(CloudError::NotFound);
        }
        if a.key_id != "AKIATEST" || a.secret != "secret-test-value" {
            return no(CloudError::Refused("InvalidAccessKeyId".into()));
        }
        if self.drop_labels.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(Arc::new(DropsLabels(self.good.clone())));
        }
        Ok(Arc::new(self.good.clone()))
    }
    fn ready(&self, _: &BackupSettings, _: &dyn SecretStore) -> bool {
        true
    }
}

#[test]
fn wrong_cloud_details_are_refused_on_their_field_and_nothing_is_saved() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.back_up();
    let picky = Arc::new(Picky {
        good: s.rig.cloud.clone(),
        drop_labels: Default::default(),
    });
    let app = BackupService::new(
        Arc::clone(s.rig.w.env.ctx.db()),
        BackupConfig {
            backups_dir: s.rig.backups.clone(),
            app_version: "0.0.0-test".to_owned(),
        },
        BackupParts {
            secrets: s.secrets.clone(),
            cloud: picky.clone(),
            disk: s.disk.clone(),
            hook: s.rig.fault.clone(),
            pack: Arc::new(mandi_backup::daily_pack::PendingPack),
        },
    );
    let right = BackupCloudCheckInput {
        cloud_endpoint: "https://example.invalid".into(),
        cloud_bucket: "mandi-test".into(),
        cloud_region: "auto".into(),
        cloud_prefix: String::new(),
        cloud_access_key_id: Some("AKIATEST".into()),
        cloud_secret_access_key: Some("secret-test-value".into()),
    };
    let snapshot = || {
        (
            app.settings().unwrap(),
            s.secrets.get(SecretName::CloudAccessKeyId).unwrap(),
            s.secrets.get(SecretName::CloudSecretAccessKey).unwrap(),
            fingerprint(&s.rig),
            s.cloud_names(),
        )
    };
    let before = snapshot();
    type Change = fn(&mut BackupCloudCheckInput);
    let cases: [(&str, Change, &[&str]); 4] = [
        (
            "wrong address",
            |i| i.cloud_endpoint = "https://wrong.example.invalid".into(),
            &["cloud_endpoint"],
        ),
        (
            "wrong bucket",
            |i| i.cloud_bucket = "other-bucket".into(),
            &["cloud_bucket"],
        ),
        (
            "wrong key id",
            |i| i.cloud_access_key_id = Some("AKIAWRONG".into()),
            &["cloud_access_key_id", "cloud_secret_access_key"],
        ),
        (
            "wrong secret",
            |i| i.cloud_secret_access_key = Some("nope-nope-nope".into()),
            &["cloud_access_key_id", "cloud_secret_access_key"],
        ),
    ];
    for (what, change, fields) in cases {
        let mut input = right.clone();
        change(&mut input);
        let error = app.cloud_check(&input).expect_err(what);
        assert_eq!(error.code, BackupCode::ErrBackupCloudFailed, "{what}");
        let named: Vec<String> = error.all().into_iter().filter_map(|e| e.field).collect();
        assert_eq!(named, fields, "{what}");
        assert!(snapshot() == before, "{what}: something was saved");
    }
    // A cloud that drops while the labels are read is an error, never "nothing there".
    picky
        .drop_labels
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let error = app.cloud_check(&right).expect_err("dropped part way");
    assert_eq!(error.code, BackupCode::ErrBackupCloudFailed);
    picky
        .drop_labels
        .store(false, std::sync::atomic::Ordering::SeqCst);
    // A malformed address is refused by Save itself, and nothing is saved.
    let mut bad = app.settings().unwrap();
    bad.cloud_endpoint = "not an address".into();
    let refused = app.settings_set(
        Some(s.rig.w.owner.user_id),
        &BackupSettingsInput {
            settings: bad,
            cloud_access_key_id: Some("AKIAWRONG".into()),
            cloud_secret_access_key: None,
        },
    );
    assert_eq!(
        refused.unwrap_err().field.as_deref(),
        Some("cloud_endpoint")
    );
    assert!(snapshot() == before);
    // The right details still work.
    let found = app.cloud_check(&right).unwrap();
    assert_eq!((found.other_shop_days, found.unlabelled_copies), (0, 0));
}

/// A way to tamper with a `.json`: its name, and what it does.
type Tamper = (&'static str, Box<dyn Fn(&mut Manifest)>);

// ------------------------------------------------------------------------------------------------
// 7. A tampered .json: the restore is refused, and the clean-up deletes nothing on its word
// ------------------------------------------------------------------------------------------------

#[test]
fn a_tampered_json_is_refused_by_restore_and_never_makes_the_clean_up_delete() {
    use new_computer::new_computer;
    let a = shop();
    a.receive("10-10-2026", "100");
    a.back_up();
    let dir = a.cloud_dir();
    let a_copy = a.cloud_names()[0].clone();
    let json = dir.join(a_copy.replace(".mbk", ".json"));
    let whole = fs::read(&json).unwrap();
    let b = second_shop(&a);
    b.back_up();
    let b_id = b.label_of_other(&dir, &a_copy).label.unwrap().install_id;
    let cases: [Tamper; 3] = [
        (
            "shop id changed to B's",
            Box::new(move |m| m.label.as_mut().unwrap().install_id = b_id.clone()),
        ),
        (
            "day changed",
            Box::new(|m| m.label.as_mut().unwrap().shop_day = "2026-01-01".into()),
        ),
        ("label removed", Box::new(|m| m.label = None)),
    ];
    let books = fingerprint(&b.rig);
    for (what, tamper) in cases {
        let mut m: Manifest = serde_json::from_slice(&whole).unwrap();
        tamper(&mut m);
        fs::write(&json, serde_json::to_vec(&m).unwrap()).unwrap();
        let error = b
            .service
            .restore(
                Some(b.rig.w.owner.user_id),
                &RestoreInput {
                    backup: BackupRef {
                        kind: BackupKind::Cloud,
                        name: a_copy.clone(),
                    },
                    key: Some(a.printed_key.clone()),
                    confirmed: true,
                },
            )
            .expect_err(what);
        assert_eq!(error.code, BackupCode::ErrBackupLabelMismatch, "{what}");
        assert_eq!(fingerprint(&b.rig), books, "{what}: B's books changed");
        let new = new_computer(a.cloud.clone());
        let fresh = new.fingerprint();
        let error = new
            .service
            .first_run_restore(&first_run(&a_copy, &a.printed_key), &|_| {})
            .expect_err(what);
        assert_eq!(error.code, BackupCode::ErrBackupLabelMismatch, "{what}");
        assert_eq!(new.fingerprint(), fresh, "{what}");
        assert!(new.is_fresh(), "{what}");
    }
    // A's copy now claims to be B's, of the day B is about to copy again: B must not delete it.
    let mut m: Manifest = serde_json::from_slice(&whole).unwrap();
    let theirs = label_of(
        &dir,
        &bundle_names(&dir)
            .into_iter()
            .find(|n| *n != a_copy)
            .unwrap(),
    );
    m.label.as_mut().unwrap().install_id = theirs.label.unwrap().install_id;
    fs::write(&json, serde_json::to_vec(&m).unwrap()).unwrap();
    b.set_clock(oct(10, 11, 0));
    b.receive("10-10-2026", "888");
    b.back_up();
    assert!(
        dir.join(&a_copy).exists(),
        "B deleted A's copy on the word of a tampered .json"
    );
    // The true .json back: A's copy restores again.
    fs::write(&json, &whole).unwrap();
    let new = new_computer(a.cloud.clone());
    new.service
        .first_run_restore(&first_run(&a_copy, &a.printed_key), &|_| {})
        .unwrap();
}

impl Shop {
    /// The label of the copy of another shop than the one named: this shop's.
    fn label_of_other(&self, dir: &Path, not: &str) -> Manifest {
        let mine = bundle_names(dir).into_iter().find(|n| n != not).unwrap();
        label_of(dir, &mine)
    }
}

// ------------------------------------------------------------------------------------------------
// 8. The readable pack has a folder per shop
// ------------------------------------------------------------------------------------------------

/// A pack of one small sheet.
struct OneSheet;

impl PackSource for OneSheet {
    fn build(&self, day: &str, _: &Path, out: &Path) -> Result<Vec<PackFile>, BackupError> {
        let path = out.join("sheet.xlsx");
        fs::write(&path, day).unwrap();
        Ok(vec![PackFile {
            part: PackPart::Sheet,
            name: "sheet.xlsx".into(),
            path,
        }])
    }
    fn pending(&self) -> bool {
        false
    }
}

#[test]
fn two_shops_never_write_over_each_others_readable_pack() {
    let a = shop();
    a.receive("10-10-2026", "100");
    let b = second_shop(&a);
    let with_pack = |s: &Shop| {
        let cloud: Arc<dyn CloudStore> = s.cloud.clone();
        BackupService::new(
            Arc::clone(s.rig.w.env.ctx.db()),
            BackupConfig {
                backups_dir: s.rig.backups.clone(),
                app_version: "0.0.0-test".to_owned(),
            },
            BackupParts {
                secrets: s.secrets.clone(),
                cloud: Arc::new(mandi_backup::cloud::FixedCloud(cloud)),
                disk: s.disk.clone(),
                hook: s.rig.fault.clone(),
                pack: Arc::new(OneSheet),
            },
        )
    };
    let packs = || {
        let mut found = Vec::new();
        walk(&a.rig.root.path().join("cloud").join("pack"), &mut found);
        found.sort();
        found
    };
    with_pack(&a).run(Scope::ALL).unwrap();
    let of_a = packs();
    assert_eq!(of_a.len(), 1, "{of_a:?}");
    let a_bytes = fs::read(&of_a[0]).unwrap();
    with_pack(&b).run(Scope::ALL).unwrap();
    let both = packs();
    assert_eq!(both.len(), 2, "one folder per shop: {both:?}");
    assert_eq!(fs::read(&of_a[0]).unwrap(), a_bytes, "A's pack untouched");
    // Each pack sits in its own shop's folder.
    for name in a.cloud_names() {
        let id = a.label(&name).label.unwrap().install_id;
        let folder = format!("pack/{id}/2026-10-10/sheet.xlsx.age");
        assert!(
            both.iter().any(|p| p.to_string_lossy().ends_with(&folder)),
            "{folder} is missing: {both:?}"
        );
    }
    assert_eq!(a.cloud_names().len(), 2, "A's and B's copy");
}
