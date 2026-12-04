//! Prints of a saved بکری: the print data, the print itself and the printer list (plan 14,
//! PRD FR-12.12, FR-7.36, FR-19.3 to FR-19.7). Every command needs the signed-in Owner
//! (NFR-SEC-13). The print data only reads (Code Standards B29).

use mandi_reports::print::{
    BikriPrintDataInput, CollectionPrintData, CollectionPrintDataInput, PrintData, PrintFrame,
    PrintFrameInput, VoucherPrintDataInput, bikri_print_data, collection_print_data, print_frame,
    voucher_print_data,
};
use mandi_reports::reports::{
    AdhariSheet, AdhariSheetInput, AdhariSheetPrintInput, CollectionSheet, CollectionSheetInput,
    CollectionSheetPrintInput, DaySlipsInput, DaySlipsPrintData, SalePrintData, TablePrintData,
    adhari_sheet, adhari_sheet_print_data, collection_sheet, collection_sheet_print_data,
    day_slips, sale_print, seller_bills,
};
use mandi_services::ServiceError;
use mandi_services::auth;
use mandi_services::core::error::ErrorCode;
use mandi_services::core::printing::{
    PrintCollectionInput, PrintInput, PrintOutcome, PrintVoucherInput,
};
use mandi_services::printing;

use super::reports_engine::engine_error;
use super::run;
use crate::error::UiError;
use crate::print_job;

/// The print data of one document of a saved بکری: the firm header in the print language, the
/// title and every label as a Fluent message ID, the lines and totals as stored and already
/// formatted for print, the amount in words, the paper class, `dir` and `lang`. One page per
/// seller (seller bill), or per buyer (buyer slips, a چکتا buyer included). Read only.
/// Errors: `ERR_NOT_FOUND` on `bikri_id`.
#[tauri::command]
pub async fn reports_bikri_print_data<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: BikriPrintDataInput,
) -> Result<PrintData, UiError> {
    run(app, "reports_bikri_print_data", move |ctx| {
        auth::require(ctx)?;
        bikri_print_data(ctx.db(), &input).map_err(print_job::reports_service_error)
    })
    .await
}

/// Prints the documents of a saved بکری on the printer of Settings, or saves each as a PDF named
/// `<document>-<number>-<language>.pdf`. Raises the print count of the بکری in the same
/// transaction as its audit row. Printing needs Windows. Errors: `ERR_NOT_FOUND` on `bikri_id`,
/// `ERR_REQUIRED` on `docs`, the copies codes on `copies`, `ERR_PRINT_WINDOWS_ONLY` on any other
/// system, `ERR_PRINTER_NOT_FOUND` (value `printer`), `ERR_PRINT_FAILED`.
#[tauri::command]
pub async fn reports_print<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: PrintInput,
) -> Result<PrintOutcome, UiError> {
    print_job::run(app, input).await
}

/// The print data of the collection list of one day (اگراہی فہرست, PRD FR-15.6, FR-7.61; plan
/// 17e): the buyers planned for the day with their dues, by collector and then by city, each with
/// his short code, name with tag, phone, dues and oldest open bill, then the totals row, under the
/// shared header and footer (FR-19.13). Names, digits and dates are in the print language. Read
/// only. Errors: `ERR_NOT_FOUND` on `collector_staff_id` or `city_id`.
/// The list is the one `assist_collection_list` gives; its total is the total of this list, not
/// the shop's total اگراہی. A list whose rows do not add up to its totals is not printed.
#[tauri::command]
pub async fn reports_collection_print_data<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: CollectionPrintDataInput,
) -> Result<CollectionPrintData, UiError> {
    run(app, "reports_collection_print_data", move |ctx| {
        auth::require(ctx)?;
        // Two reads of the same value (accepted deviation from Code Standards B2, plan 17e).
        let (list, filters) = printing::collection_for_print_searching(
            ctx,
            input.collector_staff_id,
            input.city_id,
            input.search.as_deref(),
        )?;
        collection_print_data(ctx.db(), &list, &filters, input.language)
            .map_err(print_job::reports_service_error)
    })
    .await
}

/// Prints the collection list of one day on the printer of Settings, or saves it as a PDF named
/// `collection-list-<day as YYYYMMDD>-<language>.pdf` (plan 17e). The print is written to the
/// audit log. Printing needs Windows. Errors: as `reports_collection_print_data`, the copies codes
/// on `copies`, `ERR_PRINT_WINDOWS_ONLY` on any other system, `ERR_PRINTER_NOT_FOUND` (value
/// `printer`) and `ERR_PRINT_FAILED`. A day with no buyer on the list prints nothing and answers
/// an empty outcome.
#[tauri::command]
pub async fn reports_print_collection<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: PrintCollectionInput,
) -> Result<PrintOutcome, UiError> {
    print_job::run_collection(app, input).await
}

/// The shared header and footer of a print that is not a document of a بکری or a voucher, for
/// example the اگراہی فہرست (PRD FR-15.6, FR-19.13; plan 17e): the firm and mandi in the print
/// language, the contact persons (name in the print language and phone), the trade mark (null when
/// not set, so no empty box), the title and the facts, and the print time with the labels of
/// "Page x of y". Read only. Errors: `ERR_REQUIRED` on `title_id`.
#[tauri::command]
pub async fn reports_print_header<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: PrintFrameInput,
) -> Result<PrintFrame, UiError> {
    run(app, "reports_print_header", move |ctx| {
        auth::require(ctx)?;
        if input.title_id.trim().is_empty() {
            return Err(ServiceError::reject_field(
                ErrorCode::ErrRequired,
                "title_id",
            ));
        }
        print_frame(ctx.db(), &input).map_err(print_job::reports_service_error)
    })
    .await
}

/// The names of the printers installed on this computer, for the Printing settings. Empty on
/// any system but Windows. Read only.
#[tauri::command]
pub async fn reports_list_printers<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<Vec<String>, UiError> {
    run(app, "reports_list_printers", |ctx| {
        auth::require(ctx)?;
        print_job::list_printers().map_err(ServiceError::Data)
    })
    .await
}

/// The print data of the slip of one voucher (PRD FR-15.2): the firm header, the title and
/// every label as a Fluent message ID, the party, the amount and its words in the print
/// language, the paper class, `dir` and `lang`. One page. No line about how it was paid. Every
/// voucher kind has a slip (plan 112) but سرمایہ; a جنرل entry's page lists its journal lines.
/// Read only. Errors: `ERR_NOT_FOUND` on `voucher_id`; `ERR_OUT_OF_RANGE` on `voucher_id` for a
/// سرمایہ voucher.
#[tauri::command]
pub async fn reports_voucher_print_data<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: VoucherPrintDataInput,
) -> Result<PrintData, UiError> {
    run(app, "reports_voucher_print_data", move |ctx| {
        auth::require(ctx)?;
        voucher_print_data(ctx.db(), &input).map_err(print_job::reports_voucher_service_error)
    })
    .await
}

/// Prints the slip of a saved voucher on the printer of Settings, or saves it as a PDF named
/// `receipt-slip-<voucher id>-<language>.pdf` (the numbers of the three series repeat, the row id
/// does not). The print is written to the audit log (vouchers have no print count). Printing
/// needs Windows. Errors: as `reports_print`, with `ERR_NOT_FOUND` on `voucher_id`.
#[tauri::command]
pub async fn reports_print_voucher<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: PrintVoucherInput,
) -> Result<PrintOutcome, UiError> {
    print_job::run_voucher(app, input).await
}

/// One page of the اگراہی sheet of a day: every buyer who owed at the start or bought that day,
/// with previous due, today's bill, paid on the spot and total due, and the totals over all
/// (plan 76 point 2). Read only.
#[tauri::command]
pub async fn reports_collection_sheet<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: CollectionSheetInput,
) -> Result<CollectionSheet, UiError> {
    run(app, "reports_collection_sheet", move |ctx| {
        auth::require(ctx)?;
        collection_sheet(ctx.db(), &input).map_err(engine_error)
    })
    .await
}

/// The print of the اگراہی sheet with every row, in the print language (plan 76 point 2).
#[tauri::command]
pub async fn reports_collection_sheet_print_data<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: CollectionSheetPrintInput,
) -> Result<TablePrintData, UiError> {
    run(app, "reports_collection_sheet_print_data", move |ctx| {
        auth::require(ctx)?;
        collection_sheet_print_data(ctx.db(), &input).map_err(engine_error)
    })
    .await
}

/// The buyer slips of a day for the parchi print: the R35 slip of each buyer who bought, sorted by
/// name (plan 76 point 3a). The template lays several on one A4. Read only.
#[tauri::command]
pub async fn reports_buyer_parchi_print_data<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: DaySlipsInput,
) -> Result<DaySlipsPrintData, UiError> {
    run(app, "reports_buyer_parchi_print_data", move |ctx| {
        auth::require(ctx)?;
        let mut input = input;
        input.sections = mandi_reports::reports::SlipSections::Buyers;
        day_slips(ctx.db(), &input, "print-parchi-title").map_err(engine_error)
    })
    .await
}

/// The seller bills of one بکری, one save or a whole day: the R35 slip of each seller who sold in
/// it, each titled with his name (plan 78 A1, A3). Only `sellers` is filled. Read only.
#[tauri::command]
pub async fn reports_seller_bills_print_data<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: DaySlipsInput,
) -> Result<DaySlipsPrintData, UiError> {
    run(app, "reports_seller_bills_print_data", move |ctx| {
        auth::require(ctx)?;
        seller_bills(ctx.db(), &input).map_err(engine_error)
    })
    .await
}

/// The whole sale print of one بکری, one save or a whole day: the sellers table (one row for each
/// lot) and the buyers table (one row for each buyer), on one or two pages (plan 78 A4). Read only.
#[tauri::command]
pub async fn reports_sale_print_data<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: DaySlipsInput,
) -> Result<SalePrintData, UiError> {
    run(app, "reports_sale_print_data", move |ctx| {
        auth::require(ctx)?;
        sale_print(ctx.db(), &input).map_err(engine_error)
    })
    .await
}

/// The ادھاری تفصیل of a day: the buyers who bought that day, and the whole amount owed by all
/// buyers (plan 78 A5). Read only.
#[tauri::command]
pub async fn reports_adhari_sheet<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AdhariSheetInput,
) -> Result<AdhariSheet, UiError> {
    run(app, "reports_adhari_sheet", move |ctx| {
        auth::require(ctx)?;
        adhari_sheet(ctx.db(), &input).map_err(engine_error)
    })
    .await
}

/// The print of the ادھاری تفصیل with every row, in the print language (plan 78 A5).
#[tauri::command]
pub async fn reports_adhari_sheet_print_data<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AdhariSheetPrintInput,
) -> Result<TablePrintData, UiError> {
    run(app, "reports_adhari_sheet_print_data", move |ctx| {
        auth::require(ctx)?;
        adhari_sheet_print_data(ctx.db(), &input).map_err(engine_error)
    })
    .await
}
