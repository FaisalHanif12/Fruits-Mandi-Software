//! The expected figures of a live check, from the app's own reports and never from the assistant
//! (plan 107 section 2c point 3). IGNORED: `cargo test` never runs it. It makes no network call
//! and reads no key.
//!
//! - `MANDI_ORACLE_DB`: a COPY of `mandi.db` (copied again into a temp folder for the run).
//! - `MANDI_ORACLE_SPEC`: a JSON list of `{"name", "report": ReportRunInput}`,
//!   `{"name", "view": AnalyticsRunInput}` or `{"name", "card": account id}`.
//! - `MANDI_ORACLE_OUT`: where to write `{name: page}`.
//! - `MANDI_ORACLE_TODAY`: `YYYY-MM-DD`.
#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;

use std::path::PathBuf;

use serde_json::{Map, Value, json};

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name}"))
}

#[test]
#[ignore = "run by hand with a copy of the books (plan 107)"]
fn expected_figures_from_the_apps_own_reports() {
    let source = PathBuf::from(var("MANDI_ORACLE_DB"));
    let today = var("MANDI_ORACLE_TODAY");
    let mut parts = today
        .split('-')
        .map(|p| p.parse::<u32>().expect("a number"));
    let (y, m, d) = (
        parts.next().expect("a year"),
        parts.next().expect("a month"),
        parts.next().expect("a day"),
    );
    let dir = tempfile::tempdir().expect("a folder for the copy");
    std::fs::create_dir_all(dir.path().join("data")).expect("the data folder");
    std::fs::copy(&source, dir.path().join("data").join("mandi.db")).expect("the copy");
    let env = mandi_services::testing::TestEnv::new(dir.path()).expect("open the copy");
    common::set_today(&env, i32::try_from(y).expect("a year"), m, d);

    let spec: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(var("MANDI_ORACLE_SPEC")).expect("spec"))
            .expect("JSON");
    let mut out = Map::new();
    for one in spec {
        let name = one["name"].as_str().expect("a name").to_owned();
        let value = if let Some(input) = one.get("report") {
            match serde_json::from_value(input.clone()) {
                Ok(input) => match mandi_reports::reports::run(env.ctx.db(), &input) {
                    Ok(page) => serde_json::to_value(page).expect("a page"),
                    Err(e) => json!({"error": format!("{e:?}")}),
                },
                Err(e) => json!({"bad_spec": e.to_string()}),
            }
        } else if let Some(input) = one.get("view") {
            match serde_json::from_value(input.clone()) {
                Ok(input) => match mandi_reports::analytics::run(env.ctx.db(), &input) {
                    Ok(page) => serde_json::to_value(page).expect("a page"),
                    Err(e) => json!({"error": format!("{e:?}")}),
                },
                Err(e) => json!({"bad_spec": e.to_string()}),
            }
        } else {
            let id = one["card"].as_i64().expect("an account");
            match mandi_services::assist::party_card(&env.ctx, id) {
                Ok(card) => serde_json::to_value(card).expect("a card"),
                Err(e) => json!({"error": format!("{e:?}")}),
            }
        };
        out.insert(name, value);
    }
    std::fs::write(
        var("MANDI_ORACLE_OUT"),
        serde_json::to_string_pretty(&Value::Object(out)).expect("JSON"),
    )
    .expect("write");
}
