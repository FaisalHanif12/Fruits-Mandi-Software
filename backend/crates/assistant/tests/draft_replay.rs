//! Replays the frames the real model sent in a live run (plan 114 Section 18) through the app, with
//! no network. It is the quick way to see how a fix changes the rows of the live gate: the model's
//! words are fixed, the app's reading is what runs.
//!
//! Run it with the output of `scripts` of the scratchpad (a JSON of the recorded replies):
//! `MANDI_REPLAY_IN=replay.json MANDI_REPLAY_OUT=out.json MANDI_REPLAY_ONLY=RU-N10,RU-K29 \
//!  cargo test -p mandi-assistant --test draft_replay -- --ignored --nocapture replay`
//! then `node scripts/ai-eval/gate.mjs --score out.json`.

#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
#[allow(dead_code)]
#[path = "robustness_real_user/fixture.rs"]
mod fixture;

use std::sync::Arc;

use mandi_assistant::ask::{AskReply, AssistantAskInput};
use mandi_assistant::client::RecordedClient;
use mandi_assistant::run::{self, Deps};
use mandi_assistant::runtime::Runtime;
use mandi_assistant::settings::DEFAULT_MODEL;
use mandi_reports::dashboard::BackupFacts;
use mandi_services::assistant;
use serde_json::{Value, json};

fn ask(deps: &Deps<'_>, text: &str, conversation: Option<&str>) -> Result<AskReply, String> {
    run::ask(
        deps,
        &AssistantAskInput {
            text: text.to_owned(),
            conversation_id: conversation.map(str::to_owned),
        },
    )
    .map_err(|e| format!("{e:?}"))
}

fn text_of(row: &Value, key: &str) -> String {
    row[key].as_str().unwrap_or_default().to_owned()
}

#[test]
#[ignore = "needs MANDI_REPLAY_IN and MANDI_REPLAY_OUT"]
fn replay() {
    let input = fixture::path_of("MANDI_REPLAY_IN").expect("MANDI_REPLAY_IN");
    let output = fixture::path_of("MANDI_REPLAY_OUT").expect("MANDI_REPLAY_OUT");
    let only: Vec<String> = std::env::var("MANDI_REPLAY_ONLY")
        .map(|v| v.split(',').map(|s| s.trim().to_owned()).collect())
        .unwrap_or_default();
    let recorded: Value =
        serde_json::from_str(&std::fs::read_to_string(input).expect("the replay")).expect("json");
    let master = fixture::build();
    let mut results: Vec<Value> = Vec::new();
    let rows = recorded["rows"].as_object().expect("rows");
    for (id, row) in rows {
        if !only.is_empty() && !only.contains(id) {
            continue;
        }
        let message = text_of(row, "message");
        let then = text_of(row, "then");
        let (_dir, env, owner) = fixture::copy(&master);
        fixture::apply_setup(&env, &owner, &master.ids, &text_of(row, "setup"));
        assistant::set_config(&env.ctx, &owner, true, DEFAULT_MODEL, true).expect("switch on");
        let replies: Vec<Value> = row["replies"].as_array().cloned().unwrap_or_default();
        let client = RecordedClient::new(replies);
        let runtime = Runtime::new(Arc::new(mandi_assistant::keys::MemoryKeyStore::with_key(
            "replay-this-is-not-a-key",
        )));
        let emit = |_step| {};
        let deps = Deps {
            ctx: &env.ctx,
            actor: &owner,
            runtime: &runtime,
            client: &client,
            emit: &emit,
            backup: BackupFacts {
                cloud_on: false,
                cloud_age_hours: None,
            },
        };
        let first = ask(&deps, &message, None);
        let mut first_reply = Value::Null;
        let reply = if then.is_empty() {
            first
        } else {
            match first {
                Ok(r) => {
                    first_reply = json!(r);
                    ask(&deps, &then, Some(&r.conversation_id))
                }
                Err(e) => Err(e),
            }
        };
        if std::env::var("MANDI_REPLAY_SHOW").is_ok() {
            for request in client.requests() {
                let messages = request["messages"].as_array().cloned().unwrap_or_default();
                for message in messages.iter().rev().take(2) {
                    eprintln!("{id}: {} {}", message["role"], message["content"]);
                }
            }
        }
        let calls = row["calls"].clone();
        results.push(match reply {
            Ok(r) => json!({"id": id, "message": message, "then": then, "reply": r,
                "preview": [], "first": first_reply, "calls": calls, "millis": 1}),
            Err(e) => json!({"id": id, "message": message, "then": then, "reply": null,
                "first": first_reply, "error": e, "calls": calls, "millis": 1}),
        });
    }
    std::fs::write(
        output,
        json!({"model": DEFAULT_MODEL, "offline": false, "asked": results.len(), "spent_usd": 0,
               "names": recorded["names"], "results": results})
        .to_string(),
    )
    .expect("results");
}
