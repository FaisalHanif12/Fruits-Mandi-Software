//! Plan 113 T1 (PRD FR-7.94, FR-7.96, plan Section 17, Code Standards Q2): the `origin` argument of
//! the commands, through Tauri's real IPC, on the PRD worked day (Section 4, Events 1 to 5).
//!
//! - A cancel, undo, make-inactive, dead-amount, day or month command sent with the origin
//!   `assistant` is refused with `ERR_ASSISTANT_CANNOT_CANCEL`, after the sign-in check, and
//!   changes nothing.
//! - A بکری command (and the چکتا buyer) sent with it is refused with `ERR_ASSISTANT_NO_BIKRI`.
//! - A save sent with it writes its audit rows marked `origin: "assistant"` with the draft number;
//!   the same save with no origin is not marked and works as before.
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

/// The origin of the question panel's entry card.
fn panel(draft: &str) -> Value {
    json!({ "kind": "assistant", "draft_id": draft })
}

/// `payload` with the origin added.
fn with_origin(payload: &Value, origin: Value) -> Value {
    let mut payload = payload.clone();
    payload["origin"] = origin;
    payload
}

/// The first error of a refused call as (code, field).
fn first_error(error: &Value) -> (String, Option<String>) {
    let item = &error["errors"][0];
    (
        item["code"].as_str().unwrap_or_default().to_owned(),
        item["field"].as_str().map(str::to_owned),
    )
}

/// How many rows the books hold that a refused command could have changed.
fn counts(world: &support::World) -> (i64, i64, i64, i64) {
    let conn = common::raw(&world.dir);
    let count = |table: &str| -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    };
    (
        count("journal_entries"),
        count("vouchers"),
        count("audit_log"),
        count("day_closes"),
    )
}

fn signed_in(world: &support::World) -> App {
    let app = App::new(world);
    // The test world may start signed in or out; make sure it is the Owner.
    let _ = app.call("auth_logout", json!({}));
    app.ok(
        "auth_login",
        json!({ "input": { "username": "owner", "password": OWNER_PASSWORD } }),
    );
    app
}

/// Every command that cancels, undoes, makes inactive or active, moves to the dead amount, closes
/// or reopens a day or a month, or runs the one-time openings fix, with a request of the right
/// shape aimed at a record that does not exist (plan 113 Section 4.3).
fn cancel_family() -> Vec<(&'static str, Value)> {
    let by_id = || json!({ "input": { "id": 999_999, "version": 1, "reason": "x" } });
    let by_id_cash = || {
        json!({ "input": { "id": 999_999, "version": 1, "reason": "x",
            "confirm_cash_below_zero": false } })
    };
    let by_move = || json!({ "input": { "move_id": 999_999, "reason": "x" } });
    vec![
        ("vouchers_cancel", by_id()),
        ("fruit_cancel", by_id()),
        ("purchases_cancel", by_id_cash()),
        ("purchases_write_off_undo", by_move()),
        ("trips_cost_cancel", by_id_cash()),
        ("trips_other_sale_cancel", by_id_cash()),
        ("gardens_entry_cancel", by_id_cash()),
        ("gardens_arrival_cancel", by_id_cash()),
        ("gardens_reopen", by_id()),
        (
            "accounts_set_active",
            json!({ "input": { "id": 999_999, "is_active": false } }),
        ),
        (
            "masters_set_active",
            json!({ "input": { "kind": "city", "id": 999_999, "is_active": false } }),
        ),
        (
            "rules_set_active",
            json!({ "input": { "id": 999_999, "is_active": false } }),
        ),
        (
            "masters_dead_mark",
            json!({ "input": { "account_id": 999_999, "entry_date": "11-10-2026",
                "reason": "died", "note": "" } }),
        ),
        (
            "masters_dead_undo",
            json!({ "input": { "mark_id": 999_999, "reason": "x" } }),
        ),
        ("day_close", json!({ "input": { "up_to": "" } })),
        (
            "day_reopen",
            json!({ "input": { "date": "10-10-2026", "reason": "x" } }),
        ),
        (
            "month_close_save",
            json!({ "input": { "month": "2026-10" } }),
        ),
        (
            "month_close_reverse",
            json!({ "input": { "month": "2026-10", "reason": "check" } }),
        ),
        (
            "accounts_openings_to_cash",
            json!({ "input": { "reason": "x", "sign": "adnan",
                "confirm_cash_below_zero": false } }),
        ),
    ]
}

/// Every بكری command and the چکتا buyer, with a request of the right shape (plan 113 W2).
fn bikri_family() -> Vec<(&'static str, Value)> {
    let draft = || json!({ "header": { "entry_date": "10-10-2026" }, "lots": [] });
    vec![
        (
            "bikri_save",
            json!({ "input": { "draft": draft(), "confirm_cash_below_zero": false } }),
        ),
        (
            "bikri_later_sale_save",
            json!({ "input": { "lot_id": 1, "date": "10-10-2026", "sales": [],
                "confirm_cash_below_zero": false } }),
        ),
        (
            "bikri_mixed_save",
            json!({ "input": { "date": "10-10-2026", "carried": [], "new_lots": [],
                "confirm_cash_below_zero": false } }),
        ),
        (
            "bikri_mixed_undo",
            json!({ "input": { "later_entry_ids": [], "new_bikri_id": null,
                "confirm_cash_below_zero": false } }),
        ),
        (
            "bikri_edit_save",
            json!({ "input": { "entry_id": 1, "version": 1, "reason": null, "draft": draft(),
                "confirm_cash_below_zero": false } }),
        ),
        (
            "bikri_cancel",
            json!({ "input": { "id": 1, "version": 1, "reason": "غلط اندراج",
                "confirm_cash_below_zero": false } }),
        ),
        (
            "bikri_undo",
            json!({ "input": { "id": 1, "confirm_cash_below_zero": false } }),
        ),
        (
            "bikri_write_off",
            json!({ "input": { "lot_id": 1, "qty": "1", "reason": "خراب" } }),
        ),
        (
            "bikri_write_off_undo",
            json!({ "input": { "move_id": 1, "reason": "غلط" } }),
        ),
        (
            "chukta_add",
            json!({ "input": { "name_ur": "شاہد", "name_en": "Shahid", "phone": null } }),
        ),
    ]
}

#[test]
fn every_cancel_command_refuses_the_assistant_and_changes_nothing() {
    let world = reports_world::full_day();
    let app = signed_in(&world);
    let before = counts(&world);
    for (command, payload) in cancel_family() {
        let error = app
            .call(command, with_origin(&payload, panel("d-1")))
            .unwrap_err();
        assert_eq!(
            first_error(&error),
            (
                "ERR_ASSISTANT_CANNOT_CANCEL".to_owned(),
                Some("origin".to_owned())
            ),
            "{command}: {error}"
        );
    }
    assert_eq!(
        counts(&world),
        before,
        "a refused command changed the books"
    );
}

#[test]
fn a_cancel_still_works_as_before_with_no_origin_or_the_screen() {
    let world = reports_world::full_day();
    let app = signed_in(&world);
    let before = counts(&world);
    // The same request with no origin and with the screen's reaches the service: the record does
    // not exist, so it is refused for that reason, never for the origin.
    for origin in [None, Some(json!({ "kind": "screen" }))] {
        for (command, payload) in [
            (
                "vouchers_cancel",
                json!({ "input": { "id": 999_999, "version": 1, "reason": "x" } }),
            ),
            (
                "accounts_set_active",
                json!({ "input": { "id": 999_999, "is_active": false } }),
            ),
        ] {
            let payload = match &origin {
                Some(origin) => with_origin(&payload, origin.clone()),
                None => payload,
            };
            let error = app.call(command, payload).unwrap_err();
            let (code, _) = first_error(&error);
            assert!(
                code != "ERR_ASSISTANT_CANNOT_CANCEL" && code != "ERR_ASSISTANT_NO_BIKRI",
                "{command}: {error}"
            );
        }
    }
    // The books are untouched (a refused cancel may write a security audit row, nothing more).
    let after = counts(&world);
    assert_eq!((after.0, after.1), (before.0, before.1));
}

#[test]
fn every_bikri_command_refuses_the_assistant() {
    let world = reports_world::full_day();
    let app = signed_in(&world);
    let before = counts(&world);
    for (command, payload) in bikri_family() {
        let error = app
            .call(command, with_origin(&payload, panel("d-2")))
            .unwrap_err();
        assert_eq!(
            first_error(&error),
            (
                "ERR_ASSISTANT_NO_BIKRI".to_owned(),
                Some("origin".to_owned())
            ),
            "{command}: {error}"
        );
    }
    assert_eq!(
        counts(&world),
        before,
        "a refused command changed the books"
    );
}

#[test]
fn the_sign_in_check_comes_before_the_refusal() {
    let world = reports_world::full_day();
    let app = signed_in(&world);
    app.ok("auth_logout", json!({}));
    for (command, payload) in cancel_family().into_iter().chain(bikri_family()) {
        let error = app
            .call(command, with_origin(&payload, panel("d-3")))
            .unwrap_err();
        assert_eq!(
            first_error(&error).0,
            "ERR_NOT_LOGGED_IN",
            "{command}: {error}"
        );
    }
}

/// The new value of every audit row after `id`.
fn audit_after(world: &support::World, id: i64) -> Vec<Value> {
    let conn = common::raw(&world.dir);
    let mut statement = conn
        .prepare("SELECT new_json FROM audit_log WHERE id > ?1 ORDER BY id")
        .unwrap();
    statement
        .query_map([id], |r| r.get::<_, Option<String>>(0))
        .unwrap()
        .map(|text| {
            text.unwrap()
                .map_or(Value::Null, |t| serde_json::from_str(&t).unwrap())
        })
        .collect()
}

fn last_audit_id(world: &support::World) -> i64 {
    common::raw(&world.dir)
        .query_row("SELECT COALESCE(MAX(id), 0) FROM audit_log", [], |r| {
            r.get(0)
        })
        .unwrap()
}

/// Opens a card: the row the assistant writes when it opens an entry card.
fn open_draft(world: &support::World, draft_id: &str, action: &str, mode: &str) {
    use mandi_services::db::assistant_drafts::{self, NewDraft};
    let now = world.env.ctx.now_text();
    world
        .env
        .ctx
        .db()
        .write(|tx| {
            assistant_drafts::insert(
                tx,
                &NewDraft {
                    draft_id,
                    conversation_id: "c-1",
                    action,
                    mode,
                    entity: None,
                    entity_id: None,
                    created_by: None,
                },
                &now,
            )
            .map_err(mandi_services::db::DbError::from)
        })
        .unwrap();
}

fn draft_outcome(world: &support::World, draft_id: &str) -> String {
    common::raw(&world.dir)
        .query_row(
            "SELECT outcome FROM assistant_drafts WHERE draft_id = ?1",
            [draft_id],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn a_save_from_the_panel_is_marked_in_the_audit_log_and_one_from_a_screen_is_not() {
    let world = reports_world::full_day();
    let app = signed_in(&world);
    let receipt = |amount: &str| {
        json!({ "input": { "date": "10-10-2026", "account_id": world.akram,
            "amount": amount, "collector_staff_id": null, "narration": "" } })
    };

    // From the entry card: marked, and its draft is used up in the same save.
    open_draft(&world, "d-7", "receipt", "new");
    let before = last_audit_id(&world);
    app.ok(
        "vouchers_save_receipt",
        with_origin(&receipt("100"), panel("d-7")),
    );
    let rows = audit_after(&world, before);
    assert!(!rows.is_empty());
    for row in &rows {
        assert_eq!(row["origin"], "assistant", "{row}");
        assert_eq!(row["draft_id"], "d-7", "{row}");
    }
    assert_eq!(draft_outcome(&world, "d-7"), "saved");

    // The same card pressed again saves nothing (plan 113 E2E-79).
    let vouchers = counts(&world).1;
    let error = app
        .call(
            "vouchers_save_receipt",
            with_origin(&receipt("100"), panel("d-7")),
        )
        .unwrap_err();
    assert_eq!(
        first_error(&error),
        (
            "ERR_DRAFT_ALREADY_SAVED".to_owned(),
            Some("origin.draft_id".to_owned())
        ),
        "{error}"
    );
    assert_eq!(counts(&world).1, vouchers);

    // From a screen, with and without the origin: not marked, and it saves as before.
    for payload in [
        receipt("100"),
        with_origin(&receipt("100"), json!({ "kind": "screen" })),
    ] {
        let before = last_audit_id(&world);
        app.ok("vouchers_save_receipt", payload);
        let rows = audit_after(&world, before);
        assert!(!rows.is_empty());
        assert!(
            rows.iter().all(|row| row.get("origin").is_none()),
            "{rows:?}"
        );
    }
}

#[test]
fn a_bad_or_unknown_draft_number_saves_nothing() {
    let world = reports_world::full_day();
    let app = signed_in(&world);
    let before = counts(&world);
    let payload = json!({ "input": { "date": "10-10-2026", "account_id": world.akram,
        "amount": "100", "collector_staff_id": null, "narration": "" } });
    for (draft, code) in [
        ("", "ERR_REQUIRED"),
        ("d 7", "ERR_FORMAT_INVALID"),
        // A well formed number that no card opened.
        ("d-none", "ERR_DRAFT_NOT_FOUND"),
    ] {
        let error = app
            .call("vouchers_save_receipt", with_origin(&payload, panel(draft)))
            .unwrap_err();
        assert_eq!(
            first_error(&error),
            (code.to_owned(), Some("origin.draft_id".to_owned())),
            "{draft}: {error}"
        );
    }
    assert_eq!(counts(&world), before);
}

#[test]
fn an_edit_from_the_panel_with_a_wrong_sign_changes_nothing() {
    // Plan 113 E2E-76, through the real command: the sign typed in the card travels in the origin.
    let world = reports_world::full_day();
    let app = signed_in(&world);
    let (id, version): (i64, i64) = common::raw(&world.dir)
        .query_row(
            "SELECT id, version FROM vouchers WHERE type = 'receipt' ORDER BY id LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    open_draft(&world, "d-e", "receipt", "edit");
    let edit = |sign: &str| {
        json!({ "input": { "id": id, "version": version, "reason": "رقم غلط تھی", "sign": sign,
            "entry": { "type": "receipt", "date": "10-10-2026", "account_id": world.akram,
                "amount": "9,000", "collector_staff_id": null, "narration": "" } },
            "origin": { "kind": "assistant", "draft_id": "d-e", "reason": "رقم غلط تھی",
                "sign": sign } })
    };
    let before = counts(&world);
    let error = app.call("vouchers_edit", edit("munshi")).unwrap_err();
    assert_eq!(
        first_error(&error),
        ("ERR_SIGN_WRONG".to_owned(), Some("sign".to_owned())),
        "{error}"
    );
    assert_eq!((counts(&world).0, counts(&world).1), (before.0, before.1));
    assert_eq!(draft_outcome(&world, "d-e"), "open");
    app.ok("vouchers_edit", edit("adnan"));
    assert_eq!(draft_outcome(&world, "d-e"), "saved");
}
