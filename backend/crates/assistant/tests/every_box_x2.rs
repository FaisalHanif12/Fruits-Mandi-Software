//! Plan 114 Section 19.1 X2: a freight that is asked excuses only the freight's own number. Every
//! other number he said stays in a box or is asked, never lost (PRD FR-7.94, FR-12.29 to FR-12.51).
//! The books are the gate's own (`robustness_real_user/fixture.rs`), and the app runs its real path
//! with a recorded model.

#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
#[allow(dead_code)]
#[path = "robustness_real_user/fixture.rs"]
mod fixture;

use std::sync::{Arc, OnceLock};

use mandi_assistant::ask::{AskReply, AssistantAskInput};
use mandi_assistant::client::RecordedClient;
use mandi_assistant::draft::DraftCard;
use mandi_assistant::run::{self, Deps};
use mandi_assistant::runtime::Runtime;
use mandi_assistant::settings::DEFAULT_MODEL;
use mandi_reports::dashboard::BackupFacts;
use mandi_services::assistant;
use mandi_services::auth::Actor;
use mandi_services::testing::TestEnv;
use serde_json::{Value, json};
use tempfile::TempDir;

fn master() -> &'static fixture::Master {
    static MASTER: OnceLock<fixture::Master> = OnceLock::new();
    MASTER.get_or_init(fixture::build)
}

struct Books {
    _dir: TempDir,
    env: TestEnv,
    owner: Actor,
    /// One runtime for the whole talk: it holds the open card between a message and an answer.
    runtime: Runtime,
}

impl Books {
    fn new(setup: &str) -> Books {
        let master = master();
        let (dir, env, owner) = fixture::copy(master);
        fixture::apply_setup(&env, &owner, &master.ids, setup);
        assistant::set_config(&env.ctx, &owner, true, DEFAULT_MODEL, true).expect("switched on");
        let runtime = Runtime::new(Arc::new(mandi_assistant::keys::MemoryKeyStore::with_key(
            "offline-test-this-is-not-a-key",
        )));
        Books {
            _dir: dir,
            env,
            owner,
            runtime,
        }
    }

    /// One message with the model's saved `prepare_entry` rows.
    fn say(&self, message: &str, rows: &[Value]) -> AskReply {
        let model = json!({
            "model": "openai/gpt-6-luna",
            "choices": [{"finish_reason": "tool_calls", "message": {
                "role": "assistant", "content": null,
                "tool_calls": [{"id": "call_0", "type": "function", "function": {
                    "name": "prepare_entry",
                    "arguments": json!({"entries": rows}).to_string()}}]}}],
            "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
        });
        let client = RecordedClient::new(vec![model.clone(), model]);
        let emit = |_step| {};
        let deps = Deps {
            ctx: &self.env.ctx,
            actor: &self.owner,
            runtime: &self.runtime,
            client: &client,
            emit: &emit,
            backup: BackupFacts {
                cloud_on: false,
                cloud_age_hours: None,
            },
        };
        run::ask(
            &deps,
            &AssistantAskInput {
                text: message.to_owned(),
                conversation_id: None,
            },
        )
        .unwrap_or_else(|e| panic!("{message}: {e:?}"))
    }
}

/// One row of a `prepare_entry` call, as the run saved it: only what it filled.
fn row(fields: &[(&str, &str)], words: &[(&str, &str)]) -> Value {
    let mut out = json!({"who": "", "amount": "", "direction": "none", "kind": "", "step": "",
        "role": "", "date": "", "entry": ""});
    for (key, value) in fields {
        out[*key] = json!(value);
    }
    out["words"] = words
        .iter()
        .map(|(key, value)| json!({"key": key, "value": value}))
        .collect::<Vec<_>>()
        .into();
    out
}

/// A reply in one line: what a failing wording gave instead.
fn brief(reply: &AskReply) -> String {
    let Some(card) = &reply.draft else {
        return format!(
            "no card, outcome {:?}, refusal {:?}",
            reply.outcome,
            reply.edit_refusal.as_ref().map(|r| r.error.code)
        );
    };
    let filled: Vec<String> = card
        .fields
        .iter()
        .filter(|f| !f.text.is_empty() && f.key != "date" && f.key != "sell_date")
        .map(|f| format!("{}={}", f.key, f.text))
        .collect();
    format!(
        "{:?} [{}] missing {:?}",
        card.action,
        filled.join(", "),
        card.missing
    )
}

fn text<'a>(card: &'a DraftCard, key: &str) -> &'a str {
    card.fields
        .iter()
        .find(|f| f.key == key)
        .map_or("", |f| f.text.as_str())
}

const MESSAGE: &str = "safar pe 30 peti saib 900 rate kharide, kiraya 50 fi peti, mazdoori 600";

/// What the card holds, in one line, for a failure message.
fn shown(reply: &AskReply) -> String {
    brief(reply)
}

/// The freight "50 fi peti" is no sure freight, so it is asked. That excuses the 50 and nothing else:
/// the 600 of the labour stays in its box.
#[test]
fn an_asked_freight_excuses_only_its_own_number() {
    let b = Books::new("open_trip_goods");
    let buy = row(
        &[("kind", "safar"), ("step", "purchase")],
        &[
            ("item", "saib"),
            ("qty", "q.n1"),
            ("rate", "q.n2"),
            ("charge", "q.n3"),
            ("mazdoori", "q.n4"),
        ],
    );
    let reply = b.say(MESSAGE, &[buy]);
    let card = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&reply)));
    assert!(
        card.missing.iter().any(|k| k == "l1_freight"),
        "{}",
        shown(&reply)
    );
    assert_eq!(text(card, "l1_freight"), "", "{}", shown(&reply));
    assert_eq!(text(card, "l1_labour"), "600", "{}", shown(&reply));
}

/// The model leaves the 600 out: the card is never made without it. The model is told once; when it
/// loses the 600 again the card comes with the 600 on a note (plan 114 point 25).
#[test]
fn a_number_left_out_next_to_an_asked_freight_is_never_lost() {
    let b = Books::new("open_trip_goods");
    let buy = row(
        &[("kind", "safar"), ("step", "purchase")],
        &[
            ("item", "saib"),
            ("qty", "q.n1"),
            ("rate", "q.n2"),
            ("charge", "q.n3"),
        ],
    );
    let reply = b.say(MESSAGE, &[buy]);
    let kept = reply
        .draft
        .as_ref()
        .is_some_and(|card| card.fields.iter().any(|f| f.text == "600"));
    let noted = reply.draft.as_ref().is_some_and(|card| {
        card.warnings.iter().flatten().any(|w| {
            w.code == mandi_services::core::error::ErrorCode::ErrAssistantNumberLeftOut
                && matches!(
                    w.values.get("line"),
                    Some(mandi_services::core::error::ErrorValue::Text(line)) if line.contains("600")
                )
        })
    });
    assert!(
        kept || noted || reply.draft.is_none(),
        "a card without the 600: {}",
        shown(&reply)
    );
}
