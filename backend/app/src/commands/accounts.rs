//! Accounts and the chart of accounts (PRD 10.1, 10.2, plan 07).
//!
//! No delete command exists: an account with postings can only be made inactive (PRD FR-10.6).

use mandi_services::core::accounts::{
    AccountBalance, AccountRow, AccountSaveRequest, AccountsBalancesInput, AccountsGetInput,
    AccountsList, AccountsListInput, AccountsNextCodeInput, AccountsSetActiveInput,
    AccountsSimilarInput, CoaControl, CoaControlAccounts, CoaControlAccountsInput, CoaHead,
    CoaTree, OpeningsPreview, OpeningsRequest, OpeningsSaved, OpeningsToCashDone,
    OpeningsToCashInput, OpeningsToCashPreview, ResolveCodeInput, ResolvedCode, SimilarAccount,
};
use mandi_services::{accounts, auth, coa, search};

use super::run;
use crate::error::UiError;
use mandi_services::core::origin::Origin;
use mandi_services::origin;

/// Adds an account (`id` null) or edits one (`id` and the `version` read). One transaction:
/// the account, its opening entry (PRD FR-10.9), the spelling check and the audit row.
/// Errors: the validate codes with field paths, `ERR_CODE_TAKEN`, `ERR_CODE_RESERVED`,
/// `ERR_SERIES_FULL` (`code`), `ERR_OPENING_BOTH_SIDES`, `ERR_ADVANCE_NOT_SELLER`,
/// `ERR_DATE_CLOSED`, `ERR_DATE_IN_FUTURE` (`opening_date`), `ERR_NOT_FOUND`,
/// `ERR_VERSION_CHANGED`, `ERR_SPELLING_UNCONFIRMED`, `ERR_TAG_INVALID` (`tag`, value `max` 4: the
/// tag is empty or 1 to 4 English capital letters and dots with a letter; `k` is saved as `K`).
/// The tag is stored once, in its own column, and is one more word of the three search keys.
#[tauri::command]
pub async fn accounts_save<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AccountSaveRequest,
    origin: Option<Origin>,
) -> Result<AccountRow, UiError> {
    run(app, "accounts_save", move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter(ctx, origin)?;
        accounts::save_with_confirm(ctx, &actor, &input.base, input.confirm_cash_below_zero)
    })
    .await
}

/// One account, for the edit form. Errors: `ERR_NOT_FOUND`.
#[tauri::command]
pub async fn accounts_get<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AccountsGetInput,
) -> Result<AccountRow, UiError> {
    run(app, "accounts_get", move |ctx| {
        auth::require(ctx)?;
        accounts::get(ctx, input.id)
    })
    .await
}

/// The account list with the columns of PRD FR-10.5 and its footer totals. It shows only sellers and
/// buyers, filtered by `kind` (`all`, `seller`, `buyer`; plan 32 R6, v1.32). The totals are over the
/// same rows. A چکتا buyer is no account and is not listed (PRD FR-10.5).
#[tauri::command]
pub async fn accounts_list<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AccountsListInput,
) -> Result<AccountsList, UiError> {
    run(app, "accounts_list", move |ctx| {
        auth::require(ctx)?;
        accounts::list(ctx, &input)
    })
    .await
}

/// Makes an account active or inactive. Errors: `ERR_NOT_FOUND`.
#[tauri::command]
pub async fn accounts_set_active<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AccountsSetActiveInput,
    origin: Option<Origin>,
) -> Result<AccountRow, UiError> {
    run(app, "accounts_set_active", move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter_marked(origin)?;
        origin::refuse_cancel()?;
        accounts::set_active(ctx, &actor, input.id, input.is_active)
    })
    .await
}

/// The next free code for a kind of account: `0010`, `0011` ... for sellers and `0020` ... for buyers
/// (the type number and the next running number, never a code used before, plan 32 R2); the other
/// types keep the control code plus a 4-digit serial. Errors: `ERR_SERIES_FULL`, `ERR_NOT_FOUND`
/// (`control_id`), `ERR_REQUIRED` (`control_id` for type `other`).
#[tauri::command]
pub async fn accounts_next_code<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AccountsNextCodeInput,
) -> Result<String, UiError> {
    run(app, "accounts_next_code", move |ctx| {
        auth::require(ctx)?;
        accounts::next_code(ctx, input.account_type, input.control_id)
    })
    .await
}

/// Accounts that look like the one being typed, by name in either script and by phone
/// (PRD FR-10.7, FR-7.63). An account is marked `is_duplicate` when its name, its tag and its phone
/// all equal what was typed; the same name and phone with another tag is only similar (PRD E38).
/// Duplicates come first. Read only.
#[tauri::command]
pub async fn accounts_similar<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AccountsSimilarInput,
) -> Result<Vec<SimilarAccount>, UiError> {
    run(app, "accounts_similar", move |ctx| {
        auth::require(ctx)?;
        accounts::similar(ctx, &input)
    })
    .await
}

/// Checks the openings grid and says what ابتدائی فرق would be. Nothing is saved.
#[tauri::command]
pub async fn accounts_openings_preview<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: OpeningsRequest,
) -> Result<OpeningsPreview, UiError> {
    run(app, "accounts_openings_preview", move |ctx| {
        auth::require(ctx)?;
        accounts::openings_preview_with_confirm(ctx, &input.base, input.confirm_cash_below_zero)
    })
    .await
}

/// Saves the openings grid in one transaction (all or nothing). Errors point to
/// `lines[i].<field>`.
#[tauri::command]
pub async fn accounts_openings_save<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: OpeningsRequest,
) -> Result<OpeningsSaved, UiError> {
    run(app, "accounts_openings_save", move |ctx| {
        let actor = auth::require(ctx)?;
        accounts::openings_save_with_confirm(
            ctx,
            &actor,
            &input.base,
            input.confirm_cash_below_zero,
        )
    })
    .await
}

/// What the one-time fix "پرانے ابتدائی بقایا روکڑ میں درج کریں" would move (PRD FR-10.9 v1.60,
/// plan 99): every party opening that is not against روکڑ, with cash and ابتدائی فرق before and
/// after. An empty list means there is nothing to fix. Read only.
#[tauri::command]
pub async fn accounts_openings_to_cash_preview<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<OpeningsToCashPreview, UiError> {
    run(app, "accounts_openings_to_cash_preview", |ctx| {
        auth::require(ctx)?;
        accounts::openings_to_cash_preview(ctx)
    })
    .await
}

/// Moves every party opening into روکڑ, with a reason and the Owner's sign (PRD FR-10.9 v1.60,
/// FR-21.4): the closed days are reopened and closed again in the same save. No party balance and
/// no partner total changes. Errors: `ERR_SIGN_REQUIRED`, `ERR_SIGN_WRONG` (`sign`);
/// `ERR_REASON_REQUIRED` (`reason`); `ERR_OPENINGS_ALREADY_IN_CASH`;
/// `ERR_CASH_BELOW_ZERO_NOT_CONFIRMED` (value `cash_after_paisa`); `ERR_MONTH_CLOSED`;
/// `ERR_TRIAL_NOT_BALANCED`.
#[tauri::command]
pub async fn accounts_openings_to_cash<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: OpeningsToCashInput,
    origin: Option<Origin>,
) -> Result<OpeningsToCashDone, UiError> {
    run(app, "accounts_openings_to_cash", move |ctx| {
        let actor = auth::require(ctx)?;
        let _origin = origin::enter_marked(origin)?;
        origin::refuse_cancel()?;
        accounts::openings_to_cash(ctx, &actor, &input)
    })
    .await
}

/// The chart of accounts in three levels with live balances (PRD FR-10.1).
#[tauri::command]
pub async fn coa_tree<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<CoaTree, UiError> {
    run(app, "coa_tree", |ctx| {
        auth::require(ctx)?;
        coa::tree(ctx)
    })
    .await
}

/// One page of the accounts of one control with the control's own balance (plan 38 B1, Code
/// Standards B31). Errors: `ERR_NOT_FOUND` (`control_id`), `ERR_OUT_OF_RANGE` (`limit` above 500).
#[tauri::command]
pub async fn coa_control_accounts<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: CoaControlAccountsInput,
) -> Result<CoaControlAccounts, UiError> {
    run(app, "coa_control_accounts", move |ctx| {
        auth::require(ctx)?;
        coa::control_accounts(ctx, &input)
    })
    .await
}

/// The six heads.
#[tauri::command]
pub async fn coa_heads_list<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<Vec<CoaHead>, UiError> {
    run(app, "coa_heads_list", |ctx| {
        auth::require(ctx)?;
        coa::heads(ctx)
    })
    .await
}

/// The controls, each with the flag that says whether an account of type `other` may go there.
#[tauri::command]
pub async fn coa_controls_list<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<Vec<CoaControl>, UiError> {
    run(app, "coa_controls_list", |ctx| {
        auth::require(ctx)?;
        coa::controls(ctx)
    })
    .await
}

/// Takes a code typed in an account field, on `Enter` or on leaving the field only (PRD
/// FR-7.38, FR-7.42, PRD 1.8 R5). A full code is looked up as typed; a running number (`0`, `11`)
/// is a short code. Status `found`, `several` (a field that takes any account), `unknown` (with
/// the code an `F4` add would use), `inactive`, or `reserved` (only in the field of one control,
/// for a system serial such as 01019999). Read only.
#[tauri::command]
pub async fn accounts_resolve_code<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: ResolveCodeInput,
) -> Result<ResolvedCode, UiError> {
    run(app, "accounts_resolve_code", move |ctx| {
        auth::require(ctx)?;
        search::resolve_code(ctx, &input)
    })
    .await
}

/// The balances of some accounts (at most 500), for the rows of a picker (PRD FR-7.40). Read
/// from the posted journal, so the search itself stays fast. Read only.
#[tauri::command]
pub async fn accounts_balances<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: AccountsBalancesInput,
) -> Result<Vec<AccountBalance>, UiError> {
    run(app, "accounts_balances", move |ctx| {
        auth::require(ctx)?;
        search::balances(ctx, &input.ids)
    })
    .await
}
