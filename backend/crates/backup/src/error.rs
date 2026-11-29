//! The one error type of `mandi-backup` (Code Standards B9).
//!
//! Each error carries a code for the screen. No user text is written here (CLAUDE.md rule 7);
//! the `detail` is for the log only and never reaches the screen (Code Standards B12).
//!
//! The codes are this crate's own list, [`BackupCode`]. A few of them have the same text as a
//! code of `mandi-core` (for example `ERR_DISK_FULL`), so the screen finds one message for both.
//! Run B may not change `mandi-core`, so the backup codes live here until the lead moves them.

use std::collections::BTreeMap;
use std::fmt;

use mandi_core::error::{ErrorCode, ErrorValue};
use mandi_db::DbError;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

/// Every error code the backup commands can send. Serialised as `ERR_` + SCREAMING_SNAKE_CASE.
/// Each code needs a message in `frontend/src/i18n/{ur,en}/errors.ftl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BackupCode {
    /// Not enough free disk space for the copy. Nothing was written (NFR-REL-10). Same text as
    /// the `mandi-core` code of the same name.
    ErrDiskFull,
    /// Something failed that the user cannot fix by changing input. Same text as the
    /// `mandi-core` code of the same name.
    ErrInternal,
    /// The system key store (Mac Keychain, Windows Credential Manager) did not let the app read
    /// or save a key. Same text as the `mandi-core` code of the same name.
    ErrKeystoreDenied,
    /// The data file failed its check. Same text as the `mandi-core` code of the same name.
    ErrDataCheckFailed,
    /// The data file is busy. Same text as the `mandi-core` code of the same name.
    ErrDbBusy,
    /// A required field is empty. Same text as the `mandi-core` code of the same name.
    ErrRequired,
    /// A setting or an id is not in the allowed form. Same text as the `mandi-core` code of the
    /// same name. Field and values say which.
    ErrOutOfRange,
    /// The upgrade of a restored copy failed. Same text as the `mandi-core` code of the same
    /// name (NFR-REL-13).
    ErrMigrationFailed,
    /// The backup asked for does not exist (any more).
    ErrBackupNotFound,
    /// The backup key is not set up yet, so USB and cloud copies cannot be made (NFR-BAK-6).
    ErrBackupKeyNotSet,
    /// The key was already created. It is shown once and cannot be shown again (FR-20.10).
    ErrBackupKeyAlreadySet,
    /// The typed key is not 24 letters and digits. Field `key`.
    ErrBackupKeyFormat,
    /// The typed key does not open this backup, or is not the key of this computer. Field `key`.
    /// Nothing was changed.
    ErrBackupKeyWrong,
    /// The backup is encrypted and this computer has no key for it. Type the printed key.
    /// Field `key`.
    ErrBackupKeyRequired,
    /// The backup file is damaged or was changed: its checksum, its integrity check or its
    /// counts do not match. It is never restored (FR-20.7, NFR-BAK-5).
    ErrBackupCorrupt,
    /// The `.json` next to a copy names another shop or other books than the locked copy holds:
    /// it was changed or belongs to another copy. Nothing was restored (plan 105 Section 4.7).
    ErrBackupLabelMismatch,
    /// A copy was made but failed its check right after (FR-20.7). The copy is marked bad.
    ErrBackupCheckFailed,
    /// The cloud copy is not set up: no account details, or the cloud copy is off.
    ErrBackupCloudNotConfigured,
    /// The cloud did not answer or refused (no internet, wrong keys). The copy waits in the
    /// queue and is tried again every 10 minutes (NFR-BAK-9). Value `reason`.
    ErrBackupCloudFailed,
    /// The cloud address has a path after the host, for example `https://acct.r2.cloudflarestorage.com/mandidemo`
    /// (plan 53 section 10). The bucket name goes in its own box; with a path the copy would
    /// go into an extra folder. Field `cloud_endpoint` (`source.cloud.endpoint` on the first
    /// screen). Values: `address` (the address cut off at the host, the one to use), `path`
    /// (what was cut off, for example `/mandidemo`) and, when the path is one bucket-like word,
    /// `bucket` (`mandidemo`) for an empty bucket box. Nothing was saved.
    ErrBackupCloudAddressPath,
    /// The USB folder is not there: the drive is not plugged in (FR-20.4).
    ErrBackupUsbNotPresent,
    /// Writing to the USB drive failed, for example the drive was pulled out half way. No
    /// half-written copy is left.
    ErrBackupUsbFailed,
    /// Writing the local copy failed. No half-written copy is left.
    ErrBackupLocalFailed,
    /// Another backup or restore is running. Try again in a moment.
    ErrBackupBusy,
    /// A restore was asked for without the confirmation (FR-20.9). Field `confirmed`.
    ErrBackupNotConfirmed,
    /// The backup was made by a newer version of the app than this one. It is not restored.
    ErrBackupNewerThanApp,
    /// The copy carries no key for the tamper checks, and no key on this computer makes its
    /// journal and audit chains verify. It is refused: the books would show as tampered with.
    /// Field `copy`. Make a new copy on the old computer, or pick a newer copy (PRD FR-20.11).
    ErrBackupChainKeyMissing,
    /// The copy was made on a computer that was never set up: it holds no Owner. Restoring it
    /// would leave nobody to sign in. Field `copy` (`backup` for the signed-in restore).
    ErrBackupNoOwner,
    /// A restore on a new computer was asked for, but an Owner already exists on this computer.
    /// Same text as the `mandi-core` code of the same name (PRD FR-20.11).
    ErrAlreadySetUp,
    /// The backup is not running: the data file did not open, so there is nothing to back up.
    ErrBackupNotStarted,
    /// The restore failed after the safety copy. The data file is as it was. The safety copy
    /// is kept.
    ErrBackupRestoreFailed,
    /// The update server could not be asked: no internet, or it answered with something that is
    /// not an update (plan 22, NFR-INS-3). Nothing was changed. Try later.
    ErrUpdateCheckFailed,
    /// The update is not signed by us, or was changed on the way. It is refused and nothing is
    /// installed (NFR-SEC-11).
    ErrUpdateNotSigned,
    /// The Owner is in the middle of work: an entry is not saved yet. An update is never
    /// installed during work (NFR-INS-3). Value `drafts`.
    ErrUpdateDuringWork,
    /// The Owner did not agree: `confirmed` is not true (NFR-INS-3). Field `confirmed`.
    ErrUpdateNotConfirmed,
    /// The copy of the books before the update failed, so nothing is installed (NFR-REL-13).
    ErrUpdateBackupFailed,
    /// The update on offer is not the version the Owner saw. Check again. Field
    /// `expected_version`.
    ErrUpdateChanged,
    /// There is no newer version to install.
    ErrUpdateNone,
}

/// Why a cloud copy failed. It travels with `ERR_BACKUP_CLOUD_FAILED` as the value `reason`, and
/// in `TargetResult.reason` and `StatusError.reason`, so the screen can choose the words
/// (PRD FR-20.6, NFR-BAK-9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CloudReason {
    /// No internet, a timeout or a server error. The copy waits and is tried again.
    Offline,
    /// The cloud answered and said no (wrong keys, no right to write).
    Refused,
    /// The bucket or the object was not found.
    NotFound,
}

impl CloudReason {
    /// The text sent as the value `reason`: `offline`, `refused` or `not_found`.
    pub const fn as_text(self) -> &'static str {
        match self {
            CloudReason::Offline => "offline",
            CloudReason::Refused => "refused",
            CloudReason::NotFound => "not_found",
        }
    }

    /// Reads the text of a `reason` value.
    pub fn from_text(text: &str) -> Option<Self> {
        match text {
            "offline" => Some(CloudReason::Offline),
            "refused" => Some(CloudReason::Refused),
            "not_found" => Some(CloudReason::NotFound),
            _ => None,
        }
    }
}

/// A failure of the backup crate: a code, the field it belongs to, values for the message, and
/// the cause for the log.
#[derive(Debug, Error)]
#[error("{code:?}: {detail}")]
pub struct BackupError {
    /// The code for the screen.
    pub code: BackupCode,
    /// The field it belongs to, when it points at one.
    pub field: Option<String>,
    /// Values for the message, for example `{"reason": "offline"}`.
    pub values: BTreeMap<String, ErrorValue>,
    /// The cause, for the log only.
    pub detail: String,
    /// Further problems found together with this one, so the user can fix them all at once
    /// (Code Standards 4.3).
    pub also: Vec<BackupError>,
}

impl BackupError {
    /// An error with a code and the cause for the log.
    pub fn new(code: BackupCode, detail: impl fmt::Display) -> Self {
        Self {
            code,
            field: None,
            values: BTreeMap::new(),
            detail: detail.to_string(),
            also: Vec::new(),
        }
    }

    /// This error and the ones found with it, each on its own.
    pub fn all(mut self) -> Vec<BackupError> {
        let rest = std::mem::take(&mut self.also);
        let mut items = vec![self];
        items.extend(rest);
        items
    }

    /// One error from a list of problems found together. `None` for an empty list.
    pub fn from_many(mut items: Vec<BackupError>) -> Option<BackupError> {
        if items.is_empty() {
            return None;
        }
        let mut first = items.remove(0);
        first.also.extend(items);
        Some(first)
    }

    /// The same error, pointing at a field.
    #[must_use]
    pub fn on_field(mut self, field: &str) -> Self {
        self.field = Some(field.to_owned());
        self
    }

    /// Why a cloud copy failed, when this error says so (the value `reason`).
    pub fn cloud_reason(&self) -> Option<CloudReason> {
        match self.values.get("reason") {
            Some(ErrorValue::Text(text)) => CloudReason::from_text(text),
            _ => None,
        }
    }

    /// The same error with another cause for the log. Used where the cause the other side sent
    /// back must not be kept (it can hold a key id, NFR-OBS-2).
    #[must_use]
    pub fn with_detail(mut self, detail: &str) -> Self {
        self.detail = detail.to_owned();
        self
    }

    /// The same error, with one more value for the message.
    #[must_use]
    pub fn with(mut self, name: &str, value: ErrorValue) -> Self {
        self.values.insert(name.to_owned(), value);
        self
    }

    /// An internal failure. The cause goes to the log.
    pub fn internal(detail: impl fmt::Display) -> Self {
        Self::new(BackupCode::ErrInternal, detail)
    }

    /// A file or folder problem that is not a full disk.
    pub fn io(context: &str, error: &std::io::Error) -> Self {
        Self::new(BackupCode::ErrInternal, format!("{context}: {error}"))
    }
}

impl From<DbError> for BackupError {
    fn from(error: DbError) -> Self {
        let code = match error.code() {
            ErrorCode::ErrDiskFull => BackupCode::ErrDiskFull,
            ErrorCode::ErrKeystoreDenied => BackupCode::ErrKeystoreDenied,
            ErrorCode::ErrDataCheckFailed => BackupCode::ErrDataCheckFailed,
            ErrorCode::ErrDbBusy => BackupCode::ErrDbBusy,
            ErrorCode::ErrMigrationFailed => BackupCode::ErrMigrationFailed,
            _ => BackupCode::ErrInternal,
        };
        Self::new(code, error)
    }
}

impl From<mandi_db::rusqlite::Error> for BackupError {
    fn from(error: mandi_db::rusqlite::Error) -> Self {
        Self::from(DbError::from(error))
    }
}

impl From<std::io::Error> for BackupError {
    fn from(error: std::io::Error) -> Self {
        Self::io("file", &error)
    }
}

impl From<serde_json::Error> for BackupError {
    fn from(error: serde_json::Error) -> Self {
        Self::internal(format!("json: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_serialise_with_the_err_prefix() {
        let text = serde_json::to_string(&BackupCode::ErrBackupKeyWrong).unwrap();
        assert_eq!(text, "\"ERR_BACKUP_KEY_WRONG\"");
        let text = serde_json::to_string(&BackupCode::ErrDiskFull).unwrap();
        assert_eq!(text, "\"ERR_DISK_FULL\"", "same text as the core code");
    }

    #[test]
    fn a_cloud_reason_round_trips_through_the_error_value() {
        for reason in [
            CloudReason::Offline,
            CloudReason::Refused,
            CloudReason::NotFound,
        ] {
            let error = BackupError::new(BackupCode::ErrBackupCloudFailed, "x")
                .with("reason", ErrorValue::Text(reason.as_text().into()));
            assert_eq!(error.cloud_reason(), Some(reason));
        }
        let other = BackupError::new(BackupCode::ErrBackupCorrupt, "x")
            .with("reason", ErrorValue::Text("checksum".into()));
        assert_eq!(other.cloud_reason(), None);
        assert_eq!(
            serde_json::to_string(&CloudReason::NotFound).unwrap(),
            "\"not_found\""
        );
    }

    #[test]
    fn database_errors_keep_their_meaning() {
        let error = BackupError::from(DbError::DiskFull {
            available_bytes: 1,
            needed_bytes: 2,
        });
        assert_eq!(error.code, BackupCode::ErrDiskFull);
        let error = BackupError::from(DbError::Busy);
        assert_eq!(error.code, BackupCode::ErrDbBusy);
    }

    #[test]
    fn the_cause_is_in_display_but_not_in_the_values() {
        let error = BackupError::new(BackupCode::ErrBackupCorrupt, "page 3")
            .on_field("backup")
            .with("reason", ErrorValue::Text("checksum".into()));
        assert!(error.to_string().contains("page 3"));
        assert_eq!(error.field.as_deref(), Some("backup"));
        assert!(!format!("{:?}", error.values).contains("page 3"));
    }
}
