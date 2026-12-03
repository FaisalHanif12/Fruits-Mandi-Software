//! Plan 111 I3 (PRD FR-20.3, FR-20.8, NFR-BAK-10): "back up now" makes the day's copy and sends
//! it to the cloud in the same run. While it is sent the screens say "uploading", never "waiting
//! for the internet". The result says uploaded, waiting for the internet, or failed with why.
//!
//! The test clock starts at 10-10-2026 09:00 UTC, which is 14:00 in Pakistan.
#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
mod harness;
#[allow(dead_code)]
#[path = "../../services/tests/bikri_preview/support.rs"]
mod support;

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use harness::*;
use mandi_backup::api::{
    BackupListInput, BackupSettingsInput, CloudOutcome, CloudState, RowStatus, RunReport,
};
use mandi_backup::cloud::{CloudError, CloudObject, CloudStore, FixedCloud, LocalFolderCloud};
use mandi_backup::error::{BackupCode, CloudReason};
use mandi_backup::io::IoHook;
use mandi_backup::model::BackupKind;
use mandi_backup::run::Scope;
use mandi_backup::service::{BackupConfig, BackupParts, BackupService};
use mandi_services::vouchers;

type Look = Box<dyn Fn(&str) + Send + Sync>;

/// A cloud that can be told to refuse uploads, and that lets a test look at the service while a
/// file is on its way up.
struct Probe {
    inner: LocalFolderCloud,
    refuse: Mutex<Option<CloudError>>,
    look: OnceLock<Look>,
}

impl CloudStore for Probe {
    fn put_file(&self, key: &str, source: &Path, hook: &dyn IoHook) -> Result<(), CloudError> {
        if let Some(look) = self.look.get() {
            look(key);
        }
        let refused = self
            .refuse
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(error) = refused {
            return Err(error);
        }
        self.inner.put_file(key, source, hook)
    }
    fn get_file(&self, key: &str, dest: &Path) -> Result<(), CloudError> {
        self.inner.get_file(key, dest)
    }
    fn list(&self, prefix: &str) -> Result<Vec<CloudObject>, CloudError> {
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
    cloud: Arc<Probe>,
}

fn shop_without_key() -> Shop {
    let rig = rig_for(support::world(), None);
    let cloud = Arc::new(Probe {
        inner: rig.cloud.clone(),
        refuse: Mutex::new(None),
        look: OnceLock::new(),
    });
    let service = Arc::new(BackupService::new(
        Arc::clone(rig.w.env.ctx.db()),
        BackupConfig {
            backups_dir: rig.backups.clone(),
            app_version: "0.0.0-test".to_owned(),
        },
        BackupParts {
            secrets: rig.secrets.clone(),
            cloud: Arc::new(FixedCloud(cloud.clone())),
            disk: rig.disk.clone(),
            hook: rig.fault.clone(),
            pack: Arc::new(mandi_backup::daily_pack::PendingPack),
        },
    ));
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
    Shop {
        rig,
        service,
        cloud,
    }
}

fn shop() -> Shop {
    let s = shop_without_key();
    s.service.key_setup(Some(s.rig.w.owner.user_id)).unwrap();
    s
}

impl Shop {
    /// A وصولی of `rupees` from ارشد, dated `date`.
    fn receive(&self, date: &str, rupees: &str) {
        let mut input = rupees_input(self.rig.w.arshad, rupees);
        input.date = date.to_owned();
        vouchers::save_receipt(&self.rig.w.env.ctx, &self.rig.w.owner, &input).unwrap();
    }

    fn back_up_now(&self) -> RunReport {
        self.service.back_up_now(Scope::ALL).unwrap()
    }

    /// Moves the clock on by `hours`.
    fn later(&self, hours: i64) {
        self.rig.w.env.clock.advance_seconds(hours * 3600);
    }

    /// The names of the copies in the cloud.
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
}

fn uploaded_day(outcome: Option<&CloudOutcome>) -> String {
    match outcome {
        Some(CloudOutcome::Uploaded {
            shop_day: Some(day),
            uploaded_at,
        }) => {
            assert!(!uploaded_at.is_empty());
            day.clone()
        }
        other => panic!("not uploaded: {other:?}"),
    }
}

/// PRD FR-20.3: the copy is in the cloud when the call returns, and the answer says which day
/// and when.
#[test]
fn back_up_now_sends_the_days_copy_at_once() {
    let s = shop();
    s.receive("10-10-2026", "100");
    let report = s.back_up_now();
    assert_eq!(uploaded_day(report.cloud.as_ref()), "2026-10-10");
    let status = s.service.status().unwrap();
    assert_eq!(status.cloud_state, CloudState::Uploaded, "{status:?}");
    assert_eq!(status.queue_len, 0);
    assert_eq!(status.cloud_fresh_day.as_deref(), Some("2026-10-10"));
    if let Some(CloudOutcome::Uploaded { uploaded_at, .. }) = &report.cloud {
        assert_eq!(status.last_cloud_at.as_ref(), Some(uploaded_at));
    }
    assert_eq!(s.cloud_names().len(), 1);
}

/// Umar, 04-12-2026: while the copy is on its way the screen must not say it waits for the
/// internet. The state, the count and the list row all say "uploading", with one row for it.
#[test]
fn while_the_copy_is_sent_the_screens_say_uploading_not_waiting() {
    let s = shop();
    s.receive("10-10-2026", "100");
    let during = Arc::new(Mutex::new(Vec::new()));
    let heard = Arc::new(Mutex::new(Vec::new()));
    let service = Arc::downgrade(&s.service);
    let seen = Arc::clone(&during);
    assert!(
        s.cloud
            .look
            .set(Box::new(move |key| {
                let Some(service) = service.upgrade() else {
                    return;
                };
                let status = service.status().unwrap();
                let rows = service
                    .list(&BackupListInput {
                        kind: Some(BackupKind::Cloud),
                        offset: 0,
                        limit: 100,
                        show_other_shops: false,
                    })
                    .unwrap()
                    .rows;
                let row_states: Vec<RowStatus> = rows.iter().map(|r| r.status).collect();
                seen.lock().unwrap().push((
                    key.ends_with(".json"),
                    status.cloud_state,
                    status.queue_len,
                    status.cloud_failure,
                    row_states,
                ));
            }))
            .is_ok()
    );
    let service = Arc::downgrade(&s.service);
    let told = Arc::clone(&heard);
    s.service.on_change(move || {
        if let Some(service) = service.upgrade() {
            told.lock()
                .unwrap()
                .push(service.status().unwrap().cloud_state);
        }
    });

    let report = s.back_up_now();
    assert_eq!(uploaded_day(report.cloud.as_ref()), "2026-10-10");

    let during = during.lock().unwrap();
    // The bundle, then its label.
    assert_eq!(during.len(), 2, "{during:?}");
    for (label, state, queue_len, failure, rows) in during.iter() {
        assert_eq!(*state, CloudState::Uploading, "label {label}");
        assert_eq!(*queue_len, 0, "label {label}");
        assert!(failure.is_none(), "label {label}");
        assert_eq!(rows, &[RowStatus::Uploading], "label {label}");
    }
    let heard = heard.lock().unwrap();
    assert!(heard.contains(&CloudState::Uploading), "{heard:?}");
    assert!(!heard.contains(&CloudState::Waiting), "{heard:?}");
    assert_eq!(heard.last(), Some(&CloudState::Uploaded), "{heard:?}");
}

/// PRD FR-20.3: no internet is not a failure. The copy waits, and the next "back up now" with
/// the internet back sends the day's newest copy and leaves nothing waiting.
#[test]
fn no_internet_says_waiting_and_the_next_run_sends_it() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.cloud.inner.set_offline(true);
    let report = s.back_up_now();
    assert_eq!(
        report.cloud,
        Some(CloudOutcome::WaitingForInternet {
            shop_day: Some("2026-10-10".into())
        })
    );
    let status = s.service.status().unwrap();
    assert_eq!(status.cloud_state, CloudState::Waiting, "{status:?}");
    assert_eq!(status.queue_len, 1);
    assert_eq!(
        status.cloud_failure.unwrap().reason,
        Some(CloudReason::Offline)
    );

    s.cloud.inner.set_offline(false);
    s.later(1);
    s.receive("10-10-2026", "250");
    let report = s.back_up_now();
    assert_eq!(uploaded_day(report.cloud.as_ref()), "2026-10-10");
    let status = s.service.status().unwrap();
    assert_eq!(status.cloud_state, CloudState::Uploaded, "{status:?}");
    assert_eq!(status.queue_len, 0);
    assert!(status.errors.is_empty(), "{:?}", status.errors);
    assert_eq!(s.cloud_names().len(), 1, "one copy a day");
}

/// A copy of an earlier day that still waits is sent in the same run, after the new one.
#[test]
fn a_waiting_copy_of_an_earlier_day_is_sent_in_the_same_run() {
    let s = shop();
    s.receive("10-10-2026", "100");
    s.cloud.inner.set_offline(true);
    s.back_up_now();
    s.cloud.inner.set_offline(false);
    s.later(24);
    s.receive("11-10-2026", "250");

    let order = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&order);
    assert!(
        s.cloud
            .look
            .set(Box::new(move |key| {
                if key.ends_with(".mbk") {
                    seen.lock().unwrap().push(key.to_owned());
                }
            }))
            .is_ok()
    );
    let report = s.back_up_now();
    assert_eq!(uploaded_day(report.cloud.as_ref()), "2026-10-11");
    let order = order.lock().unwrap();
    assert_eq!(order.len(), 2, "{order:?}");
    assert!(order[0].ends_with("_20261011.mbk"), "new first: {order:?}");
    assert!(order[1].ends_with("_20261010.mbk"), "{order:?}");
    assert_eq!(s.cloud_names().len(), 2);
    let status = s.service.status().unwrap();
    assert_eq!(status.cloud_state, CloudState::Uploaded, "{status:?}");
    assert_eq!(status.queue_len, 0);
    assert_eq!(status.cloud_fresh_day.as_deref(), Some("2026-10-11"));
}

/// The cloud says no (wrong keys): a failure with its reason, not "waiting for the internet".
#[test]
fn a_refused_upload_fails_with_its_reason() {
    let s = shop();
    s.receive("10-10-2026", "100");
    *s.cloud.refuse.lock().unwrap() = Some(CloudError::Refused("AccessDenied".into()));
    let report = s.back_up_now();
    assert_eq!(
        report.cloud,
        Some(CloudOutcome::Failed {
            code: BackupCode::ErrBackupCloudFailed,
            reason: Some(CloudReason::Refused),
        })
    );
    let status = s.service.status().unwrap();
    assert_eq!(status.cloud_state, CloudState::Failed, "{status:?}");
    assert_eq!(status.queue_len, 1, "it is not lost");

    // "Try again" says the same, then says uploaded once the keys are right.
    let again = s.service.retry_now().unwrap();
    assert!(matches!(
        again.cloud,
        Some(CloudOutcome::Failed {
            reason: Some(CloudReason::Refused),
            ..
        })
    ));
    *s.cloud.refuse.lock().unwrap() = None;
    let again = s.service.retry_now().unwrap();
    assert_eq!(uploaded_day(again.cloud.as_ref()), "2026-10-10");
    // Nothing waits any more, so there is nothing to say.
    assert!(s.service.retry_now().unwrap().cloud.is_none());
}

/// A copy that cannot be made says why.
#[test]
fn no_backup_key_fails_with_its_code() {
    let s = shop_without_key();
    s.receive("10-10-2026", "100");
    let report = s.back_up_now();
    assert_eq!(
        report.cloud,
        Some(CloudOutcome::Failed {
            code: BackupCode::ErrBackupKeyNotSet,
            reason: None,
        })
    );
}

/// With the cloud off there is no cloud outcome, and the runs the app starts by itself have none.
#[test]
fn the_outcome_is_only_for_a_cloud_copy_the_owner_asked_for() {
    let s = shop();
    s.receive("10-10-2026", "100");
    assert!(s.service.run(Scope::ALL).unwrap().cloud.is_none());
    let local_only = s.service.back_up_now(Scope::LOCAL_ONLY).unwrap();
    assert!(local_only.cloud.is_none());
}
