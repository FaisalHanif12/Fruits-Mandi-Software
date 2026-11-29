//! The روزنامچہ page (PRD FR-19.18, plan 103). Needs the signed-in Owner. Read only; the print
//! writes only its audit row. The page shows every journal line, as R11 does.

use mandi_reports::roznamcha::{
    self, RoznamchaDay, RoznamchaDayInput, RoznamchaPrintData, RoznamchaPrintInput,
};
use mandi_services::auth;
use mandi_services::core::printing::PrintOutcome;

use super::reports_engine::engine_error;
use super::run;
use crate::error::UiError;
use crate::print_report::{PrintRoznamchaInput, run_roznamcha};

/// One day of the books: the top of the day (cash, entries by type, the balance check) and one
/// page of entry blocks with their lines. Errors: `ERR_DATE_INVALID` or `ERR_DATE_IN_FUTURE` on
/// `date`; `ERR_NOT_A_NUMBER` on `filters.number`; `ERR_NOT_FOUND` on
/// `filters.party.account_id`; `ERR_OUT_OF_RANGE` on `limit`.
#[tauri::command]
pub async fn roznamcha_day<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: RoznamchaDayInput,
) -> Result<RoznamchaDay, UiError> {
    run(app, "roznamcha_day", move |ctx| {
        auth::require(ctx)?;
        roznamcha::day(ctx.db(), &input).map_err(engine_error)
    })
    .await
}

/// The print data of the روزنامچہ of a day: every block of the filter, formatted in the print
/// language, with the shared header and footer. Errors as `roznamcha_day`.
#[tauri::command]
pub async fn roznamcha_print_data<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: RoznamchaPrintInput,
) -> Result<RoznamchaPrintData, UiError> {
    run(app, "roznamcha_print_data", move |ctx| {
        auth::require(ctx)?;
        roznamcha::print_data(ctx.db(), &input).map_err(engine_error)
    })
    .await
}

/// Prints the روزنامچہ of a day on the printer of Settings, or saves it as a PDF named
/// `roznamcha-<YYYYMMDD>-<language>.pdf` (the day printed on, not the day shown). The print route
/// is `print=roznamcha`; its data is `roznamcha_print_data`. Errors: as that command, the copies
/// codes on `copies`, `ERR_PRINT_WINDOWS_ONLY`, `ERR_PRINTER_NOT_FOUND`, `ERR_PRINT_FAILED`.
#[tauri::command]
pub async fn roznamcha_print<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: PrintRoznamchaInput,
) -> Result<PrintOutcome, UiError> {
    run_roznamcha(app, input).await
}
