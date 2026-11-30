//! Which shop a cloud copy belongs to (plan 105, PRD FR-20.3, NFR-BAK-8). Two ids are kept next
//! to the backups, never in the data, and written into the label of every copy:
//! - `install_id` says whose copy it is. The clean-up deletes only this shop's copies, so a new
//!   shop given the cloud details of an older one never pushes the older shop's copies out. A
//!   restore takes the id of the restored copy: the shop goes on as the same shop.
//! - `computer_id` says which computer made it. It is never taken from a copy. The list on a new
//!   computer groups by it (plan 104 Section 15.4), because two computers may share one shop.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use mandi_db::rusqlite::{OptionalExtension, params};

use crate::api::{BackupCloudCheck, BackupCloudCheckInput, RowShop};
use crate::cloud::{CloudError, CloudStore};
use crate::error::BackupError;
use crate::first_run_api::CloudAccountInput;
use crate::first_run_source::{
    F_BUCKET, F_ENDPOINT, F_KEY_ID, F_SECRET, cloud_failure, validate_cloud,
};
use crate::label::CopyLabel;
use crate::model::{BackupKind, Manifest};
use crate::names::{BUNDLE_EXT, is_copy_name, manifest_name, stamp};
use crate::secrets::SecretName;
use crate::service::{BackupService, CLOUD_DIR};

/// The mark of a cloud copy in the list (Section 4.10): by the shop id in its `.json` only.
pub(crate) fn row_shop(manifest: Option<&Manifest>, ours: Option<&str>) -> RowShop {
    match manifest.and_then(shop_of) {
        None => RowShop::Unknown,
        Some(id) if Some(id) == ours => RowShop::This,
        Some(_) => RowShop::Other,
    }
}

/// The shop a copy belongs to, as its label says. None when it has no label or names no shop.
pub(crate) fn shop_of(manifest: &Manifest) -> Option<&str> {
    manifest
        .label
        .as_ref()
        .map(|label| label.install_id.as_str())
        .filter(|id| !id.is_empty())
}

/// The `settings.key` that keeps the shop id in the books (plan 105 Section 4.9).
const SHOP_KEY: &str = "backup_shop_id";

/// The shop named by the newest labelled copy in `dir`.
fn newest_shop_in(dir: &Path) -> Option<String> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".json"))
        .filter_map(|entry| {
            let bytes = fs::read(entry.path()).ok()?;
            serde_json::from_slice::<Manifest>(&bytes).ok()
        })
        .filter_map(|manifest| {
            let shop = shop_of(&manifest)?.to_owned();
            Some((manifest.created_at, shop))
        })
        .max()
        .map(|(_, shop)| shop)
}

/// A random id.
fn new_id() -> Result<String, BackupError> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|e| BackupError::internal(format!("no random source: {e}")))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// The field of the Backup settings for a field of the first screen's cloud account.
fn settings_field(field: &str) -> String {
    match field {
        F_ENDPOINT => "cloud_endpoint".to_owned(),
        F_BUCKET => "cloud_bucket".to_owned(),
        F_KEY_ID => "cloud_access_key_id".to_owned(),
        F_SECRET => "cloud_secret_access_key".to_owned(),
        other => other.replace("source.cloud.", "cloud_"),
    }
}

/// The same problems, each on its field of the Backup settings.
fn on_settings_fields(problems: Vec<BackupError>) -> BackupError {
    let renamed = problems
        .into_iter()
        .map(|mut problem| {
            problem.field = problem.field.as_deref().map(settings_field);
            problem
        })
        .collect();
    BackupError::from_many(renamed).unwrap_or_else(|| BackupError::internal("the cloud check"))
}

/// A cloud that said no, on the field to fix. The cloud's own words are not kept (NFR-OBS-2).
fn cloud_said_no(error: &CloudError) -> BackupError {
    on_settings_fields(cloud_failure(error, F_BUCKET).all())
}

impl BackupService {
    /// The id of this shop (plan 105 Sections 4.1 and 4.9). It lives in the books, so every
    /// copy carries it and a lost state file never gives the shop a new one. Books that do not
    /// have it yet take it once: from the state file, else from the label of a waiting or local
    /// copy, else a new one. The state file keeps it too, in case the books cannot be written
    /// now (then they get it next time).
    pub(crate) fn install_id(&self) -> Result<String, BackupError> {
        if let Some(id) = self.books_shop_id() {
            if self.state_copy().install_id.as_ref() != Some(&id) {
                self.update_state(|s| s.install_id = Some(id.clone()));
            }
            return Ok(id);
        }
        let id = match self
            .state_copy()
            .install_id
            .or_else(|| self.shop_in_files())
        {
            Some(id) => id,
            None => new_id()?,
        };
        self.update_state(|s| s.install_id = Some(id.clone()));
        if let Err(error) = self.write_books_shop_id(&id) {
            tracing::warn!("cannot keep the shop id in the books yet: {error}");
        }
        Ok(id)
    }

    /// This shop's id as far as it is known, without making or writing one.
    pub(crate) fn known_shop_id(&self) -> Option<String> {
        self.books_shop_id()
            .or_else(|| self.state_copy().install_id)
    }

    fn books_shop_id(&self) -> Option<String> {
        let found = self.db.read(|conn| -> Result<Option<String>, BackupError> {
            Ok(conn
                .query_row(
                    "SELECT value_json FROM settings WHERE key = ?1",
                    [SHOP_KEY],
                    |row| row.get::<_, String>(0),
                )
                .optional()?)
        });
        match found {
            Ok(text) => text.and_then(|text| serde_json::from_str::<String>(&text).ok()),
            Err(error) => {
                tracing::warn!("cannot read the shop id: {error}");
                None
            }
        }
        .filter(|id| !id.is_empty())
    }

    /// An internal note, like the head of the journal chain: no user action, so no audit row,
    /// and no change that would ask for a new copy.
    fn write_books_shop_id(&self, id: &str) -> Result<(), BackupError> {
        let value = serde_json::Value::String(id.to_owned()).to_string();
        let at = self.now_text();
        self.db.write(|tx| {
            tx.execute(
                "INSERT INTO settings (key, value_json) VALUES (?1, ?2) \
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, \
                 updated_at = ?3, version = version + 1",
                params![SHOP_KEY, value, at],
            )
            .map(|_| ())
            .map_err(BackupError::from)
        })
    }

    /// The shop in the label of a waiting copy, else of a local one: for books and a state file
    /// that both lack it.
    fn shop_in_files(&self) -> Option<String> {
        let local = self
            .settings()
            .ok()
            .map(|settings| self.local_dir(&settings));
        [Some(self.outbox_dir()), local]
            .into_iter()
            .flatten()
            .find_map(|dir| newest_shop_in(&dir))
    }

    /// The id of this computer, made once and never taken from a copy. A computer that made
    /// copies before plan 105 keeps the id those copies carry.
    pub(crate) fn computer_id(&self) -> Result<String, BackupError> {
        let state = self.state_copy();
        if let Some(id) = state.computer_id {
            return Ok(id);
        }
        let id = match state.install_id {
            Some(id) => id,
            None => new_id()?,
        };
        Ok(self.update_state(|s| s.computer_id.get_or_insert(id).clone()))
    }

    /// After a restore: whose shop this computer is now (plan 105 Section 4.7). The restored
    /// books say it themselves when they hold the id. Otherwise:
    /// - a copy that names its shop (locked inside it, else in its `.json`): that shop;
    /// - a locked copy that names none (made before this, or picked without its `.json`): a new
    ///   shop, so nothing in the cloud is taken for its own;
    /// - a plain local copy: the shop this computer was before (`before`).
    pub(crate) fn take_shop_of_copy(
        &self,
        copy: Option<&CopyLabel>,
        locked: bool,
        before: Option<String>,
    ) {
        // The computer's own id is fixed first, so it never becomes the copy's.
        if let Err(error) = self.computer_id() {
            tracing::error!("cannot fix this computer's id: {error}");
            return;
        }
        let named = copy
            .map(|label| label.install_id.clone())
            .filter(|id| !id.is_empty());
        let shop = match named {
            Some(shop) => {
                // The copy's own word wins over restored books that say otherwise.
                if self.books_shop_id().is_some_and(|books| books != shop)
                    && let Err(error) = self.write_books_shop_id(&shop)
                {
                    tracing::error!("cannot keep the restored copy's shop id: {error}");
                }
                Some(shop)
            }
            None if locked => match new_id() {
                Ok(new) => Some(new),
                Err(error) => {
                    tracing::error!("cannot make a shop id: {error}");
                    None
                }
            },
            None => before,
        };
        if shop.is_some() {
            self.update_state(|s| s.install_id = shop);
        }
    }

    /// Looks at the cloud place typed in the Backup settings before it is saved: what another
    /// shop keeps there (plan 105 Section 4.3). It reads only: it saves no setting and no key,
    /// and writes nothing to the cloud.
    ///
    /// # Errors
    /// `ERR_REQUIRED`, `ERR_OUT_OF_RANGE` and `ERR_BACKUP_CLOUD_ADDRESS_PATH` on the typed
    /// fields; `ERR_BACKUP_CLOUD_FAILED` on the field to fix; `ERR_KEYSTORE_DENIED`.
    pub fn cloud_check(
        &self,
        input: &BackupCloudCheckInput,
    ) -> Result<BackupCloudCheck, BackupError> {
        let typed_or_saved =
            |typed: &Option<String>, name: SecretName| -> Result<String, BackupError> {
                match typed.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                    Some(typed) => Ok(typed.to_owned()),
                    None => Ok(self.parts.secrets.get(name)?.unwrap_or_default()),
                }
            };
        let account = validate_cloud(&CloudAccountInput {
            endpoint: input.cloud_endpoint.clone(),
            bucket: input.cloud_bucket.clone(),
            region: input.cloud_region.clone(),
            prefix: input.cloud_prefix.clone(),
            key_id: typed_or_saved(&input.cloud_access_key_id, SecretName::CloudAccessKeyId)?,
            secret: typed_or_saved(
                &input.cloud_secret_access_key,
                SecretName::CloudSecretAccessKey,
            )?,
        })
        .map_err(on_settings_fields)?;
        let store = self.parts.cloud.open_account(&account)?;
        // No id yet means this computer has made no copy: every shop's copy is another's.
        let ours = self.known_shop_id();
        // A folder of its own: a backup running meanwhile empties the shared scratch folder.
        let work = self
            .config
            .backups_dir
            .join(format!("check-{}", stamp(self.now())));
        fs::create_dir_all(&work).map_err(|e| BackupError::io("scratch folder", &e))?;
        let found = look_for_other_shops(store.as_ref(), ours.as_deref(), &work);
        let _ = fs::remove_dir_all(&work);
        found
    }
}

/// Counts what other shops than `ours` keep in `store`, from the labels of its copies.
fn look_for_other_shops(
    store: &dyn CloudStore,
    ours: Option<&str>,
    work: &Path,
) -> Result<BackupCloudCheck, BackupError> {
    let objects = store.list(CLOUD_DIR).map_err(|e| cloud_said_no(&e))?;
    // The newest copy of each day of another shop: when it was made, and its name.
    let mut days: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut unlabelled = 0_i64;
    for name in objects
        .iter()
        .filter_map(|o| o.key.strip_prefix(CLOUD_DIR))
        .filter(|name| is_copy_name(BackupKind::Cloud, name) && name.ends_with(BUNDLE_EXT))
    {
        let file = work.join(manifest_name(name));
        let manifest = match store.get_file(&format!("{CLOUD_DIR}{}", manifest_name(name)), &file) {
            Ok(()) => fs::read(&file)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Manifest>(&bytes).ok()),
            Err(CloudError::NotFound) => None,
            // A cloud that stops half way must not look like a place with nothing in it.
            Err(error) => return Err(cloud_said_no(&error)),
        };
        let Some((manifest, shop)) = manifest.as_ref().and_then(|m| Some((m, shop_of(m)?))) else {
            unlabelled = unlabelled.saturating_add(1);
            continue;
        };
        if Some(shop) != ours {
            let day = manifest.label.as_ref().map(|label| label.shop_day.clone());
            let newest = days.entry(day.unwrap_or_default()).or_default();
            if (manifest.created_at.as_str(), name) > (newest.0.as_str(), newest.1.as_str()) {
                *newest = (manifest.created_at.clone(), name.to_owned());
            }
        }
    }
    let newest = days.last_key_value();
    Ok(BackupCloudCheck {
        other_shop_days: i64::try_from(days.len()).unwrap_or(i64::MAX),
        other_shop_newest_day: newest.map(|(day, _)| day.clone()),
        other_shop_newest_at: newest.map(|(_, (at, _))| at.clone()),
        other_shop_newest_name: newest.map(|(_, (_, name))| name.clone()),
        unlabelled_copies: unlabelled,
    })
}
