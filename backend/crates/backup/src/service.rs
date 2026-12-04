//! The backup service: the one object the app and the tests talk to (plan 18).
//!
//! It holds the open data file, the folders, the secrets, the cloud and the remembered state.
//! This file has the parts that read: status, list, settings and the key. `run.rs` makes copies,
//! `restore.rs` restores them, `schedule.rs` decides what is due.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};

use chrono::{DateTime, Duration, Utc};
use mandi_db::Db;
use mandi_db::audit::AuditEntry;
use mandi_db::clock::format_utc;
use mandi_db::disk::{DiskProbe, RealDiskProbe};
use serde_json::json;

use crate::api::{
    BackupList, BackupListInput, BackupRow, BackupSettingsInput, BackupSettingsView, BackupStatus,
    DEFAULT_PAGE, KeyCreated, KeyShown, RowShop, RowStatus, StatusError,
};
use crate::catch_up::CatchGate;
use crate::cloud::{CloudFactory, CloudObject, CloudStore, S3Factory};
use crate::daily::cloud_label;
use crate::daily_pack::{PackSource, PendingPack};
use crate::error::{BackupCode, BackupError, CloudReason};
use crate::io::{IoHook, NoHook};
use crate::key::BackupKey;
use crate::label::{CopyLabel, Reach};
use crate::model::{BackupKind, Manifest};
use crate::names::{is_copy_name, manifest_name, parse_stamp};
use crate::retention::cloud_day;
use crate::secrets::{KeyringSecretStore, SecretName, SecretStore};
use crate::settings::{self, BackupSettings};
use crate::shop::row_shop;
use crate::state::{self, Failure, State};

/// The key is confirmed within this many days, or the screen reminds the Owner (NFR-BAK-7).
pub const KEY_CONFIRM_DAYS: i64 = 7;
/// A cloud copy older than this many hours turns the status bar red (NFR-BAK-10).
pub const CLOUD_RED_HOURS: i64 = 24;
/// A cloud copy older than this many hours raises a dashboard alert (NFR-BAK-10).
pub const CLOUD_ALERT_HOURS: i64 = 48;
/// A test restore is due again after this many days (NFR-BAK-11).
pub const TEST_RESTORE_DAYS: i64 = 30;
/// Folder of the cloud objects inside the bucket prefix.
pub const CLOUD_DIR: &str = "backups/";

/// Where the backup keeps its own files.
#[derive(Debug, Clone)]
pub struct BackupConfig {
    /// The app's backups folder (`<app data>/backups`): state, scratch files, the outbox of
    /// cloud copies waiting for the internet, the safety copies, and the default local folder.
    pub backups_dir: PathBuf,
    /// The app version, written into each manifest.
    pub app_version: String,
}

/// The parts that tests replace.
#[derive(Clone)]
pub struct BackupParts {
    /// Where the key and the cloud keys live.
    pub secrets: Arc<dyn SecretStore>,
    /// Makes the cloud store.
    pub cloud: Arc<dyn CloudFactory>,
    /// Free disk space.
    pub disk: Arc<dyn DiskProbe>,
    /// Breaks writes in fault tests.
    pub hook: Arc<dyn IoHook>,
    /// Makes the readable daily pack.
    pub pack: Arc<dyn PackSource>,
}

impl BackupParts {
    /// The real parts: the Credential Manager, S3, the real disk, no faults, and no pack yet.
    pub fn real() -> Self {
        Self {
            secrets: Arc::new(KeyringSecretStore),
            cloud: Arc::new(S3Factory),
            disk: Arc::new(RealDiskProbe),
            hook: Arc::new(NoHook),
            pack: Arc::new(PendingPack),
        }
    }
}

/// The backup service. Cheap to share: wrap it in an `Arc`.
pub struct BackupService {
    pub(crate) db: Arc<Db>,
    pub(crate) config: BackupConfig,
    pub(crate) parts: BackupParts,
    pub(crate) state: Mutex<State>,
    /// Held while a backup or restore runs, so two never run together.
    pub(crate) busy: Mutex<()>,
    /// Told after every change of the backups (plan 104 Section 10).
    listener: Mutex<Option<Listener>>,
    /// The labels of cloud copies read so far.
    pub(crate) labels: LabelCache,
    /// What the saves queue on while a catch-up snapshot is taken (plan 104).
    pub(crate) catch_gate: Mutex<CatchGate>,
    /// True while a catch-up copy is being made.
    pub(crate) catching_up: AtomicBool,
    /// False until the waiting cloud copies were tried since the app started.
    pub(crate) queue_tried: AtomicBool,
    /// The cloud copy being sent now (plan 111 I3). In memory only: after a crash it waits.
    sending: Mutex<Option<String>>,
    /// The data version seen at the last copy, to tell that the data changed.
    pub(crate) data_seen: Mutex<Option<i64>>,
    /// Whether the USB folder was there at the last look.
    pub(crate) usb_was_present: Mutex<bool>,
}

/// Told after every change of the backups.
type Listener = Arc<dyn Fn() + Send + Sync>;

/// The lock of a running backup or restore. Letting go of it announces the change, so the
/// screens see that the run ended.
pub(crate) struct Busy<'a> {
    guard: Option<MutexGuard<'a, ()>>,
    service: &'a BackupService,
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.guard.take();
        self.service.announce();
    }
}

/// Marks one cloud copy as being sent. While it lives, the screens say "uploading" for it, not
/// "waiting for the internet". Dropping it announces the change.
pub(crate) struct Sending<'a> {
    before: Option<String>,
    service: &'a BackupService,
}

impl Drop for Sending<'_> {
    fn drop(&mut self) {
        *lock(&self.service.sending) = self.before.take();
        self.service.announce();
    }
}

/// Locks a mutex; a panic in another thread does not make the data unusable.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// True when the USB folder, or the drive it is on, is there (FR-20.4).
pub fn usb_present(folder: &str) -> bool {
    if folder.trim().is_empty() {
        return false;
    }
    let path = Path::new(folder);
    path.exists()
        || path
            .parent()
            .is_some_and(|parent| !parent.as_os_str().is_empty() && parent.exists())
}

impl BackupService {
    /// A service for this data file.
    pub fn new(db: Arc<Db>, config: BackupConfig, parts: BackupParts) -> Self {
        let state = state::load(&config.backups_dir);
        let service = Self {
            db,
            config,
            parts,
            state: Mutex::new(state),
            busy: Mutex::new(()),
            listener: Mutex::new(None),
            labels: LabelCache::default(),
            catch_gate: Mutex::new(CatchGate::default()),
            catching_up: AtomicBool::new(false),
            queue_tried: AtomicBool::new(false),
            sending: Mutex::new(None),
            data_seen: Mutex::new(None),
            usb_was_present: Mutex::new(false),
        };
        // A copy that a crash left in the outbox goes back in the queue (plan 104 rule 3).
        service.reconcile_queue();
        service
    }

    /// The data file.
    pub fn db(&self) -> &Arc<Db> {
        &self.db
    }

    /// Takes the busy lock, or says that a backup or restore is running.
    pub(crate) fn try_busy(&self) -> Result<Busy<'_>, BackupError> {
        let guard = match self.busy.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => {
                return Err(BackupError::new(
                    BackupCode::ErrBackupBusy,
                    "a backup or restore is running",
                ));
            }
        };
        Ok(Busy {
            guard: Some(guard),
            service: self,
        })
    }

    /// Waits for a running backup or restore to end, then takes the lock.
    pub(crate) fn wait_busy(&self) -> Busy<'_> {
        Busy {
            guard: Some(lock(&self.busy)),
            service: self,
        }
    }

    /// Sets who is told after every change of the backups: the copy, the upload, the queue, the
    /// problems. It must not call back into a run or a restore.
    pub fn on_change(&self, listener: impl Fn() + Send + Sync + 'static) {
        *lock(&self.listener) = Some(Arc::new(listener));
    }

    /// Tells the listener, with no lock of the backup state held. The app also calls it after a
    /// save, because a new entry turns an uploaded day amber.
    pub fn announce(&self) {
        let listener = lock(&self.listener).clone();
        if let Some(listener) = listener {
            listener();
        }
    }

    /// Says that the cloud copy `name` is being sent, until the answer is dropped.
    pub(crate) fn start_sending(&self, name: &str) -> Sending<'_> {
        let before = lock(&self.sending).replace(name.to_owned());
        self.announce();
        Sending {
            before,
            service: self,
        }
    }

    /// The cloud copy being sent now, if any.
    pub(crate) fn sending_file(&self) -> Option<String> {
        lock(&self.sending).clone()
    }

    pub(crate) fn now(&self) -> DateTime<Utc> {
        self.db.clock().now_utc()
    }

    pub(crate) fn now_text(&self) -> String {
        format_utc(self.now())
    }

    /// Changes the remembered state and saves it. A save that fails is logged: the copy that
    /// was just made is still good.
    pub(crate) fn update_state<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let value = {
            let mut state = lock(&self.state);
            let value = change(&mut state);
            state
                .failures
                .retain(|f| f.file.as_deref() != Some(state::STATE_FILE));
            if let Err(error) = state::save(&self.config.backups_dir, &state) {
                tracing::warn!("cannot save the backup state: {error}");
                // Loud (plan 104 rule 3): red until a save works. A queued copy is safe all
                // the same: the outbox is read again at the next start.
                state.add_failure(Failure {
                    kind: BackupKind::Cloud,
                    code: error.code,
                    at: self.now_text(),
                    check_failed: false,
                    file: Some(state::STATE_FILE.to_owned()),
                    reason: None,
                });
            }
            value
        };
        self.announce();
        value
    }

    pub(crate) fn state_copy(&self) -> State {
        lock(&self.state).clone()
    }

    /// The folder for scratch files. Emptied when a run starts.
    pub(crate) fn tmp_dir(&self) -> PathBuf {
        self.config.backups_dir.join("tmp")
    }

    /// Cloud copies that wait for the internet.
    pub(crate) fn outbox_dir(&self) -> PathBuf {
        self.config.backups_dir.join("outbox")
    }

    /// Copies of the data as it was just before a restore.
    pub fn safety_dir(&self) -> PathBuf {
        self.config.backups_dir.join("safety")
    }

    /// The folder of the 15-minute local copies.
    pub fn local_dir(&self, settings: &BackupSettings) -> PathBuf {
        if settings.local_dir.trim().is_empty() {
            self.config.backups_dir.join("local")
        } else {
            PathBuf::from(&settings.local_dir)
        }
    }

    /// The settings now.
    ///
    /// # Errors
    /// `ERR_INTERNAL` if the row cannot be read.
    pub fn settings(&self) -> Result<BackupSettings, BackupError> {
        self.db.read(settings::load)
    }

    /// The backup key, if this computer has one.
    pub(crate) fn key(&self) -> Result<Option<BackupKey>, BackupError> {
        match self.parts.secrets.get(SecretName::BackupKey)? {
            Some(text) => Ok(Some(BackupKey::parse(&text)?)),
            None => Ok(None),
        }
    }

    // ---------------------------------------------------------------------------------------
    // Key (FR-20.10, NFR-BAK-6, NFR-BAK-7)
    // ---------------------------------------------------------------------------------------

    /// Makes the backup key and returns it to be shown once and printed. It is stored in the
    /// Credential Manager only.
    ///
    /// A key that exists is kept. The one exception: a key that was never confirmed and has not
    /// locked any USB or cloud copy yet is replaced, so a lost first printout does not lock the
    /// Owner out (the wizard can be run again).
    ///
    /// # Errors
    /// `ERR_BACKUP_KEY_ALREADY_SET`; `ERR_INTERNAL` if the Credential Manager fails.
    pub fn key_setup(&self, user_id: Option<i64>) -> Result<KeyCreated, BackupError> {
        let _busy = self.try_busy()?;
        let state = self.state_copy();
        let has_key = self.parts.secrets.get(SecretName::BackupKey)?.is_some();
        let locked_something =
            state.last_usb.is_some() || state.last_cloud.is_some() || !state.queue.is_empty();
        if has_key && (state.key_confirmed_at.is_some() || locked_something) {
            return Err(BackupError::new(
                BackupCode::ErrBackupKeyAlreadySet,
                "the key exists and is in use",
            ));
        }
        let key = BackupKey::generate()?;
        self.parts.secrets.set(SecretName::BackupKey, key.raw())?;
        let created_at = self.now_text();
        self.update_state(|s| {
            s.key_created_at = Some(created_at.clone());
            s.key_confirmed_at = None;
        });
        self.audit(user_id, "create", "backup_key", None);
        Ok(KeyCreated {
            key: key.display(),
            created_at,
        })
    }

    /// Checks the key the Owner typed from the printed sheet against the stored one, and
    /// remembers that he has it (NFR-BAK-7).
    ///
    /// # Errors
    /// `ERR_BACKUP_KEY_FORMAT` and `ERR_BACKUP_KEY_WRONG` on field `key`;
    /// `ERR_BACKUP_KEY_NOT_SET` when there is no key yet.
    pub fn key_confirm(&self, user_id: Option<i64>, typed: &str) -> Result<(), BackupError> {
        let typed = BackupKey::parse(typed)?;
        let Some(stored) = self.key()? else {
            return Err(BackupError::new(
                BackupCode::ErrBackupKeyNotSet,
                "no key yet",
            ));
        };
        if !stored.same_as(&typed) {
            return Err(
                BackupError::new(BackupCode::ErrBackupKeyWrong, "typed key differs")
                    .on_field("key"),
            );
        }
        let at = self.now_text();
        self.update_state(|s| s.key_confirmed_at = Some(at));
        self.audit(user_id, "confirm", "backup_key", None);
        Ok(())
    }

    /// Gives the backup key back for a second look (PRD FR-20.10, v1.54). The caller has already
    /// proved the Owner's password and sign (`mandi_services::backup_key::prove`). The audit row of
    /// the viewing is written first and is required: if it cannot be written, the key is not given.
    /// The row holds no key (NFR-SEC-7).
    ///
    /// # Errors
    /// `ERR_BACKUP_KEY_NOT_SET` when this computer has no key; `ERR_INTERNAL` if the Credential
    /// Manager or the audit row fails.
    pub fn key_reveal(&self, user_id: i64) -> Result<KeyShown, BackupError> {
        let Some(key) = self.key()? else {
            return Err(BackupError::new(
                BackupCode::ErrBackupKeyNotSet,
                "no key on this computer",
            ));
        };
        self.db.write(|tx| {
            self.db
                .auditor()
                .write(
                    tx,
                    &AuditEntry {
                        user_id: Some(user_id),
                        action: "reveal".to_owned(),
                        entity: "backup_key".to_owned(),
                        entity_id: None,
                        old_json: None,
                        new_json: Some(json!({ "backup_key": "viewed" })),
                        reason: None,
                    },
                )
                .map(|_| ())
                .map_err(BackupError::from)
        })?;
        Ok(KeyShown { key: key.display() })
    }

    /// Writes an audit row. Best effort: the action it describes has happened.
    pub(crate) fn audit(
        &self,
        user_id: Option<i64>,
        action: &str,
        entity: &str,
        new: Option<serde_json::Value>,
    ) {
        let result = self.db.write(|tx| {
            self.db
                .auditor()
                .write(
                    tx,
                    &AuditEntry {
                        user_id,
                        action: action.to_owned(),
                        entity: entity.to_owned(),
                        entity_id: None,
                        old_json: None,
                        new_json: new,
                        reason: None,
                    },
                )
                .map(|_| ())
                .map_err(BackupError::from)
        });
        if let Err(error) = result {
            tracing::warn!("cannot write the audit row of {entity}: {error}");
        }
    }

    // ---------------------------------------------------------------------------------------
    // Settings (PRD 21 "Backup")
    // ---------------------------------------------------------------------------------------

    /// The settings and whether the cloud keys are stored. The keys themselves never leave the
    /// Credential Manager.
    ///
    /// # Errors
    /// `ERR_INTERNAL`.
    pub fn settings_view(&self) -> Result<BackupSettingsView, BackupError> {
        let settings = self.settings()?;
        let has = |name| matches!(self.parts.secrets.get(name), Ok(Some(v)) if !v.is_empty());
        Ok(BackupSettingsView {
            local_dir_effective: self.local_dir(&settings).display().to_string(),
            cloud_access_key_set: has(SecretName::CloudAccessKeyId),
            cloud_secret_set: has(SecretName::CloudSecretAccessKey),
            settings,
        })
    }

    /// Saves the settings (with an audit row) and the cloud keys (in the Credential Manager).
    ///
    /// # Errors
    /// The errors of [`BackupSettings::validate`], each on its field; `ERR_INTERNAL`.
    pub fn settings_set(
        &self,
        user_id: Option<i64>,
        input: &BackupSettingsInput,
    ) -> Result<BackupSettingsView, BackupError> {
        let _busy = self.try_busy()?;
        settings::save(&self.db, user_id, &input.settings)?;
        let secrets = [
            (SecretName::CloudAccessKeyId, &input.cloud_access_key_id),
            (
                SecretName::CloudSecretAccessKey,
                &input.cloud_secret_access_key,
            ),
        ];
        for (name, value) in secrets {
            match value {
                None => {}
                Some(text) if text.trim().is_empty() => self.parts.secrets.delete(name)?,
                Some(text) => self.parts.secrets.set(name, text.trim())?,
            }
        }
        if input.cloud_access_key_id.is_some() || input.cloud_secret_access_key.is_some() {
            // The keys are secret, so the row says only that they changed.
            self.audit(
                user_id,
                "edit",
                "backup_cloud_keys",
                Some(json!({ "changed": true })),
            );
        }
        self.settings_view()
    }

    // ---------------------------------------------------------------------------------------
    // Status (FR-20.7, NFR-BAK-10, NFR-BAK-11)
    // ---------------------------------------------------------------------------------------

    /// The state of the backups. Reads the settings and the remembered state only: no network.
    ///
    /// # Errors
    /// `ERR_INTERNAL`.
    pub fn status(&self) -> Result<BackupStatus, BackupError> {
        let settings = self.settings()?;
        let state = self.state_copy();
        let now = self.now();
        let age_of = |text: &Option<String>| -> Option<Duration> {
            let at = text
                .as_deref()
                .and_then(|t| DateTime::parse_from_rfc3339(t).ok())?;
            Some(now - at.with_timezone(&Utc))
        };
        let cloud_age = age_of(&state.last_cloud.as_ref().map(|s| s.at.clone()));
        let sending = self.sending_file();
        let view = self.cloud_view(&settings, &state, sending.is_some())?;
        let waiting = state
            .queue
            .iter()
            .filter(|q| sending.as_ref() != Some(&q.file))
            .count();
        // A Keychain that refuses must not blank the status bar: it shows the failed copy (plan
        // 104 rule 4). Whether a key exists then comes from the record that one was made.
        let key_set = match self.parts.secrets.get(SecretName::BackupKey) {
            Ok(key) => key.is_some(),
            Err(error) => {
                tracing::warn!("cannot read the backup key: {error}");
                state.key_created_at.is_some()
            }
        };
        let key_confirm_due = state.key_confirmed_at.is_none()
            && age_of(&state.key_created_at)
                .is_some_and(|age| age > Duration::days(KEY_CONFIRM_DAYS));
        let test_age = age_of(&state.last_test_restore_at);
        let test_restore_due = state.last_cloud.is_some()
            && (state.last_test_restore_ok != Some(true)
                || test_age.is_none_or(|age| age > Duration::days(TEST_RESTORE_DAYS)));
        Ok(BackupStatus {
            key_set,
            key_confirmed: state.key_confirmed_at.is_some(),
            key_confirm_due,
            last_local_at: state.last_local.as_ref().map(|s| s.at.clone()),
            last_usb_at: state.last_usb.as_ref().map(|s| s.at.clone()),
            last_cloud_at: state
                .last_cloud
                .as_ref()
                .map(|s| s.uploaded_at.clone().unwrap_or_else(|| s.at.clone())),
            cloud_age_hours: cloud_age.map(|age| age.num_hours()),
            cloud_level: view.level,
            cloud_state: view.state,
            cloud_fresh_day: state.last_cloud.as_ref().and_then(|s| {
                s.shop_day
                    .clone()
                    .or_else(|| cloud_day(&s.file).map(|day| day.format("%Y-%m-%d").to_string()))
            }),
            cloud_copy_made_at: state.last_cloud.as_ref().map(|s| s.at.clone()),
            cloud_failure: view.failure,
            cloud_behind_hours: view.behind_hours,
            catch_up_running: self.catching_up.load(Ordering::SeqCst),
            clock_behind: view.clock_behind,
            cloud_conflict_days: state.conflict_days.clone(),
            queue_len: i64::try_from(waiting).unwrap_or(i64::MAX),
            usb_enabled: settings.usb_enabled,
            usb_present: settings.usb_enabled && usb_present(&settings.usb_folder),
            cloud_enabled: settings.cloud_enabled,
            cloud_ready: self
                .parts
                .cloud
                .ready(&settings, self.parts.secrets.as_ref()),
            running: self.busy.try_lock().is_err(),
            errors: state
                .failures
                .iter()
                .map(|f| StatusError {
                    kind: f.kind,
                    code: f.code,
                    at: f.at.clone(),
                    check_failed: f.check_failed,
                    file: f.file.clone(),
                    reason: f.reason,
                })
                .collect(),
            last_test_restore_at: state.last_test_restore_at.clone(),
            test_restore_due,
            pack_pending: self.parts.pack.pending(),
        })
    }

    // ---------------------------------------------------------------------------------------
    // List (FR-20.8)
    // ---------------------------------------------------------------------------------------

    /// The copies in the local folder, on the USB drive and in the cloud, newest first, one page.
    ///
    /// # Errors
    /// `ERR_INTERNAL`. An unreachable cloud is not an error: `cloud_reachable` is false.
    pub fn list(&self, input: &BackupListInput) -> Result<BackupList, BackupError> {
        let settings = self.settings()?;
        let wants = |kind: BackupKind| input.kind.is_none_or(|k| k == kind);
        let mut rows = Vec::new();
        if wants(BackupKind::Local) {
            rows.extend(scan_folder(BackupKind::Local, &self.local_dir(&settings)));
        }
        if wants(BackupKind::Usb) && settings.usb_enabled && usb_present(&settings.usb_folder) {
            rows.extend(scan_folder(
                BackupKind::Usb,
                Path::new(&settings.usb_folder),
            ));
        }
        let mut cloud_reachable = true;
        // A copy that waits, or is being sent, has one row: that one, until it is confirmed.
        let waiting = if wants(BackupKind::Cloud) && settings.cloud_enabled {
            self.waiting_rows()
        } else {
            Vec::new()
        };
        let not_confirmed: BTreeSet<String> = waiting.iter().map(|row| row.name.clone()).collect();
        rows.extend(waiting);
        if wants(BackupKind::Cloud)
            && self
                .parts
                .cloud
                .ready(&settings, self.parts.secrets.as_ref())
        {
            match self.cloud_rows(&settings) {
                Ok(found) => rows.extend(
                    found
                        .into_iter()
                        .filter(|row| !not_confirmed.contains(&row.name)),
                ),
                Err(error) => {
                    tracing::warn!("cannot list the cloud copies: {error}");
                    cloud_reachable = false;
                }
            }
        }
        let uploaded = |row: &BackupRow| {
            row.kind == BackupKind::Cloud
                && !matches!(row.status, RowStatus::Waiting | RowStatus::Uploading)
        };
        // The cloud copies as `cloud_rows` ordered them.
        let mut by_books = rows
            .iter()
            .filter(|row| uploaded(row))
            .cloned()
            .collect::<Vec<_>>()
            .into_iter();
        rows.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| b.name.cmp(&a.name))
        });
        // The places the times give to cloud copies are filled in that order, so a copy made
        // while the date was wrong does not lead the cloud copies.
        for row in &mut rows {
            if uploaded(row)
                && let Some(next) = by_books.next()
            {
                *row = next;
            }
        }
        let all = rows.len();
        if !input.show_other_shops {
            rows.retain(|row| row.shop == RowShop::This);
        }
        let hidden_other_count = i64::try_from(all.saturating_sub(rows.len())).unwrap_or(i64::MAX);
        let total_count = i64::try_from(rows.len()).unwrap_or(i64::MAX);
        let limit = if input.limit > 0 {
            input.limit
        } else {
            DEFAULT_PAGE
        };
        let offset = usize::try_from(input.offset.max(0)).unwrap_or(0);
        let page = rows
            .into_iter()
            .skip(offset)
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .collect();
        Ok(BackupList {
            rows: page,
            total_count,
            cloud_reachable,
            hidden_other_count,
        })
    }

    pub(crate) fn cloud_rows(
        &self,
        settings: &BackupSettings,
    ) -> Result<Vec<BackupRow>, BackupError> {
        let store = self
            .parts
            .cloud
            .open(settings, self.parts.secrets.as_ref())?;
        let work = self.work_dir("list")?;
        let ours = self.known_shop_id();
        let rows = cloud_rows_from(
            store.as_ref(),
            &work,
            &self.labels,
            &|label| row_shop(label, ours.as_deref()),
            &|old, new| self.covers_by_the_books(old, new),
        )
        .map_err(crate::cloud::CloudError::into_backup_error);
        let _ = fs::remove_dir_all(&work);
        rows
    }

    /// The cloud copies that wait to upload, with their tries and last reason (plan 104).
    fn waiting_rows(&self) -> Vec<BackupRow> {
        let outbox = self.outbox_dir();
        let ours = self.known_shop_id();
        let sending = self.sending_file();
        self.state_copy()
            .queue
            .into_iter()
            .map(|item| {
                let manifest: Option<Manifest> = fs::read(outbox.join(manifest_name(&item.file)))
                    .ok()
                    .and_then(|bytes| serde_json::from_slice(&bytes).ok());
                BackupRow {
                    kind: BackupKind::Cloud,
                    created_at: manifest
                        .as_ref()
                        .map_or_else(|| item.queued_at.clone(), |m| m.created_at.clone()),
                    size_bytes: manifest.as_ref().map_or(0, |m| m.size_bytes),
                    encrypted: true,
                    status: if sending.as_ref() == Some(&item.file) {
                        RowStatus::Uploading
                    } else {
                        RowStatus::Waiting
                    },
                    shop_day: item.shop_day.or_else(|| day_text(&item.file)),
                    attempts: Some(item.attempts),
                    last_reason: CloudReason::from_text(&item.last_reason),
                    last_code: item.last_code,
                    // Without a label it is still this computer's own waiting copy.
                    shop: match row_shop(manifest.as_ref(), ours.as_deref()) {
                        RowShop::Unknown => RowShop::This,
                        known => known,
                    },
                    name: item.file,
                }
            })
            .collect()
    }
}

fn day_text(name: &str) -> Option<String> {
    cloud_day(name).map(|day| day.format("%Y-%m-%d").to_string())
}

/// A label as the cloud holds it now: the copy's name, and the size and time of its label.
type LabelKey = (String, u64, DateTime<Utc>);

/// The labels of cloud copies read so far, so a list does not download them again. A label that
/// was uploaded again (a retry) has another time or size and is read again.
#[derive(Default)]
pub(crate) struct LabelCache(Mutex<BTreeMap<LabelKey, Manifest>>);

impl LabelCache {
    pub(crate) fn get(
        &self,
        store: &dyn CloudStore,
        name: &str,
        side: &CloudObject,
        work: &Path,
    ) -> Option<Manifest> {
        let key = (name.to_owned(), side.size, side.modified);
        if let Some(found) = lock(&self.0).get(&key) {
            return Some(found.clone());
        }
        let label = cloud_label(store, name, work)?;
        lock(&self.0).insert(key, label.clone());
        Some(label)
    }
}

/// Where a copy stands among the copies of one place, the newest the greatest (plan 104 Section
/// 15.4). The copies of one computer stand by how far their books go (restore count, audit row,
/// journal entry), which no clock can move. Computers stand against each other by the newest
/// change inside each one's furthest copy. The fields are compared in this order. They group by
/// computer, not by shop: after a restore two computers share one shop (plan 105).
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Rank {
    /// When the newest change inside the computer's furthest copy was saved.
    computer_change: Option<DateTime<Utc>>,
    computer: String,
    reach: Option<Reach>,
}

/// The rank of each copy, from its label. A copy without a label ranks lowest.
fn ranks(manifests: &[Option<Manifest>]) -> Vec<Rank> {
    let mut furthest: BTreeMap<&str, (Reach, Option<DateTime<Utc>>)> = BTreeMap::new();
    for label in manifests.iter().flatten().filter_map(|m| m.label.as_ref()) {
        let found = (label.reach(), newest_change_of(label));
        let best = furthest.entry(label.computer()).or_insert(found);
        if found > *best {
            *best = found;
        }
    }
    manifests
        .iter()
        .map(|manifest| {
            manifest
                .as_ref()
                .and_then(|m| m.label.as_ref())
                .map_or_else(Rank::default, |label| Rank {
                    computer_change: furthest
                        .get(label.computer())
                        .and_then(|(_, change)| *change),
                    computer: label.computer().to_owned(),
                    reach: Some(label.reach()),
                })
        })
        .collect()
}

/// A cloud row with what orders it: its rank, then when the cloud's own clock confirmed its
/// upload.
struct CloudRow {
    rank: Rank,
    confirmed: DateTime<Utc>,
    label: Option<Manifest>,
    row: BackupRow,
}

impl CloudRow {
    fn order(&self) -> (&Rank, DateTime<Utc>, &str) {
        (&self.rank, self.confirmed, self.row.name.as_str())
    }
}

/// When the newest change inside a copy was saved, from its label.
fn newest_change_of(label: &CopyLabel) -> Option<DateTime<Utc>> {
    let at = label.data_at.as_deref()?;
    DateTime::parse_from_rfc3339(at)
        .ok()
        .map(|at| at.with_timezone(&Utc))
}

/// The copies in a cloud store, with the result of their check from the label next to them, the
/// highest [`Rank`] first, one row a day. `covers(old, new)` says whether `new`
/// holds all of `old`. The first screen of a new computer asks for these before anything else is
/// set up.
pub(crate) fn cloud_rows_from(
    store: &dyn CloudStore,
    work: &Path,
    labels: &LabelCache,
    mark: &dyn Fn(Option<&Manifest>) -> RowShop,
    covers: &dyn Fn(&Manifest, &Manifest) -> bool,
) -> Result<Vec<BackupRow>, crate::cloud::CloudError> {
    let objects = store.list(CLOUD_DIR)?;
    let sides: BTreeMap<&str, &CloudObject> = objects
        .iter()
        .filter_map(|o| Some((o.key.strip_prefix(CLOUD_DIR)?, o)))
        .filter(|(name, _)| name.ends_with(".json"))
        .collect();
    let mut rows: Vec<CloudRow> = objects
        .iter()
        .filter_map(|object| {
            let name = object.key.strip_prefix(CLOUD_DIR)?;
            if !is_copy_name(BackupKind::Cloud, name) {
                return None;
            }
            // The label is uploaded after the bundle and checked, so its presence says the
            // upload finished.
            let side = sides.get(manifest_name(name).as_str()).copied();
            let label = side.and_then(|side| labels.get(store, name, side, work));
            let status = if side.is_some() {
                RowStatus::Good
            } else {
                RowStatus::Unchecked
            };
            let shop = mark(label.as_ref());
            Some(CloudRow {
                rank: Rank::default(),
                confirmed: side.map_or(object.modified, |side| side.modified),
                label,
                row: BackupRow {
                    kind: BackupKind::Cloud,
                    name: name.to_owned(),
                    created_at: parse_stamp(name)
                        .map_or_else(|| format_utc(object.modified), format_utc),
                    size_bytes: object.size,
                    encrypted: true,
                    status,
                    shop_day: day_text(name),
                    attempts: None,
                    last_reason: None,
                    last_code: None,
                    shop,
                },
            })
        })
        .collect();
    let labels: Vec<Option<Manifest>> = rows.iter().map(|row| row.label.clone()).collect();
    for (row, rank) in rows.iter_mut().zip(ranks(&labels)) {
        row.rank = rank;
    }
    Ok(one_row_a_day(rows, covers))
}

/// One row for each shop day of each shop: the checked copy whose books go furthest. Another
/// copy of that shop and day that it holds entirely is left out (a delete that failed; the next
/// upload removes it). One that it does not hold stays, and both are marked as a conflict (plan
/// 104 rule 1). Copies of different shops never hide or mark each other (plan 105).
fn one_row_a_day(
    mut rows: Vec<CloudRow>,
    covers: &dyn Fn(&Manifest, &Manifest) -> bool,
) -> Vec<BackupRow> {
    // Checked copies first, then the furthest books, then the latest confirmed upload.
    rows.sort_by(|a, b| {
        (b.row.status == RowStatus::Good, b.order())
            .cmp(&(a.row.status == RowStatus::Good, a.order()))
    });
    let shop_in = |row: &CloudRow| -> String {
        row.label
            .as_ref()
            .and_then(|m| m.label.as_ref())
            .map(|label| label.install_id.clone())
            .unwrap_or_default()
    };
    let checked_days: BTreeSet<String> = rows
        .iter()
        .filter(|row| row.row.status == RowStatus::Good)
        .filter_map(|row| row.row.shop_day.clone())
        .collect();
    let mut first_of_day: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut kept: Vec<CloudRow> = Vec::new();
    for mut row in rows {
        let Some(day) = row.row.shop_day.clone() else {
            kept.push(row);
            continue;
        };
        // An unconfirmed upload beside a checked copy says nothing: it is left out.
        if row.row.status != RowStatus::Good && checked_days.contains(&day) {
            continue;
        }
        let key = (day, shop_in(&row));
        let Some(first) = first_of_day.get(&key).copied() else {
            first_of_day.insert(key, kept.len());
            kept.push(row);
            continue;
        };
        let Some(newest) = kept.get_mut(first) else {
            continue;
        };
        let held = match (&row.label, &newest.label) {
            (Some(old), Some(new)) => covers(old, new),
            _ => false,
        };
        if row.row.status != RowStatus::Good || held {
            continue;
        }
        newest.row.status = RowStatus::Conflict;
        row.row.status = RowStatus::Conflict;
        kept.push(row);
    }
    kept.sort_by(|a, b| b.order().cmp(&a.order()));
    kept.into_iter().map(|row| row.row).collect()
}

/// The copies in a folder, the highest [`Rank`] first, for the first screen of a new computer.
pub(crate) fn folder_rows_by_books(dir: &Path) -> Vec<BackupRow> {
    let rows = scan_folder(BackupKind::Usb, dir);
    let manifests: Vec<Option<Manifest>> = rows
        .iter()
        .map(|row| {
            fs::read(dir.join(manifest_name(&row.name)))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Manifest>(&bytes).ok())
        })
        .collect();
    let mut ranked: Vec<(Rank, BackupRow)> = ranks(&manifests).into_iter().zip(rows).collect();
    ranked.sort_by(|(a_rank, a), (b_rank, b)| {
        (b_rank, &b.created_at, &b.name).cmp(&(a_rank, &a.created_at, &a.name))
    });
    ranked.into_iter().map(|(_, row)| row).collect()
}

/// The copies in one folder, with the result of their check from the manifest next to them.
pub(crate) fn scan_folder(kind: BackupKind, dir: &Path) -> Vec<BackupRow> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !is_copy_name(kind, &name) {
                return None;
            }
            // A link is followed; a directory, a broken or looping link and a device are not
            // copies (R4-6).
            let meta = fs::metadata(entry.path()).ok().filter(|m| m.is_file())?;
            let size_bytes = meta.len();
            let manifest: Option<Manifest> = fs::read(dir.join(manifest_name(&name)))
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok());
            let created_at = manifest
                .as_ref()
                .map(|m| m.created_at.clone())
                .or_else(|| parse_stamp(&name).map(format_utc))?;
            let status = match &manifest {
                Some(m) if m.integrity_ok => RowStatus::Good,
                Some(_) => RowStatus::Bad,
                None => RowStatus::Unchecked,
            };
            let shop_day = (kind != BackupKind::Local)
                .then(|| day_text(&name))
                .flatten();
            Some(BackupRow {
                kind,
                name,
                created_at,
                size_bytes,
                encrypted: kind != BackupKind::Local,
                status,
                shop_day,
                attempts: None,
                last_reason: None,
                last_code: None,
                shop: RowShop::This,
            })
        })
        .collect()
}
