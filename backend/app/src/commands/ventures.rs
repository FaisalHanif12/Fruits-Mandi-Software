//! Gardens and market trips together (plan 111 I2 and I8, PRD FR-9.1, 12.10, 12.11, FR-19.11). One
//! read-only command for the page باغات اور مارکیٹ سفر. It needs the signed-in Owner. It shows no
//! partner figure.

use mandi_services::core::ventures::{VenturesList, VenturesListInput};
use mandi_services::{auth, ventures};

use super::run;
use crate::error::UiError;

/// One page of gardens and market trips, newest first, with each one's profit or loss and the
/// commission on its goods, and the count and totals over the whole filter (PRD FR-19.11). Read
/// only. Errors: `ERR_DATE_INVALID` on `from` or `to`; `ERR_OUT_OF_RANGE` on `limit`.
#[tauri::command]
pub async fn ventures_list<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    input: VenturesListInput,
) -> Result<VenturesList, UiError> {
    run(app, "ventures_list", move |ctx| {
        auth::require(ctx)?;
        ventures::list(ctx, &input)
    })
    .await
}
