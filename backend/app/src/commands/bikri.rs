//! The بکری screen (PRD 12, plans 12 and 13). Every command needs the signed-in Owner. The
//! preview only reads (Code Standards B29). `bikri_save` is the one action
//! that writes: one transaction (Code Standards B3). The reads of saved بکری only read.

use mandi_reports::reports::{
    BikriListPrintData, BikriListPrintInput, bikri_list_print_data as list_print_data,
};
use mandi_services::cancel_guard;
use mandi_services::core::bikri::{
    BikriCancelled, BikriDetail, BikriEdited, BikriFindInput, BikriGetInput, BikriList,
    BikriListInput, BikriListRow, BikriNavigateInput, BikriPreview, BikriPreviewInput,
    BikriSaveInput, BikriSaved, CancelPreview, CancelPreviewInput, EditOpenInput, EditPreviewInput,
    EditSaveInput, EditableBikri, LaterSaleInput, LaterSaleSaveInput, LaterSaleSaved,
    MixedSaleInput, MixedSalePreview, MixedSaleSaveInput, MixedSaleSaved, MixedUndoInput,
    MixedUndoResult, SellerPaidSpread, SellerPaidSpreadInput, StockList, StockListInput, UndoInput,
    UndoResult, WriteOffDone, WriteOffInput, WriteOffUndone,
};
use mandi_services::core::cancel::{BikriCancelRequest, BikriWriteOffUndoRequest};
use mandi_services::core::hours::AfterHoursPass;
use mandi_services::core::paging::PageInput;
use mandi_services::{auth, bikri};
use serde::Deserialize;
use ts_rs::TS;

use super::reports_engine::engine_error;
use super::{run, run_save};
use crate::error::UiError;
use mandi_services::core::origin::Origin;
use mandi_services::origin;

/// Input of `bikri_find`: the filters and, since plan 76 point 8, the page. No page gives the
/// newest 50, as before.
#[derive(Debug, Clone, Default, Deserialize, TS)]
pub struct BikriFindPageInput {
    /// The filters.
    #[serde(flatten)]
    #[ts(flatten)]
    pub base: BikriFindInput,
    /// Where the page starts and how many rows it holds (at most 100). A page that is full may
    /// have another after it.
    #[serde(flatten)]
    #[ts(flatten)]
    pub page: PageInput,
}

/// Works out a whole typed بکری for the live summary: every line, commission and لاگا with its
/// working, the seller summary, the buyer bills, the live partner split, the cash note and all
/// errors and warnings, each at its field. Nothing is saved. The draft is text; the answer is
/// money in paisa.
#[tauri::command]
pub async fn bikri_preview<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: BikriPreviewInput,
) -> Result<BikriPreview, UiError> {
    run(app, "bikri_preview", move |ctx| {
        auth::require(ctx)?;
        bikri::preview(ctx, &input.draft)
    })
    .await
}

/// Works out what a seller takes on the spot (موقع پر ادائیگی, PRD FR-12.23 v1.53, plan 91): the amount
/// asked is spread over the نقد of his lots of this بکری, lot by lot in lot order, each up to its
/// credit and all the rest on his last lot. Gives the نقد to write into each lot field and the
/// preview of the draft with it in place (its `sellers` hold the summary lines). `entry_id` is the
/// posting being edited, or null. Read only. Errors come back inside `preview.errors`, at
/// `seller_paid[k].amount` and `seller_paid[k].seller_account_id`.
#[tauri::command]
pub async fn bikri_seller_paid_spread<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: SellerPaidSpreadInput,
) -> Result<SellerPaidSpread, UiError> {
    run(app, "bikri_seller_paid_spread", move |ctx| {
        auth::require(ctx)?;
        bikri::seller_paid_spread(ctx, &input)
    })
    .await
}

/// Saves a بکری (PRD FR-12.8) in one transaction: the بکری with its lots and lines and their
/// stored values, one balanced journal entry (sale part and cash part), the partner share rows,
/// stock moves, analytics facts, bill matching, advance matching, the line of a چکتا buyer with
/// his person key and the audit row; the draft of the screen is removed. All or nothing. It works the draft out
/// with the same function as `bikri_preview`, so the saved numbers are the previewed ones.
/// Errors: every error and code of the preview, each at its field (`lots[i].sales[j].qty`, ...);
/// `ERR_NO_LOTS` and `ERR_NO_SALE_LINES` on `lots`; `ERR_DATE_CLOSED`, `ERR_DATE_IN_FUTURE` on
/// `header.entry_date`; `ERR_SHARES_NOT_100` on `split`; `ERR_CASH_BELOW_ZERO_NOT_CONFIRMED`
/// (value `cash_after_paisa`) when the entry takes cash below 0 and `confirm_cash_below_zero` is
/// false.
#[tauri::command]
pub async fn bikri_save<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: BikriSaveInput,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<BikriSaved, UiError> {
    run_save(app, "bikri_save", after_hours, move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter_marked(origin)?;
        origin::refuse_bikri()?;
        bikri::save(ctx, &actor, &input)
    })
    .await
}

/// A saved بکری with its stored values, its postings and its partner split (never worked out
/// again). Read only. Errors: `ERR_NOT_FOUND` on `id`.
#[tauri::command]
pub async fn bikri_get<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: BikriGetInput,
) -> Result<BikriDetail, UiError> {
    run(app, "bikri_get", move |ctx| {
        auth::require(ctx)?;
        bikri::get(ctx, input.id)
    })
    .await
}

/// One page of the list of بکری of a day or a window of days, with its filters and the totals over
/// the whole filter (PRD 12.7 پچھلی بکری, FR-12.46, FR-19.11). With `group_by_day` it also returns
/// one heading for each day of the window, empty days included; with `all` the filters are set
/// aside (plan 72). Read only.
/// Errors: the date codes on `date`, `from`, `to`; `ERR_DATE_IN_FUTURE` for a date after today;
/// with `group_by_day`: `ERR_REQUIRED`, `ERR_DATE_RANGE` and `ERR_OUT_OF_RANGE` on the window.
#[tauri::command]
pub async fn bikri_list<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: BikriListInput,
) -> Result<BikriList, UiError> {
    run(app, "bikri_list", move |ctx| {
        auth::require(ctx)?;
        bikri::list(ctx, &input)
    })
    .await
}

/// The print data of پچھلی بکری with every row (PRD FR-12.46, FR-19.10, plan 72 P8): the window of
/// days and today's section as the screen shows them, with the same filters or the switch "show
/// every بکری", grouped by day with a heading for each (date, count, خام بکری), the totals of the
/// window, every figure formatted for the print language. The shared header and footer come from
/// `reports_print_header` with `title_id` and `filters`. Read only.
/// Errors: as `bikri_list` for the window; `ERR_DATE_RANGE` on `to` when it is not before today
/// while `with_today` is on.
#[tauri::command]
pub async fn bikri_list_print_data<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: BikriListPrintInput,
) -> Result<BikriListPrintData, UiError> {
    run(app, "bikri_list_print_data", move |ctx| {
        auth::require(ctx)?;
        let whole = bikri::list_whole(ctx, &input.list)?;
        list_print_data(ctx.db(), &whole, &input).map_err(engine_error)
    })
    .await
}

/// Finds بکری by number, truck, seller, day or item (PRD FR-12.13, F3). Newest first, one page: 50
/// rows unless `limit` says otherwise (at most 100); `offset` skips the rows of the earlier pages.
/// Read only. Errors: the date codes on `date`.
#[tauri::command]
pub async fn bikri_find<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: BikriFindPageInput,
) -> Result<Vec<BikriListRow>, UiError> {
    run(app, "bikri_find", move |ctx| {
        auth::require(ctx)?;
        bikri::find_page(ctx, &input.base, input.page)
    })
    .await
}

/// The id of the first, previous, next or last بکری by number (PRD FR-12.13); null when there is
/// none in that direction. Read only. Errors: `ERR_NOT_FOUND` on `current_id`.
#[tauri::command]
pub async fn bikri_navigate<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: BikriNavigateInput,
) -> Result<Option<i64>, UiError> {
    run(app, "bikri_navigate", move |ctx| {
        auth::require(ctx)?;
        bikri::navigate(ctx, &input)
    })
    .await
}

// ---- Plan 16: goods left to sell, later sales, edit, cancel, undo, write-off ----
//
// Every command needs the signed-in Owner. The types and the codes are the contract
// (`mandi_core::bikri::edit`); each command is one service call.

/// The lots that still have goods left to sell, with the write-offs that can be undone (PRD
/// FR-12.14, FR-12.16). Read only.
#[tauri::command]
pub async fn bikri_stock_list<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: StockListInput,
) -> Result<StockList, UiError> {
    run(app, "bikri_stock_list", move |ctx| {
        auth::require(ctx)?;
        bikri::stock_list(ctx, &input)
    })
    .await
}

/// Works out a later sale of the goods left in one lot for the live summary (PRD FR-12.17). It
/// shares its working with `bikri_later_sale_save`. Nothing is saved.
#[tauri::command]
pub async fn bikri_later_sale_preview<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: LaterSaleInput,
) -> Result<BikriPreview, UiError> {
    run(app, "bikri_later_sale_preview", move |ctx| {
        auth::require(ctx)?;
        bikri::later_sale_preview(ctx, &input)
    })
    .await
}

/// Saves a later sale as a new posting of the lot's بکری, on its own day (PRD FR-12.17): one
/// transaction, no lot charges again.
#[tauri::command]
pub async fn bikri_later_sale_save<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: LaterSaleSaveInput,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<LaterSaleSaved, UiError> {
    run_save(app, "bikri_later_sale_save", after_hours, move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter_marked(origin)?;
        origin::refuse_bikri()?;
        bikri::later_sale_save(ctx, &actor, &input)
    })
    .await
}

/// Works out a screen that holds carried lots and new lots for the live summary (plan 76 point 1,
/// PRD FR-12.17). It shares its working with `bikri_mixed_save`. Nothing is saved.
#[tauri::command]
pub async fn bikri_mixed_preview<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: MixedSaleInput,
) -> Result<MixedSalePreview, UiError> {
    run(app, "bikri_mixed_preview", move |ctx| {
        auth::require(ctx)?;
        bikri::mixed_preview(ctx, &input)
    })
    .await
}

/// Saves carried lots and new lots in one transaction: a later posting for each carried lot and a
/// new بکری for the new lots (plan 76 point 1).
#[tauri::command]
pub async fn bikri_mixed_save<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: MixedSaleSaveInput,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<MixedSaleSaved, UiError> {
    run_save(app, "bikri_mixed_save", after_hours, move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter_marked(origin)?;
        origin::refuse_bikri()?;
        bikri::mixed_save(ctx, &actor, &input)
    })
    .await
}

/// Undoes a mixed save straight after it: the later postings are reversed and the new بکری is
/// cancelled, in one transaction (plan 76 point 1, PRD FR-7.47).
///
/// Only straight after the save, in the same session (PRD FR-7.47): else `ERR_UNDO_EXPIRED`. It
/// needs no code, sign or reason.
#[tauri::command]
pub async fn bikri_mixed_undo<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: MixedUndoInput,
    origin: Option<Origin>,
) -> Result<MixedUndoResult, UiError> {
    run(app, "bikri_mixed_undo", move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter_marked(origin)?;
        origin::refuse_bikri()?;
        cancel_guard::undo_mixed(ctx, &actor, &input)
    })
    .await
}

/// Loads one posting of a saved بکری as a draft with its stored values, to edit (PRD FR-12.18).
/// Read only.
#[tauri::command]
pub async fn bikri_open_for_edit<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: EditOpenInput,
) -> Result<EditableBikri, UiError> {
    run(app, "bikri_open_for_edit", move |ctx| {
        auth::require(ctx)?;
        bikri::open_for_edit(ctx, &input)
    })
    .await
}

/// Works out an edited posting for the live summary (PRD FR-12.20). It shares its working with
/// `bikri_edit_save`. Nothing is saved.
#[tauri::command]
pub async fn bikri_edit_preview<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: EditPreviewInput,
) -> Result<BikriPreview, UiError> {
    run(app, "bikri_edit_preview", move |ctx| {
        auth::require(ctx)?;
        bikri::edit_preview(ctx, &input)
    })
    .await
}

/// Saves an edit (PRD FR-12.19): a reversal of the posting and a new posting on the same day, in
/// one transaction. Lines the user did not change keep their stored values exactly.
#[tauri::command]
pub async fn bikri_edit_save<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: EditSaveInput,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<BikriEdited, UiError> {
    run_save(app, "bikri_edit_save", after_hours, move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter_marked(origin)?;
        origin::refuse_bikri()?;
        bikri::edit_save(ctx, &actor, &input)
    })
    .await
}

/// What a cancel would reverse and do to cash, for the confirm box (PRD FR-7.8). Read only.
#[tauri::command]
pub async fn bikri_cancel_preview<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: CancelPreviewInput,
) -> Result<CancelPreview, UiError> {
    run(app, "bikri_cancel_preview", move |ctx| {
        auth::require(ctx)?;
        bikri::cancel_preview(ctx, &input)
    })
    .await
}

/// Cancels a بکری with a reason (PRD FR-12.22): every posting is reversed in one transaction, the
/// number is kept, and matching is worked out again.
///
/// From PRD FR-7.93 (plan 100) the request also carries `partner_code` and `sign`; they and the
/// reason are checked first and nothing changes on a wrong one: errors as
/// `mandi_services::cancel_guard::confirm`.
#[tauri::command]
pub async fn bikri_cancel<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: BikriCancelRequest,
    origin: Option<Origin>,
) -> Result<BikriCancelled, UiError> {
    run(app, "bikri_cancel", move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter_marked(origin)?;
        origin::refuse_bikri()?;
        cancel_guard::cancel_bikri(ctx, &actor, &input)
    })
    .await
}

/// Undoes a بکری straight after its save (PRD FR-7.47): a cancel with a fixed reason, giving back
/// a draft with the same values.
///
/// Only straight after the save, in the same session (PRD FR-7.47): else `ERR_UNDO_EXPIRED`. It
/// needs no code, sign or reason.
#[tauri::command]
pub async fn bikri_undo<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: UndoInput,
    origin: Option<Origin>,
) -> Result<UndoResult, UiError> {
    run(app, "bikri_undo", move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter_marked(origin)?;
        origin::refuse_bikri()?;
        cancel_guard::undo_bikri(ctx, &actor, &input)
    })
    .await
}

/// Writes off goods left in a lot with a reason (PRD FR-12.16): a stock move, no journal entry.
#[tauri::command]
pub async fn bikri_write_off<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: WriteOffInput,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<WriteOffDone, UiError> {
    run_save(app, "bikri_write_off", after_hours, move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter_marked(origin)?;
        origin::refuse_bikri()?;
        bikri::write_off(ctx, &actor, &input)
    })
    .await
}

/// Undoes a write-off with a reason (PRD FR-12.16): the opposite stock move is recorded.
///
/// From PRD FR-7.93 (plan 100) the request also carries `partner_code` and `sign`; they and the
/// reason are checked first and nothing changes on a wrong one: errors as
/// `mandi_services::cancel_guard::confirm`.
#[tauri::command]
pub async fn bikri_write_off_undo<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: BikriWriteOffUndoRequest,
    origin: Option<Origin>,
) -> Result<WriteOffUndone, UiError> {
    run(app, "bikri_write_off_undo", move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter_marked(origin)?;
        origin::refuse_bikri()?;
        cancel_guard::undo_bikri_write_off(ctx, &actor, &input)
    })
    .await
}

/// The goods a new بکری opens with (PRD FR-12.39, FR-12.40): the purchases of open trips and the
/// arrivals of open gardens with goods left and a date to sell on or before the date given, in one
/// list, oldest date to sell first, then number. Read only.
#[tauri::command]
pub async fn bikri_ready_goods<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: mandi_services::core::bikri::ReadyGoodsInput,
) -> Result<mandi_services::core::bikri::ReadyGoods, UiError> {
    run(app, "bikri_ready_goods", move |ctx| {
        auth::require(ctx)?;
        bikri::ready_goods(ctx, &input)
    })
    .await
}

/// How many rows each of the three load buttons of the بکری screen would list (plan 78 C1): the lots
/// with goods left (`stock_lots`, the باقی مال card), the purchases of open trips (`trip_rows`) and the
/// arrivals of open gardens (`garden_rows`) with goods left for our shop, on any day to sell. A
/// button is shown only when its count is above 0. Read only.
#[tauri::command]
pub async fn bikri_goods_sources<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<mandi_services::core::bikri::GoodsSources, UiError> {
    run(app, "bikri_goods_sources", move |ctx| {
        auth::require(ctx)?;
        bikri::goods_sources(ctx)
    })
    .await
}

/// The rows of the card of one kind of goods that is loaded by hand (plan 78 C1): the purchases of open
/// trips (`kind` `trip`) or the arrivals of open gardens (`garden`) with goods left for our shop, on any
/// day to sell, oldest day to sell first, then number. The same rows as `bikri_ready_goods`, with no
/// day filter. Each picked row becomes a lot posted as before. Read only.
#[tauri::command]
pub async fn bikri_goods_to_load<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: mandi_services::core::bikri::GoodsToLoadInput,
) -> Result<mandi_services::core::bikri::ReadyGoods, UiError> {
    run(app, "bikri_goods_to_load", move |ctx| {
        auth::require(ctx)?;
        bikri::goods_to_load(ctx, &input)
    })
    .await
}
