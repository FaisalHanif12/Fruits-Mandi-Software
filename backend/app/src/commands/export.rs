//! The Excel export commands (plan 22 round 10, PRD FR-18.4, FR-19.3, NFR-SEC-13, NFR-SPD-17).
//! Every command needs the signed-in Owner (NFR-SEC-4). They only read the books; the one thing
//! written is the file the Owner chose.
//!
//! The work is in `mandi_reports::export`. It reads every row of the filter (never a page) and
//! writes a sheet in the language asked for. It runs on a worker thread, so the window never
//! waits, and it tells the screen how far it has come with the event `export-progress` (one
//! event for the reading, one for every 500 rows written, one at the end). The screen picks its
//! own `job_id`, which comes back in every event, so two exports never mix.
//!
//! Example: `reports_export_excel` with `{ job_id: "j1", id: "R18", language: "en", path:
//! "C:\\Users\\Owner\\trial.xlsx" }` answers `{ path, size_bytes, rows }` after the events
//! `reading`, `writing` (0 of 17), `writing` (17 of 17) and `done`.

use mandi_reports::dashboard::{
    BuyerDuesPrintInput, CashSalesDayPrintInput, CashSalesMonthPrintInput, CommissionPrintInput,
    LentOpenPrintInput, SalesPrintInput, SellerDuesPrintInput, TotalDuesPrintInput,
    TotalWorthPrintInput, buyer_dues_spec, cash_sales_day_spec, cash_sales_month_spec,
    commission_month_spec, lent_open_spec, sales_period_spec, seller_dues_spec, total_dues_spec,
    total_worth_spec,
};
use mandi_reports::export::{
    AnalyticsExportInput, BikriListExportInput, ExcelExported, ExportProgress, ExportStage,
    ReportExportInput, export_analytics, export_bikri_list, export_report, export_report_page,
    export_table,
};
use mandi_reports::reports::{
    AdhariSheetPrintInput, CollectionSheetPrintInput, ReportId, adhari_sheet_spec,
    collection_sheet_spec, partner_statement_month_spec,
};
use mandi_reports::roznamcha::{RoznamchaPrintInput, excel_spec};
use mandi_services::ServiceError;
use mandi_services::core::error::ErrorCode;
use mandi_services::core::statement::{
    PartnersStatementMonthInput, PartnersStatementMonthPrintInput,
};
use mandi_services::{auth, bikri, partner_code, partners};
use serde::{Deserialize, Serialize};
use tauri::Emitter;
use ts_rs::TS;

use super::partner_gate;
use super::reports_engine::{engine_error, statement_all};
use super::run;
use crate::error::UiError;

/// The event the screen listens to.
pub const PROGRESS_EVENT: &str = "export-progress";

/// The longest job id the screen may send.
const MAX_JOB_ID: usize = 64;

/// The input of `reports_export_excel`: the export plus the screen's job id.
#[derive(Debug, Clone, Deserialize, TS)]
pub struct ReportsExportRequest {
    /// An id the screen picks (letters, digits, `-` and `_`, at most 64) to match the events.
    pub job_id: String,
    /// The report, filters, language and path.
    #[serde(flatten)]
    #[ts(flatten)]
    pub export: ReportExportInput,
}

/// The input of `analytics_export_excel`.
#[derive(Debug, Clone, Deserialize, TS)]
pub struct AnalyticsExportRequest {
    /// An id the screen picks to match the events.
    pub job_id: String,
    /// The view, filters, language and path.
    #[serde(flatten)]
    #[ts(flatten)]
    pub export: AnalyticsExportInput,
}

/// The input of `bikri_list_export_excel`: the export plus the screen's job id.
#[derive(Debug, Clone, Deserialize, TS)]
pub struct BikriListExportRequest {
    /// An id the screen picks (letters, digits, `-` and `_`, at most 64) to match the events.
    pub job_id: String,
    /// The window, the filters, the language and the path.
    #[serde(flatten)]
    #[ts(flatten)]
    pub export: BikriListExportInput,
}

/// The table to export as a sheet (plan 76): the same filter the screen and its print have, with the
/// language of the sheet inside it. The paper is not used.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TableExportSource {
    /// One month of the commission page (point 7). The partner columns only when the partner
    /// section is open.
    CommissionMonth(CommissionPrintInput),
    /// The sales of a period (plan 83, PRD FR-9.9).
    SalesPeriod(SalesPrintInput),
    /// The buyers who owe (point 9).
    BuyerDues(BuyerDuesPrintInput),
    /// The sellers with a balance (plan 79 item 2a).
    SellerDues(SellerDuesPrintInput),
    /// The four parts of کل اگراہی (plan 79 item 2b).
    TotalDues(TotalDuesPrintInput),
    /// کل مالیت: every row of money to have and money to give (plan 100, PRD FR-9.10).
    TotalWorth(TotalWorthPrintInput),
    /// The people who borrowed and still owe (plan 79 item 3).
    LentOpen(LentOpenPrintInput),
    /// The sellers with an open advance (plan 79 item 3).
    AdvancesOpen(mandi_services::core::vouchers::AdvancesReportPrintInput),
    /// One month of cash sales (plan 79 item 2c).
    CashSalesMonth(CashSalesMonthPrintInput),
    /// One day of cash sales (plan 79 item 2c).
    CashSalesDay(CashSalesDayPrintInput),
    /// The اگراہی sheet of a day (point 2).
    CollectionSheet(CollectionSheetPrintInput),
    /// The ادھاری تفصیل sheet of a day, the buyers-only sheet of R5 (PRD v1.43, plan 80 Q-R5-2).
    AdhariSheet(AdhariSheetPrintInput),
    /// One month of a partner's statement (point 11). Behind the partner code.
    PartnerStatementMonth(PartnersStatementMonthPrintInput),
    /// The روزنامچہ of a day, every block of the filter (plan 103, PRD FR-19.18). Open, as the
    /// page is. The paper is not used.
    Roznamcha(RoznamchaPrintInput),
}

/// The input of `tables_export_excel`.
#[derive(Debug, Clone, Deserialize, TS)]
pub struct TablesExportRequest {
    /// An id the screen picks (letters, digits, `-` and `_`, at most 64) to match the events.
    pub job_id: String,
    /// Where to save: an absolute path ending in `.xlsx`, in a folder that exists.
    pub path: String,
    /// The table and its filter.
    pub source: TableExportSource,
}

/// The payload of the event `export-progress`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ExportProgressEvent {
    /// The job id the screen sent.
    pub job_id: String,
    /// The step: `reading`, `writing` or `done`.
    pub stage: ExportStage,
    /// Rows written so far.
    #[ts(type = "number")]
    pub done: u64,
    /// Rows to write. 0 while the rows are still being read.
    #[ts(type = "number")]
    pub total: u64,
}

fn check_job_id(job_id: &str) -> Result<(), ServiceError> {
    let good = !job_id.is_empty()
        && job_id.len() <= MAX_JOB_ID
        && job_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if good {
        Ok(())
    } else {
        Err(ServiceError::reject_field(
            ErrorCode::ErrOutOfRange,
            "job_id",
        ))
    }
}

/// Sends one progress event. A screen that is not listening is not a problem.
fn emit<R: tauri::Runtime>(app: &tauri::AppHandle<R>, job_id: &str, progress: ExportProgress) {
    let event = ExportProgressEvent {
        job_id: job_id.to_owned(),
        stage: progress.stage,
        done: progress.done,
        total: progress.total,
    };
    if let Err(error) = app.emit(PROGRESS_EVENT, event) {
        tracing::debug!("export progress event: {error}");
    }
}

/// Saves a report as an `.xlsx` file with every row of the filter (PRD FR-19.3).
#[tauri::command]
pub async fn reports_export_excel<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: ReportsExportRequest,
) -> Result<ExcelExported, UiError> {
    let handle = app.clone();
    run(app, "reports_export_excel", move |ctx| {
        auth::require(ctx)?;
        let mut input = input;
        partner_gate::report(ctx, input.export.id, &mut input.export.filters)?;
        check_job_id(&input.job_id)?;
        let job = input.job_id.clone();
        // R31, the partner statement, is put together by the services (see `reports_engine`).
        if input.export.id == ReportId::R31 {
            let page = statement_all(ctx, &input.export.filters)?;
            return export_report_page(ctx.db(), &page, &input.export, &mut |p| {
                emit(&handle, &job, p);
            })
            .map_err(engine_error);
        }
        export_report(ctx.db(), &input.export, &mut |p| emit(&handle, &job, p))
            .map_err(engine_error)
    })
    .await
}

/// Saves one of the tables of plan 76 as an `.xlsx` file with every row of its filter: the
/// commission month, the buyer dues, the اگراہی sheet or a month of a partner's statement (PRD
/// FR-19.3, FR-19.11). The sheet is made from the same table as the print, so the two agree.
/// The partner columns of the commission month stay out while the partner section is locked, and
/// the partner statement is refused then (PRD FR-17.11).
#[tauri::command]
pub async fn tables_export_excel<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: TablesExportRequest,
) -> Result<ExcelExported, UiError> {
    let handle = app.clone();
    run(app, "tables_export_excel", move |ctx| {
        auth::require(ctx)?;
        check_job_id(&input.job_id)?;
        let job = input.job_id.clone();
        let (spec, language) = match &input.source {
            TableExportSource::CommissionMonth(i) => {
                let show_partners = !partner_code::is_locked(ctx)?;
                (
                    commission_month_spec(ctx.db(), i, show_partners).map_err(engine_error)?,
                    i.language,
                )
            }
            TableExportSource::SalesPeriod(i) => (
                sales_period_spec(ctx.db(), i).map_err(engine_error)?,
                i.language,
            ),
            TableExportSource::BuyerDues(i) => (
                buyer_dues_spec(ctx.db(), i).map_err(engine_error)?,
                i.language,
            ),
            TableExportSource::SellerDues(i) => (
                seller_dues_spec(ctx.db(), i).map_err(engine_error)?,
                i.language,
            ),
            TableExportSource::TotalDues(i) => (
                total_dues_spec(ctx.db(), i).map_err(engine_error)?,
                i.language,
            ),
            TableExportSource::TotalWorth(i) => (
                total_worth_spec(ctx.db()).map_err(engine_error)?,
                i.language,
            ),
            TableExportSource::LentOpen(i) => (
                lent_open_spec(ctx.db(), i).map_err(engine_error)?,
                i.language,
            ),
            TableExportSource::AdvancesOpen(i) => {
                (super::vouchers::advances_table(ctx, i)?, i.language)
            }
            TableExportSource::CashSalesMonth(i) => (
                cash_sales_month_spec(ctx.db(), i).map_err(engine_error)?,
                i.language,
            ),
            TableExportSource::CashSalesDay(i) => (
                cash_sales_day_spec(ctx.db(), i).map_err(engine_error)?,
                i.language,
            ),
            TableExportSource::CollectionSheet(i) => (
                collection_sheet_spec(ctx.db(), i).map_err(engine_error)?,
                i.language,
            ),
            TableExportSource::AdhariSheet(i) => (
                adhari_sheet_spec(ctx.db(), i).map_err(engine_error)?,
                i.language,
            ),
            TableExportSource::Roznamcha(i) => {
                (excel_spec(ctx.db(), i).map_err(engine_error)?, i.language)
            }
            TableExportSource::PartnerStatementMonth(i) => {
                partner_code::require_unlocked(ctx)?;
                let month = partners::statement_month(
                    ctx,
                    &PartnersStatementMonthInput {
                        partner_id: i.partner_id,
                        month: i.month.clone(),
                    },
                )?;
                (partner_statement_month_spec(&month, i.language), i.language)
            }
        };
        export_table(ctx.db(), &spec, language, &input.path, &mut |p| {
            emit(&handle, &job, p);
        })
        .map_err(engine_error)
    })
    .await
}

/// Saves پچھلی بکری as an `.xlsx` file with every row of today's section and of the window, a bold
/// heading for each day and the totals row (PRD FR-12.46, FR-19.3, plan 72 P8). Follows the screen's
/// filters or the switch "show every بکری".
#[tauri::command]
pub async fn bikri_list_export_excel<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: BikriListExportRequest,
) -> Result<ExcelExported, UiError> {
    let handle = app.clone();
    run(app, "bikri_list_export_excel", move |ctx| {
        auth::require(ctx)?;
        check_job_id(&input.job_id)?;
        let job = input.job_id.clone();
        let whole = bikri::list_whole(ctx, &input.export.list)?;
        export_bikri_list(ctx.db(), &whole, &input.export, &mut |p| {
            emit(&handle, &job, p);
        })
        .map_err(engine_error)
    })
    .await
}

/// Saves an analytics view as an `.xlsx` file with every row (PRD FR-18.4).
#[tauri::command]
pub async fn analytics_export_excel<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AnalyticsExportRequest,
) -> Result<ExcelExported, UiError> {
    let handle = app.clone();
    run(app, "analytics_export_excel", move |ctx| {
        auth::require(ctx)?;
        let mut input = input;
        partner_gate::analytics(ctx, input.export.view, &mut input.export.filters)?;
        check_job_id(&input.job_id)?;
        let job = input.job_id.clone();
        export_analytics(ctx.db(), &input.export, &mut |p| emit(&handle, &job, p))
            .map_err(engine_error)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_id_is_short_and_plain() {
        assert!(check_job_id("export-1_a").is_ok());
        for bad in ["", "a b", "x/y", &"a".repeat(65), "اردو"] {
            assert!(check_job_id(bad).is_err(), "{bad}");
        }
    }
}
