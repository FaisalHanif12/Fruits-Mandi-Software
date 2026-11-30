//! Helpers for the plan 104 fault tests (robustness). A shop with the cloud on (a folder), a
//! Keychain that can refuse, a disk that can run full or pause, and a cloud that can be broken at
//! one exact step. Never touches the network or the real Keychain.
#![allow(dead_code)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};

use chrono::{DateTime, TimeZone, Utc};
use mandi_backup::api::{
    BackupListInput, BackupRef, BackupRow, BackupSettingsInput, BackupStatus, RestoreInput,
};
use mandi_backup::cloud::{CloudError, CloudObject, CloudStore, FixedCloud, LocalFolderCloud};
use mandi_backup::error::{BackupCode, BackupError};
use mandi_backup::io::{IoHook, hash_file};
use mandi_backup::key::BackupKey;
use mandi_backup::model::{BackupKind, Manifest};
use mandi_backup::pack::open;
use mandi_backup::run::Scope;
use mandi_backup::secrets::{MemorySecretStore, SecretName, SecretStore};
use mandi_backup::service::{BackupConfig, BackupParts, BackupService};
use mandi_db::disk::DiskProbe;
use mandi_services::core::hours::AfterHoursPass;
use mandi_services::db::rusqlite::Connection;
use mandi_services::{hours, vouchers};

use crate::harness::{Rig, rig_for, rupees_input, settings_on};
use crate::support;

pub const PLENTY: u64 = 10 * 1024 * 1024 * 1024;

pub fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One step of an upload or a prune that the test breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Break {
    PutBundle,
    VerifyDownload,
    VerifyGarbage,
    PutManifest,
    List,
    DeleteBundle,
    DeleteManifest,
}

/// How a listing comes back.
#[derive(Debug, Clone)]
pub enum ListShape {
    Whole,
    /// Only the objects whose key contains one of these.
    Only(Vec<String>),
    /// Without the objects whose key contains this.
    Without(String),
    Empty,
}

/// The cloud: a folder that can be broken, or swapped for another store.
pub struct Cloud {
    pub inner: LocalFolderCloud,
    pub broken: Mutex<Option<Break>>,
    pub put_error: Mutex<Option<CloudError>>,
    pub shape: Mutex<ListShape>,
    /// When set, every call goes to this store instead of the folder.
    pub other: Mutex<Option<Arc<dyn CloudStore>>>,
}

impl Cloud {
    pub fn new(inner: LocalFolderCloud) -> Arc<Self> {
        Arc::new(Self {
            inner,
            broken: Mutex::new(None),
            put_error: Mutex::new(None),
            shape: Mutex::new(ListShape::Whole),
            other: Mutex::new(None),
        })
    }

    pub fn break_at(&self, step: Option<Break>) {
        *lock(&self.broken) = step;
    }

    pub fn is_broken(&self, step: Break) -> bool {
        *lock(&self.broken) == Some(step)
    }

    fn offline() -> CloudError {
        CloudError::Offline("the connection dropped".into())
    }

    fn swapped(&self) -> Option<Arc<dyn CloudStore>> {
        lock(&self.other).clone()
    }
}

impl CloudStore for Cloud {
    fn put_file(&self, key: &str, source: &Path, hook: &dyn IoHook) -> Result<(), CloudError> {
        if let Some(other) = self.swapped() {
            return other.put_file(key, source, hook);
        }
        if let Some(error) = lock(&self.put_error).clone() {
            return Err(error);
        }
        if key.ends_with(".mbk") && self.is_broken(Break::PutBundle) {
            return Err(Self::offline());
        }
        if key.ends_with(".json") && self.is_broken(Break::PutManifest) {
            return Err(Self::offline());
        }
        self.inner.put_file(key, source, hook)
    }

    fn get_file(&self, key: &str, dest: &Path) -> Result<(), CloudError> {
        if let Some(other) = self.swapped() {
            return other.get_file(key, dest);
        }
        if key.ends_with(".mbk") && self.is_broken(Break::VerifyDownload) {
            return Err(Self::offline());
        }
        self.inner.get_file(key, dest)?;
        if key.ends_with(".mbk") && self.is_broken(Break::VerifyGarbage) {
            flip_byte(dest);
        }
        Ok(())
    }

    fn list(&self, prefix: &str) -> Result<Vec<CloudObject>, CloudError> {
        if let Some(other) = self.swapped() {
            return other.list(prefix);
        }
        if self.is_broken(Break::List) {
            return Err(Self::offline());
        }
        let mut found = self.inner.list(prefix)?;
        match lock(&self.shape).clone() {
            ListShape::Whole => {}
            ListShape::Only(parts) => {
                found.retain(|o| parts.iter().any(|p| o.key.contains(p.as_str())))
            }
            ListShape::Without(part) => found.retain(|o| !o.key.contains(&part)),
            ListShape::Empty => found.clear(),
        }
        Ok(found)
    }

    fn delete(&self, key: &str) -> Result<(), CloudError> {
        if let Some(other) = self.swapped() {
            return other.delete(key);
        }
        if key.ends_with(".mbk") && self.is_broken(Break::DeleteBundle) {
            return Err(Self::offline());
        }
        if key.ends_with(".json") && self.is_broken(Break::DeleteManifest) {
            return Err(Self::offline());
        }
        self.inner.delete(key)
    }
}

pub fn flip_byte(path: &Path) {
    let mut bytes = fs::read(path).unwrap();
    let at = bytes.len() / 2;
    bytes[at] ^= 0x5a;
    fs::write(path, bytes).unwrap();
}

/// The Keychain, which can refuse.
#[derive(Default)]
pub struct Keyring {
    pub inner: MemorySecretStore,
    pub refused: AtomicBool,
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

/// The free space the backup sees. It can also pause the next caller (the snapshot asks first).
pub struct GateDisk {
    pub free: AtomicU64,
    pause: Mutex<Option<(Sender<()>, Receiver<()>)>>,
}

impl Default for GateDisk {
    fn default() -> Self {
        Self {
            free: AtomicU64::new(PLENTY),
            pause: Mutex::new(None),
        }
    }
}

impl GateDisk {
    pub fn set(&self, bytes: u64) {
        self.free.store(bytes, Ordering::SeqCst);
    }

    /// The next question about free space tells `entered` and waits for `release`.
    pub fn pause_next(&self, entered: Sender<()>, release: Receiver<()>) {
        *lock(&self.pause) = Some((entered, release));
    }
}

impl DiskProbe for GateDisk {
    fn available_bytes(&self, _: &Path) -> io::Result<u64> {
        let waiting = lock(&self.pause).take();
        if let Some((entered, release)) = waiting {
            entered.send(()).ok();
            release.recv().ok();
        }
        Ok(self.free.load(Ordering::SeqCst))
    }
}

/// A shop with the cloud on and no USB.
pub struct Shop {
    pub rig: Rig,
    pub service: Arc<BackupService>,
    pub cloud: Arc<Cloud>,
    pub secrets: Arc<Keyring>,
    pub disk: Arc<GateDisk>,
    pub printed_key: String,
}

pub fn service_on(
    rig: &Rig,
    cloud: Arc<dyn CloudStore>,
    secrets: Arc<dyn SecretStore>,
    disk: Arc<dyn DiskProbe>,
) -> Arc<BackupService> {
    Arc::new(BackupService::new(
        Arc::clone(rig.w.env.ctx.db()),
        BackupConfig {
            backups_dir: rig.backups.clone(),
            app_version: "0.0.0-test".to_owned(),
        },
        BackupParts {
            secrets,
            cloud: Arc::new(FixedCloud(cloud)),
            disk,
            hook: rig.fault.clone(),
            pack: Arc::new(mandi_backup::daily_pack::PendingPack),
        },
    ))
}

pub fn shop() -> Shop {
    let rig = rig_for(support::world(), None);
    let cloud = Cloud::new(rig.cloud.clone());
    let secrets = Arc::new(Keyring::default());
    let disk = Arc::new(GateDisk::default());
    let service = service_on(&rig, cloud.clone(), secrets.clone(), disk.clone());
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
        disk,
        printed_key,
    }
}

/// A UTC moment. Pakistan is UTC+5: 04:00 UTC is 09:00 in the shop.
pub fn utc(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(y, m, d, h, min, 0).unwrap()
}

pub fn oct(d: u32, h: u32, min: u32) -> DateTime<Utc> {
    utc(2026, 10, d, h, min)
}

impl Shop {
    /// The app started again on the same folders and data.
    pub fn restarted(&self) -> Arc<BackupService> {
        service_on(
            &self.rig,
            self.cloud.clone(),
            self.secrets.clone(),
            self.disk.clone(),
        )
    }

    pub fn set_clock(&self, at: DateTime<Utc>) {
        self.rig.w.env.clock.set(at);
    }

    /// A وصولی of `rupees` from ارشد on `date` (DD-MM-YYYY).
    pub fn receive(&self, date: &str, rupees: &str) {
        let mut input = rupees_input(self.rig.w.arshad, rupees);
        input.date = date.to_owned();
        vouchers::save_receipt(&self.rig.w.env.ctx, &self.rig.w.owner, &input).unwrap();
    }

    /// A وصولی outside the shop hours, with the reason and the sign (PRD FR-21.5).
    pub fn receive_late(&self, date: &str, rupees: &str) {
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

    pub fn back_up(&self) -> mandi_backup::api::RunReport {
        self.service.run(Scope::ALL).unwrap()
    }

    pub fn status(&self) -> BackupStatus {
        self.service.status().unwrap()
    }

    pub fn cloud_dir(&self) -> PathBuf {
        self.rig.root.path().join("cloud").join("backups")
    }

    pub fn cloud_names(&self) -> Vec<String> {
        bundle_names(&self.cloud_dir())
    }

    /// Cloud copies that are whole: a bundle, its label, and the label's checksum matches.
    pub fn good_copies(&self) -> Vec<String> {
        good_copies(&self.cloud_dir())
    }

    pub fn label(&self, bundle: &str) -> Manifest {
        label_of(&self.cloud_dir(), bundle)
    }

    pub fn receipts_in(&self, bundle: &str) -> Vec<i64> {
        receipts_in_bundle(&self.cloud_dir().join(bundle), &self.printed_key)
    }

    /// True when some whole cloud copy holds a receipt of `rupees`.
    pub fn cloud_holds(&self, rupees: i64) -> bool {
        self.good_copies()
            .iter()
            .any(|n| self.receipts_in(n).contains(&rupees))
    }

    /// The days of the whole cloud copies, as `YYYYMMDD`.
    pub fn good_days(&self) -> Vec<String> {
        let mut days: Vec<String> = self.good_copies().iter().map(|n| day_of(n)).collect();
        days.sort();
        days.dedup();
        days
    }

    /// The receipts in the live books.
    pub fn live_receipts(&self) -> Vec<i64> {
        let conn = Connection::open(self.rig.w.dir.path().join("data").join("mandi.db")).unwrap();
        receipts(&conn)
    }

    pub fn rows(&self, kind: BackupKind) -> Vec<BackupRow> {
        self.service
            .list(&BackupListInput {
                show_other_shops: true,
                kind: Some(kind),
                offset: 0,
                limit: 2_000,
            })
            .unwrap()
            .rows
    }

    pub fn restore_local(&self, name: &str) {
        self.service
            .restore(
                Some(self.rig.w.owner.user_id),
                &RestoreInput {
                    backup: BackupRef {
                        kind: BackupKind::Local,
                        name: name.to_owned(),
                    },
                    key: None,
                    confirmed: true,
                },
            )
            .unwrap();
    }

    pub fn local_count(&self) -> usize {
        fs::read_dir(self.rig.backups.join("local")).map_or(0, |d| {
            d.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".db"))
                .count()
        })
    }

    /// Every file under the backups folder and the cloud that is still half written.
    pub fn partials(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        walk(&self.rig.backups, &mut found);
        walk(&self.cloud_dir(), &mut found);
        found.retain(|p| p.to_string_lossy().ends_with(".partial"));
        found
    }
}

pub fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out);
        } else {
            out.push(path);
        }
    }
}

pub fn bundle_names(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".mbk"))
        .collect();
    names.sort();
    names
}

pub fn label_of(dir: &Path, bundle: &str) -> Manifest {
    serde_json::from_slice(&fs::read(dir.join(bundle.replace(".mbk", ".json"))).unwrap()).unwrap()
}

pub fn good_copies(dir: &Path) -> Vec<String> {
    bundle_names(dir)
        .into_iter()
        .filter(|name| {
            let Ok(bytes) = fs::read(dir.join(name.replace(".mbk", ".json"))) else {
                return false;
            };
            let Ok(label) = serde_json::from_slice::<Manifest>(&bytes) else {
                return false;
            };
            hash_file(&dir.join(name)).is_ok_and(|sum| sum == label.file_blake3)
        })
        .collect()
}

/// `20261010` from `mandi-<stamp>_20261010.mbk`.
pub fn day_of(name: &str) -> String {
    name.rsplit('_')
        .next()
        .unwrap()
        .trim_end_matches(".mbk")
        .to_owned()
}

pub fn receipts(conn: &Connection) -> Vec<i64> {
    conn.prepare("SELECT amount_paisa / 100 FROM vouchers WHERE type = 'receipt' ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

pub fn receipts_in_bundle(bundle: &Path, printed_key: &str) -> Vec<i64> {
    let dir = tempfile::tempdir().unwrap();
    let plain = dir.path().join("plain.db");
    open(bundle, &BackupKey::parse(printed_key).unwrap(), &plain).unwrap();
    receipts(&Connection::open(plain).unwrap())
}

/// Every WARN and ERROR line the code logs on this thread while `run` goes on. The backup runs on
/// the calling thread, so its lines land here.
pub fn logged<T>(run: impl FnOnce() -> T) -> (T, Vec<String>) {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let value = tracing::subscriber::with_default(Capture(Arc::clone(&lines)), run);
    let seen = lock(&lines).clone();
    (value, seen)
}

struct Capture(Arc<Mutex<Vec<String>>>);

struct Fields(String);

impl tracing::field::Visit for Fields {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0.push_str(&format!("{}={value:?} ", field.name()));
    }
}

impl tracing::Subscriber for Capture {
    fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
        *metadata.level() <= tracing::Level::WARN
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        let mut fields = Fields(format!("{} ", event.metadata().level()));
        event.record(&mut fields);
        lock(&self.0).push(fields.0);
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}
