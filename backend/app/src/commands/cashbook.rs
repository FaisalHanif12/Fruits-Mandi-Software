//! The روکڑ بک (PRD 16.1, plan 17). Needs the signed-in Owner. Read only.

use mandi_services::core::cashbook::{Cashbook, CashbookInput};
use mandi_services::{auth, cashbook};

use super::run;
use crate::error::UiError;

/// The cash book of a range, one page: the opening and closing cash, every cash in and out from
/// all modules with the running cash, the totals of the page and of the whole range, and for each
/// month of the page whether it goes on in another page (PRD FR-16.14 v1.69, FR-19.11, plan 113 B1).
/// There is no cash count command (FR-16.1).
///
/// With no sort the rows are NEWEST first, 50 to a page when `limit` is 0, so `offset` 0 is the page
/// that holds the newest money. The answer says where the page is (`offset`, `limit`, `page_number`,
/// `page_count`).
///
/// Errors: the date codes on `from` and `to`.
#[tauri::command]
pub async fn cashbook_get<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: CashbookInput,
) -> Result<Cashbook, UiError> {
    run(app, "cashbook_get", move |ctx| {
        auth::require(ctx)?;
        cashbook::get(ctx, &input)
    })
    .await
}
