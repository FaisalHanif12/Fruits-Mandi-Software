//! Vouchers (PRD 15, plans 10 and 15): پیشگی, وصولی and ادائیگی on one screen with a type list
//! (PRD FR-7.67). The other kinds use the same list and numbering in later plans. A voucher is
//! never deleted; it is cancelled by a reversal.

use mandi_services::cancel_guard;
use mandi_services::core::cancel::VoucherCancelRequest;
use mandi_services::core::hours::AfterHoursPass;
use mandi_services::core::links::Link;
use mandi_services::core::vouchers::{
    AdvanceInput, AdvancesInput, AdvancesPreview, AdvancesReport, AdvancesReportInput,
    AdvancesSaved, PayableKhatas, PayableKhatasInput, PaymentInput, ReceiptInput, ReceiptsInput,
    ReceiptsSaved, VoucherCancelled, VoucherEditInput, VoucherEditable, VoucherGetInput,
    VoucherPreview, VoucherPreviewInput, VoucherRow, VoucherSaved, VouchersList, VouchersListInput,
    VouchersListPrintInput,
};
use mandi_services::{auth, vouchers};
use serde::Deserialize;
use ts_rs::TS;

use super::{run, run_save, run_save_with_box};
use crate::error::UiError;
use mandi_services::core::origin::Origin;
use mandi_services::origin;

/// Input of `vouchers_preview`: the entry as before and, since plan 76 point 10, the link typed on
/// a new loan (ادھار رقم). Null uses the person's stored link, so every other caller sends null.
#[derive(Debug, Clone, Deserialize, TS)]
pub struct VouchersPreviewRequest {
    /// The entry as typed, and the voucher an edit replaces.
    #[serde(flatten)]
    #[ts(flatten)]
    pub base: VoucherPreviewInput,
    /// What the person's loans would be linked to, as typed on the loan form. Ignored for an
    /// edit and for every entry that is not a new loan.
    #[serde(default)]
    pub link: Option<Link>,
}

/// Gives an advance to a seller (PRD 15.4): seller بنام (an advance line), روکڑ جمع.
/// One transaction: the voucher, its journal entry, the audit row. Errors: the validate codes
/// (`date`, `amount`), `ERR_DATE_CLOSED`, `ERR_DATE_IN_FUTURE` (`date`), `ERR_NOT_A_SELLER`,
/// `ERR_ACCOUNT_INACTIVE`, `ERR_NOT_FOUND` (`seller_account_id`), `ERR_FIELD_NOT_ALLOWED` (an
/// old client that still sends `mode`, `bank_account_id`, `cheque_no` or `cheque_date`; the field
/// is the name sent and nothing is posted).
#[tauri::command]
pub async fn vouchers_save_advance<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AdvanceInput,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<VoucherSaved, UiError> {
    run_save(app, "vouchers_save_advance", after_hours, move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter(ctx, origin)?;
        vouchers::save_advance(ctx, &actor, &input)
    })
    .await
}

/// Checks the running list of advances (PRD FR-15.1) and gives each line's current and new
/// balance and the total. Nothing is saved. The same function as the save (Code Standards B5).
#[tauri::command]
pub async fn vouchers_preview_advances<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AdvancesInput,
) -> Result<AdvancesPreview, UiError> {
    run(app, "vouchers_preview_advances", move |ctx| {
        auth::require(ctx)?;
        vouchers::preview_advances(ctx, &input)
    })
    .await
}

/// Saves the running list (PRD FR-15.1): each voucher is its own posting event in its own
/// transaction, and the answer has one result per line. A line that fails does not stop the
/// others.
#[tauri::command]
pub async fn vouchers_save_advances<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AdvancesInput,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<AdvancesSaved, UiError> {
    run_save(app, "vouchers_save_advances", after_hours, move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter(ctx, origin)?;
        vouchers::save_advances(ctx, &actor, &input)
    })
    .await
}

/// The vouchers of a kind in a date range, by day and number.
#[tauri::command]
pub async fn vouchers_list<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: VouchersListInput,
) -> Result<VouchersList, UiError> {
    run(app, "vouchers_list", move |ctx| {
        auth::require(ctx)?;
        vouchers::list(ctx, &input)
    })
    .await
}

/// The table of a روکڑ list (وصولی, ادائیگی, پیشگی, خرچہ, ادھار رقم, الگ کھاتہ, جنرل): every
/// voucher of the filter with the totals of the whole filter (plan 112, PRD FR-19.10). The print
/// and the PDF are made from it.
pub(crate) fn list_table(
    ctx: &mandi_services::Context,
    input: &VouchersListPrintInput,
) -> Result<mandi_reports::reports::TableSpec, mandi_services::ServiceError> {
    let read = vouchers::list_for_print(ctx, &input.list)?;
    mandi_reports::reports::voucher_list_spec(
        ctx.db(),
        &input.list,
        input.language,
        &read.list,
        &read.per_kind,
    )
    .map_err(super::reports_engine::engine_error)
}

/// The print data of a روکڑ list with every row of the days chosen (plan 112, PRD FR-19.10).
/// Read only. Errors: as `vouchers_list`.
#[tauri::command]
pub async fn vouchers_list_print_data<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: VouchersListPrintInput,
) -> Result<mandi_reports::reports::TablePrintData, UiError> {
    run(app, "vouchers_list_print_data", move |ctx| {
        auth::require(ctx)?;
        let spec = list_table(ctx, &input)?;
        mandi_reports::reports::table_print_data(ctx.db(), input.language, input.paper, spec)
            .map_err(super::reports_engine::engine_error)
    })
    .await
}

/// The payable khatas the خرچہ screen can pay (PRD FR-16.15, plan 101), each with what it owes.
/// Paying one is `vouchers_save_payment` on its account. Read only.
#[tauri::command]
pub async fn vouchers_payable_khatas<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: PayableKhatasInput,
) -> Result<PayableKhatas, UiError> {
    run(app, "vouchers_payable_khatas", move |ctx| {
        auth::require(ctx)?;
        vouchers::payable_khatas(ctx, &input)
    })
    .await
}

/// Receives money (PRD 15.2): روکڑ بنام, the account جمع. From a buyer it settles his
/// oldest open bills first and the extra stays as his credit (FR-15.4, FR-15.5); the account
/// چکتا کھاتہ takes no receipt, he has no ledger (FR-13.6). From a seller it is an advance
/// returned (FR-15.12): it adjusts his open advances, oldest first, then settles what he owes.
/// One transaction: the voucher, its journal entry, the matching rows and the audit row. Errors:
/// the validate codes (`date`, `amount`), `ERR_DATE_CLOSED`, `ERR_DATE_IN_FUTURE` (`date`),
/// `ERR_NOT_FOUND`, `ERR_ACCOUNT_INACTIVE`, `ERR_NOT_A_BUYER` (`account_id`),
/// `ERR_FIELD_NOT_ALLOWED` (a removed field was sent),
/// `ERR_RETURN_EXCEEDS_OPEN` (value `open_paisa`, field `amount`, a seller only).
#[tauri::command]
pub async fn vouchers_save_receipt<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: ReceiptInput,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<VoucherSaved, UiError> {
    run_save(app, "vouchers_save_receipt", after_hours, move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter(ctx, origin)?;
        vouchers::save_receipt(ctx, &actor, &input)
    })
    .await
}

/// Pays money out (PRD 15.3): the account بنام, روکڑ جمع. To a seller above his open
/// payable it saves with a warning and the extra shows as "بیوپاری کے ذمے" (FR-15.7). To a
/// buyer it is cash lent: a reason is required and it becomes one of his bills (FR-15.11). A
/// payment never adjusts advances. Errors: as `vouchers_save_receipt`, plus
/// `ERR_PAYMENT_TO_BUYER_NEEDS_REASON` (`reason`) and `ERR_CASH_BELOW_ZERO_NOT_CONFIRMED` (value
/// `cash_after_paisa`) when the payment takes cash below 0 and `confirm_cash_below_zero` is
/// false.
#[tauri::command]
pub async fn vouchers_save_payment<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: PaymentInput,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<VoucherSaved, UiError> {
    run_save(app, "vouchers_save_payment", after_hours, move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter(ctx, origin)?;
        vouchers::save_payment(ctx, &actor, &input)
    })
    .await
}

/// Checks any of the three entries and works out what saving it would do: the balance before
/// and after, the bills it settles (a buyer's receipt), the advances it adjusts (a seller's
/// receipt), the payable and the warning of FR-15.7 (a seller's payment), the cash after it and
/// the right-type hint of FR-7.68. Nothing is saved. The same function as the save (Code
/// Standards B5). With `replacing_voucher_id` it shows an edit: the old posting is taken back
/// first.
#[tauri::command]
pub async fn vouchers_preview<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: VouchersPreviewRequest,
) -> Result<VoucherPreview, UiError> {
    run(app, "vouchers_preview", move |ctx| {
        auth::require(ctx)?;
        vouchers::preview_with_link(ctx, &input.base, input.link.as_ref())
    })
    .await
}

/// Edits a voucher (PRD FR-15.3, Architecture 12): while its day is open, the posting is taken
/// back by a reversal on the same day and the new version is posted, in one transaction. The
/// matching rows of the old posting are switched off and the party is matched again, oldest
/// first. The voucher keeps its number and its type. Errors: every error of the type's save, plus
/// `ERR_NOT_FOUND` (`id`), `ERR_VERSION_CHANGED`, `ERR_VOUCHER_CANCELLED`, `ERR_DATE_CLOSED`
/// (either day), `ERR_CASH_BELOW_ZERO_NOT_CONFIRMED`.
#[tauri::command]
pub async fn vouchers_edit<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: VoucherEditInput,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<VoucherSaved, UiError> {
    run_save_with_box(app, "vouchers_edit", after_hours, move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter(ctx, origin)?;
        vouchers::edit(ctx, &actor, &input)
    })
    .await
}

/// Cancels a voucher (PRD FR-15.3): the posting is taken back by a reversal and the voucher is
/// marked منسوخ. It keeps its number. A buyer's receipt that was matched to bills becomes
/// credit again and is matched to his oldest bills (FR-12.22). Errors: `ERR_NOT_FOUND` (`id`),
/// `ERR_VERSION_CHANGED`, `ERR_VOUCHER_CANCELLED`, `ERR_REASON_REQUIRED` (`reason`),
/// `ERR_DATE_CLOSED`, `ERR_CASH_BELOW_ZERO_NOT_CONFIRMED`.
///
/// From PRD FR-7.93 (plan 100) the request also carries `partner_code` and `sign`; they and the
/// reason are checked first and nothing changes on a wrong one: errors as
/// `mandi_services::cancel_guard::confirm`.
#[tauri::command]
pub async fn vouchers_cancel<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: VoucherCancelRequest,
    origin: Option<Origin>,
) -> Result<VoucherCancelled, UiError> {
    run(app, "vouchers_cancel", move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter_marked(origin)?;
        origin::refuse_cancel()?;
        cancel_guard::cancel_voucher(ctx, &actor, &input)
    })
    .await
}

/// One voucher with its stored values, its `version` for an edit or a cancel, and whether it can
/// still be edited. Read only. Errors: `ERR_NOT_FOUND` on `id`.
#[tauri::command]
pub async fn vouchers_get<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: VoucherGetInput,
) -> Result<VoucherRow, UiError> {
    run(app, "vouchers_get", move |ctx| {
        auth::require(ctx)?;
        vouchers::get(ctx, input.id)
    })
    .await
}

/// A saved voucher as the typed entry of its own type (all 13 types), for the edit screen to start
/// from (plan 44 T2, PRD FR-7.70). Sending `entry` back to `vouchers_edit_preview` changes
/// nothing. Read only. Errors: `ERR_NOT_FOUND` and `ERR_VOUCHER_CANCELLED` on `id`.
#[tauri::command]
pub async fn vouchers_open_for_edit<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: VoucherGetInput,
) -> Result<VoucherEditable, UiError> {
    run(app, "vouchers_open_for_edit", move |ctx| {
        auth::require(ctx)?;
        vouchers::open_for_edit(ctx, &input)
    })
    .await
}

/// Saves the receipts of the collection round (PRD FR-7.61): each is its own posting event in
/// its own transaction, a row with amount 0 or empty is skipped, and the answer has one result
/// per row. A row that fails does not stop the others.
#[tauri::command]
pub async fn vouchers_save_receipts_batch<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: ReceiptsInput,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<ReceiptsSaved, UiError> {
    run_save(
        app,
        "vouchers_save_receipts_batch",
        after_hours,
        move |ctx| {
            let actor = auth::require(ctx)?;
            let _origin = origin::enter(ctx, origin)?;
            vouchers::save_receipts_batch(ctx, &actor, &input)
        },
    )
    .await
}

/// The advances of sellers (PRD R26 data): given, returned (a seller's وصولی), adjusted (by his
/// sales) and open, with the last day, for one seller or all. Read only. Errors: the date codes
/// on `as_of`, `ERR_NOT_FOUND` and `ERR_NOT_A_SELLER` on `seller_id`.
#[tauri::command]
pub async fn advances_report<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AdvancesReportInput,
) -> Result<AdvancesReport, UiError> {
    run(app, "advances_report", move |ctx| {
        auth::require(ctx)?;
        vouchers::advances_report(ctx, &input)
    })
    .await
}

/// The table of the advances page: every seller of the filter, with the totals of the whole filter
/// (plan 79 item 3, PRD FR-19.10). The print, the PDF and the Excel sheet are made from it.
pub(crate) fn advances_table(
    ctx: &mandi_services::Context,
    input: &mandi_services::core::vouchers::AdvancesReportPrintInput,
) -> Result<mandi_reports::reports::TableSpec, mandi_services::ServiceError> {
    let report = vouchers::advances_report(
        ctx,
        &AdvancesReportInput {
            seller_id: input.seller_id,
            as_of: input.as_of.clone(),
            // Every seller of the filter, not a page.
            offset: 0,
            limit: u32::MAX,
            search: input.search.clone(),
            only_open: input.only_open,
        },
    )?;
    mandi_reports::dashboard::advances_spec(ctx.db(), &report, input.search.as_deref())
        .map_err(super::reports_engine::engine_error)
}

/// The print of the advances page: every seller of the filter with the totals of the whole filter
/// (plan 79 item 3, PRD FR-19.10). Errors as `advances_report`.
#[tauri::command]
pub async fn advances_report_print_data<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: mandi_services::core::vouchers::AdvancesReportPrintInput,
) -> Result<mandi_reports::reports::TablePrintData, UiError> {
    run(app, "advances_report_print_data", move |ctx| {
        auth::require(ctx)?;
        let spec = advances_table(ctx, &input)?;
        mandi_reports::reports::table_print_data(ctx.db(), input.language, input.paper, spec)
            .map_err(super::reports_engine::engine_error)
    })
    .await
}
