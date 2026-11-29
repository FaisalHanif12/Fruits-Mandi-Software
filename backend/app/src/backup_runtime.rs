//! The running backup (plan 18): the service the commands use, the scheduler thread that makes
//! the 15-minute and daily copies, and the copy at exit (PRD FR-20.2, FR-20.3, FR-20.6).
//!
//! The service is made once at start-up, when the data file opened, and managed by Tauri. If the
//! data file did not open there is no service and every backup command answers `ERR_INTERNAL`
//! (the screen already shows the data error from `app_data_status`).

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::Duration;

use mandi_backup::api::BackupStatus;
use mandi_backup::run::Scope;
use mandi_backup::service::{BackupConfig, BackupParts, BackupService};
use serde::Serialize;
use tauri::{Emitter, Manager};

use crate::error::UiError;
use crate::state::AppState;

/// How often the scheduler looks at what is due.
const TICK: Duration = Duration::from_secs(30);
/// How long the app waits for the copy at exit before it closes anyway (a copy that is still
/// uploading is not lost: it is in the outbox and goes on at the next start).
const EXIT_WAIT: Duration = Duration::from_secs(120);
/// The event the screen listens to while the copy at exit runs.
pub const EXIT_EVENT: &str = "backup-exit";
/// The event the screen listens to while the missed copy of an earlier day is made.
pub const CATCH_UP_EVENT: &str = "backup-catch-up";
/// The event with the new backup status, sent whenever it changes (plan 104 Section 10).
pub const STATE_EVENT: &str = "backup_state_changed";

/// The service, managed by Tauri.
#[derive(Clone)]
pub struct BackupRuntime {
    service: Arc<BackupService>,
    stop: Arc<AtomicBool>,
}

impl BackupRuntime {
    /// A runtime for a service. Tests give a service with a folder for the cloud and secrets in
    /// memory.
    pub fn new(service: Arc<BackupService>) -> Self {
        Self {
            service,
            stop: Arc::new(AtomicBool::new(false)),
        }
    }

    /// The service.
    pub fn service(&self) -> &Arc<BackupService> {
        &self.service
    }

    /// Watches the backups and the saves. After every change the status goes to the screens, when
    /// it differs from the one sent last, so the status bar turns from red to green by itself
    /// (plan 104 Section 10). And every write of the data, whichever command makes it, first
    /// makes the missed copy of an earlier day (PRD FR-20.3, plan 104 Section 15 #12).
    pub fn watch<R: tauri::Runtime>(&self, app: tauri::AppHandle<R>) {
        let handle = app.clone();
        self.service.db().set_before_write(move || {
            WROTE.set(true);
            if let Ok(runtime) = BackupRuntime::of(&handle) {
                runtime.catch_up(&handle);
            }
        });
        let service = Arc::downgrade(&self.service);
        let sent: Mutex<Option<BackupStatus>> = Mutex::new(None);
        self.service.on_change(move || {
            let Some(service) = service.upgrade() else {
                return;
            };
            // Held while the status is read and sent, so an older one never goes after a newer.
            let mut sent = sent.lock().unwrap_or_else(PoisonError::into_inner);
            match service.status() {
                Ok(status) if sent.as_ref() != Some(&status) => {
                    app.emit(STATE_EVENT, &status).ok();
                    *sent = Some(status);
                }
                Ok(_) => {}
                Err(error) => tracing::warn!("cannot read the backup status: {error}"),
            }
        });
    }

    /// The real runtime for the open data file: the Credential Manager, S3, the real disk. The
    /// backups folder is `backups` next to the `data` folder.
    pub fn real(state: &AppState, app_version: &str) -> Result<Self, UiError> {
        let db = state.db()?;
        let backups_dir = db
            .path()
            .parent()
            .and_then(std::path::Path::parent)
            .map_or_else(
                || std::path::PathBuf::from("backups"),
                |root| root.join("backups"),
            );
        let config = BackupConfig {
            backups_dir,
            app_version: app_version.to_owned(),
        };
        // The readable pack gets its spreadsheets from the report engine (PRD FR-20.5).
        let parts = BackupParts {
            pack: Arc::new(crate::sheet_pack::SheetPack::new(Arc::clone(db.clock()))),
            ..BackupParts::real()
        };
        Ok(Self::new(Arc::new(BackupService::new(db, config, parts))))
    }

    /// The runtime the app manages.
    ///
    /// # Errors
    /// `ERR_INTERNAL` when the app has none (the data file did not open).
    pub fn of<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<Self, UiError> {
        app.try_state::<BackupRuntime>()
            .map(|runtime| runtime.inner().clone())
            .ok_or_else(|| UiError::internal("the backup is not started"))
    }

    /// Starts the scheduler on its own thread. It looks every 30 seconds and runs what is due.
    /// A failure or a panic in one round is logged and the next round goes on.
    pub fn start_scheduler(&self) {
        let runtime = self.clone();
        let spawned = std::thread::Builder::new()
            .name("mandi-backup-scheduler".to_owned())
            .spawn(move || {
                loop {
                    // Sleep in short steps, so a stop is heard at once.
                    let mut waited = Duration::ZERO;
                    while waited < TICK {
                        if runtime.stop.load(Ordering::SeqCst) {
                            return;
                        }
                        std::thread::sleep(Duration::from_secs(1));
                        waited += Duration::from_secs(1);
                    }
                    let round = catch_unwind(AssertUnwindSafe(|| runtime.service.tick()));
                    // The colours also change with time alone (an entry now over 24 hours).
                    runtime.service.announce();
                    match round {
                        Ok(Ok(reports)) => {
                            for report in reports {
                                tracing::info!(
                                    results = report.results.len(),
                                    "scheduled backup done"
                                );
                            }
                        }
                        Ok(Err(error)) => tracing::warn!("scheduled backup: {error}"),
                        Err(_) => tracing::error!("scheduled backup panicked"),
                    }
                }
            });
        if let Err(error) = spawned {
            tracing::error!("cannot start the backup scheduler: {error}");
        }
    }

    /// The missed copy of an earlier day (PRD FR-20.3 v1.62, plan 104): every write calls this
    /// before it happens. The caller waits only while the snapshot is taken (the screen shows
    /// "پچھلے دن کا بیک اپ بن رہا ہے" from the `backup-catch-up` event); the check and the upload
    /// go on a thread. A snapshot that fails never stops the save.
    pub fn catch_up<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>) {
        if !self.service.catch_up_due() {
            return;
        }
        app.emit(CATCH_UP_EVENT, CatchUpProgress { phase: "running" })
            .ok();
        let taken = self.service.catch_up_snapshot();
        let phase = if taken.is_err() { "failed" } else { "done" };
        app.emit(CATCH_UP_EVENT, CatchUpProgress { phase }).ok();
        let Ok(Some(pending)) = taken else {
            return;
        };
        let service = Arc::clone(&self.service);
        let spawned = std::thread::Builder::new()
            .name("mandi-backup-catch-up".to_owned())
            .spawn(move || {
                service.finish_catch_up(pending);
            });
        if let Err(error) = spawned {
            // The snapshot waits in its folder and is finished at the next round.
            tracing::error!("cannot finish the missed copy now: {error}");
        }
    }

    /// [`BackupRuntime::catch_up`] when the app opens, without holding up the window.
    pub fn catch_up_at_start<R: tauri::Runtime>(&self, app: tauri::AppHandle<R>) {
        let runtime = self.clone();
        let spawned = std::thread::Builder::new()
            .name("mandi-backup-start".to_owned())
            .spawn(move || runtime.catch_up(&app));
        if let Err(error) = spawned {
            tracing::error!("cannot check for a missed copy: {error}");
        }
    }

    /// Stops the scheduler thread.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// Starts a copy to every place in the background, for example when a day is closed
    /// (PRD FR-21.1: closing a day starts the cloud copy). Day close itself lives in
    /// `services::day`; the late part of plan 22 calls this from the `day_close` command.
    pub fn run_in_background(&self) {
        let service = Arc::clone(&self.service);
        let spawned = std::thread::Builder::new()
            .name("mandi-backup-now".to_owned())
            .spawn(move || {
                if let Err(error) = service.run_automatic(Scope::ALL) {
                    tracing::warn!("backup after day close: {error}");
                }
            });
        if let Err(error) = spawned {
            tracing::error!("cannot start the backup: {error}");
        }
    }
}

thread_local! {
    /// True once this thread wrote to the data since [`forget_writes`].
    static WROTE: Cell<bool> = const { Cell::new(false) };
}

/// Starts looking for a write by this thread.
pub(crate) fn forget_writes() {
    WROTE.set(false);
}

/// After a command that wrote: the new entry can make the day's cloud copy out of date, so the
/// status is sent again at once (plan 104 Section 10).
pub(crate) fn announce_writes<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if WROTE.replace(false)
        && let Ok(runtime) = BackupRuntime::of(app)
    {
        runtime.service().announce();
    }
}

/// What the screen hears while the missed copy of an earlier day is made.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct CatchUpProgress {
    /// `running` while the snapshot is taken (saves wait), then `done` or `failed`.
    pub phase: &'static str,
}

/// What the screen hears while the copy at exit runs.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct ExitProgress {
    /// `running` while the copy is made, then `done`.
    pub phase: &'static str,
}

/// Makes the copy at exit (FR-20.3) when the main window is closed: the first close request is
/// held, the copy runs on a thread (the screen shows progress from the `backup-exit` event), and
/// the window closes when the copy is done or after two minutes, whichever comes first.
pub fn hold_close_for_backup<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    window: &tauri::WebviewWindow<R>,
) {
    let done = Arc::new(AtomicBool::new(false));
    let handle = app.clone();
    let closing = window.clone();
    window.on_window_event(move |event| {
        let tauri::WindowEvent::CloseRequested { api, .. } = event else {
            return;
        };
        if done.swap(true, Ordering::SeqCst) {
            return;
        }
        let Ok(runtime) = BackupRuntime::of(&handle) else {
            return;
        };
        api.prevent_close();
        runtime.stop();
        let app = handle.clone();
        let window = closing.clone();
        let worker = std::thread::Builder::new()
            .name("mandi-backup-exit".to_owned())
            .spawn(move || {
                app.emit(EXIT_EVENT, ExitProgress { phase: "running" }).ok();
                let (tx, rx) = mpsc::channel();
                let service = Arc::clone(runtime.service());
                let copy = std::thread::spawn(move || {
                    let result = service.run_on_exit();
                    tx.send(()).ok();
                    result
                });
                if rx.recv_timeout(EXIT_WAIT).is_err() {
                    tracing::warn!("the copy at exit took too long, closing anyway");
                } else if let Ok(Err(error)) = copy.join() {
                    tracing::warn!("copy at exit: {error}");
                }
                app.emit(EXIT_EVENT, ExitProgress { phase: "done" }).ok();
                window.close().ok();
            });
        if let Err(error) = worker {
            tracing::error!("cannot start the copy at exit: {error}");
            closing.close().ok();
        }
    });
}
