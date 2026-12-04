//! Tauri commands, one file per module (Tech Stack 5.4).
//! Each command: check sign-in, parse, call one service, return a typed result (Code Standards B2).

pub mod accounts;
pub mod app;
pub mod assist;
pub mod auth;
pub mod bikri;
pub mod capital;
pub mod cashbook;
pub mod chukta;
pub mod day;
pub mod dead;
pub mod drafts;
pub mod expenses;
pub mod fruit;
pub mod gardens;
pub mod general;
pub mod khata;
pub mod lent;
pub mod masters;
pub mod partners;
pub mod party_ledgers;
pub mod purchases;
pub mod reports;
pub mod rules;
pub mod search;
pub mod settings;
pub mod translit;
pub mod trips;
pub mod ventures;
pub mod vouchers;
pub mod windows;
// Run B, plan 18 (append-only block).
pub mod backup;
// Run B, plan 20 (append-only block).
pub mod reports_engine;
// Run B, plan 20, step B3 (append-only block).
// Run B, plan 21 (append-only block).
pub mod analytics;
// Run B, plan 22 (append-only block).
pub mod audit;
pub mod export;
pub mod health;
pub mod month;
pub mod settings_day;
pub mod support;
pub mod updates;
// Run B, plan 19 (append-only block).
pub mod dashboard;
pub mod screen_prefs;
// Run B, D5 round 14 (append-only block).
pub mod report_print;
// Plan 44 (append-only block).
pub mod edit;
pub mod partner_code;
pub(crate) mod partner_gate;
// Plan 48, ask the app (append-only block).
pub mod assistant;
// Plan 56, restore on a new computer (append-only block).
pub mod backup_first_run;
// Plan 103, the روزنامچہ page (append-only block).
pub mod roznamcha;

use std::fmt;

use mandi_services::core::hours::AfterHoursPass;
use mandi_services::{Context, ServiceError};

use crate::error::UiError;
use crate::runner::run_blocking;
use crate::state::AppState;

/// Stands in for a secret in a `Debug` print, so a password can never reach a log by accident
/// (Code Standards S2, NFR-OBS-2).
pub(crate) struct Hidden;

impl fmt::Debug for Hidden {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[hidden]")
    }
}

/// Runs one command body on a worker thread with the services context (Code Standards 5.6).
/// The body does the sign-in check first (`auth::require`), then one service call. A panic or a
/// service failure becomes a `UiError`; nothing here can close the app.
pub(crate) async fn run<R, T, F>(
    app: tauri::AppHandle<R>,
    name: &'static str,
    body: F,
) -> Result<T, UiError>
where
    R: tauri::Runtime,
    T: Send + 'static,
    F: FnOnce(&Context) -> Result<T, ServiceError> + Send + 'static,
{
    let state = AppState::of(&app)?;
    let handle = app.clone();
    run_blocking(name, move || {
        let ctx = state.context()?;
        crate::backup_runtime::forget_writes();
        let done = body(&ctx).map_err(|error| {
            // A save refused on a closed day goes to the audit log (PRD FR-21.3 v1.61).
            mandi_services::audit::note_refused_save(&ctx, name, &error);
            UiError::from(error)
        });
        crate::backup_runtime::announce_writes(&handle);
        done
    })
    .await
}

/// [`run`] for a command that saves an entry: the pass the screen sent for a save outside the shop
/// hours (PRD FR-21.5) is checked and in scope for this one call only, and outside the hours with
/// no pass the command is refused at once (`mandi_services::hours`; each save checks again inside
/// its transaction).
pub(crate) async fn run_save<R, T, F>(
    app: tauri::AppHandle<R>,
    name: &'static str,
    after_hours: Option<AfterHoursPass>,
    body: F,
) -> Result<T, UiError>
where
    R: tauri::Runtime,
    T: Send + 'static,
    F: FnOnce(&Context) -> Result<T, ServiceError> + Send + 'static,
{
    run(app, name, move |ctx| {
        // The pass is checked first; it is in scope until the body ends.
        let _pass = mandi_services::hours::enter(ctx, after_hours)?;
        mandi_services::hours::ask_first(ctx)?;
        body(ctx)
    })
    .await
}

/// [`run_save`] for a command whose own box can be the late-save pass (a voucher edit's reason and
/// sign, a garden's rent change): its save asks inside, after reading that box.
pub(crate) async fn run_save_with_box<R, T, F>(
    app: tauri::AppHandle<R>,
    name: &'static str,
    after_hours: Option<AfterHoursPass>,
    body: F,
) -> Result<T, UiError>
where
    R: tauri::Runtime,
    T: Send + 'static,
    F: FnOnce(&Context) -> Result<T, ServiceError> + Send + 'static,
{
    run(app, name, move |ctx| {
        let _pass = mandi_services::hours::enter(ctx, after_hours)?;
        body(ctx)
    })
    .await
}
