//! Plan 103: the روزنامچہ commands signed in, through Tauri's real IPC and the real capability
//! file: `roznamcha_day`, `roznamcha_print_data` and the Excel export of the day
//! (`tables_export_excel` with the source `roznamcha`), on the PRD worked day (Section 4, Events 1
//! to 5): cash at the start 50,000, in 22,800, out 14,316, end 58,484. A day after today is
//! refused with `ERR_DATE_IN_FUTURE`.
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

    /// The code and field of a refusal.
    fn refused(&self, command: &str, payload: Value) -> (String, String) {
        let error = self
            .call(command, payload)
            .expect_err("the call should be refused");
        let first = &error["errors"][0];
        (
            first["code"].as_str().unwrap_or_default().to_owned(),
            first["field"].as_str().unwrap_or_default().to_owned(),
        )
    }
}

fn day_input(date: &str) -> Value {
    json!({ "input": { "date": date, "show_history": false, "offset": 0, "limit": 25 } })
}

fn print_input(date: &str) -> Value {
    json!({ "input": { "date": date, "show_history": false, "language": "en" } })
}

fn excel_input(date: &str, path: &str) -> Value {
    json!({ "input": {
        "job_id": "roznamcha-1",
        "path": path,
        "source": { "kind": "roznamcha", "date": date, "show_history": false, "language": "ur" }
    } })
}

#[test]
fn the_roznamcha_commands_give_the_worked_day_to_the_signed_in_owner() {
    let world = reports_world::full_day();
    let app = App::new(&world);
    app.ok("auth_logout", json!({}));
    assert_eq!(
        app.refused("roznamcha_day", day_input("10-10-2026")).0,
        "ERR_NOT_LOGGED_IN"
    );
    app.ok(
        "auth_login",
        json!({ "input": { "username": "owner", "password": OWNER_PASSWORD } }),
    );

    // The day: the figures arrive as paisa.
    let day = app.ok("roznamcha_day", day_input("10-10-2026"));
    let s = &day["summary"];
    assert_eq!(
        [
            &s["cash_start_paisa"],
            &s["cash_in_paisa"],
            &s["cash_out_paisa"],
            &s["cash_end_paisa"]
        ],
        [
            &json!(5_000_000),
            &json!(2_280_000),
            &json!(1_431_600),
            &json!(5_848_400)
        ]
    );
    assert_eq!(
        (&s["dr_total_paisa"], &s["cr_total_paisa"], &s["balanced"]),
        (&json!(8_148_000), &json!(8_148_000), &json!(true))
    );
    assert_eq!(day["total_count"], json!(6));
    let blocks = day["entries"].as_array().unwrap();
    assert_eq!(blocks.len(), 6);
    assert_eq!(
        (&blocks[0]["kind"], &blocks[0]["dr_total_paisa"]),
        (&json!("bikri"), &json!(3_656_400))
    );

    // The print data: the same figures, written by the backend.
    let print = app.ok("roznamcha_print_data", print_input("10-10-2026"));
    let p = &print["summary"];
    assert_eq!(
        [
            &p["cash_start"],
            &p["cash_in"],
            &p["cash_out"],
            &p["cash_end"]
        ],
        [
            &json!("50,000"),
            &json!("22,800"),
            &json!("14,316"),
            &json!("58,484")
        ]
    );
    assert_eq!(print["entries"].as_array().unwrap().len(), 6);

    // The Excel export of the day: a heading row and the lines of each block, saved to a file.
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("roznamcha.xlsx");
    let path = file.to_str().unwrap();
    let saved = app.ok("tables_export_excel", excel_input("10-10-2026", path));
    let lines: usize = blocks
        .iter()
        .map(|b| b["lines"].as_array().unwrap().len())
        .sum();
    assert_eq!(saved["rows"], json!(lines + blocks.len()));
    assert!(saved["size_bytes"].as_u64().unwrap() > 0);
    assert_eq!(&std::fs::read(&file).unwrap()[..2], b"PK", "an xlsx file");

    // The inputs exactly as the screen sends them (frontend-rz): the first load, every filter at
    // once, the print on paper, the print job and the Excel with a type filter.
    let first = app.ok(
        "roznamcha_day",
        json!({ "input": { "date": "2026-10-10", "filters": {}, "show_history": false,
                           "offset": 0, "limit": 25 } }),
    );
    assert_eq!(first["summary"], day["summary"]);
    assert_eq!(first["limit"], json!(25));
    let every = |number: &str, offset: u32| {
        json!({ "input": { "date": "2026-10-10",
            "filters": { "entry_type": "receipt",
                         "party": { "account_id": world.akram, "person_key": null },
                         "number": number },
            "show_history": true, "offset": offset, "limit": 25 } })
    };
    let none = app.ok("roznamcha_day", every("12", 25));
    assert_eq!(
        (&none["total_count"], &none["party"]["name_en"]),
        (&json!(0), &json!("Akram Toll Tax"))
    );
    let receipt = app.ok("roznamcha_day", every("1", 0));
    assert_eq!(receipt["total_count"], json!(1));
    assert_eq!(
        (
            &receipt["entries"][0]["kind"],
            &receipt["summary"]["dr_total_paisa"]
        ),
        (&json!("receipt"), &json!(1_000_000))
    );
    let print_sent = |date: &str| {
        json!({ "date": date, "filters": {}, "show_history": false, "language": "ur",
                "paper": "a4" })
    };
    let ur = app.ok(
        "roznamcha_print_data",
        json!({ "input": print_sent("2026-10-10") }),
    );
    assert_eq!(ur["summary"]["cash_end"], json!("58,484"));
    // The print job reads the same input; a future day stops it before any print window.
    for to in ["pdf", "printer"] {
        assert_eq!(
            app.refused(
                "roznamcha_print",
                json!({ "input": { "print": print_sent("2026-10-11"), "to": to,
                                   "copies": null } }),
            ),
            ("ERR_DATE_IN_FUTURE".to_owned(), "date".to_owned()),
            "{to}"
        );
    }
    let filtered = folder.path().join("receipts.xlsx");
    let saved = app.ok(
        "tables_export_excel",
        json!({ "input": { "job_id": "roznamcha-2", "path": filtered.to_str().unwrap(),
            "source": { "kind": "roznamcha", "date": "2026-10-10",
                        "filters": { "entry_type": "receipt" }, "show_history": true,
                        "language": "en" } } }),
    );
    // The receipt's heading row and its two lines.
    assert_eq!(saved["rows"], json!(3));

    // A day after today is refused on its field, and no file is written.
    let future = folder.path().join("future.xlsx");
    for (command, payload, field) in [
        ("roznamcha_day", day_input("11-10-2026"), "date"),
        ("roznamcha_print_data", print_input("11-10-2026"), "date"),
        (
            "tables_export_excel",
            excel_input("11-10-2026", future.to_str().unwrap()),
            "date",
        ),
    ] {
        assert_eq!(
            app.refused(command, payload),
            ("ERR_DATE_IN_FUTURE".to_owned(), field.to_owned()),
            "{command}"
        );
    }
    assert!(!future.exists());
}
