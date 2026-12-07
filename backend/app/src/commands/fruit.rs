//! Fruit taken (PRD 16.7, plan 17d): a partner takes fruit home, or fruit is served to the shop's
//! guests. Every command needs the signed-in Owner. The reads and the preview only read (Code
//! Standards B29); the others are one transaction each (Code Standards B3). Until plan 17d T2 each
//! command answers `ERR_NOT_IMPLEMENTED`.

use mandi_services::cancel_guard;
use mandi_services::core::accounts::AccountRow;
use mandi_services::core::cancel::FruitCancelRequest;
use mandi_services::core::fruit::{
    AgentShopInput, FruitCancelled, FruitEditInput, FruitEdited, FruitGetInput, FruitInput,
    FruitList, FruitListInput, FruitLots, FruitLotsInput, FruitPreview, FruitRow, FruitSaved,
};
use mandi_services::core::hours::AfterHoursPass;
use mandi_services::partner_code;
use mandi_services::{auth, fruit};

use super::{run, run_save};
use crate::error::UiError;
use mandi_services::core::origin::Origin;
use mandi_services::origin;

/// Works out a fruit entry before it is saved: the value, each partner's part, who is credited and
/// the lot's balance after. Read only. The mistakes come back inside the preview, each at its field.
#[tauri::command]
pub async fn fruit_preview<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: FruitInput,
) -> Result<FruitPreview, UiError> {
    run(app, "fruit_preview", move |ctx| {
        auth::require(ctx)?;
        let mut shown = fruit::preview(ctx, &input)?;
        if partner_code::is_locked(ctx)? {
            shown.hide_partners();
        }
        Ok(shown)
    })
    .await
}

/// Saves a fruit entry (PRD FR-16.10, FR-16.11). Errors: `ERR_PARTNER_REQUIRED` and
/// `ERR_NOT_FOUND` on `partner_id`; the date codes on `date`; `ERR_REQUIRED` and
/// `ERR_LOT_NOT_FOUND` on `lot_id`; `ERR_GARDEN_CLOSED` on `lot_id`; `ERR_REQUIRED` on
/// `agent_account_id`; the quantity codes on `qty`; `ERR_QTY_EXCEEDS_LOT` on `qty` (value
/// `available`); `ERR_MUST_BE_MORE_THAN_ZERO` on `rate`.
#[tauri::command]
pub async fn fruit_save<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: FruitInput,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<FruitSaved, UiError> {
    run_save(app, "fruit_save", after_hours, move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter(ctx, origin)?;
        let mut shown = fruit::save(ctx, &actor, &input)?;
        if partner_code::is_locked(ctx)? {
            shown.preview.hide_partners();
        }
        Ok(shown)
    })
    .await
}

/// Edits an entry by reversal while its day is open (PRD FR-16.12): the old posting is reversed and
/// the new one is posted. Errors as `fruit_save`, and `ERR_NOT_FOUND` on `id`,
/// `ERR_VERSION_CHANGED` on `version`, `ERR_REASON_REQUIRED` on `reason`, `ERR_FRUIT_CANCELLED` and
/// `ERR_DATE_CLOSED` on `id`.
#[tauri::command]
pub async fn fruit_edit<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: FruitEditInput,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<FruitEdited, UiError> {
    run_save(app, "fruit_edit", after_hours, move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter(ctx, origin)?;
        let mut shown = fruit::edit(ctx, &actor, &input)?;
        if partner_code::is_locked(ctx)? {
            shown.preview.hide_partners();
        }
        Ok(shown)
    })
    .await
}

/// Cancels an entry by reversal while its day is open (PRD FR-16.12). Errors: `ERR_NOT_FOUND`,
/// `ERR_FRUIT_CANCELLED` and `ERR_DATE_CLOSED` on `id`; `ERR_VERSION_CHANGED` on `version`;
/// `ERR_REASON_REQUIRED` on `reason`.
///
/// From PRD FR-7.93 (plan 100) the request also carries `partner_code` and `sign`; they and the
/// reason are checked first and nothing changes on a wrong one: errors as
/// `mandi_services::cancel_guard::confirm`.
#[tauri::command]
pub async fn fruit_cancel<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: FruitCancelRequest,
    origin: Option<Origin>,
) -> Result<FruitCancelled, UiError> {
    run(app, "fruit_cancel", move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter_marked(origin)?;
        origin::refuse_cancel()?;
        cancel_guard::cancel_fruit(ctx, &actor, &input)
    })
    .await
}

/// One entry, with everything the edit form needs. Read only. `ERR_NOT_FOUND` on `id`.
#[tauri::command]
pub async fn fruit_get<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: FruitGetInput,
) -> Result<FruitRow, UiError> {
    run(app, "fruit_get", move |ctx| {
        auth::require(ctx)?;
        fruit::get(ctx, &input)
    })
    .await
}

/// One page of entries with the totals over the whole filter (PRD FR-19.11). Read only. The filters
/// are partner or guests, item, source, dates and status. While the partner section is locked
/// (PRD FR-17.11, NFR-SEC-14) a request for one partner's fruit is refused with
/// `ERR_PARTNER_LOCKED`, and a request for everyone lists the shop's guests' fruit only, with
/// `partners_locked` true (the same rule as report R37).
#[tauri::command]
pub async fn fruit_list<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: FruitListInput,
) -> Result<FruitList, UiError> {
    run(app, "fruit_list", move |ctx| {
        auth::require(ctx)?;
        fruit::list(ctx, &input)
    })
    .await
}

/// The lots fruit can be taken from: a balance above 0, not trip goods, not a lot of a closed
/// garden (PRD FR-16.11). Read only.
#[tauri::command]
pub async fn fruit_lots<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: FruitLotsInput,
) -> Result<FruitLots, UiError> {
    run(app, "fruit_lots", move |ctx| {
        auth::require(ctx)?;
        fruit::lots(ctx, &input)
    })
    .await
}

/// Adds another commission agent's shop on the spot, from the آڑھتی box of the پھل screen (PRD
/// FR-16.11 v1.59, FR-7.69). It makes a seller account marked آڑھتی دکان, with both names and an
/// optional phone, and the code is given by itself. The answer is the new account (`id`, `code`, the
/// names), so the box can choose it at once; it is already in `search_accounts` with scope
/// `agent_shop`. Errors: the name codes on `name_ur` and `name_en`, `ERR_SPELLING_UNCONFIRMED`, the
/// phone code on `phone1`.
#[tauri::command]
pub async fn fruit_agent_shop_add<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AgentShopInput,
    origin: Option<Origin>,
) -> Result<AccountRow, UiError> {
    run(app, "fruit_agent_shop_add", move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter(ctx, origin)?;
        fruit::agent_shop_add(ctx, &actor, &input)
    })
    .await
}
