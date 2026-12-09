//! The plan 04 commands through Tauri's real IPC and the real capability file: JSON shapes,
//! errors, and the sign-in check on every command (D1-A12, D1-A13, NFR-SEC-4). There are no
//! roles: the Owner is the only user (PRD Section 2).
#![cfg(test)]

mod common;

use std::sync::OnceLock;

use mandi_app_lib::state::AppState;
use mandi_services::testing::TestEnv;
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;
use tempfile::TempDir;

const OWNER_PASSWORD: &str = "secret1";

/// One global capturing subscriber for this test file: commands run on worker threads.
fn log() -> &'static common::Capture {
    static LOG: OnceLock<common::Capture> = OnceLock::new();
    LOG.get_or_init(|| {
        let capture = common::Capture::default();
        tracing::subscriber::set_global_default(mandi_app_lib::logging::subscriber(
            capture.clone(),
        ))
        .unwrap();
        capture
    })
}

struct Harness {
    _app: tauri::App<MockRuntime>,
    window: tauri::WebviewWindow<MockRuntime>,
    dir: TempDir,
    /// The wall clock of the books.
    clock: std::sync::Arc<mandi_services::db::clock::ManualClock>,
}

impl Harness {
    fn new() -> Self {
        log();
        let dir = tempfile::tempdir().unwrap();
        let env = TestEnv::new(dir.path()).unwrap();
        let clock = env.clock.clone();
        let state = AppState::with_context(env.ctx.clone());
        let app = mock_builder()
            .manage(state)
            .invoke_handler(mandi_app_lib::handler())
            .build(mandi_app_lib::context())
            .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        Self {
            _app: app,
            window,
            dir,
            clock,
        }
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

    fn code(&self, command: &str, payload: Value) -> String {
        let error = self.call(command, payload).unwrap_err();
        error["errors"][0]["code"].as_str().unwrap().to_owned()
    }

    fn login(&self, username: &str, password: &str) -> Result<Value, Value> {
        self.call(
            "auth_login",
            json!({ "input": { "username": username, "password": password } }),
        )
    }

    /// Runs one statement on the data file, to write what only OLD data has (a truck number: a new
    /// بکری has none, PRD v1.34, plan 71 H1 to H3).
    fn exec(&self, statement: &str) {
        mandi_services::db::rusqlite::Connection::open(
            self.dir.path().join("data").join("mandi.db"),
        )
        .unwrap()
        .execute(statement, mandi_services::db::rusqlite::params![])
        .unwrap();
    }

    fn sql<T: rusqlite_free::FromSqlText>(&self, query: &str) -> T {
        let conn = mandi_services::db::rusqlite::Connection::open(
            self.dir.path().join("data").join("mandi.db"),
        )
        .unwrap();
        let text: String = conn
            .query_row(query, [], |r| r.get::<_, rusqlite_free::Text>(0))
            .unwrap()
            .0;
        T::from_text(&text)
    }

    /// Runs the wizard and signs the Owner in. Returns the recovery code.
    fn set_up_and_login(&self) -> String {
        let done = self.ok("setup_first_run", json!({ "input": first_run() }));
        self.ok_login("owner", OWNER_PASSWORD);
        done["recovery_code"].as_str().unwrap().to_owned()
    }

    fn ok_login(&self, username: &str, password: &str) -> Value {
        self.login(username, password)
            .unwrap_or_else(|e| panic!("login failed: {e}"))
    }
}

/// Reads one value of a query as text.
mod rusqlite_free {
    use mandi_services::db::rusqlite::types::{FromSql, FromSqlResult, ValueRef};

    pub struct Text(pub String);

    impl FromSql for Text {
        fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
            Ok(Text(match value {
                ValueRef::Integer(i) => i.to_string(),
                ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
                ValueRef::Null => String::new(),
                other => format!("{other:?}"),
            }))
        }
    }

    pub trait FromSqlText {
        fn from_text(text: &str) -> Self;
    }

    impl FromSqlText for String {
        fn from_text(text: &str) -> Self {
            text.to_owned()
        }
    }

    impl FromSqlText for i64 {
        fn from_text(text: &str) -> Self {
            text.parse().unwrap_or(-1)
        }
    }
}

fn first_run() -> Value {
    json!({
        "firm_name_ur": "ماہر عدنان اینڈ برادرز",
        "firm_name_en": "Maher Adnan and Brothers",
        "mandi_ur": "نئی سبزی منڈی کوٹ رادھا کشن",
        "mandi_en": "New Sabzi Mandi Kot Radha Kishan",
        "address": "Kot Radha Kishan",
        "phone": "0300-1234567",
        "owner_username": "owner",
        "owner_display_name": "Maher Adnan",
        "password": OWNER_PASSWORD,
        "password_repeat": OWNER_PASSWORD,
    })
}

fn is_reference(text: &str) -> bool {
    text.len() == 15
        && text.starts_with("E-")
        && text.as_bytes().get(10) == Some(&b'-')
        && text[2..10].bytes().all(|c| c.is_ascii_digit())
        && text[11..].bytes().all(|c| c.is_ascii_digit())
}

#[test]
fn the_json_shapes_are_the_contract() {
    let h = Harness::new();
    let conf: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    // Before the wizard.
    let status = h.ok("auth_status", json!({}));
    assert_eq!(
        status,
        json!({
            "first_run": true, "session": null, "locked": false, "login_language": "ur",
            "firm": { "name_ur": "", "name_en": "", "mandi_ur": "", "mandi_en": "" },
            "app_version": conf["version"],
        })
    );
    let done = h.ok("setup_first_run", json!({ "input": first_run() }));
    assert_eq!(
        done.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["recovery_code"]
    );
    // Sign in: the SessionUser.
    let user = h.ok_login("Owner", OWNER_PASSWORD);
    assert_eq!(
        user,
        json!({ "id": 1, "username": "owner", "display_name": "Maher Adnan", "language": "ur", "text_size": 100 })
    );
    let status = h.ok("auth_status", json!({}));
    assert_eq!(status["first_run"], false);
    assert_eq!(status["session"], user);
    assert_eq!(status["firm"]["name_en"], "Maher Adnan and Brothers");
    // The rest of the read commands.
    let settings = h.ok("settings_get", json!({}));
    assert_eq!(settings["idle_lock_minutes"], 15);
    assert_eq!(settings["default_language"], "ur");
    assert_eq!(settings["number_grouping"], "international");
    // Up to four firm phones (plan 100 H).
    assert_eq!(settings["firm"]["phones"], json!(["03001234567"]));
    assert_eq!(h.ok("day_status", json!({}))["today_open"], true);
    assert_eq!(h.ok("day_status", json!({}))["closed_up_to"], Value::Null);
    // Writes return null or the saved value.
    assert_eq!(
        h.ok(
            "settings_set_security",
            json!({ "input": { "idle_lock_minutes": "20" } })
        ),
        Value::Null
    );
    assert_eq!(
        h.ok(
            "settings_set_default_language",
            json!({ "input": { "language": "en" } })
        ),
        Value::Null
    );
    assert_eq!(
        h.ok(
            "prefs_set",
            json!({ "input": { "key": "text_size", "value": "120" } })
        ),
        Value::Null
    );
    assert_eq!(
        h.ok(
            "prefs_set",
            json!({ "input": { "key": "language", "value": "en" } })
        ),
        Value::Null
    );
    assert_eq!(
        h.ok(
            "prefs_set",
            json!({ "input": { "key": "last_screen", "value": "/bikri" } })
        ),
        Value::Null
    );
    let firm = settings["firm"].clone();
    assert_eq!(
        h.ok("settings_set_firm", json!({ "input": firm })),
        settings["firm"]
    );
    assert_eq!(h.ok("auth_lock", json!({})), Value::Null);
    assert_eq!(h.ok("auth_status", json!({}))["locked"], true);
    let again = h.ok(
        "auth_unlock",
        json!({ "input": { "password": OWNER_PASSWORD } }),
    );
    assert_eq!(
        (again["language"].as_str(), again["text_size"].as_i64()),
        (Some("en"), Some(120))
    );
    assert_eq!(h.ok("auth_logout", json!({})), Value::Null);
}

#[test]
fn errors_arrive_as_ui_errors_with_codes_fields_values_and_a_reference() {
    let h = Harness::new();
    // Field errors of the wizard, all together.
    let mut bad = first_run();
    bad["firm_name_ur"] = json!("English");
    bad["password"] = json!("abc");
    bad["password_repeat"] = json!("abd");
    let error = h
        .call("setup_first_run", json!({ "input": bad }))
        .unwrap_err();
    assert_eq!(error["ok"], false);
    assert!(is_reference(error["ref"].as_str().unwrap()), "{error}");
    let items = error["errors"].as_array().unwrap();
    let find = |field: &str| {
        items
            .iter()
            .find(|i| i["field"] == field)
            .unwrap_or_else(|| panic!("{field} in {error}"))
    };
    assert_eq!(find("firm_name_ur")["code"], "ERR_NAME_UR_SCRIPT");
    assert_eq!(find("password")["code"], "ERR_PASSWORD_TOO_SHORT");
    assert_eq!(find("password")["values"], json!({ "min": 6 }));
    h.ok("setup_first_run", json!({ "input": first_run() }));
    // A wrong password: the field, and the tries left as a value.
    let error = h.login("owner", "nope-nope").unwrap_err();
    assert_eq!(
        error["errors"],
        json!([{ "code": "ERR_WRONG_PASSWORD", "field": "password", "values": { "tries_left": 9 } }])
    );
    // The tenth wrong try is the lock (10 in a step, Umar 12-11-2026).
    for _ in 0..8 {
        h.login("owner", "nope-nope").unwrap_err();
    }
    let error = h.login("owner", "nope-nope").unwrap_err();
    assert_eq!(error["errors"][0]["code"], "ERR_LOCKED_WAIT");
    assert_eq!(error["errors"][0]["values"], json!({ "seconds": 60 }));
    assert_eq!(error["errors"][0]["field"], Value::Null);
    // The reference is written to the log with the codes.
    let reference = error["ref"].as_str().unwrap();
    assert!(
        log()
            .text()
            .lines()
            .any(|l| l.contains(reference) && l.contains("ErrLockedWait")),
        "{reference} not in the log"
    );
    // A second wizard.
    assert_eq!(
        h.code("setup_first_run", json!({ "input": first_run() })),
        "ERR_ALREADY_SET_UP"
    );
}

/// Every command, its payload, and whether it needs the Owner signed in (false: open to everyone).
fn command_table() -> Vec<(&'static str, Value, bool)> {
    let firm = json!({ "name_ur": "فرم", "name_en": "Firm", "mandi_ur": "منڈی", "mandi_en": "Mandi", "address": "", "phone": "" });
    vec![
        ("app_info", json!({}), false),
        ("app_data_status", json!({}), false),
        ("auth_status", json!({}), false),
        ("setup_first_run", json!({ "input": first_run() }), false),
        (
            "auth_login",
            json!({ "input": { "username": "x", "password": "y" } }),
            false,
        ),
        (
            "auth_recover",
            json!({ "input": { "username": "x", "recovery_code": "y", "new_password": "abcdef", "new_password_repeat": "abcdef" } }),
            false,
        ),
        ("auth_logout", json!({}), true),
        ("auth_lock", json!({}), true),
        ("auth_unlock", json!({ "input": { "password": "y" } }), true),
        (
            "auth_change_password",
            json!({ "input": { "current": "y", "new": "abcdef", "repeat": "abcdef" } }),
            true,
        ),
        ("settings_get", json!({}), true),
        (
            "prefs_set",
            json!({ "input": { "key": "text_size", "value": "110" } }),
            true,
        ),
        ("day_status", json!({}), true),
        (
            "translit_suggest",
            json!({ "input": { "text": "arshad", "direction": "to_urdu" } }),
            true,
        ),
        (
            "translit_learn",
            json!({ "input": { "roman": "xyz", "urdu": "زیڈ", "kind": "word" } }),
            true,
        ),
        ("translit_pairs_list", json!({ "input": {} }), true),
        (
            "masters_list",
            json!({ "input": { "kind": "city", "include_inactive": true } }),
            true,
        ),
        (
            "masters_save",
            json!({ "input": { "kind": "city", "id": null, "version": null, "code": "", "name_ur": "لاہور", "name_en": "Lahore", "confirmed_rules_words": [] } }),
            true,
        ),
        (
            "masters_set_active",
            json!({ "input": { "kind": "city", "id": 1, "is_active": false } }),
            true,
        ),
        (
            "masters_next_code",
            json!({ "input": { "kind": "city" } }),
            true,
        ),
        (
            "search_masters",
            json!({ "input": { "scope": "city", "text": "lah", "limit": 10 } }),
            true,
        ),
        (
            "search_recent",
            json!({ "input": { "scope": "city" } }),
            true,
        ),
        (
            "search_touch",
            json!({ "input": { "scope": "city", "id": 1 } }),
            true,
        ),
        ("accounts_get", json!({ "input": { "id": 1 } }), true),
        (
            "accounts_list",
            json!({ "input": { "filter": { "account_type": null, "text": "", "include_inactive": true }, "offset": 0, "limit": 10 } }),
            true,
        ),
        (
            "accounts_set_active",
            json!({ "input": { "id": 1, "is_active": false } }),
            true,
        ),
        (
            "accounts_next_code",
            json!({ "input": { "account_type": "buyer", "control_id": null } }),
            true,
        ),
        (
            "accounts_similar",
            json!({ "input": { "name_ur": "", "name_en": "akram", "phone": "", "exclude_id": null } }),
            true,
        ),
        (
            "accounts_openings_preview",
            json!({ "input": { "lines": [] } }),
            true,
        ),
        (
            "accounts_openings_save",
            json!({ "input": { "lines": [] } }),
            true,
        ),
        ("accounts_openings_to_cash_preview", json!({}), true),
        (
            "accounts_openings_to_cash",
            json!({ "input": { "reason": "x", "sign": "adnan", "confirm_cash_below_zero": false } }),
            true,
        ),
        ("coa_tree", json!({}), true),
        (
            "coa_control_accounts",
            json!({ "input": { "control_id": 1, "offset": 0, "limit": 25 } }),
            true,
        ),
        ("coa_heads_list", json!({}), true),
        ("coa_controls_list", json!({}), true),
        (
            "search_accounts",
            json!({ "input": { "scope": "buyer", "control_id": null, "text": "1", "limit": 10 } }),
            true,
        ),
        (
            "search_global",
            json!({ "input": { "text": "akram", "limit": 10 } }),
            true,
        ),
        (
            "search_accounts_recent",
            json!({ "input": { "scope": "control", "control_id": 1 } }),
            true,
        ),
        (
            "search_accounts_touch",
            json!({ "input": { "scope": "buyer", "control_id": null, "id": 1 } }),
            true,
        ),
        (
            "accounts_resolve_code",
            json!({ "input": { "scope": "buyer", "control_id": null, "text": "1" } }),
            true,
        ),
        (
            "accounts_balances",
            json!({ "input": { "ids": [1] } }),
            true,
        ),
        (
            "assist_party_card",
            json!({ "input": { "account_id": 1 } }),
            true,
        ),
        (
            "rules_list",
            json!({ "input": { "filter": { "side": null, "charge_type": null, "account_id": null, "item_id": null, "include_inactive": true } } }),
            true,
        ),
        ("rules_get", json!({ "input": { "id": 1 } }), true),
        (
            "rules_save",
            json!({ "input": { "id": null, "version": null, "side": "seller", "charge_type": "commission",
                "account_id": null, "item_id": null, "item_group": null, "method": "percent", "value": "6",
                "from_date": "01-01-2026", "to_date": "", "is_active": true, "note": "" } }),
            true,
        ),
        (
            "rules_set_active",
            json!({ "input": { "id": 1, "is_active": false } }),
            true,
        ),
        (
            "rules_test",
            json!({ "input": { "seller_id": 1, "buyer_id": 2, "item_id": 1, "date": "10-10-2026", "qty": "20", "rate": "600" } }),
            true,
        ),
        ("settings_get_charges", json!({}), true),
        (
            "settings_set_charges",
            json!({ "input": {
                "seller_commission": { "version": 1, "method": "percent", "value": "6" },
                "buyer_commission": { "version": 1, "method": "percent", "value": "6" },
                "laga_fruit": { "version": 1, "method": "per_unit", "value": "8" } } }),
            true,
        ),
        ("settings_get_overrides", json!({}), true),
        (
            "purchases_preview",
            json!({ "input": { "trip_id": 1, "date": "10-10-2026", "supplier": null, "item_id": 1,
                "packing_id": 1, "qty": "20", "weight": null, "rate": "500", "freight": "400", "labour": null,
                "other_cost": null, "note": null, "parts": [], "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "purchases_save",
            json!({ "input": { "trip_id": 1, "date": "10-10-2026", "supplier": null, "item_id": 1,
                "packing_id": 1, "qty": "20", "weight": null, "rate": "500", "freight": "400", "labour": null,
                "other_cost": null, "note": null, "parts": [], "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "purchases_cancel",
            json!({ "input": { "id": 1, "version": 1, "reason": "x", "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "purchases_list",
            json!({ "input": { "trip_id": null, "from": null, "to": null, "item_id": null, "state": null,
                "offset": 0, "limit": 0 } }),
            true,
        ),
        ("purchases_get", json!({ "input": { "id": 1 } }), true),
        (
            "purchases_write_off",
            json!({ "input": { "purchase_id": 1, "qty": "1", "reason": "x" } }),
            true,
        ),
        (
            "purchases_write_off_undo",
            json!({ "input": { "move_id": 1, "reason": "x" } }),
            true,
        ),
        (
            "purchases_set_sell_date",
            json!({ "input": { "id": 1, "version": 1, "sell_date": "11-10-2026" } }),
            true,
        ),
        (
            "purchases_entry_preview",
            json!({ "input": { "trip_id": 1, "date": "10-10-2026", "supplier": null, "sell_date": null,
                "parts": [], "confirm_cash_below_zero": false, "lines": [] } }),
            true,
        ),
        (
            "purchases_entry_save",
            json!({ "input": { "trip_id": 1, "date": "10-10-2026", "supplier": null, "sell_date": null,
                "parts": [], "confirm_cash_below_zero": false, "lines": [] } }),
            true,
        ),
        (
            "purchases_change_split",
            json!({ "input": { "id": 1, "version": 1, "other_qty": "5", "shop_name": null } }),
            true,
        ),
        (
            "gardens_arrival_entry_preview",
            json!({ "input": { "garden_id": 1, "date": "10-10-2026", "sell_date": null, "lines": [] } }),
            true,
        ),
        (
            "gardens_arrival_entry_save",
            json!({ "input": { "garden_id": 1, "date": "10-10-2026", "sell_date": null, "lines": [] } }),
            true,
        ),
        (
            "gardens_arrival_change_split",
            json!({ "input": { "id": 1, "version": 1, "other_qty": "5", "shop_name": null } }),
            true,
        ),
        ("trips_defaults", json!({}), true),
        (
            "trips_create",
            json!({ "input": { "date": "10-10-2026", "market": null, "sent_person": null, "note": null,
                "partners": [{ "partner_id": 1, "share": "100", "source": "shop" }] } }),
            true,
        ),
        (
            "trips_set_partners",
            json!({ "input": { "id": 1, "version": 1,
                "partners": [{ "partner_id": 1, "share": "100", "source": "shop" }] } }),
            true,
        ),
        (
            "trips_list",
            json!({ "input": { "from": null, "to": null, "status": null, "partner_id": null, "search": null,
                "offset": 0, "limit": 0 } }),
            true,
        ),
        (
            "trips_get",
            json!({ "input": { "id": 1, "entries_offset": 0, "entries_limit": 0 } }),
            true,
        ),
        ("trips_summary", json!({}), true),
        (
            "ventures_list",
            json!({ "input": { "kind": "all", "status": "all", "text": null, "from": null, "to": null,
                "page": 1, "limit": 0 } }),
            true,
        ),
        (
            "trips_cost_preview",
            json!({ "input": { "trip_id": 1, "date": "10-10-2026", "amount": "4,000", "reason": "x",
                "parts": [], "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "trips_cost_save",
            json!({ "input": { "trip_id": 1, "date": "10-10-2026", "amount": "4,000", "reason": "x",
                "parts": [], "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "trips_cost_cancel",
            json!({ "input": { "id": 1, "version": 1, "reason": "x", "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "trips_other_sale_preview",
            json!({ "input": { "trip_id": 1, "date": "10-10-2026", "shop": null, "purchase_id": 1,
                "qty": "5", "amount": "3,000", "note": null } }),
            true,
        ),
        (
            "trips_other_sale_save",
            json!({ "input": { "trip_id": 1, "date": "10-10-2026", "shop": null, "purchase_id": 1,
                "qty": "5", "amount": "3,000", "note": null } }),
            true,
        ),
        (
            "trips_other_sale_cancel",
            json!({ "input": { "id": 1, "version": 1, "reason": "x", "confirm_cash_below_zero": false } }),
            true,
        ),
        ("gardens_defaults", json!({}), true),
        (
            "gardens_create_preview",
            json!({ "input": { "name_ur": "شاہ پور باغ", "name_en": "Shahpur Garden", "confirmed_rules_words": [], "date": "10-10-2026", "item_id": null, "rent": "50,000", "season_end": null, "note": null, "partners": [{ "partner_id": 1, "share": "100", "source": "shop" }], "paid_now": null, "parts": [], "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "gardens_create",
            json!({ "input": { "name_ur": "شاہ پور باغ", "name_en": "Shahpur Garden", "confirmed_rules_words": [], "date": "10-10-2026", "item_id": null, "rent": "50,000", "season_end": null, "note": null, "partners": [{ "partner_id": 1, "share": "100", "source": "shop" }], "paid_now": null, "parts": [], "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "gardens_set_partners",
            json!({ "input": { "id": 1, "version": 1, "partners": [{ "partner_id": 1, "share": "100", "source": "shop" }] } }),
            true,
        ),
        ("gardens_list", json!({ "input": {} }), true),
        ("gardens_get", json!({ "input": { "id": 1 } }), true),
        ("gardens_summary", json!({}), true),
        (
            "gardens_entry_preview",
            json!({ "input": { "type": "installment", "garden_id": 1, "date": "10-10-2026", "amount": "30,000", "reason": "x", "parts": [], "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "gardens_entry_save",
            json!({ "input": { "type": "other_sale", "garden_id": 1, "date": "10-10-2026", "shop": null, "qty": "20", "amount": "10,000", "note": null } }),
            true,
        ),
        (
            "gardens_entry_cancel",
            json!({ "input": { "id": 1, "version": 1, "reason": "x", "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "gardens_close_preview",
            json!({ "input": { "id": 1, "version": 1, "date": "13-10-2026" } }),
            true,
        ),
        (
            "gardens_close",
            json!({ "input": { "id": 1, "version": 1, "date": "13-10-2026" } }),
            true,
        ),
        (
            "gardens_reopen",
            json!({ "input": { "id": 1, "version": 1, "reason": "x" } }),
            true,
        ),
        (
            "gardens_arrival_save",
            json!({ "input": { "garden_id": 1, "date": "10-10-2026", "sell_date": null, "item_id": 1,
                "packing_id": 1, "qty": "100", "weight": null, "note": null } }),
            true,
        ),
        (
            "gardens_arrival_cancel",
            json!({ "input": { "id": 1, "version": 1, "reason": "x" } }),
            true,
        ),
        (
            "gardens_arrival_set_sell_date",
            json!({ "input": { "id": 1, "version": 1, "sell_date": "11-10-2026" } }),
            true,
        ),
        (
            "gardens_sale_money",
            json!({ "input": { "garden_id": 1, "from": null, "to": null, "arrival_id": null, "search": null, "offset": 0, "limit": 0 } }),
            true,
        ),
        (
            "gardens_arrivals_list",
            json!({ "input": { "garden_id": null, "from": null, "to": null, "item_id": null,
                "state": null, "offset": 0, "limit": 0 } }),
            true,
        ),
        ("gardens_arrival_get", json!({ "input": { "id": 1 } }), true),
        (
            "gardens_arrival_write_off",
            json!({ "input": { "arrival_id": 1, "qty": "1", "reason": "x" } }),
            true,
        ),
        (
            "gardens_arrival_write_off_undo",
            json!({ "input": { "move_id": 1, "reason": "x" } }),
            true,
        ),
        (
            "fruit_preview",
            json!({ "input": { "for_guests": false, "partner_id": 1, "date": "10-10-2026", "source": "other_shop", "lot_id": null, "agent_account_id": 1, "item_id": 1, "packing_id": 1, "qty": "2", "weight": null, "rate": "580", "note": null } }),
            true,
        ),
        (
            "fruit_save",
            json!({ "input": { "for_guests": false, "partner_id": 1, "date": "10-10-2026", "source": "other_shop", "lot_id": null, "agent_account_id": 1, "item_id": 1, "packing_id": 1, "qty": "2", "weight": null, "rate": "580", "note": null } }),
            true,
        ),
        (
            "fruit_edit",
            json!({ "input": { "id": 1, "version": 1, "reason": "x", "entry": { "for_guests": false, "partner_id": 1, "date": "10-10-2026", "source": "other_shop", "lot_id": null, "agent_account_id": 1, "item_id": 1, "packing_id": 1, "qty": "2", "weight": null, "rate": "580", "note": null } } }),
            true,
        ),
        (
            "fruit_cancel",
            json!({ "input": { "id": 1, "version": 1, "reason": "x" } }),
            true,
        ),
        ("fruit_get", json!({ "input": { "id": 1 } }), true),
        ("fruit_list", json!({ "input": {} }), true),
        ("fruit_lots", json!({ "input": {} }), true),
        (
            "fruit_agent_shop_add",
            json!({ "input": { "name_ur": "حاجی ٹریڈرز", "name_en": "Haji Traders", "phone": "" } }),
            true,
        ),
        (
            "masters_dead_preview",
            json!({ "input": { "account_id": 1 } }),
            true,
        ),
        (
            "masters_dead_mark",
            json!({ "input": { "account_id": 1, "entry_date": "11-10-2026", "reason": "died", "note": "" } }),
            true,
        ),
        (
            "masters_dead_undo",
            json!({ "input": { "mark_id": 1, "reason": "x" } }),
            true,
        ),
        (
            "reports_dead_amount",
            json!({ "input": { "filter": "owed", "search": "", "offset": 0, "limit": 10 } }),
            true,
        ),
        (
            "vouchers_save_advance",
            json!({ "input": { "date": "10-10-2026", "seller_account_id": 1, "amount": "15,000", "expected_goods": "", "narration": "" } }),
            true,
        ),
        (
            "vouchers_preview_advances",
            json!({ "input": { "lines": [] } }),
            true,
        ),
        (
            "vouchers_save_advances",
            json!({ "input": { "lines": [] } }),
            true,
        ),
        (
            "vouchers_list",
            json!({ "input": { "voucher_type": "advance", "from": "", "to": "" } }),
            true,
        ),
        (
            "assist_advances",
            json!({ "input": { "seller_id": 1 } }),
            true,
        ),
        (
            "vouchers_save_receipt",
            json!({ "input": { "date": "10-10-2026", "account_id": 1, "amount": "10,000", "collector_staff_id": null, "narration": "" } }),
            true,
        ),
        (
            "vouchers_save_payment",
            json!({ "input": { "date": "10-10-2026", "account_id": 1, "amount": "4,316", "reason": "", "narration": "" } }),
            true,
        ),
        (
            "vouchers_preview",
            json!({ "input": { "entry": { "type": "receipt", "date": "10-10-2026", "account_id": 1, "amount": "10,000", "collector_staff_id": null, "narration": "" }, "replacing_voucher_id": null } }),
            true,
        ),
        (
            "vouchers_edit",
            json!({ "input": { "id": 1, "version": 1, "reason": "", "entry": { "type": "receipt", "date": "10-10-2026",
                "account_id": 1, "amount": "10,000", "collector_staff_id": null, "narration": "" } } }),
            true,
        ),
        (
            "vouchers_cancel",
            json!({ "input": { "id": 1, "version": 1, "reason": "x" } }),
            true,
        ),
        ("vouchers_get", json!({ "input": { "id": 1 } }), true),
        (
            "vouchers_open_for_edit",
            json!({ "input": { "id": 1 } }),
            true,
        ),
        (
            "vouchers_save_receipts_batch",
            json!({ "input": { "rows": [] } }),
            true,
        ),
        (
            "advances_report",
            json!({ "input": { "seller_id": null, "as_of": "" } }),
            true,
        ),
        (
            "assist_open_bills",
            json!({ "input": { "account_id": 1 } }),
            true,
        ),
        (
            "assist_open_payables",
            json!({ "input": { "seller_id": 1, "include_settled": false } }),
            true,
        ),
        // Plan 101: the payable khatas of the خرچہ screen.
        (
            "vouchers_payable_khatas",
            json!({ "input": { "text": "" } }),
            true,
        ),
        (
            "assist_collection_list",
            json!({ "input": { "date": "10-10-2026", "collector_staff_id": null, "city_id": null } }),
            true,
        ),
        (
            "day_close_preview",
            json!({ "input": { "up_to": "" } }),
            true,
        ),
        ("day_close", json!({ "input": { "up_to": "" } }), true),
        (
            "day_reopen",
            json!({ "input": { "date": "10-10-2026", "reason": "x" } }),
            true,
        ),
        ("partners_list", json!({}), true),
        ("partners_get", json!({ "input": { "id": 1 } }), true),
        (
            "partners_create",
            json!({ "input": { "name_ur": "الف", "name_en": "Partner A", "opening_capital": null,
                "confirmed_rules_words": [] } }),
            true,
        ),
        (
            "partners_update",
            json!({ "input": { "id": 1, "version": 1, "name_ur": "الف", "name_en": "Partner A",
                "is_active": true, "confirmed_rules_words": [] } }),
            true,
        ),
        (
            "partners_set_shares",
            json!({ "input": { "effective_from": "10-10-2026",
                "shares": [{ "partner_id": 1, "share": "100" }] } }),
            true,
        ),
        (
            "partners_check_shares",
            json!({ "input": { "shares": [{ "partner_id": 1, "share": "100" }] } }),
            true,
        ),
        ("partners_overview", json!({}), true),
        (
            "cashbook_get",
            json!({ "input": { "from": null, "to": null, "offset": 0, "limit": 0 } }),
            true,
        ),
        (
            "vouchers_save_shop_expense",
            json!({ "input": { "date": "10-10-2026", "expense_head_id": 1, "amount": "3,000", "paid_to": null, "narration": null, "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "vouchers_save_personal_expense",
            json!({ "input": { "date": "10-10-2026", "partner_id": 1, "amount": "2,000", "reason": "x", "return_by": null, "taken_by": null, "narration": null, "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "vouchers_save_personal_return",
            json!({ "input": { "date": "11-10-2026", "partner_id": 1, "amount": "2,000", "narration": null } }),
            true,
        ),
        (
            "vouchers_preview_expense",
            json!({ "input": { "entry": { "type": "shop_expense", "date": "10-10-2026", "expense_head_id": 1, "amount": "3,000", "paid_to": null, "narration": null, "confirm_cash_below_zero": false }, "replacing_voucher_id": null } }),
            true,
        ),
        (
            "partner_takes",
            json!({ "input": { "partner_id": 1, "offset": 0, "limit": 0 } }),
            true,
        ),
        (
            "vouchers_list_print_data",
            json!({ "input": { "list": { "voucher_type": "advance", "from": "", "to": "" }, "language": "ur" } }),
            true,
        ),
        (
            "vouchers_print_list",
            json!({ "input": { "sheet": { "list": { "voucher_type": "advance", "from": "", "to": "" }, "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "partner_takes_print_data",
            json!({ "input": { "list": { "partner_id": null, "from": null, "to": null }, "language": "ur" } }),
            true,
        ),
        (
            "partner_takes_print",
            json!({ "input": { "sheet": { "list": { "partner_id": null, "from": null, "to": null }, "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "vouchers_repeat_last_month_preview",
            json!({ "input": { "month": "2026-10" } }),
            true,
        ),
        ("masters_expense_heads", json!({}), true),
        (
            "vouchers_save_money_lent",
            json!({ "input": { "date": "10-10-2026", "person_account_id": 1, "amount": "5,000", "reason": "x", "return_by": null, "narration": null, "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "vouchers_save_money_lent_return",
            json!({ "input": { "date": "11-10-2026", "person_account_id": 1, "amount": "3,000", "mode": "cash", "salary_head_id": null, "narration": null } }),
            true,
        ),
        (
            "lent_person_create",
            json!({ "input": { "name_ur": "اسلم", "name_en": "Aslam", "phone": null, "staff_id": null, "confirmed_rules_words": [] } }),
            true,
        ),
        (
            "lent_list",
            json!({ "input": { "person_id": 1, "offset": 0, "limit": 0 } }),
            true,
        ),
        (
            "lent_report",
            json!({ "input": { "as_of": null, "offset": 0, "limit": 0 } }),
            true,
        ),
        ("assist_attention_overdue", json!({}), true),
        (
            "vouchers_save_capital_in",
            json!({ "input": { "date": "11-10-2026", "partner_id": 1, "amount": "50,000", "narration": null, "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "vouchers_save_capital_out",
            json!({ "input": { "date": "20-10-2026", "partner_id": 1, "amount": "10,000", "narration": null, "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "capital_history",
            json!({ "input": { "partner_id": 1, "offset": 0, "limit": 0 } }),
            true,
        ),
        (
            "partners_statement",
            json!({ "input": { "partner_id": 1, "from": null, "to": null, "offset": 0, "limit": 0 } }),
            true,
        ),
        (
            "khata_create",
            json!({ "input": { "name_ur": "خاندانی کھاتہ", "name_en": "Family Khata", "note": null, "confirmed_rules_words": [] } }),
            true,
        ),
        (
            "vouchers_save_khata_out",
            json!({ "input": { "date": "10-10-2026", "khata_account_id": 1, "amount": "10,000", "reason": "x", "narration": null, "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "vouchers_save_khata_in",
            json!({ "input": { "date": "11-10-2026", "khata_account_id": 1, "amount": "4,000", "reason": "x", "narration": null, "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "khata_statement",
            json!({ "input": { "khata_account_id": 1, "from": null, "to": null, "offset": 0, "limit": 0 } }),
            true,
        ),
        (
            "general_preview",
            json!({ "input": { "date": "10-10-2026", "lines": [{ "account_id": 1, "dr": "100", "cr": "", "narration": null }, { "account_id": 2, "dr": "", "cr": "100", "narration": null }] } }),
            true,
        ),
        (
            "general_save",
            json!({ "input": { "date": "10-10-2026", "narration": null, "lines": [{ "account_id": 1, "dr": "100", "cr": "", "narration": null }, { "account_id": 2, "dr": "", "cr": "100", "narration": null }], "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "bikri_preview",
            json!({ "input": { "draft": { "header": { "entry_date": "10-10-2026" }, "lots": [] } } }),
            true,
        ),
        (
            "bikri_seller_paid_spread",
            json!({ "input": { "draft": { "header": { "entry_date": "10-10-2026" }, "lots": [] },
                "entry_id": null, "seller_paid": [] } }),
            true,
        ),
        (
            "assist_seller_memory",
            json!({ "input": { "seller_account_id": 1 } }),
            true,
        ),
        (
            "assist_last_rate",
            json!({ "input": { "item_id": 1, "packing_id": 1, "date": "10-10-2026" } }),
            true,
        ),
        (
            "bikri_save",
            json!({ "input": { "draft": { "header": { "entry_date": "10-10-2026" }, "lots": [] },
                "confirm_cash_below_zero": false } }),
            true,
        ),
        ("bikri_get", json!({ "input": { "id": 1 } }), true),
        (
            "bikri_list",
            json!({ "input": { "date": "10-10-2026" } }),
            true,
        ),
        ("bikri_find", json!({ "input": { "number": 1 } }), true),
        (
            "bikri_navigate",
            json!({ "input": { "current_id": null, "to": "last" } }),
            true,
        ),
        (
            "bikri_stock_list",
            json!({ "input": { "date": null, "from": null, "to": null, "seller_id": null,
                "item_id": null, "include_written_off": false } }),
            true,
        ),
        (
            "bikri_ready_goods",
            json!({ "input": { "date": "10-10-2026" } }),
            true,
        ),
        ("bikri_goods_sources", json!({}), true),
        (
            "bikri_goods_to_load",
            json!({ "input": { "kind": "trip" } }),
            true,
        ),
        (
            "bikri_later_sale_preview",
            json!({ "input": { "lot_id": 1, "date": "10-10-2026", "sales": [] } }),
            true,
        ),
        (
            "bikri_later_sale_save",
            json!({ "input": { "lot_id": 1, "date": "10-10-2026", "sales": [],
                "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "bikri_mixed_preview",
            json!({ "input": { "date": "10-10-2026", "carried": [], "new_lots": [] } }),
            true,
        ),
        (
            "bikri_mixed_save",
            json!({ "input": { "date": "10-10-2026", "carried": [], "new_lots": [],
                "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "bikri_mixed_undo",
            json!({ "input": { "later_entry_ids": [], "new_bikri_id": null,
                "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "bikri_open_for_edit",
            json!({ "input": { "bikri_id": 1, "entry_id": 1 } }),
            true,
        ),
        (
            "bikri_edit_preview",
            json!({ "input": { "entry_id": 1,
                "draft": { "header": { "entry_date": "10-10-2026" }, "lots": [] } } }),
            true,
        ),
        (
            "bikri_edit_save",
            json!({ "input": { "entry_id": 1, "version": 1, "reason": null,
                "draft": { "header": { "entry_date": "10-10-2026" }, "lots": [] },
                "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "bikri_cancel_preview",
            json!({ "input": { "id": 1 } }),
            true,
        ),
        (
            "bikri_cancel",
            json!({ "input": { "id": 1, "version": 1, "reason": "غلط اندراج",
                "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "bikri_undo",
            json!({ "input": { "id": 1, "confirm_cash_below_zero": false } }),
            true,
        ),
        (
            "bikri_write_off",
            json!({ "input": { "lot_id": 1, "qty": "1", "reason": "خراب" } }),
            true,
        ),
        (
            "bikri_write_off_undo",
            json!({ "input": { "move_id": 1, "reason": "غلط" } }),
            true,
        ),
        (
            "chukta_search",
            json!({ "input": { "text": "shahid" } }),
            true,
        ),
        (
            "chukta_add",
            json!({ "input": { "name_ur": "شاہد", "name_en": "Shahid", "phone": null } }),
            true,
        ),
        (
            "party_ledgers_list",
            json!({ "input": { "side": "buyer", "text": null, "offset": 0, "limit": 0 } }),
            true,
        ),
        (
            "party_ledgers_statement",
            json!({ "input": { "account_id": 1, "from": null, "to": null, "offset": 0, "limit": 0 } }),
            true,
        ),
        (
            "party_ledgers_go_to_date",
            json!({ "input": { "account_id": 1, "date": "10-10-2026" } }),
            true,
        ),
        (
            "party_ledgers_statement_print_data",
            json!({ "input": { "account_id": 1, "from": "01-10-2026", "to": "10-10-2026", "language": "en" } }),
            true,
        ),
        (
            "party_ledgers_statement_rows",
            json!({ "input": { "account_id": 1 } }),
            true,
        ),
        (
            "party_ledgers_statement_rows_print_data",
            json!({ "input": { "account_id": 1, "language": "en" } }),
            true,
        ),
        (
            "party_ledgers_statement_rows_print",
            json!({ "input": { "statement": { "account_id": 1, "language": "en" }, "to": "pdf" } }),
            true,
        ),
        (
            "party_ledgers_statement_print",
            json!({ "input": { "statement": { "account_id": 1, "from": "01-10-2026", "to": "10-10-2026", "language": "en" }, "to": "pdf" } }),
            true,
        ),
        (
            "drafts_save",
            json!({ "input": { "screen": "bikri", "payload_json": "{}" } }),
            true,
        ),
        (
            "drafts_get",
            json!({ "input": { "screen": "bikri" } }),
            true,
        ),
        (
            "drafts_discard",
            json!({ "input": { "screen": "bikri" } }),
            true,
        ),
        (
            "settings_set_overrides",
            json!({ "input": { "allow_line_override": false, "credit_limit_mode": "warn",
                "rate_check_enabled": true, "rate_check_percent": 30 } }),
            true,
        ),
        (
            "accounts_save",
            json!({ "input": { "id": null, "version": null, "account_type": "buyer", "control_id": null, "code": "",
                "name_ur": "اکرم", "name_en": "Akram", "confirmed_rules_words": [], "father_or_firm_ur": "",
                "father_or_firm_en": "", "city_id": null, "adda_id": null, "phone1": "", "phone2": "",
                "address": "", "linked_account_id": null, "opening_date": "", "opening_dr": "", "opening_cr": "",
                "opening_is_advance": false, "credit_allowed": true, "credit_limit": "", "default_marka_id": null,
                "collector_staff_id": null, "is_active": true, "note": "" } }),
            true,
        ),
        (
            "translit_pairs_remove",
            json!({ "input": { "id": 1 } }),
            true,
        ),
        ("settings_set_firm", json!({ "input": firm }), true),
        (
            "settings_set_security",
            json!({ "input": { "idle_lock_minutes": "5" } }),
            true,
        ),
        (
            "settings_set_default_language",
            json!({ "input": { "language": "en" } }),
            true,
        ),
        (
            "reports_bikri_print_data",
            json!({ "input": { "bikri_id": 1, "doc": "seller_bill", "language": "ur", "only_buyer_id": null } }),
            true,
        ),
        (
            "reports_print",
            json!({ "input": { "bikri_id": 1, "docs": ["seller_bill"], "language": "ur", "copies": null,
                "to": "pdf", "only_buyer_id": null } }),
            true,
        ),
        (
            "reports_voucher_print_data",
            json!({ "input": { "voucher_id": 1, "language": "ur" } }),
            true,
        ),
        (
            "reports_print_voucher",
            json!({ "input": { "voucher_id": 1, "language": "ur", "copies": null, "to": "pdf" } }),
            true,
        ),
        (
            "reports_collection_sheet",
            json!({ "input": { "date": "10-10-2026" } }),
            true,
        ),
        (
            "reports_collection_sheet_print_data",
            json!({ "input": { "date": "10-10-2026", "language": "ur" } }),
            true,
        ),
        (
            "reports_buyer_parchi_print_data",
            json!({ "input": { "date": "10-10-2026", "language": "ur" } }),
            true,
        ),
        (
            "reports_sale_print_data",
            json!({ "input": { "date": "10-10-2026", "language": "ur" } }),
            true,
        ),
        (
            "reports_seller_bills_print_data",
            json!({ "input": { "date": "10-10-2026", "language": "ur" } }),
            true,
        ),
        (
            "reports_adhari_sheet",
            json!({ "input": { "date": "10-10-2026" } }),
            true,
        ),
        (
            "reports_adhari_sheet_print_data",
            json!({ "input": { "date": "10-10-2026", "language": "ur" } }),
            true,
        ),
        (
            "reports_buyer_parchi_print",
            json!({ "input": { "slips": { "date": "10-10-2026", "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "reports_seller_bills_print",
            json!({ "input": { "slips": { "date": "10-10-2026", "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "reports_sale_print",
            json!({ "input": { "slips": { "date": "10-10-2026", "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "reports_adhari_sheet_print",
            json!({ "input": { "sheet": { "date": "10-10-2026", "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "dashboard_buyer_dues_print",
            json!({ "input": { "sheet": { "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "dashboard_seller_dues_print",
            json!({ "input": { "sheet": { "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "dashboard_total_dues_print",
            json!({ "input": { "sheet": { "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "dashboard_lent_open_print",
            json!({ "input": { "sheet": { "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "advances_report_print",
            json!({ "input": { "sheet": { "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "dashboard_cash_sales_month_print",
            json!({ "input": { "sheet": { "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "dashboard_cash_sales_day_print",
            json!({ "input": { "sheet": { "date": "10-10-2026", "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "dashboard_commission_print",
            json!({ "input": { "sheet": { "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "dashboard_sales_print",
            json!({ "input": { "sheet": { "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "partners_statement_month_print",
            json!({ "input": { "statement": { "partner_id": 1, "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "reports_collection_sheet_print",
            json!({ "input": { "sheet": { "date": "10-10-2026", "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "partners_statement_month",
            json!({ "input": { "partner_id": 1, "month": null } }),
            true,
        ),
        (
            "partners_statement_day",
            json!({ "input": { "partner_id": 1, "date": "2026-10-10" } }),
            true,
        ),
        (
            "partners_statement_month_print_data",
            json!({ "input": { "partner_id": 1, "month": null, "language": "ur" } }),
            true,
        ),
        (
            "partners_open_ventures",
            json!({ "input": { "partner_id": 1 } }),
            true,
        ),
        (
            "reports_print_header",
            json!({ "input": { "language": "ur", "title_id": "print-collection-list-title", "facts": [] } }),
            true,
        ),
        (
            "reports_collection_print_data",
            json!({ "input": { "date": "10-10-2026", "collector_staff_id": null, "city_id": null, "language": "ur" } }),
            true,
        ),
        (
            "reports_print_collection",
            json!({ "input": { "date": "10-10-2026", "collector_staff_id": null, "city_id": null, "language": "ur",
                "copies": null, "to": "pdf" } }),
            true,
        ),
        ("reports_list_printers", json!({}), true),
        ("settings_get_printing", json!({}), true),
        (
            "settings_set_printing",
            json!({ "input": { "paper_seller_bill": "a4", "paper_buyer_slips": "a5", "printer": "", "copies": "1", "print_after_save": ["seller_bill"] } }),
            true,
        ),
        // Run B, plan 18 (append-only block).
        ("backup_status", json!({}), true),
        (
            "backup_list",
            json!({ "input": { "kind": null, "offset": 0, "limit": 10 } }),
            true,
        ),
        ("backup_retry_now", json!({}), true),
        (
            "backup_cloud_check",
            json!({ "input": { "cloud_endpoint": "", "cloud_bucket": "", "cloud_region": "auto",
                "cloud_prefix": "mandi", "cloud_access_key_id": null, "cloud_secret_access_key": null } }),
            true,
        ),
        (
            "backup_now",
            json!({ "input": { "local": true, "usb": false, "cloud": false } }),
            true,
        ),
        (
            "backup_restore_preview",
            json!({ "input": { "backup": { "kind": "local", "name": "mandi-local-20200101T000000000Z.db" }, "key": null } }),
            true,
        ),
        (
            "backup_restore",
            json!({ "input": { "backup": { "kind": "local", "name": "mandi-local-20200101T000000000Z.db" }, "key": null, "confirmed": false } }),
            true,
        ),
        (
            "backup_test_restore",
            json!({ "input": { "backup": null, "key": null } }),
            true,
        ),
        ("backup_settings_get", json!({}), true),
        (
            "backup_settings_set",
            json!({ "input": { "settings": { "local_dir": "", "usb_enabled": false, "usb_folder": "", "cloud_enabled": false,
                "cloud_endpoint": "", "cloud_bucket": "", "cloud_region": "auto", "cloud_prefix": "mandi", "closing_time": "21:00" },
                "cloud_access_key_id": null, "cloud_secret_access_key": null } }),
            true,
        ),
        ("backup_key_setup", json!({}), true),
        (
            "backup_key_confirm",
            json!({ "input": { "key": "ABCD-EFGH-JKLM-NPQR-STUV-WXYZ" } }),
            true,
        ),
        // PRD FR-20.10 v1.54: the key shown again with the password and the sign.
        (
            "backup_key_reveal",
            json!({ "input": { "password": "wrong-password", "sign": "adnan" } }),
            true,
        ),
        // Plan 56, restore on a new computer (append-only block): open before sign-in, and
        // refused with ERR_ALREADY_SET_UP once an Owner exists.
        (
            "backup_first_run_list",
            json!({ "input": { "source": { "folder": "/mandi-test-no-such-folder" } } }),
            false,
        ),
        (
            "backup_first_run_preview",
            json!({ "input": { "source": { "folder": "/mandi-test-no-such-folder" }, "copy": null,
                "key": "ABCD-EFGH-JKLM-NPQR-STUV-WXYZ" } }),
            false,
        ),
        (
            "backup_first_run_restore",
            json!({ "input": { "source": { "folder": "/mandi-test-no-such-folder" },
                "copy": "mandi-20200101T000000000Z.mbk", "key": "ABCD-EFGH-JKLM-NPQR-STUV-WXYZ" } }),
            false,
        ),
        // Run B, plan 20 (append-only block).
        ("reports_catalog", json!({}), true),
        (
            "reports_run",
            json!({ "input": { "id": "R18", "filters": {}, "offset": 0, "limit": 10 } }),
            true,
        ),
        (
            "reports_print_data",
            json!({ "input": { "id": "R18", "filters": {}, "language": "en" } }),
            true,
        ),
        // Run B, plan 21 (append-only block).
        ("analytics_catalog", json!({}), true),
        (
            "analytics_run",
            json!({ "input": { "view": "A", "filters": {}, "offset": 0, "limit": 10 } }),
            true,
        ),
        (
            "analytics_lines",
            json!({ "input": { "view": "A", "filters": {}, "row_key": {}, "column_key": null, "offset": 0, "limit": 10 } }),
            true,
        ),
        (
            "analytics_print_data",
            json!({ "input": { "view": "A", "filters": {}, "language": "en" } }),
            true,
        ),
        ("analytics_views_get", json!({}), true),
        (
            "analytics_views_save",
            json!({ "input": { "views": [] } }),
            true,
        ), // Run B, plan 22 (append-only block).
        ("settings_day_get", json!({}), true),
        (
            "settings_day_set",
            json!({ "input": { "opening_time": "05:00", "closing_time": "21:00", "auto_day_close": false } }),
            true,
        ),
        (
            "settings_set_number_grouping",
            json!({ "input": { "grouping": "lakh" } }),
            true,
        ),
        (
            "settings_set_owner_sign",
            json!({ "input": { "password": "x", "sign": "sana" } }),
            true,
        ),
        (
            "audit_list",
            json!({ "input": { "filters": {}, "offset": 0, "limit": 10 } }),
            true,
        ),
        ("audit_options", json!({}), true),
        ("health_run", json!({}), true),
        ("health_last", json!({}), true),
        (
            "support_info_save",
            json!({ "input": { "path": null } }),
            true,
        ),
        ("updates_check", json!({}), true),
        (
            "updates_install",
            json!({ "input": { "expected_version": "99.0.0", "confirmed": true } }),
            true,
        ),
        (
            "reports_export_excel",
            json!({ "input": { "job_id": "j1", "id": "R18", "language": "en", "path": "/no-such-folder/mandi-ipc-auth.xlsx" } }),
            true,
        ),
        (
            "bikri_list_print_data",
            json!({ "input": { "from": "01-10-2026", "to": "09-10-2026", "language": "en" } }),
            true,
        ),
        (
            "bikri_list_print",
            json!({ "input": { "list": { "from": "01-10-2026", "to": "09-10-2026", "language": "en" }, "to": "pdf" } }),
            true,
        ),
        (
            "bikri_list_export_excel",
            json!({ "input": { "job_id": "j1", "from": "01-10-2026", "to": "09-10-2026", "language": "en", "path": "/no-such-folder/mandi-ipc-auth.xlsx" } }),
            true,
        ),
        (
            "tables_export_excel",
            json!({ "input": { "job_id": "j1", "path": "/no-such-folder/mandi-ipc-auth.xlsx", "source": { "kind": "buyer_dues", "language": "en" } } }),
            true,
        ),
        (
            "analytics_export_excel",
            json!({ "input": { "job_id": "j1", "view": "A", "filters": {}, "language": "en", "path": "/no-such-folder/mandi-ipc-auth.xlsx" } }),
            true,
        ),
        ("month_list", json!({}), true),
        (
            "month_close_preview",
            json!({ "input": { "month": "2026-10" } }),
            true,
        ),
        (
            "month_close_save",
            json!({ "input": { "month": "2026-10" } }),
            true,
        ),
        (
            "month_close_reverse",
            json!({ "input": { "month": "2026-10", "reason": "check" } }),
            true,
        ),
        // Run B, plan 19 (append-only block).
        (
            "dashboard_commission_month",
            json!({ "input": { "month": null } }),
            true,
        ),
        (
            "dashboard_commission_day",
            json!({ "input": { "date": "2026-10-10" } }),
            true,
        ),
        (
            "dashboard_commission_print_data",
            json!({ "input": { "month": null, "language": "ur" } }),
            true,
        ),
        (
            "dashboard_sales_period",
            json!({ "input": { "period": null } }),
            true,
        ),
        (
            "dashboard_sales_day",
            json!({ "input": { "date": "2026-10-10" } }),
            true,
        ),
        (
            "dashboard_sales_print_data",
            json!({ "input": { "language": "ur" } }),
            true,
        ),
        ("dashboard_buyer_dues", json!({ "input": {} }), true),
        ("dashboard_seller_dues", json!({ "input": {} }), true),
        (
            "dashboard_seller_dues_print_data",
            json!({ "input": { "language": "ur" } }),
            true,
        ),
        ("dashboard_total_dues", json!({}), true),
        ("dashboard_lent_open", json!({ "input": {} }), true),
        ("dashboard_cash_sales_month", json!({ "input": {} }), true),
        (
            "dashboard_total_dues_print_data",
            json!({ "input": { "language": "ur" } }),
            true,
        ),
        (
            "dashboard_lent_open_print_data",
            json!({ "input": { "language": "ur" } }),
            true,
        ),
        (
            "dashboard_cash_sales_month_print_data",
            json!({ "input": { "language": "ur" } }),
            true,
        ),
        (
            "dashboard_cash_sales_day_print_data",
            json!({ "input": { "date": "10-10-2026", "language": "ur" } }),
            true,
        ),
        (
            "advances_report_print_data",
            json!({ "input": { "language": "ur" } }),
            true,
        ),
        (
            "dashboard_cash_sales_day",
            json!({ "input": { "date": "10-10-2026" } }),
            true,
        ),
        (
            "dashboard_buyer_dues_print_data",
            json!({ "input": { "language": "ur" } }),
            true,
        ),
        (
            "windows_bounds",
            json!({ "input": { "source": { "kind": "expenses" } } }),
            true,
        ),
        (
            "khata_set_link",
            json!({ "input": { "khata_account_id": 1, "link": { "kind": "none" } } }),
            true,
        ),
        (
            "lent_person_update",
            json!({ "input": { "person_account_id": 1 } }),
            true,
        ),
        ("lent_dues", json!({ "input": {} }), true),
        ("dashboard_get", json!({}), true),
        ("assist_attention", json!({}), true),
        // Plan 100: the total worth page and "بعد میں" on the bell.
        (
            "assist_snooze",
            json!({ "input": { "item_key": "kind:drafts" } }),
            true,
        ),
        ("dashboard_total_worth", json!({ "input": {} }), true),
        (
            "dashboard_total_worth_print_data",
            json!({ "input": { "language": "ur" } }),
            true,
        ),
        (
            "dashboard_total_worth_print",
            json!({ "input": { "sheet": { "language": "ur" }, "to": "pdf" } }),
            true,
        ),
        (
            "prefs_screen_get",
            json!({ "input": { "screen": "report.r20" } }),
            true,
        ),
        (
            "prefs_screen_set",
            json!({ "input": { "screen": "report.r20", "value": "{\"city_id\":3}" } }),
            true,
        ),
        // Run B, D5 round 12 (append-only block).
        (
            "reports_buyer_bills_print_data",
            json!({ "input": { "id": "R5", "filters": {}, "language": "en" } }),
            true,
        ),
        // Run B, D5 round 14 (append-only block).
        (
            "reports_print_report",
            json!({ "input": { "report": { "id": "R18", "filters": {}, "language": "en" }, "to": "pdf" } }),
            true,
        ),
        (
            "analytics_print_view",
            json!({ "input": { "view": { "view": "A", "filters": {}, "language": "en" }, "to": "pdf" } }),
            true,
        ),
        // Plan 44 (append-only block).
        (
            "bikri_edit_review",
            json!({ "input": { "entry_id": 1,
                "draft": { "header": { "entry_date": "10-10-2026" }, "lots": [] } } }),
            true,
        ),
        (
            "vouchers_edit_preview",
            json!({ "input": { "id": 1, "version": 1, "reason": "", "entry": { "type": "receipt", "date": "10-10-2026",
                "account_id": 1, "amount": "10,000", "collector_staff_id": null, "narration": "" } } }),
            true,
        ),
        (
            "fruit_edit_preview",
            json!({ "input": { "id": 1, "version": 1, "reason": "x", "entry": { "for_guests": false, "partner_id": 1, "date": "10-10-2026", "source": "other_shop", "lot_id": null, "agent_account_id": 1, "item_id": 1, "packing_id": 1, "qty": "2", "weight": null, "rate": "580", "note": null } } }),
            true,
        ),
        (
            "purchases_edit_preview",
            json!({ "input": { "id": 1, "version": 1, "purchase": { "trip_id": 1, "date": "10-10-2026", "supplier": null, "item_id": 1, "packing_id": 1, "qty": "20", "weight": null, "rate": "500", "freight": "400", "labour": null, "other_cost": null, "note": null, "parts": [], "confirm_cash_below_zero": false }, "reason": "" } }),
            true,
        ),
        (
            "purchases_edit_save",
            json!({ "input": { "id": 1, "version": 1, "purchase": { "trip_id": 1, "date": "10-10-2026", "supplier": null, "item_id": 1, "packing_id": 1, "qty": "20", "weight": null, "rate": "500", "freight": "400", "labour": null, "other_cost": null, "note": null, "parts": [], "confirm_cash_below_zero": false }, "reason": "" } }),
            true,
        ),
        (
            "trips_cost_edit_preview",
            json!({ "input": { "id": 1, "version": 1, "cost": { "trip_id": 1, "date": "10-10-2026", "amount": "4,000", "reason": "x", "parts": [], "confirm_cash_below_zero": false }, "reason": "" } }),
            true,
        ),
        (
            "trips_cost_edit_save",
            json!({ "input": { "id": 1, "version": 1, "cost": { "trip_id": 1, "date": "10-10-2026", "amount": "4,000", "reason": "x", "parts": [], "confirm_cash_below_zero": false }, "reason": "" } }),
            true,
        ),
        (
            "trips_other_sale_edit_preview",
            json!({ "input": { "id": 1, "version": 1, "sale": { "trip_id": 1, "date": "10-10-2026", "shop": null, "purchase_id": 1, "qty": "5", "amount": "3,000", "note": null }, "reason": "" } }),
            true,
        ),
        (
            "trips_other_sale_edit_save",
            json!({ "input": { "id": 1, "version": 1, "sale": { "trip_id": 1, "date": "10-10-2026", "shop": null, "purchase_id": 1, "qty": "5", "amount": "3,000", "note": null }, "reason": "" } }),
            true,
        ),
        (
            "gardens_entry_edit_preview",
            json!({ "input": { "id": 1, "version": 1, "entry": { "type": "other_sale", "garden_id": 1, "date": "10-10-2026", "shop": null, "qty": "20", "amount": "10,000", "note": null }, "reason": "" } }),
            true,
        ),
        (
            "gardens_entry_edit_save",
            json!({ "input": { "id": 1, "version": 1, "entry": { "type": "other_sale", "garden_id": 1, "date": "10-10-2026", "shop": null, "qty": "20", "amount": "10,000", "note": null }, "reason": "" } }),
            true,
        ),
        (
            "gardens_arrival_edit_preview",
            json!({ "input": { "id": 1, "version": 1, "arrival": { "garden_id": 1, "date": "10-10-2026", "sell_date": null, "item_id": 1, "packing_id": 1, "qty": "100", "weight": null, "note": null }, "reason": "" } }),
            true,
        ),
        (
            "gardens_arrival_edit_save",
            json!({ "input": { "id": 1, "version": 1, "arrival": { "garden_id": 1, "date": "10-10-2026", "sell_date": null, "item_id": 1, "packing_id": 1, "qty": "100", "weight": null, "note": null }, "reason": "" } }),
            true,
        ),
        (
            "trips_header_edit_preview",
            json!({ "input": { "id": 1, "version": 1, "trip": { "date": "10-10-2026", "market": null, "sent_person": null, "note": null, "partners": [{ "partner_id": 1, "share": "100", "source": "shop" }] }, "reason": "" } }),
            true,
        ),
        (
            "trips_header_edit_save",
            json!({ "input": { "id": 1, "version": 1, "trip": { "date": "10-10-2026", "market": null, "sent_person": null, "note": null, "partners": [{ "partner_id": 1, "share": "100", "source": "shop" }] }, "reason": "" } }),
            true,
        ),
        (
            "gardens_header_edit_preview",
            json!({ "input": { "id": 1, "version": 1, "garden": { "name_ur": "شاہ پور باغ", "name_en": "Shahpur Garden", "confirmed_rules_words": [], "date": "10-10-2026", "item_id": null, "rent": "50,000", "season_end": null, "note": null, "partners": [{ "partner_id": 1, "share": "100", "source": "shop" }], "paid_now": null, "parts": [], "confirm_cash_below_zero": false }, "reason": "" } }),
            true,
        ),
        (
            "gardens_header_edit_save",
            json!({ "input": { "id": 1, "version": 1, "garden": { "name_ur": "شاہ پور باغ", "name_en": "Shahpur Garden", "confirmed_rules_words": [], "date": "10-10-2026", "item_id": null, "rent": "50,000", "season_end": null, "note": null, "partners": [{ "partner_id": 1, "share": "100", "source": "shop" }], "paid_now": null, "parts": [], "confirm_cash_below_zero": false }, "reason": "" } }),
            true,
        ),
        (
            "day_fix_open",
            json!({ "input": { "date": "10-10-2026", "reason": "x", "sign": "adnan" } }),
            true,
        ),
        ("day_fix_close", json!({ "input": { "token": "x" } }), true),
        (
            "audit_edit_stamp",
            json!({ "input": { "entity": "bikri", "ids": [1] } }),
            true,
        ),
        (
            "audit_edit_history",
            json!({ "input": { "entity": "bikri", "id": 1 } }),
            true,
        ),
        ("partners_code_status", json!({}), true),
        (
            "partners_code_set",
            json!({ "input": { "password": "x", "code": "4826", "code_again": "4826" } }),
            true,
        ),
        (
            "partners_code_change",
            json!({ "input": { "old_code_or_password": "x", "code": "4826", "code_again": "4826" } }),
            true,
        ),
        (
            "partners_code_unlock",
            json!({ "input": { "code": "4826" } }),
            true,
        ),
        ("partners_code_lock", json!({}), true),
        (
            "partners_code_reset",
            json!({ "input": { "password_or_recovery": "x", "code": "4826", "code_again": "4826" } }),
            true,
        ),
        // Plan 48, ask the app (append-only block).
        ("assistant_status", json!({}), true),
        (
            "assistant_ask",
            json!({ "input": { "text": "ikram ke total bakaya kitne hai", "conversation_id": null } }),
            true,
        ),
        (
            "assistant_quick",
            json!({ "input": { "chip": "cash_in_hand", "party_id": null, "conversation_id": null } }),
            true,
        ),
        (
            "assistant_pick",
            json!({ "input": { "question_id": 1, "choice": { "type": "match", "key": "a20" } } }),
            true,
        ),
        (
            "assistant_rerun",
            json!({ "input": { "question_id": 1 } }),
            true,
        ),
        (
            "assistant_new_conversation",
            json!({ "input": { "conversation_id": null } }),
            true,
        ),
        (
            "assistant_settings_set",
            json!({ "input": { "enabled": false, "model": "openai/gpt-6-luna" } }),
            true,
        ),
        (
            "assistant_key_save",
            json!({ "input": { "key": "test-key", "password": "x" } }),
            true,
        ),
        (
            "assistant_key_remove",
            json!({ "input": { "password": "x" } }),
            true,
        ),
        ("assistant_test", json!({}), true),
        (
            "assistant_log_list",
            json!({ "input": { "offset": 0, "limit": 100 } }),
            true,
        ),
        // Plan 82: the warm-up call when the panel opens.
        ("assistant_warm", json!({}), true),
        // Plan 113 T1: the entry card of the question panel.
        (
            "assistant_draft_answer",
            json!({ "input": { "conversation_id": "c-1", "draft_id": "d-1", "key": "party", "text": "x", "choice": null } }),
            true,
        ),
        (
            "assistant_draft_close",
            json!({ "input": { "draft_id": "d-1", "outcome": "left" } }),
            true,
        ),
        (
            "assistant_draft_start",
            json!({ "input": { "action": "receipt", "conversation_id": null } }),
            true,
        ),
        (
            "assistant_list_refresh",
            json!({ "input": { "conversation_id": "c-1", "list_id": "l-1" } }),
            true,
        ),
        // Plan 113: the amount in words of a typed amount, for the card. Read only.
        (
            "assist_amount_words",
            json!({ "input": { "text": "19,316", "language": "ur" } }),
            true,
        ),
        // Plan 103, the روزنامچہ page.
        ("roznamcha_day", json!({ "input": {} }), true),
        (
            "roznamcha_print_data",
            json!({ "input": { "language": "ur" } }),
            true,
        ),
        (
            "roznamcha_print",
            json!({ "input": { "print": { "language": "ur" }, "to": "pdf" } }),
            true,
        ),
    ]
}

#[test]
fn every_registered_command_is_in_the_table() {
    let build_rs = include_str!("../build.rs");
    let listed = build_rs.split("APP_COMMANDS").nth(1).unwrap();
    let listed = &listed[listed.find('[').unwrap()..listed.find("];").unwrap()];
    let registered: Vec<String> = listed
        .split('"')
        .enumerate()
        .filter(|(i, _)| i % 2 == 1)
        .map(|(_, name)| name.to_owned())
        .collect();
    let table: Vec<&str> = command_table().iter().map(|(name, _, _)| *name).collect();
    for name in &registered {
        assert!(
            table.contains(&name.as_str()),
            "{name} is registered but is not in the table"
        );
    }
    for name in &table {
        assert!(
            registered.iter().any(|r| r == name),
            "{name} is in the table but not registered"
        );
    }
    // And the capability file allows exactly these commands (plus the plugin permissions).
    let capability: Value =
        serde_json::from_str(include_str!("../capabilities/default.json")).unwrap();
    for name in &registered {
        let permission = format!("allow-{}", name.replace('_', "-"));
        assert!(
            capability["permissions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p == &permission),
            "{permission}"
        );
    }
}

/// A snapshot of what the protected commands could change.
fn snapshot(h: &Harness) -> (String, String, i64) {
    (
        h.sql::<String>("SELECT COALESCE(group_concat(id || username || role || is_active || version || password_hash, '|'), '') FROM users"),
        h.sql::<String>("SELECT COALESCE(group_concat(key || value_json || version, '|'), '') FROM settings"),
        h.sql::<i64>("SELECT COUNT(*) FROM user_prefs"),
    )
}

#[test]
fn without_a_session_every_protected_command_is_refused_without_a_row() {
    // D1-A13: every command except first run, sign-in, recovery, app info, data status and the
    // sign-in status (the screen needs it to know which page to show) refuses before sign-in
    // with ERR_NOT_LOGGED_IN, and writes nothing.
    let h = Harness::new();
    h.set_up_and_login();
    h.ok("auth_logout", json!({}));
    let rows = || h.sql::<i64>("SELECT COUNT(*) FROM audit_log");
    let (before, data) = (rows(), snapshot(&h));
    for (command, payload, protected) in command_table() {
        if !protected {
            assert!(
                matches!(
                    command,
                    "app_info"
                        | "app_data_status"
                        | "auth_status"
                        | "setup_first_run"
                        | "auth_login"
                        | "auth_recover"
                        | "backup_first_run_list"
                        | "backup_first_run_preview"
                        | "backup_first_run_restore"
                ),
                "{command} is open to everyone but is not on the list"
            );
            continue;
        }
        assert_eq!(h.code(command, payload), "ERR_NOT_LOGGED_IN", "{command}");
    }
    assert_eq!(rows(), before, "nothing was written");
    assert_eq!(snapshot(&h), data, "no table changed");
}

#[test]
fn while_locked_every_protected_command_is_refused_without_a_row() {
    // The idle lock (PRD FR-8.4): only status, unlock and logout work until the password is typed.
    let h = Harness::new();
    h.set_up_and_login();
    h.ok("auth_lock", json!({}));
    let rows = || h.sql::<i64>("SELECT COUNT(*) FROM audit_log");
    let (before, data) = (rows(), snapshot(&h));
    for (command, payload, protected) in command_table() {
        if !protected || matches!(command, "auth_unlock" | "auth_logout" | "auth_lock") {
            continue;
        }
        assert_eq!(h.code(command, payload), "ERR_SESSION_LOCKED", "{command}");
    }
    assert_eq!(rows(), before, "nothing was written while locked");
    assert_eq!(snapshot(&h), data, "no table changed while locked");
    assert_eq!(h.ok("auth_status", json!({}))["locked"], true);
    // The wrong password does not open it; the right one does, and the commands work again.
    assert_eq!(
        h.code(
            "auth_unlock",
            json!({ "input": { "password": "wrong-Zq77" } })
        ),
        "ERR_WRONG_PASSWORD"
    );
    h.ok(
        "auth_unlock",
        json!({ "input": { "password": OWNER_PASSWORD } }),
    );
    h.ok("settings_get", json!({}));
}

#[test]
fn recovery_through_the_ipc_spends_the_code() {
    let h = Harness::new();
    let code = h.set_up_and_login();
    h.ok("auth_logout", json!({}));
    let input = |code: &str, password: &str| json!({ "input": { "username": "owner", "recovery_code": code, "new_password": password, "new_password_repeat": password } });
    let done = h.ok("auth_recover", input(&code, "brand-new-1"));
    let new_code = done["new_recovery_code"].as_str().unwrap().to_owned();
    assert_ne!(new_code, code);
    h.ok_login("owner", "brand-new-1");
    h.ok("auth_logout", json!({}));
    assert_eq!(
        h.code("auth_recover", input(&code, "again-pass1")),
        "ERR_RECOVERY_CODE_WRONG"
    );
    assert!(
        h.call("auth_recover", input(&new_code, "third-pass1"))
            .is_ok()
    );
}

#[test]
fn passwords_and_codes_never_reach_the_log_or_the_debug_text() {
    let h = Harness::new();
    let code = h.set_up_and_login();
    h.login("owner", "wrong-Zq77").unwrap_err();
    h.call(
        "setup_first_run",
        json!({ "input": first_run_with("leaky-Pw88") }),
    )
    .unwrap_err();
    h.ok("auth_logout", json!({}));
    h.call("auth_recover", json!({ "input": { "username": "owner", "recovery_code": "ABCD-EFGH-JKMN-PQRS", "new_password": "recover-Pw99", "new_password_repeat": "recover-Pw99" } })).unwrap_err();
    // The worker threads write their last lines a moment after the answer: wait for the line
    // we need, up to five seconds (a busy computer running every test at once can be slow).
    for _ in 0..50 {
        if log().text().contains("ErrWrongPassword") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let text = log().text();
    for secret in [
        OWNER_PASSWORD,
        "wrong-Zq77",
        "leaky-Pw88",
        "recover-Pw99",
        "ABCD-EFGH-JKMN-PQRS",
        code.as_str(),
        "$argon2",
    ] {
        assert!(!text.contains(secret), "{secret} leaked into the log");
    }
    assert!(text.contains("ErrWrongPassword"), "the codes are logged");
}

#[test]
fn inputs_hide_their_secrets_in_debug_text() {
    use mandi_app_lib::commands::auth::{FirstRunInput, LoginInput, RecoverInput, UnlockInput};
    let login: LoginInput =
        serde_json::from_value(json!({ "username": "owner", "password": "secret-A1" })).unwrap();
    let unlock: UnlockInput = serde_json::from_value(json!({ "password": "secret-B2" })).unwrap();
    let recover: RecoverInput = serde_json::from_value(json!({ "username": "o", "recovery_code": "CODE-C3", "new_password": "secret-D4", "new_password_repeat": "secret-D4" })).unwrap();
    let first: FirstRunInput = serde_json::from_value(first_run_with("secret-E5")).unwrap();
    let text = format!("{login:?} {unlock:?} {recover:?} {first:?}");
    for secret in [
        "secret-A1",
        "secret-B2",
        "CODE-C3",
        "secret-D4",
        "secret-E5",
    ] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
    assert!(text.contains("[hidden]") && text.contains("owner"));
}

fn first_run_with(password: &str) -> Value {
    let mut input = first_run();
    input["password"] = json!(password);
    input["password_repeat"] = json!(password);
    input
}

#[test]
fn bad_json_never_reaches_the_service() {
    let h = Harness::new();
    h.set_up_and_login();
    // A language that does not exist is refused by the IPC layer, and nothing is written.
    let before = h.sql::<i64>("SELECT COUNT(*) FROM audit_log");
    let result = h.call(
        "settings_set_default_language",
        json!({ "input": { "language": "klingon" } }),
    );
    assert!(result.is_err());
    assert_eq!(h.sql::<i64>("SELECT COUNT(*) FROM audit_log"), before);
    let result = h.call(
        "prefs_set",
        json!({ "input": { "key": "colour", "value": "red" } }),
    );
    assert!(result.is_err());
}

#[test]
fn the_translit_commands_work_through_the_ipc() {
    let h = Harness::new();
    h.set_up_and_login();
    // Suggestions: the plan examples, in the JSON shape the screen reads.
    let up = |text: &str| {
        h.ok(
            "translit_suggest",
            json!({ "input": { "text": text, "direction": "to_urdu" } }),
        )
    };
    assert_eq!(up("tariq mehmood")["items"][0]["text"], "طارق محمود");
    assert_eq!(up("tariq mehmood")["items"][0]["source"], "word_list");
    assert_eq!(up("")["items"], json!([]));
    let down = h.ok(
        "translit_suggest",
        json!({ "input": { "text": "ارشد ملتانی", "direction": "to_english" } }),
    );
    assert_eq!(down["items"].as_array().unwrap().len(), 1);
    assert_eq!(down["items"][0]["text"], "Arshad Multani");
    assert_eq!(down["items"][0]["source"], "word_list");
    // Too long: the field and the limit.
    let error = h
        .call(
            "translit_suggest",
            json!({ "input": { "text": "a".repeat(501), "direction": "to_urdu" } }),
        )
        .unwrap_err();
    assert_eq!(
        error["errors"],
        json!([{ "code": "ERR_TEXT_TOO_LONG", "field": "text", "values": { "max": 500 } }])
    );
    // A direction that does not exist is refused by the IPC layer.
    assert!(
        h.call(
            "translit_suggest",
            json!({ "input": { "text": "ali", "direction": "sideways" } })
        )
        .is_err()
    );
    // Learning: nothing comes back, the next suggestion has it first, the list shows it.
    assert_eq!(
        h.ok(
            "translit_learn",
            json!({ "input": { "roman": "xyz", "urdu": "زیڈ", "kind": "word" } })
        ),
        Value::Null
    );
    assert_eq!(up("xyz")["items"][0]["text"], "زیڈ");
    assert_eq!(up("xyz")["items"][0]["source"], "learned");
    let list = h.ok("translit_pairs_list", json!({ "input": {} }));
    assert_eq!(list["rows"].as_array().unwrap().len(), 1);
    assert_eq!(
        (
            list["total_count"].as_i64(),
            list["totals"]["use_count"].as_i64()
        ),
        (Some(1), Some(1))
    );
    let row = &list["rows"][0];
    assert_eq!(
        (
            row["roman"].as_str(),
            row["urdu"].as_str(),
            row["kind"].as_str()
        ),
        (Some("xyz"), Some("زیڈ"), Some("word"))
    );
    assert_eq!(row["use_count"], 1);
    assert!(row["last_used_at"].is_string() && row["id"].is_number());
    // Errors name their field.
    let error = h
        .call(
            "translit_learn",
            json!({ "input": { "roman": "زیڈ", "urdu": "xyz", "kind": "name" } }),
        )
        .unwrap_err();
    let items = error["errors"].as_array().unwrap();
    let find = |field: &str| items.iter().find(|i| i["field"] == field).unwrap()["code"].clone();
    assert_eq!(find("roman"), "ERR_NAME_EN_SCRIPT");
    assert_eq!(find("urdu"), "ERR_NAME_UR_SCRIPT");
    // A kind that does not exist is refused by the IPC layer.
    assert!(
        h.call(
            "translit_learn",
            json!({ "input": { "roman": "xyz", "urdu": "زیڈ", "kind": "colour" } })
        )
        .is_err()
    );
    // Removing.
    let id = row["id"].clone();
    assert_eq!(
        h.ok("translit_pairs_remove", json!({ "input": { "id": id } })),
        Value::Null
    );
    assert_eq!(
        h.code("translit_pairs_remove", json!({ "input": { "id": id } })),
        "ERR_NOT_FOUND"
    );
    assert_ne!(up("xyz")["items"][0]["text"], "زیڈ");
    assert_eq!(
        h.ok("translit_pairs_list", json!({ "input": {} }))["rows"],
        json!([])
    );
}

#[test]
fn the_masters_and_search_commands_work_through_the_ipc() {
    let h = Harness::new();
    h.set_up_and_login();
    let save = |input: Value| h.call("masters_save", json!({ "input": input }));
    let city = |code: &str, ur: &str, en: &str, confirmed: &[&str]| {
        json!({ "kind": "city", "id": null, "version": null, "code": code,
                "name_ur": ur, "name_en": en, "confirmed_rules_words": confirmed })
    };
    // Add: the row comes back tagged by kind, with its version.
    let lahore = save(city("", "لاہور", "Lahore", &[])).unwrap();
    assert_eq!(
        lahore,
        json!({ "kind": "city", "id": 1, "version": 1, "code": "1", "name_ur": "لاہور",
                "name_en": "Lahore", "is_active": true })
    );
    assert_eq!(
        h.ok("masters_next_code", json!({ "input": { "kind": "city" } })),
        json!("2")
    );
    assert_eq!(
        h.ok("masters_next_code", json!({ "input": { "kind": "staff" } })),
        json!("0060")
    );
    // The error shape: code and field.
    let taken = save(city("1", "ملتان", "Multan", &[])).unwrap_err();
    assert_eq!(taken["errors"][0]["code"], "ERR_CODE_TAKEN");
    assert_eq!(taken["errors"][0]["field"], "code");
    let script = save(city("", "Multan", "ملتان", &[])).unwrap_err();
    let fields: Vec<(&str, &str)> = script["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["field"].as_str().unwrap(), e["code"].as_str().unwrap()))
        .collect();
    assert_eq!(
        fields,
        [
            ("name_ur", "ERR_NAME_UR_SCRIPT"),
            ("name_en", "ERR_NAME_EN_SCRIPT")
        ]
    );
    // A spelling only the rules can make is refused until it is confirmed.
    let rules = save(city("", "علی قزکس", "Ali Qzxwv", &[])).unwrap_err();
    assert_eq!(rules["errors"][0]["code"], "ERR_SPELLING_UNCONFIRMED");
    assert_eq!(rules["errors"][0]["field"], "name_ur");
    assert_eq!(rules["errors"][0]["values"]["words"], "قزکس");
    save(city("", "علی قزکس", "Ali Qzxwv", &["قزکس", "Qzxwv"])).unwrap();
    // An edit with a stale version.
    let stale = save(
        json!({ "kind": "city", "id": 1, "version": 99, "code": "", "name_ur": "لاہور",
        "name_en": "Lahore", "confirmed_rules_words": [] }),
    )
    .unwrap_err();
    assert_eq!(stale["errors"][0]["code"], "ERR_VERSION_CHANGED");
    // List and make inactive.
    let list = h.ok(
        "masters_list",
        json!({ "input": { "kind": "city", "include_inactive": false } }),
    );
    assert_eq!(list["rows"].as_array().unwrap().len(), 2);
    assert_eq!(list["total_count"], 2);
    let off = h.ok(
        "masters_set_active",
        json!({ "input": { "kind": "city", "id": 1, "is_active": false } }),
    );
    assert_eq!(off["is_active"], false);
    assert_eq!(
        h.ok(
            "masters_list",
            json!({ "input": { "kind": "city", "include_inactive": false } })
        )["rows"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // Search: the shape the Picker reads, in both scripts; an inactive record is not offered.
    let hits = h.ok(
        "search_masters",
        json!({ "input": { "scope": "city", "text": "qzxw", "limit": 10 } }),
    );
    assert_eq!(
        hits,
        json!([{ "id": 2, "kind": "city", "code": "2", "name_ur": "علی قزکس", "name_en": "Ali Qzxwv",
                 "extra_ur": "", "extra_en": "", "is_active": true, "sold_by_weight": false }])
    );
    assert_eq!(
        h.ok(
            "search_masters",
            json!({ "input": { "scope": "city", "text": "lahore", "limit": 10 } })
        ),
        json!([])
    );
    h.ok(
        "search_touch",
        json!({ "input": { "scope": "city", "id": 2 } }),
    );
    let recent = h.ok("search_recent", json!({ "input": { "scope": "city" } }));
    assert_eq!(recent[0]["id"], 2);
    assert_eq!(
        h.code(
            "search_touch",
            json!({ "input": { "scope": "city", "id": 77 } })
        ),
        "ERR_NOT_FOUND"
    );
    // A kind that does not exist is refused by the IPC layer.
    assert!(
        h.call(
            "masters_list",
            json!({ "input": { "kind": "colour", "include_inactive": true } })
        )
        .is_err()
    );
}

#[test]
fn there_is_no_command_that_deletes_a_master() {
    // PRD E21, Code Standards D3: a master can only be made inactive. The app exposes exactly
    // these commands for the masters and none of them deletes.
    let build_rs = include_str!("../build.rs");
    let listed = build_rs.split("APP_COMMANDS").nth(1).unwrap();
    let listed = &listed[listed.find('[').unwrap()..listed.find("];").unwrap()];
    let names: Vec<&str> = listed
        .split('"')
        .enumerate()
        .filter(|(i, _)| i % 2 == 1)
        .map(|(_, name)| name)
        .collect();
    let masters: Vec<&&str> = names
        .iter()
        .filter(|n| n.starts_with("masters_") || n.starts_with("search_"))
        .collect();
    assert_eq!(
        masters,
        [
            &"masters_list",
            &"masters_save",
            &"masters_set_active",
            &"masters_next_code",
            &"search_masters",
            &"search_recent",
            &"search_touch",
            &"search_accounts",
            &"search_global",
            &"search_accounts_recent",
            &"search_accounts_touch",
            // Plan 40: the dead amount. A move makes an account inactive; nothing deletes.
            &"masters_dead_preview",
            &"masters_dead_mark",
            &"masters_dead_undo",
            &"masters_expense_heads"
        ]
    );
    for name in &names {
        assert!(
            !(name.contains("delete")
                || name.ends_with("_remove")
                    && !name.starts_with("translit_")
                    // Plan 48: takes the OpenRouter key out of Credential Manager, never a record.
                    && *name != "assistant_key_remove"),
            "{name} looks like a delete command"
        );
    }
}

#[test]
fn change_password_works_through_the_ipc_and_counts_wrong_tries() {
    // End-gate review 12: the command calls the sign-in check first, then the service.
    let h = Harness::new();
    h.set_up_and_login();
    let change = |current: &str, new: &str, repeat: &str| json!({ "input": { "current": current, "new": new, "repeat": repeat } });
    // Field errors name the fields of the input.
    let error = h
        .call("auth_change_password", change("", "short", "short"))
        .unwrap_err();
    let items = error["errors"].as_array().unwrap();
    let find = |field: &str| {
        items
            .iter()
            .find(|i| i["field"] == field)
            .map(|i| i["code"].clone())
    };
    assert_eq!(find("current"), Some(json!("ERR_REQUIRED")));
    assert_eq!(find("new"), Some(json!("ERR_PASSWORD_TOO_SHORT")));
    let error = h
        .call(
            "auth_change_password",
            change("nope-nope", "brand-new-9", "brand-new-8"),
        )
        .unwrap_err();
    assert_eq!(error["errors"][0]["code"], "ERR_PASSWORDS_DIFFER");
    assert_eq!(error["errors"][0]["field"], "repeat");
    // A wrong current password: the field and the tries left.
    let error = h
        .call(
            "auth_change_password",
            change("nope-nope", "brand-new-9", "brand-new-9"),
        )
        .unwrap_err();
    assert_eq!(
        error["errors"],
        json!([{ "code": "ERR_WRONG_PASSWORD", "field": "current", "values": { "tries_left": 9 } }])
    );
    // A right one: null, and the new password signs in.
    assert_eq!(
        h.ok(
            "auth_change_password",
            change(OWNER_PASSWORD, "brand-new-9", "brand-new-9")
        ),
        Value::Null
    );
    h.ok("auth_logout", json!({}));
    assert!(h.login("owner", OWNER_PASSWORD).is_err());
    h.ok_login("owner", "brand-new-9");
}

#[test]
fn the_firm_spelling_check_works_through_the_ipc() {
    // End-gate review 3: the wizard and Settings both take `confirmed_rules_words`.
    let h = Harness::new();
    let mut input = first_run();
    input["firm_name_ur"] = json!("علی قزکس");
    input["firm_name_en"] = json!("Ali Qzxwv");
    let error = h
        .call("setup_first_run", json!({ "input": input.clone() }))
        .unwrap_err();
    let items = error["errors"].as_array().unwrap();
    let got: Vec<(&str, &str, &str)> = items
        .iter()
        .map(|i| {
            (
                i["code"].as_str().unwrap(),
                i["field"].as_str().unwrap(),
                i["values"]["words"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            ("ERR_SPELLING_UNCONFIRMED", "firm_name_ur", "قزکس"),
            ("ERR_SPELLING_UNCONFIRMED", "firm_name_en", "Qzxwv"),
        ]
    );
    input["confirmed_rules_words"] = json!(["قزکس", "Qzxwv"]);
    h.ok("setup_first_run", json!({ "input": input }));
    h.ok_login("owner", OWNER_PASSWORD);

    // Settings: a new rules-only word is refused until it is sent back as confirmed.
    let mut firm = h.ok("settings_get", json!({}))["firm"].clone();
    firm["mandi_ur"] = json!("وزبنم منڈی");
    firm["mandi_en"] = json!("Wvbnm Mandi");
    let error = h
        .call("settings_set_firm", json!({ "input": firm.clone() }))
        .unwrap_err();
    assert_eq!(error["errors"][0]["code"], "ERR_SPELLING_UNCONFIRMED");
    assert_eq!(error["errors"][0]["field"], "mandi_ur");
    assert_eq!(error["errors"][1]["field"], "mandi_en");
    assert_eq!(
        h.ok("settings_get", json!({}))["firm"]["mandi_en"],
        "New Sabzi Mandi Kot Radha Kishan",
        "nothing saved on error"
    );
    firm["confirmed_rules_words"] = json!(["وزبنم", "Wvbnm"]);
    let saved = h.ok("settings_set_firm", json!({ "input": firm }));
    assert_eq!(saved["mandi_en"], "Wvbnm Mandi");
    assert!(
        saved.get("confirmed_rules_words").is_none(),
        "an output has no input field"
    );
}

#[test]
fn the_partners_commands_work_through_the_ipc() {
    // Plan 11: partners, the shares and the overview, as the screens call them (PRD 17.1).
    let h = Harness::new();
    h.set_up_and_login();
    let create = |ur: &str, en: &str, opening: Value| {
        h.call(
            "partners_create",
            json!({ "input": { "name_ur": ur, "name_en": en, "opening_capital": opening,
                "confirmed_rules_words": [] } }),
        )
    };
    let a = create("الف", "Partner A", Value::Null).unwrap();
    assert_eq!(
        a,
        json!({ "id": 1, "name_ur": "الف", "name_en": "Partner A", "capital_account_id": a["capital_account_id"],
                "capital_account_code": "06020001", "drawings_account_id": a["drawings_account_id"],
                "drawings_account_code": "06030001", "venture_account_id": a["venture_account_id"],
                "venture_account_code": "06040001", "share_bps": 0, "is_active": true, "version": 1 })
    );
    let b = create("ب", "Partner B", json!("50,000")).unwrap();
    let c = create("ج", "Partner C", Value::Null).unwrap();
    // A bad opening capital names its field.
    let bad = create("د", "Partner D", json!("1.5")).unwrap_err();
    assert_eq!(bad["errors"][0]["code"], "ERR_DECIMALS_NOT_ALLOWED");
    assert_eq!(bad["errors"][0]["field"], "opening_capital");

    let shares = |rows: &[(&Value, &str)]| -> Value {
        json!(
            rows.iter()
                .map(|(p, s)| json!({ "partner_id": p["id"], "share": s }))
                .collect::<Vec<_>>()
        )
    };
    // The running total comes from the backend (rule 1: the screen never adds percents).
    let check = h.ok(
        "partners_check_shares",
        json!({ "input": { "shares": shares(&[(&a, "40"), (&b, "30"), (&c, "20")]) } }),
    );
    assert_eq!(check["total_bps"], 9_000);
    assert_eq!(check["is_100"], false);
    assert_eq!(check["errors"][0]["code"], "ERR_SHARES_NOT_100");
    assert_eq!(check["errors"][0]["field"], "shares");
    assert_eq!(check["errors"][0]["values"]["total_bps"], 9_000);
    let good = h.ok(
        "partners_check_shares",
        json!({ "input": { "shares": shares(&[(&a, "40"), (&b, "30"), (&c, "30")]) } }),
    );
    assert_eq!(
        (good["total_bps"].as_i64(), good["is_100"].as_bool()),
        (Some(10_000), Some(true))
    );

    // Saving the same 90% is refused with the same code; back-dating is refused too.
    let refused = h
        .call(
            "partners_set_shares",
            json!({ "input": { "effective_from": "10-10-2026",
                "shares": shares(&[(&a, "40"), (&b, "30"), (&c, "20")]) } }),
        )
        .unwrap_err();
    assert_eq!(refused["errors"][0]["code"], "ERR_SHARES_NOT_100");
    let early = h
        .call(
            "partners_set_shares",
            json!({ "input": { "effective_from": "09-10-2026",
                "shares": shares(&[(&a, "40"), (&b, "30"), (&c, "30")]) } }),
        )
        .unwrap_err();
    assert_eq!(early["errors"][0]["code"], "ERR_SHARE_BACKDATED");
    assert_eq!(early["errors"][0]["field"], "effective_from");
    assert_eq!(early["errors"][0]["values"]["today"], "10-10-2026");

    let saved = h.ok(
        "partners_set_shares",
        json!({ "input": { "effective_from": "10-10-2026",
            "shares": shares(&[(&a, "40"), (&b, "30"), (&c, "30")]) } }),
    );
    let bps: Vec<i64> = saved
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["share_bps"].as_i64().unwrap())
        .collect();
    assert_eq!(bps, [4_000, 3_000, 3_000]);
    // Plan 44: the list is wrapped with the lock flag (false until the partner code exists).
    let listed = h.ok("partners_list", json!({}));
    assert_eq!(listed["partners"], saved);
    assert_eq!(listed["partners_locked"], json!(false));

    let detail = h.ok("partners_get", json!({ "input": { "id": 1 } }));
    assert_eq!(detail["row"]["share_bps"], 4_000);
    assert_eq!(
        detail["shares"],
        json!([{ "share_bps": 4_000, "effective_from": "2026-10-10" }])
    );
    let missing = h
        .call("partners_get", json!({ "input": { "id": 99 } }))
        .unwrap_err();
    assert_eq!(missing["errors"][0]["code"], "ERR_NOT_FOUND");

    // An edit with a stale version, and the overview with money as plain numbers.
    let stale = h
        .call(
            "partners_update",
            json!({ "input": { "id": 1, "version": 9, "name_ur": "الف", "name_en": "Partner A",
                "is_active": true, "confirmed_rules_words": [] } }),
        )
        .unwrap_err();
    assert_eq!(stale["errors"][0]["code"], "ERR_VERSION_CHANGED");
    let overview = h.ok("partners_overview", json!({}));
    let rows = overview.as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1]["partner_id"], 2);
    assert_eq!(rows[1]["share_bps"], 3_000);
    assert_eq!(
        rows[1]["capital_balance_paisa"], 5_000_000,
        "50,000 rupees in paisa"
    );
    assert_eq!(rows[0]["today_income_paisa"], 0);
}

#[test]
fn the_voucher_commands_work_through_the_ipc() {
    // Plan 15: cash lent makes a bill, a receipt settles it, the preview says so, edit and cancel
    // go through the reversal, and the reads and the slip answer in paisa.
    let h = Harness::new();
    h.set_up_and_login();
    let account = |kind: &str, ur: &str, en: &str| -> i64 {
        h.ok(
            "accounts_save",
            json!({ "input": { "id": null, "version": null, "account_type": kind, "control_id": null,
                "code": "", "name_ur": ur, "name_en": en, "confirmed_rules_words": [],
                "father_or_firm_ur": "", "father_or_firm_en": "", "city_id": null, "adda_id": null,
                "phone1": "", "phone2": "", "address": "", "linked_account_id": null,
                "opening_date": "", "opening_dr": "", "opening_cr": "", "opening_is_advance": false,
                "credit_allowed": true, "credit_limit": "", "default_marka_id": null,
                "collector_staff_id": null, "is_active": true,
                "note": "" } }),
        )["id"]
            .as_i64()
            .unwrap()
    };
    let rahim = account("seller", "رحیم", "Rahim");
    let akram = account("buyer", "اکرم ٹول ٹیکس", "Akram Toll Tax");
    let payment = |account_id: i64, amount: &str, reason: &str, confirm: bool| json!({ "input": { "date": "10-10-2026", "account_id": account_id, "amount": amount, "reason": reason, "narration": "", "confirm_cash_below_zero": confirm } });
    let receipt = |account_id: i64, amount: &str| {
        json!({ "date": "10-10-2026", "account_id": account_id, "amount": amount,
            "collector_staff_id": null, "narration": "" })
    };

    // The reason of cash lent to a buyer is optional (PRD FR-15.11 v1.60); an empty till asks
    // first (PRD FR-6.7).
    let asks = h
        .call(
            "vouchers_save_payment",
            payment(akram, "3,000", "نقد ادھار", false),
        )
        .unwrap_err();
    assert_eq!(
        asks["errors"][0]["code"],
        "ERR_CASH_BELOW_ZERO_NOT_CONFIRMED"
    );
    assert_eq!(asks["errors"][0]["values"]["cash_after_paisa"], -300_000);
    let lent = h.ok(
        "vouchers_save_payment",
        payment(akram, "3,000", "نقد ادھار", true),
    );
    assert_eq!(lent["number"], 1);
    assert_eq!(lent["voucher_type"], "payment");

    // The bill, the preview of a receipt, and the save.
    let bills = h.ok(
        "assist_open_bills",
        json!({ "input": { "account_id": akram } }),
    );
    assert_eq!(bills["open_paisa"], 300_000);
    assert_eq!(bills["bills"][0]["source"], "cash_lent");
    assert_eq!(bills["bills"][0]["days"], 0);
    let preview = h.ok(
        "vouchers_preview",
        json!({ "input": { "entry": { "type": "receipt", "date": "10-10-2026", "account_id": akram,
            "amount": "1,000", "collector_staff_id": null, "narration": "" },
            "replacing_voucher_id": null } }),
    );
    assert_eq!(preview["errors"], json!([]), "{preview}");
    assert_eq!(preview["bill_effects"][0]["settled_paisa"], 100_000);
    assert_eq!(preview["bill_effects"][0]["still_open_paisa"], 200_000);
    assert_eq!(
        preview["new_balance"],
        json!({ "amount_paisa": 200_000, "side": "dr" })
    );
    let saved = h.ok(
        "vouchers_save_receipt",
        json!({ "input": receipt(akram, "1,000") }),
    );
    assert_eq!(
        (saved["number"].clone(), saved["voucher_type"].clone()),
        (json!(1), json!("receipt"))
    );
    let id = saved["voucher_id"].as_i64().unwrap();

    // Read, edit (the version comes from the read), and the stale version is refused.
    let row = h.ok("vouchers_get", json!({ "input": { "id": id } }));
    assert_eq!(
        (row["can_edit"].clone(), row["status"].clone()),
        (json!(true), json!("saved"))
    );
    let version = row["version"].as_i64().unwrap();
    let edit = |version: i64, amount: &str| {
        h.call(
            "vouchers_edit",
            json!({ "input": { "id": id, "version": version, "reason": "x", "sign": "adnan", "confirm_cash_below_zero": false,
                "entry": { "type": "receipt", "date": "10-10-2026", "account_id": akram, "amount": amount, "collector_staff_id": null, "narration": "" } } }),
        )
    };
    assert_eq!(
        edit(version + 7, "2,000").unwrap_err()["errors"][0]["code"],
        "ERR_VERSION_CHANGED"
    );
    // The Owner's sign is asked on every edit of a receipt (plan 92), at its own field.
    let unsigned = h
        .call(
            "vouchers_edit",
            json!({ "input": { "id": id, "version": version, "reason": "x", "sign": "",
                "entry": { "type": "receipt", "date": "10-10-2026", "account_id": akram, "amount": "2,000", "collector_staff_id": null, "narration": "" } } }),
        )
        .unwrap_err();
    assert_eq!(
        (
            &unsigned["errors"][0]["code"],
            &unsigned["errors"][0]["field"]
        ),
        (&json!("ERR_SIGN_REQUIRED"), &json!("sign"))
    );
    let edited = edit(version, "2,000").unwrap();
    assert_eq!(
        edited["new_balance"],
        json!({ "amount_paisa": 100_000, "side": "dr" })
    );

    // The slip answers in paisa-free text, in both languages; printing needs Windows.
    let slip = h.ok(
        "reports_voucher_print_data",
        json!({ "input": { "voucher_id": id, "language": "en" } }),
    );
    assert_eq!(slip["doc"], "receipt_slip");
    assert_eq!(slip["pages"][0]["amounts"][0]["amount"], "2,000");
    assert_eq!(
        slip["pages"][0]["words"]["text"],
        "Two thousand rupees only"
    );
    assert_eq!(
        h.call(
            "reports_voucher_print_data",
            json!({ "input": { "voucher_id": 999, "language": "ur" } })
        )
        .unwrap_err()["errors"][0]["field"],
        "voucher_id"
    );

    // Cancel needs a reason, the sign and the partner code (PRD FR-7.93, plan 100 C); the voucher
    // keeps its number and is marked cancelled.
    h.ok(
        "partners_code_set",
        json!({ "input": { "password": OWNER_PASSWORD, "code": "4826", "code_again": "4826" } }),
    );
    let row = h.ok("vouchers_get", json!({ "input": { "id": id } }));
    let no_reason = h
        .call(
            "vouchers_cancel",
            json!({ "input": { "id": id, "version": row["version"], "reason": "", "confirm_cash_below_zero": false,
                "partner_code": "4826", "sign": "adnan" } }),
        )
        .unwrap_err();
    assert_eq!(no_reason["errors"][0]["code"], "ERR_REASON_REQUIRED");
    // Taking the 2,000 back leaves cash at -3,000, so it asks (PRD FR-6.7).
    let asks = h
        .call(
            "vouchers_cancel",
            json!({ "input": { "id": id, "version": row["version"], "reason": "غلط",
                "confirm_cash_below_zero": false, "partner_code": "4826", "sign": "adnan" } }),
        )
        .unwrap_err();
    assert_eq!(
        asks["errors"][0]["code"],
        "ERR_CASH_BELOW_ZERO_NOT_CONFIRMED"
    );
    assert_eq!(asks["errors"][0]["values"]["cash_after_paisa"], -300_000);
    let cancelled = h.ok(
        "vouchers_cancel",
        json!({ "input": { "id": id, "version": row["version"], "reason": "غلط",
            "confirm_cash_below_zero": true, "partner_code": "4826", "sign": "adnan" } }),
    );
    assert_eq!(cancelled["number"], 1);
    assert_eq!(
        cancelled["new_balance"],
        json!({ "amount_paisa": 300_000, "side": "dr" })
    );
    assert_eq!(
        h.call(
            "vouchers_cancel",
            json!({ "input": { "id": id, "version": row["version"], "reason": "x", "confirm_cash_below_zero": false,
                "partner_code": "4826", "sign": "adnan" } })
        )
        .unwrap_err()["errors"][0]["code"],
        "ERR_VOUCHER_CANCELLED"
    );

    // The collection list (every buyer who owes, no collection day), the payables and the
    // advances report.
    let list = h.ok(
        "assist_collection_list",
        json!({ "input": { "collector_staff_id": null, "city_id": null } }),
    );
    assert_eq!(list["total_paisa"], json!(300_000));
    assert!(list.get("weekday").is_none());
    let payables = h.ok(
        "assist_open_payables",
        json!({ "input": { "seller_id": rahim, "include_settled": false } }),
    );
    assert_eq!(payables["postings"], json!([]));
    let report = h.ok(
        "advances_report",
        json!({ "input": { "seller_id": null, "as_of": "" } }),
    );
    assert_eq!(report["rows"], json!([]));
    // The round skips an empty row, and the search finds the voucher by its number.
    let round = h.ok(
        "vouchers_save_receipts_batch",
        json!({ "input": { "rows": [receipt(akram, "0"), receipt(akram, "500")] } }),
    );
    assert_eq!(round["rows"][0]["skipped"], true);
    assert_eq!(round["saved_paisa"], 50_000);
    let found = h.ok(
        "search_global",
        json!({ "input": { "text": "R-2", "limit": 10 } }),
    );
    assert!(
        found
            .as_array()
            .unwrap()
            .iter()
            .any(|hit| hit["kind"] == "voucher")
    );
    let listed = h.ok(
        "vouchers_list",
        json!({ "input": { "voucher_type": "receipt", "from": "", "to": "", "account_id": akram, "show_finished": true } }),
    );
    assert_eq!(listed["rows"].as_array().unwrap().len(), 2);
    // The whole list prints with the same filter and the backend's total (plan 112, FR-19.10).
    let sheet = h.ok(
        "vouchers_list_print_data",
        json!({ "input": { "list": { "voucher_type": "receipt", "from": "", "to": "",
            "account_id": akram, "show_finished": true }, "language": "en" } }),
    );
    assert_eq!(sheet["rows"].as_array().unwrap().len(), 2);
    assert_eq!(sheet["totals_label_id"], "glossary-meezan");
    let keys: Vec<&str> = sheet["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, vec!["number", "date", "account", "amount", "state"]);
    assert_eq!(sheet["totals"][3]["type"], "money");
    // A list of two kinds has no one sum: a totals row for each kind.
    let khatas = h.ok(
        "vouchers_list_print_data",
        json!({ "input": { "list": { "voucher_types": ["khata_out", "khata_in"], "from": "",
            "to": "" }, "language": "ur" } }),
    );
    assert_eq!(khatas["totals_label_id"], "cashbook-type-khata-out");
    assert_eq!(
        khatas["extra_totals"][0]["label_id"],
        "cashbook-type-khata-in"
    );
    let takes = h.ok(
        "partner_takes_print_data",
        json!({ "input": { "list": { "partner_id": null, "from": null, "to": null },
            "language": "ur" } }),
    );
    assert_eq!(takes["rows"], json!([]));
    assert_eq!(takes["totals_label_id"], "glossary-meezan");
    // Printing needs Windows or a Mac (plan 69).
    if !cfg!(any(windows, target_os = "macos")) {
        let id2 = listed["rows"][1]["id"].as_i64().unwrap();
        assert_eq!(
            h.call(
                "reports_print_voucher",
                json!({ "input": { "voucher_id": id2, "language": "ur", "copies": null, "to": "pdf" } })
            )
            .unwrap_err()["errors"][0]["code"],
            "ERR_PRINT_WINDOWS_ONLY"
        );
    }
}

#[test]
fn the_bikri_commands_work_through_the_ipc() {
    // Plan 12: Event 1 of PRD 4.4 typed as text, answered in paisa, and the memories.
    let h = Harness::new();
    h.set_up_and_login();
    let master = |kind: &str, ur: &str, en: &str, extra: Value| -> i64 {
        let mut input = json!({ "kind": kind, "id": null, "version": null, "code": "",
            "name_ur": ur, "name_en": en, "confirmed_rules_words": [] });
        for (key, value) in extra.as_object().unwrap() {
            input[key] = value.clone();
        }
        h.ok("masters_save", json!({ "input": input }))["id"]
            .as_i64()
            .unwrap()
    };
    let account = |kind: &str, ur: &str, en: &str| -> i64 {
        h.ok(
            "accounts_save",
            json!({ "input": { "id": null, "version": null, "account_type": kind, "control_id": null,
                "code": "", "name_ur": ur, "name_en": en, "confirmed_rules_words": [],
                "father_or_firm_ur": "", "father_or_firm_en": "", "city_id": null, "adda_id": null,
                "phone1": "", "phone2": "", "address": "", "linked_account_id": null,
                "opening_date": "", "opening_dr": "", "opening_cr": "", "opening_is_advance": false,
                "credit_allowed": true, "credit_limit": "", "default_marka_id": null,
                "collector_staff_id": null, "is_active": true,
                "note": "" } }),
        )["id"]
            .as_i64()
            .unwrap()
    };
    let rahim = account("seller", "رحیم", "Rahim");
    let akram = account("buyer", "اکرم ٹول ٹیکس", "Akram Toll Tax");
    let arshad = account("buyer", "ارشد ملتانی", "Arshad Multani");
    let banana = master(
        "item",
        "کیلا",
        "Banana",
        json!({ "item_group": "fruit", "default_packing_id": null, "sold_by": "unit" }),
    );
    let packing = master("packing", "پیٹی", "Box", json!({ "approx_kg": "" }));
    let mut partner_ids = Vec::new();
    for (ur, en) in [("الف", "Partner A"), ("ب", "Partner B"), ("ج", "Partner C")] {
        let row = h.ok(
            "partners_create",
            json!({ "input": { "name_ur": ur, "name_en": en, "opening_capital": null,
                "confirmed_rules_words": [] } }),
        );
        partner_ids.push(row["id"].as_i64().unwrap());
    }
    h.ok(
        "partners_set_shares",
        json!({ "input": { "effective_from": "10-10-2026", "shares": [
            { "partner_id": partner_ids[0], "share": "40" },
            { "partner_id": partner_ids[1], "share": "30" },
            { "partner_id": partner_ids[2], "share": "30" } ] } }),
    );

    let sale = |key: &str, buyer: i64, qty: &str, rate: &str| {
        json!({ "key": key, "buyer_account_id": buyer, "chukta": null, "qty": qty, "weight": null,
            "seller_rate": rate, "rate_differs": false, "buyer_rate": null, "paid": null,
            "seller_comm": null, "buyer_comm": null, "laga": null, "note": null })
    };
    let event1 = json!({ "input": { "draft": {
        "header": { "entry_date": "10-10-2026" },
        "lots": [{ "key": "lot-1", "seller_account_id": rahim, "item_id": banana,
            "packing_id": packing, "marka_id": null, "store_id": null, "qty_received": "50",
            "weight_received": null, "freight": "3,000", "freight_paid_by": "firm",
            "labour": { "method": "per_unit", "value": "5" },
            "munshiana": { "method": "manual", "value": "50" },
            "phone": { "method": "manual", "value": "20" },
            "cash_paid": "5,000", "store_rent": null, "adjust_advance": true,
            "sales": [sale("s-1", akram, "20", "600"), sale("s-2", arshad, "30", "580")] }]
    } } });
    let p = h.ok("bikri_preview", event1.clone());
    assert_eq!(p["errors"], json!([]), "{p}");
    assert_eq!(p["warnings"], json!([]));
    assert_eq!(p["allow_line_override"], true);
    // Money is paisa in plain JSON numbers: 19,316 rupees net, 31,564 of buyer bills.
    assert_eq!(p["summary"]["net"], 1_931_600);
    assert_eq!(p["summary"]["buyer_credit"], 3_156_400);
    assert_eq!(p["summary"]["shared_income"], 394_800);
    let line = &p["lots"][0]["lines"][0];
    assert_eq!(line["calc"]["buyer_total"], 1_288_000);
    assert_eq!(
        line["calc"]["seller_comm"]["working"]["message_id"],
        "working-percent"
    );
    assert_eq!(line["calc"]["seller_comm"]["source"], "default");
    assert!(
        p["lots"][0]["lines"][0].get("rate_hint").is_none()
            && p["lots"][0]["lines"][1].get("rate_hint").is_none(),
        "the retired rate hint is not sent (PRD FR-7.53, v1.44)"
    );
    let split: Vec<i64> = p["split"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["income_paisa"].as_i64().unwrap())
        .collect();
    assert_eq!(split, [158_000, 118_400, 118_400]);
    // No cash was put in this database, so Event 1 takes cash below zero and asks.
    assert_eq!(p["cash"]["cash_after_paisa"], -500_000);
    assert_eq!(p["cash"]["needs_confirm"], true);

    // Plan 72 P13: the same draft with a commission and لاگا typed on line 1, as the screen sends
    // them. Seller 4% = 480, buyer 4% = 480, لاگا 10 per نگ = 200: the buyer pays
    // 12,000 + 480 + 200 = 12,680. Each is manual and typed.
    let mut typed_event1 = event1.clone();
    let row = &mut typed_event1["input"]["draft"]["lots"][0]["sales"][0];
    row["seller_comm"] = json!({ "method": "percent", "value": "4" });
    row["buyer_comm"] = json!({ "method": "percent", "value": "4" });
    row["laga"] = json!({ "method": "per_unit", "value": "10" });
    let t = h.ok("bikri_preview", typed_event1);
    assert_eq!(t["errors"], json!([]), "{t}");
    let typed_calc = &t["lots"][0]["lines"][0]["calc"];
    assert_eq!(typed_calc["seller_comm"]["amount"], 48_000);
    assert_eq!(typed_calc["buyer_comm"]["amount"], 48_000);
    assert_eq!(typed_calc["laga"]["amount"], 20_000);
    assert_eq!(typed_calc["buyer_total"], 1_268_000);
    for charge in ["seller_comm", "buyer_comm", "laga"] {
        assert_eq!(typed_calc[charge]["method"], "manual", "{charge}");
        assert_eq!(typed_calc[charge]["source"], "typed", "{charge}");
    }

    // The memories read nothing yet.
    let seller = h.ok(
        "assist_seller_memory",
        json!({ "input": { "seller_account_id": rahim } }),
    );
    assert_eq!(
        seller,
        json!({ "item_id": null, "packing_id": null, "marka_id": null, "from_last_lot": false })
    );
    assert_eq!(
        h.code(
            "assist_seller_memory",
            json!({ "input": { "seller_account_id": akram } })
        ),
        "ERR_NOT_A_SELLER"
    );
    assert_eq!(
        h.ok(
            "assist_last_rate",
            json!({ "input": { "item_id": banana, "packing_id": packing, "date": "10-10-2026" } })
        ),
        Value::Null
    );
    // The rate check starts off, at 30% (PRD FR-7.55 v1.44).
    let overrides = h.ok("settings_get_overrides", json!({}));
    assert_eq!(overrides["rate_check_enabled"], false);
    assert_eq!(overrides["rate_check_percent"], 30);

    // Plan 13: the save, the reads, the drafts and the global search through the IPC.
    let draft = event1["input"]["draft"].clone();
    let save_input = |confirm: bool| json!({ "input": { "draft": draft.clone(), "confirm_cash_below_zero": confirm } });
    // No cash was put in, so Event 1 asks for the confirmation and writes nothing.
    let asked = h.call("bikri_save", save_input(false)).unwrap_err();
    assert_eq!(
        asked["errors"][0]["code"],
        "ERR_CASH_BELOW_ZERO_NOT_CONFIRMED"
    );
    assert_eq!(asked["errors"][0]["values"]["cash_after_paisa"], -500_000);
    assert_eq!(h.sql::<i64>("SELECT COUNT(*) FROM bikri_entries"), 0);
    // A draft is kept, then removed by the save.
    h.ok(
        "drafts_save",
        json!({ "input": { "screen": "bikri", "payload_json": "{\"typing\":true}" } }),
    );
    let kept = h.ok("drafts_get", json!({ "input": { "screen": "bikri" } }));
    assert_eq!(kept["payload_json"], "{\"typing\":true}");
    assert_eq!(
        h.code(
            "drafts_save",
            json!({ "input": { "screen": "bikri", "payload_json": "not json" } })
        ),
        "ERR_DRAFT_INVALID"
    );
    let saved = h.ok("bikri_save", save_input(true));
    assert_eq!(saved["number"], 1);
    assert_eq!(saved["bikri_id"], 1);
    // The answer carries the numbers that were saved, in paisa.
    assert_eq!(saved["preview"]["summary"]["net"], 1_931_600);
    assert_eq!(
        h.ok("drafts_get", json!({ "input": { "screen": "bikri" } })),
        Value::Null
    );
    // Reads.
    let detail = h.ok("bikri_get", json!({ "input": { "id": 1 } }));
    assert_eq!(detail["lots"][0]["net"], 1_931_600);
    assert_eq!(detail["lots"][0]["sales"][0]["buyer_total"], 1_288_000);
    assert_eq!(detail["status"], "saved");
    let listed = h.ok("bikri_list", json!({ "input": { "date": "10-10-2026" } }));
    assert_eq!(listed["rows"][0]["number"], 1);
    assert_eq!(listed["rows"][0]["buyer_total"], 3_156_400);
    assert_eq!(listed["total_count"], 1);
    assert_eq!(listed["totals"]["buyer_total"], 3_156_400);
    h.exec("UPDATE bikri_entries SET truck_no = 'LES-1234' WHERE number = 1");
    let found = h.ok("bikri_find", json!({ "input": { "truck_no": "les" } }));
    assert_eq!(found[0]["id"], 1);
    assert_eq!(
        h.ok(
            "bikri_navigate",
            json!({ "input": { "current_id": null, "to": "last" } })
        ),
        json!(1)
    );
    assert_eq!(
        h.ok(
            "bikri_navigate",
            json!({ "input": { "current_id": 1, "to": "next" } })
        ),
        Value::Null
    );
    assert_eq!(
        h.code("bikri_get", json!({ "input": { "id": 99 } })),
        "ERR_NOT_FOUND"
    );
    // Plan 64: the چکتا buyers are added and found through the IPC; no ledger, no balance.
    assert_eq!(
        h.ok("chukta_search", json!({ "input": { "text": "" } })),
        json!([])
    );
    let added = h.ok(
        "chukta_add",
        json!({ "input": { "name_ur": "شاہد", "name_en": "Shahid", "phone": "0300-0000000" } }),
    );
    assert_eq!(added["name_en"], "Shahid");
    assert_eq!(added["phone"], "03000000000");
    assert_eq!(
        h.ok("chukta_search", json!({ "input": { "text": "shahid" } }))[0]["id"],
        added["id"]
    );
    assert_eq!(
        h.code(
            "chukta_add",
            json!({ "input": { "name_ur": "", "name_en": "X", "phone": null } })
        ),
        "ERR_CHUKTA_NAME_REQUIRED"
    );
    let hits = h.ok(
        "search_global",
        json!({ "input": { "text": "LES-12", "limit": 10 } }),
    );
    assert!(
        hits.as_array()
            .unwrap()
            .iter()
            .any(|hit| hit["kind"] == "bikri" && hit["hit"]["number"] == 1),
        "{hits}"
    );
    // Plan 14: the print data, the Printing settings and the print itself through the IPC.
    let print_data = |doc: &str, language: &str| {
        h.ok(
            "reports_bikri_print_data",
            json!({ "input": { "bikri_id": 1, "doc": doc, "language": language, "only_buyer_id": null } }),
        )
    };
    let bill = print_data("seller_bill", "en");
    assert_eq!(bill["dir"], "ltr");
    assert_eq!(bill["paper"], "a4");
    assert_eq!(bill["header"]["firm"]["name"], "Maher Adnan and Brothers");
    assert_eq!(bill["pages"][0]["amounts"][9]["label_id"], "print-net-sale");
    assert_eq!(bill["pages"][0]["amounts"][9]["amount"], "19,316");
    assert_eq!(
        bill["pages"][0]["words"]["text"],
        "Nineteen thousand three hundred sixteen rupees only"
    );
    let slips = print_data("buyer_slips", "ur");
    assert_eq!(slips["dir"], "rtl");
    assert_eq!(slips["paper"], "a5");
    assert_eq!(slips["pages"].as_array().unwrap().len(), 2);
    assert_eq!(slips["pages"][1]["amounts"][3]["amount"], "18,684");
    assert_eq!(
        h.code(
            "reports_bikri_print_data",
            json!({ "input": { "bikri_id": 99, "doc": "seller_bill", "language": "ur", "only_buyer_id": null } })
        ),
        "ERR_NOT_FOUND"
    );
    // The Printing settings: the starting values (A21), a save, and the codes at their fields.
    let printing = h.ok("settings_get_printing", json!({}));
    assert_eq!(
        printing,
        json!({ "paper_seller_bill": "a4", "paper_buyer_slips": "a5", "paper_receipt_slip": "a5", "paper_collection_list": "a4", "printer": "", "copies": 1,
            "print_after_save": ["seller_bill", "buyer_slips"] })
    );
    let bad = h
        .call(
            "settings_set_printing",
            json!({ "input": { "paper_seller_bill": "a4", "paper_buyer_slips": "mm80", "printer": "", "copies": "0", "print_after_save": ["seller_bill"] } }),
        )
        .unwrap_err();
    assert_eq!(bad["errors"][0]["code"], "ERR_OUT_OF_RANGE");
    assert_eq!(bad["errors"][0]["field"], "copies");
    assert_eq!(bad["errors"][0]["values"]["max"], 99);
    let saved_printing = h.ok(
        "settings_set_printing",
        json!({ "input": { "paper_seller_bill": "a4", "paper_buyer_slips": "mm80", "printer": "Office Laser", "copies": "2", "urdu_digits": true, "print_after_save": ["seller_bill"] } }),
    );
    // An old screen may still send the field of the gone Urdu digits setting: it is ignored, and
    // the settings never hold it (plan 63).
    assert_eq!(saved_printing["copies"], 2);
    assert!(saved_printing.get("urdu_digits").is_none());
    assert_eq!(h.ok("settings_get_printing", json!({})), saved_printing);
    assert_eq!(print_data("buyer_slips", "ur")["paper"], "mm80");
    // A print: the checks come first, then the platform. Printing needs Windows, so on any
    // other computer a good request is answered with ERR_PRINT_WINDOWS_ONLY and nothing is
    // counted or written.
    let print = |docs: Value, copies: Value, id: i64| {
        h.call(
            "reports_print",
            json!({ "input": { "bikri_id": id, "docs": docs, "language": "ur", "copies": copies,
                "to": "pdf", "only_buyer_id": null } }),
        )
    };
    let code_of = |result: Result<Value, Value>| {
        result.unwrap_err()["errors"][0]["code"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(code_of(print(json!([]), Value::Null, 1)), "ERR_REQUIRED");
    assert_eq!(
        code_of(print(json!(["seller_bill"]), json!("100"), 1)),
        "ERR_OUT_OF_RANGE"
    );
    assert_eq!(
        code_of(print(json!(["seller_bill"]), Value::Null, 99)),
        "ERR_NOT_FOUND"
    );
    if cfg!(not(windows)) {
        // The printer list is empty on a Mac too: its system print window has its own.
        assert_eq!(h.ok("reports_list_printers", json!({})), json!([]));
    }
    if cfg!(not(any(windows, target_os = "macos"))) {
        assert_eq!(
            code_of(print(json!(["seller_bill", "buyer_slips"]), Value::Null, 1)),
            "ERR_PRINT_WINDOWS_ONLY"
        );
        assert_eq!(
            h.sql::<i64>("SELECT print_count FROM bikri_entries WHERE id = 1"),
            0
        );
        assert_eq!(
            h.sql::<i64>("SELECT COUNT(*) FROM audit_log WHERE action = 'print'"),
            0
        );
    }
    // The books balance after the save through the IPC.
    let (dr, cr): (i64, i64) = {
        let conn = mandi_services::db::rusqlite::Connection::open(
            h.dir.path().join("data").join("mandi.db"),
        )
        .unwrap();
        conn.query_row(
            "SELECT COALESCE(SUM(dr_paisa), 0), COALESCE(SUM(cr_paisa), 0) FROM journal_lines",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
    };
    assert_eq!((dr, cr), (3_656_400, 3_656_400));
}

/// Plan 17: every command of the contract is registered, refuses before sign-in (the table tests
/// above) and, when signed in, is built: none answers `ERR_NOT_IMPLEMENTED` any more (it answers
/// the data or the user's mistakes at the fields).
#[test]
fn the_plan_17_commands_are_built_when_signed_in() {
    const BUILT: [&str; 24] = [
        "cashbook_get",
        "vouchers_save_shop_expense",
        "vouchers_save_personal_expense",
        "vouchers_save_personal_return",
        "vouchers_preview_expense",
        "partner_takes",
        "vouchers_repeat_last_month_preview",
        "masters_expense_heads",
        "vouchers_save_money_lent",
        "vouchers_save_money_lent_return",
        "lent_person_create",
        "lent_list",
        "lent_report",
        "assist_attention_overdue",
        "vouchers_save_capital_in",
        "vouchers_save_capital_out",
        "capital_history",
        "partners_statement",
        "khata_create",
        "vouchers_save_khata_out",
        "vouchers_save_khata_in",
        "khata_statement",
        "general_preview",
        "general_save",
    ];
    let h = Harness::new();
    h.set_up_and_login();
    let table = command_table();
    for name in BUILT {
        let payload = table
            .iter()
            .find(|(n, _, _)| *n == name)
            .unwrap_or_else(|| panic!("{name} is not in the table"))
            .1
            .clone();
        if let Err(error) = h.call(name, payload) {
            assert_ne!(
                error["errors"][0]["code"].as_str(),
                Some("ERR_NOT_IMPLEMENTED"),
                "{name} is still a stub"
            );
        }
    }
}

// ---- Plan 17e through the real IPC: the tag, the firm contacts, the shared header ----

const WRITE_FIXTURES: &str = "MANDI_WRITE_FIXTURES";

fn fixtures_folder() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("crates")
        .join("services")
        .join("tests")
        .join("fixtures")
}

/// Writes the file (when asked to) or checks that it holds exactly this text. The frontend copies
/// the files from the services fixtures folder (they are written by the real commands).
fn write_or_check(file: &str, text: &str) {
    let path = fixtures_folder().join(file);
    if std::env::var_os(WRITE_FIXTURES).is_some() {
        std::fs::write(&path, text).unwrap();
        return;
    }
    let on_disk = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!("{file} is missing: run with {WRITE_FIXTURES}=1 to write the fixtures")
    });
    assert!(
        on_disk == text,
        "{file} is not the real answer any more. If the change is on purpose, run with \
         {WRITE_FIXTURES}=1, read the diff and tell frontend."
    );
}

/// One pair of files: the `input` the command takes and the real answer.
fn fixture_pair(name: &str, request: &Value, answer: &Value) {
    write_or_check(
        &format!("{name}_request.json"),
        &(serde_json::to_string_pretty(request).unwrap() + "\n"),
    );
    write_or_check(
        &format!("{name}.json"),
        &(serde_json::to_string_pretty(answer).unwrap() + "\n"),
    );
}

/// A refusal as the screen gets it; the reference number is a counter, so a stand-in is written.
fn fixture_refusal(name: &str, request: &Value, error: &Value) {
    assert!(is_reference(error["ref"].as_str().unwrap()), "{error}");
    let mut wire = error.clone();
    wire["ref"] = json!("E-20261010-0001");
    fixture_pair(name, request, &wire);
}

fn tag_account_json(tag: &str) -> Value {
    json!({ "id": null, "version": null, "account_type": "buyer", "control_id": null,
        "code": "", "name_ur": "اکرم ٹول ٹیکس", "name_en": "Akram Toll Tax",
        "confirmed_rules_words": [], "father_or_firm_ur": "", "father_or_firm_en": "",
        "city_id": null, "adda_id": null, "phone1": "03001234567", "phone2": "", "address": "",
        "linked_account_id": null, "opening_date": "", "opening_dr": "", "opening_cr": "",
        "opening_is_advance": false, "credit_allowed": true, "credit_limit": "",
        "default_marka_id": null, "collector_staff_id": null,
        "is_active": true, "note": "", "tag": tag })
}

#[test]
fn plan_17e_the_tag_the_firm_contacts_and_the_shared_header_through_the_ipc() {
    let h = Harness::new();
    h.set_up_and_login();

    // The tag: "k" is saved as "K"; "1A" is refused at the field `tag`.
    let request = tag_account_json("k");
    let saved = h.ok("accounts_save", json!({ "input": request }));
    assert_eq!(saved["tag"], "K");
    assert_eq!(saved["name_en"], "Akram Toll Tax");
    fixture_pair("accounts_save_tag", &request, &saved);
    let bad = tag_account_json("1A");
    let error = h
        .call("accounts_save", json!({ "input": bad }))
        .unwrap_err();
    assert_eq!(error["errors"][0]["code"], "ERR_TAG_INVALID");
    assert_eq!(error["errors"][0]["field"], "tag");
    assert_eq!(error["errors"][0]["values"]["max"], 4);
    fixture_refusal("accounts_save_tag_refused", &bad, &error);
    // No tag: the answer has no `tag` key at all.
    let mut plain = tag_account_json("");
    plain["name_ur"] = json!("ناصر");
    plain["name_en"] = json!("Nasir");
    plain["phone1"] = json!("");
    let nasir = h.ok("accounts_save", json!({ "input": plain }));
    assert!(nasir.get("tag").is_none(), "{nasir}");

    // The firm contacts and the trade mark: saved by `settings_set_firm`, read by `settings_get`.
    let settings = h.ok("settings_get", json!({}));
    assert_eq!(settings["firm"]["firm_contacts"], json!([]));
    assert_eq!(settings["firm"]["trade_mark"], "");
    let mut firm = settings["firm"].clone();
    // Plan 42: each person has a role; the phone is optional. The header prints the owners first.
    firm["firm_contacts"] = json!([
        { "name_ur": "آصف بھٹی", "name_en": "Asif Bhatti", "role": "munshi",
          "phone": "0300-4058860" },
        { "name_ur": "اکرم", "name_en": "Akram", "role": "owner", "phone": "03211234567" },
        { "name_ur": "علی", "name_en": "Ali", "role": "owner", "phone": "" }
    ]);
    firm["trade_mark"] = json!("RH");
    let set = h.ok("settings_set_firm", json!({ "input": firm }));
    assert_eq!(set["trade_mark"], "RH");
    assert_eq!(set["firm_contacts"][0]["phone"], "03004058860");
    assert_eq!(set["firm_contacts"][0]["role"], "munshi");
    assert_eq!(set["firm_contacts"][2]["phone"], "");
    fixture_pair("settings_set_firm_contacts", &firm, &set);
    let after = h.ok("settings_get", json!({}));
    assert_eq!(after["firm"], set);
    fixture_pair("settings_get_contacts", &json!({}), &after);
    let mut too_many = set.clone();
    let ali =
        json!({ "name_ur": "علی", "name_en": "Ali", "role": "owner", "phone": "03001234567" });
    // At most 8 people now (plan 100 H).
    too_many["firm_contacts"] = json!([ali, ali, ali, ali, ali, ali, ali, ali, ali]);
    let error = h
        .call("settings_set_firm", json!({ "input": too_many }))
        .unwrap_err();
    assert_eq!(error["errors"][0]["code"], "ERR_OUT_OF_RANGE");
    assert_eq!(error["errors"][0]["field"], "firm_contacts");
    fixture_refusal("settings_set_firm_contacts_refused", &too_many, &error);

    // The one read command for every header: the contacts follow the print language, and the
    // trade mark is there. The footer holds the print time and the "Page x of y" labels.
    for (language, file) in [
        ("ur", "reports_print_header_ur"),
        ("en", "reports_print_header_en"),
    ] {
        let request = json!({ "language": language, "title_id": "print-collection-list-title",
            "facts": [{ "label_id": "print-fact-date", "value": "10-10-2026" }] });
        let frame = h.ok("reports_print_header", json!({ "input": request }));
        assert_eq!(frame["header"]["trade_mark"], "RH");
        assert_eq!(frame["header"]["contacts"].as_array().unwrap().len(), 3);
        assert_eq!(frame["footer"]["printed_at"], "10-10-2026 14:00");
        fixture_pair(file, &request, &frame);
    }
    let en = h.ok(
        "reports_print_header",
        json!({ "input": { "language": "en", "title_id": "t", "facts": [] } }),
    );
    // The owners first (in the order of the Settings), then the munshi.
    let names: Vec<&str> = en["header"]["contacts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["Akram", "Ali", "Asif Bhatti"]);
    assert_eq!(en["header"]["contacts"][0]["role"], "owner");
    assert_eq!(en["header"]["contacts"][1]["phone"], "");
    assert_eq!(
        h.code(
            "reports_print_header",
            json!({ "input": { "language": "en", "title_id": " ", "facts": [] } })
        ),
        "ERR_REQUIRED"
    );

    // The collection list: with no buyer who owes it prints an empty list; the print command
    // needs Windows.
    let request = json!({ "collector_staff_id": null, "city_id": null, "language": "ur" });
    let empty = h.ok("reports_collection_print_data", json!({ "input": request }));
    assert_eq!(empty["doc"], "collection_list");
    assert_eq!(empty["groups"], json!([]));
    assert_eq!(empty["total"]["amount"], "0");
    assert_eq!(empty["header"]["trade_mark"], "RH");
    fixture_pair("reports_collection_print_data_empty", &request, &empty);
    assert_eq!(
        h.code(
            "reports_collection_print_data",
            json!({ "input": { "collector_staff_id": 99, "city_id": null, "language": "ur" } })
        ),
        "ERR_NOT_FOUND"
    );
    if !cfg!(any(windows, target_os = "macos")) {
        assert_eq!(
            h.code(
                "reports_print_collection",
                json!({ "input": { "collector_staff_id": null, "city_id": null,
                    "language": "ur", "copies": null, "to": "pdf" } })
            ),
            "ERR_PRINT_WINDOWS_ONLY"
        );
    }
    // The bikri print command refuses the two documents it does not print.
    assert_eq!(
        h.code(
            "reports_print",
            json!({ "input": { "bikri_id": 1, "docs": ["collection_list"], "language": "ur",
                "copies": null, "to": "pdf", "only_buyer_id": null } })
        ),
        "ERR_FORMAT_INVALID"
    );
}

// ---- Plan 102: the shop hours (PRD FR-21.5) -------------------------------------------------------

/// Every command that saves an entry and takes the after-hours pass `afterHours`.
const SAVE_COMMANDS: [&str; 48] = [
    "bikri_save",
    "bikri_later_sale_save",
    "bikri_mixed_save",
    "bikri_edit_save",
    "bikri_write_off",
    "vouchers_save_receipt",
    "vouchers_save_receipts_batch",
    "vouchers_save_payment",
    "vouchers_save_advance",
    "vouchers_save_advances",
    "vouchers_save_shop_expense",
    "vouchers_save_personal_expense",
    "vouchers_save_personal_return",
    "vouchers_save_money_lent",
    "vouchers_save_money_lent_return",
    "vouchers_save_capital_in",
    "vouchers_save_capital_out",
    "vouchers_save_khata_in",
    "vouchers_save_khata_out",
    "vouchers_edit",
    "general_save",
    "fruit_save",
    "fruit_edit",
    "trips_create",
    "trips_cost_save",
    "trips_cost_edit_save",
    "trips_other_sale_save",
    "trips_other_sale_edit_save",
    "trips_header_edit_save",
    "trips_set_partners",
    "purchases_save",
    "purchases_entry_save",
    "purchases_edit_save",
    "purchases_write_off",
    "purchases_change_split",
    "gardens_create",
    "gardens_entry_save",
    "gardens_entry_edit_save",
    "gardens_arrival_save",
    "gardens_arrival_entry_save",
    "gardens_arrival_edit_save",
    "gardens_arrival_write_off",
    "gardens_arrival_change_split",
    "gardens_close",
    "gardens_header_edit_save",
    "gardens_set_partners",
    "month_close_save",
    "month_close_reverse",
];

/// The two whose own box can be the pass: the save reads it first, then asks inside.
const OWN_BOX: [&str; 2] = ["vouchers_edit", "gardens_header_edit_save"];

fn with_pass(payload: &Value, sign: &str) -> Value {
    let mut payload = payload.clone();
    payload["afterHours"] = json!({ "reason": "دیر سے", "sign": sign });
    payload
}

#[test]
fn every_save_command_asks_for_the_pass_outside_the_shop_hours() {
    let h = Harness::new();
    h.set_up_and_login();
    // 22:00 shop time on 10-10-26 (17:00 UTC).
    h.clock.set(
        chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2026, 10, 10, 17, 0, 0)
            .single()
            .unwrap(),
    );
    let table = command_table();
    let before = snapshot(&h);
    for name in SAVE_COMMANDS {
        let payload = &table
            .iter()
            .find(|(command, _, _)| *command == name)
            .unwrap_or_else(|| panic!("{name} is not in the command table"))
            .1;
        let refused = h.call(name, payload.clone()).expect_err(name);
        if !OWN_BOX.contains(&name) {
            let first = &refused["errors"][0];
            assert_eq!(first["code"], "ERR_OUTSIDE_HOURS", "{name}: {refused}");
            assert_eq!(first["field"], "after_hours", "{name}");
            assert_eq!(first["values"]["opening"], "05:00", "{name}");
            assert_eq!(first["values"]["closing"], "21:00", "{name}");
        }
        // The command reads the pass: a wrong sign is refused at its field.
        let wrong = h.call(name, with_pass(payload, "munshi")).expect_err(name);
        assert_eq!(
            wrong["errors"][0]["code"], "ERR_SIGN_WRONG",
            "{name}: {wrong}"
        );
        assert_eq!(wrong["errors"][0]["field"], "after_hours.sign", "{name}");
    }
    assert_eq!(
        snapshot(&h),
        before,
        "a refused late save changed the books"
    );
    // With the right sign the pass lets each command on to its own checks.
    for name in SAVE_COMMANDS {
        let payload = &table.iter().find(|(c, _, _)| *c == name).unwrap().1;
        if let Err(error) = h.call(name, with_pass(payload, "adnan")) {
            let code = error["errors"][0]["code"].as_str().unwrap_or_default();
            assert!(
                code != "ERR_OUTSIDE_HOURS" && code != "ERR_SIGN_WRONG",
                "{name}: {error}"
            );
        }
    }
}

#[test]
fn the_commands_that_take_the_pass_are_exactly_these() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands");
    let mut found = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        for marker in ["run_save(", "run_save_with_box("] {
            for (at, _) in text.match_indices(marker) {
                let rest = &text[at + marker.len()..];
                // The call names the command after the app handle: run_save(app, "name", ...
                let Some(quote) = rest.find('"') else {
                    continue;
                };
                if rest[..quote].contains(';') || rest[..quote].contains('(') {
                    continue;
                }
                let name: String = rest[quote + 1..]
                    .chars()
                    .take_while(|c| *c != '"')
                    .collect();
                found.insert(name);
            }
        }
    }
    let wanted: std::collections::BTreeSet<String> =
        SAVE_COMMANDS.iter().map(|s| (*s).to_owned()).collect();
    assert_eq!(found, wanted);
}
