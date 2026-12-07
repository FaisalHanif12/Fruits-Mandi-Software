//! ادھار رقم: money lent to staff and others (PRD 16.5, plan 17). Every command needs the
//! signed-in Owner. Reads only read (Code Standards B29).

use mandi_services::core::hours::AfterHoursPass;
use mandi_services::core::lent::{
    AttentionOverdue, LentDues, LentDuesInput, LentList, LentListInput, LentPerson,
    LentPersonCreateRequest, LentPersonUpdateInput, LentReport, LentReportInput, MoneyLentRequest,
    MoneyLentReturnInput,
};
use mandi_services::core::vouchers::VoucherSaved;
use mandi_services::{auth, lent, vouchers};

use super::{run, run_save};
use crate::error::UiError;
use mandi_services::core::origin::Origin;
use mandi_services::origin;

/// Saves money lent (PRD 16.5): the person's account بنام, روکڑ جمع. One transaction. The link of
/// the person (plan 76 point 10) is set in the same transaction when it is sent, differs from his
/// own and he owes nothing. Errors: the date and money codes; `ERR_LENT_PERSON_REQUIRED` and
/// `ERR_NOT_FOUND` on `person_account_id`; `ERR_REASON_REQUIRED` on `reason`;
/// `ERR_RETURN_BY_BEFORE_ENTRY` on `return_by` (PRD FR-16.9); `ERR_LINK_FIXED_WHILE_OWED` on
/// `link`; `ERR_CASH_BELOW_ZERO_NOT_CONFIRMED` (value `cash_after_paisa`).
#[tauri::command]
pub async fn vouchers_save_money_lent<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: MoneyLentRequest,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<VoucherSaved, UiError> {
    run_save(app, "vouchers_save_money_lent", after_hours, move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter(ctx, origin)?;
        vouchers::save_money_lent_linked(ctx, &actor, &input)
    })
    .await
}

/// Saves a return of money lent (PRD FR-16.4): in cash (روکڑ بنام, person جمع) or from salary (the
/// salary head بنام, person جمع, split as a shop expense). Errors: as `vouchers_save_money_lent`
/// without `reason`, `return_by` and `link`; `ERR_RETURN_EXCEEDS_OPEN` (value `open_paisa`) on
/// `amount`; `ERR_NOT_FOUND` on `salary_head_id`; `ERR_SALARY_NOT_ALLOWED_FOR_LINKED` on `mode`
/// for a person whose loans are linked to a partner.
#[tauri::command]
pub async fn vouchers_save_money_lent_return<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: MoneyLentReturnInput,
    after_hours: Option<AfterHoursPass>,
    origin: Option<Origin>,
) -> Result<VoucherSaved, UiError> {
    run_save(
        app,
        "vouchers_save_money_lent_return",
        after_hours,
        move |ctx| {
            let actor = auth::require(ctx)?;
            let _origin = origin::enter(ctx, origin)?;
            vouchers::save_money_lent_return(ctx, &actor, &input)
        },
    )
    .await
}

/// Makes the account of a person who can be lent money (control 0103; the `F4` of the screen),
/// with his type and link (plan 76 point 10; no link is the shop). Errors: the name codes on
/// `name_ur` and `name_en`, `ERR_SPELLING_UNCONFIRMED`, the phone code on `phone`,
/// `ERR_NOT_FOUND` on `staff_id`; `ERR_LINK_PARTNER_REQUIRED`, `ERR_NOT_FOUND` and
/// `ERR_PARTNER_INACTIVE` on `link.partner_id`.
#[tauri::command]
pub async fn lent_person_create<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: LentPersonCreateRequest,
    origin: Option<Origin>,
) -> Result<LentPerson, UiError> {
    run(app, "lent_person_create", move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter(ctx, origin)?;
        lent::person_create_linked(ctx, &actor, &input)
    })
    .await
}

/// Changes the type and the link of a person who is lent money (plan 76 point 10, PRD FR-16.13).
/// The link changes only while he owes nothing. Errors: `ERR_NOT_FOUND` on `person_account_id`;
/// `ERR_LINK_FIXED_WHILE_OWED` on `link`; `ERR_LINK_PARTNER_REQUIRED`, `ERR_NOT_FOUND` and
/// `ERR_PARTNER_INACTIVE` on `link.partner_id`.
#[tauri::command]
pub async fn lent_person_update<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: LentPersonUpdateInput,
    origin: Option<Origin>,
) -> Result<LentPerson, UiError> {
    run(app, "lent_person_update", move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter(ctx, origin)?;
        lent::person_update(ctx, &actor, &input)
    })
    .await
}

/// The page behind the dashboard tile of garden owners and others (plan 76 point 10, PRD
/// FR-16.13): one month of money given and returned, with the person, type and link of each, and
/// the people with their open amounts. Read only. Errors: `ERR_FORMAT_INVALID` and
/// `ERR_DATE_IN_FUTURE` on `month`.
#[tauri::command]
pub async fn lent_dues<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: LentDuesInput,
) -> Result<LentDues, UiError> {
    run(app, "lent_dues", move |ctx| {
        auth::require(ctx)?;
        lent::dues(ctx, &input)
    })
    .await
}

/// One person's loans, oldest first, with what was returned against each, one page (PRD FR-16.5).
/// Read only. Errors: `ERR_NOT_FOUND` on `person_id`.
#[tauri::command]
pub async fn lent_list<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: LentListInput,
) -> Result<LentList, UiError> {
    run(app, "lent_list", move |ctx| {
        auth::require(ctx)?;
        lent::list(ctx, &input)
    })
    .await
}

/// R32 data: everyone who was lent money as of a day, one page, with the totals over all people.
/// Read only. Errors: the date codes on `as_of`.
#[tauri::command]
pub async fn lent_report<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: LentReportInput,
) -> Result<LentReport, UiError> {
    run(app, "lent_report", move |ctx| {
        auth::require(ctx)?;
        lent::report(ctx, &input)
    })
    .await
}

/// The overdue loans and partner takes past their return-by day (PRD FR-7.44). Read only; nothing
/// is written (Code Standards B29).
#[tauri::command]
pub async fn assist_attention_overdue<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<AttentionOverdue, UiError> {
    run(app, "assist_attention_overdue", move |ctx| {
        auth::require(ctx)?;
        lent::attention_overdue(ctx)
    })
    .await
}
