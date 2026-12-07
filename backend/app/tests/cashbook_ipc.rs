//! Plan 113 B1: the روکڑ بک command through Tauri's real IPC and the real capability file, on the
//! PRD worked day (Section 4, Events 1 to 5): 8 cash rows from the first day, cash at the end
//! 58,484 (E2E-8).
//!
//! `cashbook_get` takes one argument, `input` (no `fromEnd`): with no sort the rows are NEWEST first
//! and a page holds 50 when `limit` is 0, so page 1 holds the newest money (PRD FR-16.14 v1.69). A
//! key the command does not know is dropped by Tauri without an error, so this test also proves the
//! wire names of the answer fields (`page_totals`, `offset`, `limit`, `page_number`, `page_count`,
//! `month_pages`) and that the command still needs the signed-in Owner.
#![cfg(test)]

#[path = "../../crates/services/tests/common/mod.rs"]
mod common;
#[path = "../../crates/services/tests/reports_world/mod.rs"]
mod reports_world;
#[allow(dead_code)]
#[path = "../../crates/services/tests/bikri_preview/support.rs"]
mod support;

use common::OWNER_PASSWORD;
use mandi_app_lib::state::AppState;
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;

/// The app over the worked day's books, as the screen calls it.
struct App {
    _app: tauri::App<MockRuntime>,
    window: tauri::WebviewWindow<MockRuntime>,
}

impl App {
    fn new(world: &support::World) -> Self {
        let app = mock_builder()
            .manage(AppState::with_context(world.env.ctx.clone()))
            .invoke_handler(mandi_app_lib::handler())
            .build(mandi_app_lib::context())
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        Self { _app: app, window }
    }

    /// Calls a command like the screen does: `Ok(result json)` or `Err(UiError json)`.
    fn call(&self, command: &str, payload: Value) -> Result<Value, Value> {
        let request = InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: self.window.url().unwrap(),
            body: InvokeBody::Json(payload),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        };
        get_ipc_response(&self.window, request).map(|body| body.deserialize::<Value>().unwrap())
    }

    fn ok(&self, command: &str, payload: Value) -> Value {
        self.call(command, payload)
            .unwrap_or_else(|e| panic!("{command} failed: {e}"))
    }
}

/// The input of the screen: pages of 3 rows, with month headings.
fn input() -> Value {
    json!({ "from": null, "to": null, "offset": 0, "limit": 3, "group_by_month": true })
}

/// The rows of a page as (kind, running cash in paisa).
fn rows(book: &Value) -> Vec<(String, i64)> {
    book["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["kind"].as_str().unwrap().to_owned(),
                r["running_paisa"].as_i64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn page_1_is_the_newest_money_through_the_real_command() {
    let world = reports_world::full_day();
    let app = App::new(&world);

    // The command needs the signed-in Owner.
    app.ok("auth_logout", json!({}));
    let error = app
        .call("cashbook_get", json!({ "input": input() }))
        .unwrap_err();
    assert_eq!(error["errors"][0]["code"], json!("ERR_NOT_LOGGED_IN"));
    app.ok(
        "auth_login",
        json!({ "input": { "username": "owner", "password": OWNER_PASSWORD } }),
    );

    // Page 1 of 3 (pages of 3): the newest rows, the closing as the first balance. The worked day,
    // newest first: ذاتی خرچہ الف 58,484, دکان خرچہ 60,484, ادائیگی 63,484.
    let first = app.ok("cashbook_get", json!({ "input": input() }));
    assert_eq!(
        (
            &first["offset"],
            &first["limit"],
            &first["page_number"],
            &first["page_count"],
            &first["total_count"]
        ),
        (&json!(0), &json!(3), &json!(1), &json!(3), &json!(8))
    );
    assert_eq!(
        rows(&first),
        [
            ("personal_expense".to_owned(), 5_848_400),
            ("shop_expense".to_owned(), 6_048_400),
            ("payment".to_owned(), 6_348_400)
        ]
    );
    assert_eq!(first["closing_paisa"], json!(5_848_400));
    assert_eq!(first["opening_paisa"], json!(0));
    // The page and the whole range are apart: this page paid out 2,000 + 3,000 + 4,316; the whole
    // range took in 65,000 + 12,800 + 10,000 and paid out 15,000 + 5,000 + 4,316 + 3,000 + 2,000.
    assert_eq!(
        first["page_totals"],
        json!({ "in_paisa": 0, "out_paisa": 931_600 })
    );
    assert_eq!(
        first["totals"],
        json!({ "in_paisa": 8_780_000, "out_paisa": 2_931_600 })
    );
    // October goes on in the next page: 3 of its 6 rows are here.
    assert_eq!(
        first["month_pages"],
        json!([{
            "month": "2026-10",
            "rows_on_page": 3,
            "rows_in_month": 6,
            "continues_before": false,
            "continues_after": true
        }])
    );

    // The last page (offset 6) holds the two oldest rows: the old پیشگی and the opening cash.
    let mut asked = input();
    asked["offset"] = json!(6);
    let last = app.ok("cashbook_get", json!({ "input": asked }));
    assert_eq!(
        (&last["offset"], &last["page_number"], &last["page_count"]),
        (&json!(6), &json!(3), &json!(3))
    );
    assert_eq!(
        rows(&last),
        [
            ("advance".to_owned(), 5_000_000),
            ("opening_cash".to_owned(), 6_500_000)
        ]
    );

    // No limit: the cash book's page of 50, all 8 rows on page 1.
    let whole = app.ok(
        "cashbook_get",
        json!({ "input": { "from": null, "to": null } }),
    );
    assert_eq!(
        (&whole["limit"], &whole["page_count"], &whole["total_count"]),
        (&json!(50), &json!(1), &json!(8))
    );
    assert_eq!(rows(&whole).first().map(|r| r.1), Some(5_848_400));

    // An explicit sort by day, ascending, gives oldest first: the opening cash first.
    let mut oldest = input();
    oldest["sort"] = json!({ "column": "entry_date", "direction": "asc" });
    let oldest = app.ok("cashbook_get", json!({ "input": oldest }));
    assert_eq!(
        rows(&oldest).first(),
        Some(&("opening_cash".to_owned(), 6_500_000))
    );
    assert_eq!(oldest["closing_paisa"], json!(5_848_400));
}
