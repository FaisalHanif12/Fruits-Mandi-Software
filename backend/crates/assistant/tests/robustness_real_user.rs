//! The live real-user gate (plan 114 Section 18 D, task R-T3). It sends every message of
//! `scripts/ai-eval/real-user-bank.tsv` through the app's own question path (`run::ask`, the
//! function behind `assistant_ask`) with the real model, on its own copy of the books of
//! `robustness_real_user/fixture.rs`, and writes what came back as JSON. `scripts/ai-eval/gate.mjs`
//! runs it and scores the rows.
//!
//! The live test is IGNORED: `cargo test` never calls the network. The key is read by the app's
//! own key store (the macOS keychain in development), never by this file.
//!
//! Environment: `MANDI_GATE_BANK` (the TSV), `MANDI_GATE_OUT` (the results JSON),
//! `MANDI_GATE_ONLY` (ids, comma separated), `MANDI_GATE_THREADS` (default 3),
//! `MANDI_GATE_BUDGET` (dollars, default 2; no new row starts past it), `MANDI_GATE_MODEL`,
//! `MANDI_GATE_OFFLINE=1` (a model that never answers: the app's own reading only, no network).
//!
//! The `setup` column may hold several words joined by `+`; `his` runs the row on the second books
//! (`fixture::his_books`, plan 114 Section 21 point 6). The `then` column may hold several turns of
//! one chat split by `||`: a message, `#answer:key=text` (typed in the card's box) or
//! `#choose:key=value` (a button of the card).
//!
//! The replay (plan 114 Section 19 E1) reads `MANDI_GATE_REPLAY`, the results JSON of an earlier
//! run, and gives the model's saved calls back to the current app code, in order, with no key and no
//! network. `gate.mjs --replay <results.json>`.
#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
#[path = "robustness_real_user/fixture.rs"]
mod fixture;

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mandi_assistant::ask::{AskReply, AssistantAskInput, FailureKind};
use mandi_assistant::client::{CallError, ModelClient, OpenRouterClient, Reply, ToolCall, Usage};
use mandi_assistant::draft::engine as draft;
use mandi_assistant::draft::{AssistantDraftAnswerInput, DraftAction, DraftCard};
use mandi_assistant::run::{self, Deps};
use mandi_assistant::runtime::Runtime;
use mandi_assistant::settings::DEFAULT_MODEL;
use mandi_reports::dashboard::BackupFacts;
use mandi_services::assistant;
use mandi_services::core::capital::CapitalInput;
use mandi_services::core::expenses::{PersonalExpenseInput, PersonalReturnInput, ShopExpenseInput};
use mandi_services::core::khata::{KhataInInput, KhataOutInput};
use mandi_services::core::lent::{LentReturnMode, MoneyLentInput, MoneyLentReturnInput};
use mandi_services::core::origin::Origin;
use mandi_services::core::vouchers::ReceiptInput;
use mandi_services::core::vouchers::{
    AdvanceInput, PaymentInput, VoucherEntry, VoucherPreviewInput,
};
use serde_json::{Value, json};

/// Dollars a million tokens of the default model, and OpenRouter's fee (scripts/ai-eval/budget.mjs).
const PRICE_IN: f64 = 0.10;
const PRICE_CACHED: f64 = 0.01;
const PRICE_OUT: f64 = 0.50;
const FEE: f64 = 1.055;
/// What a call with no usage block (a timeout) is counted as, in dollars.
const LOST_CALL: f64 = 0.003;

#[derive(Debug, Clone)]
struct Row {
    id: String,
    message: String,
    then: String,
    setup: String,
}

fn bank(path: &std::path::Path, only: &[String]) -> Vec<Row> {
    let text = std::fs::read_to_string(path).expect("the bank");
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().expect("a header").split('\t').collect();
    let at = |name: &str| head.iter().position(|h| *h == name).expect(name);
    let (id, message, then, setup) = (at("id"), at("message"), at("then"), at("setup"));
    lines
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let cells: Vec<&str> = l.split('\t').collect();
            Row {
                id: cells[id].to_owned(),
                message: cells[message].replace("\\n", "\n"),
                then: cells[then].to_owned(),
                setup: cells[setup].to_owned(),
            }
        })
        .filter(|r| only.is_empty() || only.contains(&r.id))
        .collect()
}

/// The real client with a note of every call: time and tokens.
struct Recorder {
    inner: Box<dyn ModelClient>,
    calls: Mutex<Vec<Value>>,
    /// Spent by this run, in millionths of a dollar.
    spent: Arc<AtomicU64>,
    /// True for the model that never answers: nothing is spent.
    offline: bool,
}

impl ModelClient for Recorder {
    fn call(&self, key: &str, body: &Value, timeout: Duration) -> Result<Reply, CallError> {
        let started = Instant::now();
        let result = self.inner.call(key, body, timeout);
        let millis = started.elapsed().as_millis();
        let (cost, note) = match &result {
            Ok(reply) => {
                let u = &reply.usage;
                let fresh = (u.prompt_tokens - u.cached_tokens).max(0) as f64;
                let cost = if self.offline {
                    0.0
                } else {
                    (fresh * PRICE_IN
                        + u.cached_tokens as f64 * PRICE_CACHED
                        + u.completion_tokens as f64 * PRICE_OUT)
                        / 1_000_000.0
                        * FEE
                };
                // The words the model sent back for the entry, for the report of a failure.
                let tools: Vec<Value> = reply
                    .tool_calls
                    .iter()
                    .map(|t| json!(format!("{t:?}")))
                    .collect();
                // The text of the reply, exactly, so a replay can serve it (plan 114 Section 21).
                // Only the model's own words: no key, no header, nothing of the request.
                (
                    cost,
                    json!({"millis": millis, "prompt": u.prompt_tokens, "cached": u.cached_tokens,
                           "out": u.completion_tokens, "finish": reply.finish_reason,
                           "tools": tools, "text": reply.content}),
                )
            }
            Err(e) => (
                if self.offline { 0.0 } else { LOST_CALL },
                json!({"millis": millis, "error": format!("{e:?}")}),
            ),
        };
        self.spent
            .fetch_add((cost * 1_000_000.0).ceil() as u64, Ordering::SeqCst);
        self.calls.lock().expect("notes").push(note);
        result
    }

    fn retry_wait(&self) -> Duration {
        self.inner.retry_wait()
    }
}

struct OfflineClient;

impl ModelClient for OfflineClient {
    fn call(&self, _key: &str, _body: &Value, _timeout: Duration) -> Result<Reply, CallError> {
        Err(CallError::new(FailureKind::Offline))
    }

    fn retry_wait(&self) -> Duration {
        Duration::ZERO
    }
}

/// The text of a Rust debug string that starts at `"`, and what follows it.
fn debug_string(from: &str) -> Option<(String, &str)> {
    let mut chars = from.strip_prefix('"')?.char_indices();
    let mut out = String::new();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Some((out, &from[at + 2..])),
            '\\' => match chars.next()?.1 {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '0' => out.push('\0'),
                'u' => {
                    let hex: String = chars
                        .by_ref()
                        .map(|(_, c)| c)
                        .take_while(|c| *c != '}')
                        .filter(|c| *c != '{')
                        .collect();
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}

/// A tool call as the run saved it: `ToolCall { id: "..", name: "..", arguments: ".." }`.
fn saved_tool(text: &str) -> Option<ToolCall> {
    let rest = text.strip_prefix("ToolCall { id: ")?;
    let (id, rest) = debug_string(rest)?;
    let (name, rest) = debug_string(rest.strip_prefix(", name: ")?)?;
    let (arguments, _) = debug_string(rest.strip_prefix(", arguments: ")?)?;
    Some(ToolCall {
        id,
        name,
        arguments,
    })
}

/// One call the current code made while a saved run was replayed.
struct Made {
    /// The call had to name a tool.
    forced: bool,
    /// The request, so two replays of one run can be compared.
    request: u64,
    /// It was answered by a saved text reply.
    text: bool,
    /// A text reply of an older run, saved without its words: a blank one was served.
    text_unsaved: bool,
    /// Why the saved answer cannot stand for this call.
    problem: Option<&'static str>,
}

/// The model of a saved run: call N gets what call N got then (plan 114 Section 19 E1).
struct ReplayClient {
    saved: Vec<Value>,
    made: Arc<Mutex<Vec<Made>>>,
}

impl ModelClient for ReplayClient {
    fn call(&self, _key: &str, body: &Value, _timeout: Duration) -> Result<Reply, CallError> {
        let mut made = self.made.lock().expect("made");
        let at = made.len();
        let mut hasher = DefaultHasher::new();
        body.to_string().hash(&mut hasher);
        let mut this = Made {
            forced: body["tool_choice"].is_object(),
            request: hasher.finish(),
            text: false,
            text_unsaved: false,
            problem: None,
        };
        let Some(saved) = self.saved.get(at) else {
            this.problem = Some("more calls than saved");
            made.push(this);
            return Err(CallError::new(FailureKind::BadReply));
        };
        if let Some(error) = saved["error"].as_str() {
            made.push(this);
            let kind = [
                ("Timeout", FailureKind::Timeout),
                ("Offline", FailureKind::Offline),
                ("Dropped", FailureKind::Dropped),
                ("Busy", FailureKind::Busy),
                ("Server", FailureKind::Server),
            ]
            .into_iter()
            .find(|(word, _)| error.contains(word))
            .map_or(FailureKind::BadReply, |(_, kind)| kind);
            return Err(CallError::new(kind));
        }
        let tool_calls: Vec<ToolCall> = saved["tools"]
            .as_array()
            .map(|tools| {
                tools
                    .iter()
                    .map(|t| saved_tool(t.as_str().unwrap_or_default()).expect("a saved call"))
                    .collect()
            })
            .unwrap_or_default();
        this.text = tool_calls.is_empty();
        // A run saved before the words were kept has no `text` at all (a null one is a reply with
        // no words).
        let words = saved.get("text");
        this.text_unsaved = this.text && words.is_none();
        // A forced call could not have been answered by another tool.
        if this.forced
            && !tool_calls.is_empty()
            && !tool_calls.iter().any(|t| t.name == "prepare_entry")
        {
            this.problem = Some("forced now, the saved reply is another tool");
        }
        let blank = this.text_unsaved;
        made.push(this);
        // The words of the reply as the model sent them. A text reply of an older run has none
        // saved: it says nothing, and the row takes the result the saved run recorded.
        let content = match words {
            Some(words) => words.as_str().map(str::to_owned),
            None if blank => Some(
                json!({"kind": "not_understood", "text": "", "show": [], "next": [], "choose": null,
                       "entry": null, "nearest": null})
                .to_string(),
            ),
            None => None,
        };
        let message = json!({"role": "assistant", "content": content, "tool_calls": tool_calls
            .iter()
            .map(|t| json!({"id": t.id, "type": "function",
                            "function": {"name": t.name, "arguments": t.arguments}}))
            .collect::<Vec<_>>()});
        let count = |key: &str| saved[key].as_i64().unwrap_or(0);
        Ok(Reply {
            finish_reason: saved["finish"].as_str().unwrap_or("stop").to_owned(),
            content,
            tool_calls,
            usage: Usage {
                prompt_tokens: count("prompt"),
                cached_tokens: count("cached"),
                completion_tokens: count("out"),
                reasoning_tokens: 0,
            },
            model: Some("replay".to_owned()),
            message,
        })
    }

    fn retry_wait(&self) -> Duration {
        Duration::ZERO
    }
}

fn runtime(offline: bool) -> Runtime {
    if offline {
        Runtime::new(Arc::new(mandi_assistant::keys::MemoryKeyStore::with_key(
            "offline-run-this-is-not-a-key",
        )))
    } else {
        Runtime::real()
    }
}

struct Setting<'a> {
    master: &'a fixture::Master,
    /// The second books, for the rows whose setup says `his`.
    his: Option<&'a fixture::Master>,
    model: &'a str,
    offline: bool,
    spent: Arc<AtomicU64>,
    /// The rows of the run being replayed, by id.
    replay: Option<&'a HashMap<String, Value>>,
}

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

/// What the card on screen shows under the entry: the card runs the same voucher preview as the
/// screens (`vouchers::preview`), which blocks a save (errors) or asks (warnings).
fn preview_of(env: &mandi_services::testing::TestEnv, card: &DraftCard) -> Value {
    let field = |key: &str| {
        card.fields
            .iter()
            .find(|f| f.key == key)
            .map(|f| f.text.clone())
            .unwrap_or_default()
    };
    let id = |key: &str| field(key).get(1..).and_then(|n| n.parse::<i64>().ok());
    let date = {
        let iso = field("date");
        let mut parts = iso.splitn(3, '-');
        match (parts.next(), parts.next(), parts.next()) {
            (Some(y), Some(m), Some(d)) => format!("{d}-{m}-{y}"),
            _ => iso.clone(),
        }
    };
    let amount = field("amount");
    let capital = || CapitalInput {
        date: date.clone(),
        partner_id: id("partner"),
        amount: amount.clone(),
        narration: None,
        confirm_cash_below_zero: false,
    };
    let entry = match card.action {
        DraftAction::Receipt => VoucherEntry::Receipt(ReceiptInput {
            date: date.clone(),
            account_id: id("party").unwrap_or_default(),
            amount: amount.clone(),
            removed: Default::default(),
            collector_staff_id: None,
            narration: String::new(),
        }),
        DraftAction::Payment => VoucherEntry::Payment(PaymentInput {
            date: date.clone(),
            account_id: id("party").unwrap_or_default(),
            amount: amount.clone(),
            removed: Default::default(),
            reason: field("reason"),
            narration: String::new(),
            confirm_cash_below_zero: false,
        }),
        DraftAction::Advance => VoucherEntry::Advance(AdvanceInput {
            take_off_balance: field("take_off_balance") == "true",
            confirm_cash_below_zero: false,
            date: date.clone(),
            seller_account_id: id("party").unwrap_or_default(),
            amount: amount.clone(),
            removed: Default::default(),
            expected_goods: String::new(),
            narration: String::new(),
            reason: None,
        }),
        DraftAction::ShopExpense => VoucherEntry::ShopExpense(ShopExpenseInput {
            date: date.clone(),
            expense_head_id: id("head"),
            amount: amount.clone(),
            paid_to: None,
            narration: None,
            confirm_cash_below_zero: false,
        }),
        DraftAction::PersonalReturn => VoucherEntry::PersonalReturn(PersonalReturnInput {
            date: date.clone(),
            partner_id: id("partner"),
            amount: amount.clone(),
            narration: None,
        }),
        DraftAction::PersonalExpense => VoucherEntry::PersonalExpense(PersonalExpenseInput {
            date: date.clone(),
            partner_id: id("partner"),
            amount: amount.clone(),
            reason: field("reason"),
            return_by: None,
            taken_by: None,
            narration: None,
            confirm_cash_below_zero: false,
        }),
        DraftAction::MoneyLent => VoucherEntry::MoneyLent(MoneyLentInput {
            date: date.clone(),
            person_account_id: id("person"),
            amount: amount.clone(),
            reason: field("reason"),
            return_by: None,
            narration: None,
            confirm_cash_below_zero: false,
        }),
        DraftAction::MoneyLentReturn => VoucherEntry::MoneyLentReturn(MoneyLentReturnInput {
            date: date.clone(),
            person_account_id: id("person"),
            amount: amount.clone(),
            mode: if field("mode") == "salary" {
                LentReturnMode::Salary
            } else {
                LentReturnMode::Cash
            },
            salary_head_id: id("salary_head"),
            narration: None,
        }),
        DraftAction::KhataOut => VoucherEntry::KhataOut(KhataOutInput {
            date: date.clone(),
            khata_account_id: id("khata"),
            amount: amount.clone(),
            reason: field("reason"),
            narration: None,
            confirm_cash_below_zero: false,
        }),
        DraftAction::KhataIn => VoucherEntry::KhataIn(KhataInInput {
            date: date.clone(),
            khata_account_id: id("khata"),
            amount: amount.clone(),
            reason: field("reason"),
            narration: None,
            confirm_cash_below_zero: false,
        }),
        DraftAction::CapitalIn => VoucherEntry::CapitalIn(capital()),
        DraftAction::CapitalOut => VoucherEntry::CapitalOut(capital()),
        _ => return Value::Null,
    };
    let input = VoucherPreviewInput {
        entry,
        replacing_voucher_id: card
            .edit
            .as_ref()
            .and_then(|e| e.entry.as_ref())
            .map(|e| e.id),
    };
    match mandi_services::vouchers::preview(&env.ctx, &input) {
        Ok(p) => json!({"errors": p.errors, "warnings": p.warnings}),
        Err(e) => json!({"failed": format!("{e:?}")}),
    }
}

/// One later turn of a chat: a box of the open card is answered, or the next message is sent. With
/// no card to answer, the reply before stands, and the row is scored on it.
fn next_turn(deps: &Deps<'_>, before: AskReply, step: &str) -> Result<AskReply, String> {
    let (answer, typed) = match (step.strip_prefix("#answer:"), step.strip_prefix("#choose:")) {
        (Some(rest), _) => (rest, true),
        (_, Some(rest)) => (rest, false),
        _ => return ask(deps, step, Some(&before.conversation_id)),
    };
    let Some((key, value)) = answer.split_once('=') else {
        return Err(format!("a step with no value: {step}"));
    };
    let Some(draft_id) = before.draft.as_ref().map(|c| c.draft_id.clone()) else {
        return Ok(before);
    };
    let input = AssistantDraftAnswerInput {
        conversation_id: before.conversation_id.clone(),
        draft_id,
        key: key.to_owned(),
        text: typed.then(|| value.to_owned()),
        choice: (!typed).then(|| value.to_owned()),
    };
    // A refused answer (a bad amount) leaves the card as it was, as on the screen.
    Ok(draft::answer(deps, &input).unwrap_or(before))
}

/// One message on its own copy of the books.
fn run_row(s: &Setting<'_>, row: &Row) -> Value {
    let words: Vec<&str> = row.setup.split('+').collect();
    let master = match s.his {
        Some(his) if words.contains(&"his") => his,
        _ => s.master,
    };
    let (_dir, env, owner) = fixture::copy(master);
    for word in words.iter().filter(|w| **w != "his") {
        fixture::apply_setup(&env, &owner, &master.ids, word);
    }
    if let Err(e) = assistant::set_config(&env.ctx, &owner, true, s.model, true) {
        return json!({"id": row.id, "error": format!("switch on: {e:?}")});
    }
    let saved = s
        .replay
        .map(|rows| rows.get(&row.id).cloned().unwrap_or(Value::Null));
    let made = Arc::new(Mutex::new(Vec::new()));
    let saved_calls = saved
        .as_ref()
        .and_then(|r| r["calls"].as_array().cloned())
        .unwrap_or_default();
    let client = Recorder {
        inner: if saved.is_some() {
            Box::new(ReplayClient {
                saved: saved_calls,
                made: Arc::clone(&made),
            })
        } else if s.offline {
            Box::new(OfflineClient)
        } else {
            Box::new(OpenRouterClient)
        },
        calls: Mutex::new(Vec::new()),
        spent: Arc::clone(&s.spent),
        offline: s.offline,
    };
    let runtime = runtime(s.offline);
    // The first read of the key store is slow on a Mac: paid before the clock.
    let _ = runtime.keys().get();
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
    let started = Instant::now();
    let first = ask(&deps, &row.message, None);
    let mut first_reply = Value::Null;
    let reply = if row.then.is_empty() {
        first
    } else {
        match first {
            Ok(r) => {
                first_reply = json!(r);
                if words.contains(&"saved_first_turn")
                    && let Some(card) = &r.draft
                {
                    // The Owner pressed F10 on the card: the screen's own save, marked as the
                    // draft's (PRD FR-7.94).
                    let scope = mandi_services::origin::enter(
                        &env.ctx,
                        Some(Origin::Assistant {
                            draft_id: card.draft_id.clone(),
                            reason: None,
                            sign: None,
                            code: None,
                        }),
                    );
                    let saved = scope.and_then(|_s| {
                        mandi_services::vouchers::save_receipt(
                            &env.ctx,
                            &owner,
                            &ReceiptInput {
                                date: "11-12-2026".into(),
                                account_id: s.master.ids.accounts["0021"],
                                amount: "10,000".into(),
                                removed: Default::default(),
                                collector_staff_id: None,
                                narration: String::new(),
                            },
                        )
                    });
                    if let Err(e) = saved {
                        return json!({"id": row.id, "error": format!("save of the first turn: {e:?}"),
                                      "first": first_reply});
                    }
                }
                row.then
                    .split("||")
                    .try_fold(r, |before, step| next_turn(&deps, before, step))
            }
            Err(e) => Err(e),
        }
    };
    let millis = started.elapsed().as_millis();
    let calls = std::mem::take(&mut *client.calls.lock().expect("notes"));
    let mut out = match reply {
        Ok(r) => {
            let preview: Vec<Value> = match (&r.draft, &r.list) {
                (Some(card), _) => vec![preview_of(&env, card)],
                (None, Some(list)) => list
                    .rows
                    .iter()
                    .map(|x| preview_of(&env, &x.card))
                    .collect(),
                (None, None) => Vec::new(),
            };
            json!({"id": row.id, "message": row.message, "then": row.then, "reply": r,
                   "preview": preview, "first": first_reply, "calls": calls, "millis": millis})
        }
        Err(e) => json!({"id": row.id, "message": row.message, "then": row.then, "reply": null,
                         "first": first_reply, "error": e, "calls": calls, "millis": millis}),
    };
    if let Some(saved) = &saved {
        note_replay(&mut out, saved, &made.lock().expect("made"));
    }
    out
}

/// The reason of a row that a blank reply of an older run made impossible to follow.
const UNSAVED_TEXT: &str = "reply text not saved";

/// Says whether the saved answers could stand for this row, and takes the recorded result where the
/// model answered in text and the run did not save those words (an older run).
fn note_replay(out: &mut Value, saved: &Value, made: &[Made]) {
    let calls = saved["calls"].as_array().map_or(&[][..], Vec::as_slice);
    let saved_count = calls.len();
    // Saved text replies after a last text reply are the rewrites of a refused answer: the
    // recorded result already holds what came of them.
    let covered = made.last().is_some_and(|m| m.text_unsaved)
        && calls
            .get(made.len()..)
            .is_some_and(|rest| rest.iter().all(|c| c["tools"] == json!([])));
    // With no call at all the app answered alone: what it did now is the true result, whatever the
    // model was asked before.
    let text_unsaved = made.iter().any(|m| m.text_unsaved);
    let problem = if saved.is_null() {
        Some("not in the saved run".to_owned())
    } else if let Some(p) = made.iter().find_map(|m| m.problem) {
        Some(p.to_owned())
    } else if !made.is_empty() && made.len() < saved_count && !covered {
        Some(format!("{} calls of {saved_count} made now", made.len()))
    } else {
        None
    };
    // A row that could not follow the saved calls after a blank reply is not a wrong answer of the
    // app: the words of that reply were not saved, so it cannot be replayed (not a High).
    let problem = match problem {
        Some(_) if text_unsaved && !saved.is_null() => Some(UNSAVED_TEXT.to_owned()),
        other => other,
    };
    if problem.is_none() && text_unsaved {
        for key in ["reply", "preview", "error"] {
            match saved.get(key) {
                Some(v) => out[key] = v.clone(),
                None => {
                    out.as_object_mut().expect("a row").remove(key);
                }
            }
        }
    }
    out["replay"] = json!({"saved": saved_count, "made": made.len(), "problem": problem,
        "text_unsaved": text_unsaved,
        "forced": made.iter().map(|m| m.forced).collect::<Vec<_>>(),
        "requests": made.iter().map(|m| m.request.to_string()).collect::<Vec<_>>()});
}

#[allow(clippy::too_many_arguments)]
fn run_all(
    master: &fixture::Master,
    his: Option<&fixture::Master>,
    rows: &[Row],
    threads: usize,
    model: &str,
    offline: bool,
    budget: f64,
    replay: Option<&HashMap<String, Value>>,
    flush: &(dyn Fn(&[Value], f64) + Sync),
) {
    let next = AtomicUsize::new(0);
    let spent = Arc::new(AtomicU64::new(0));
    let done: Mutex<Vec<Value>> = Mutex::new(Vec::new());
    let limit = (budget * 1_000_000.0) as u64;
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let setting = Setting {
                    master,
                    his,
                    model,
                    offline,
                    spent: Arc::clone(&spent),
                    replay,
                };
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(row) = rows.get(i) else { break };
                    let out = if spent.load(Ordering::SeqCst) >= limit {
                        json!({"id": row.id, "budget_stop": true})
                    } else {
                        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            run_row(&setting, row)
                        }));
                        result.unwrap_or_else(|_| json!({"id": row.id, "error": "panic"}))
                    };
                    eprintln!("gate {} done", row.id);
                    let mut all = done.lock().expect("rows");
                    all.push(out);
                    flush(&all, spent.load(Ordering::SeqCst) as f64 / 1_000_000.0);
                }
            });
        }
    });
}

fn gate(offline: bool, replay: Option<&HashMap<String, Value>>) {
    let bank_path = fixture::path_of("MANDI_GATE_BANK").unwrap_or_else(|| {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../scripts/ai-eval/real-user-bank.tsv")
    });
    let out = fixture::path_of("MANDI_GATE_OUT").expect("MANDI_GATE_OUT");
    let only: Vec<String> = std::env::var("MANDI_GATE_ONLY")
        .map(|v| v.split(',').map(|s| s.trim().to_owned()).collect())
        .unwrap_or_default();
    let threads = std::env::var("MANDI_GATE_THREADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3_usize)
        .clamp(1, 8);
    let budget = std::env::var("MANDI_GATE_BUDGET")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2.0_f64);
    let model = std::env::var("MANDI_GATE_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.to_owned());
    if !offline {
        let saved = Runtime::real()
            .keys()
            .get()
            .map(|k| k.is_some())
            .unwrap_or(false);
        if !saved {
            std::fs::write(&out, json!({"waiting_for_key": true}).to_string()).expect("results");
            return;
        }
    }
    let rows = bank(&bank_path, &only);
    let master = fixture::build();
    let his = rows
        .iter()
        .any(|r| r.setup.split('+').any(|w| w == "his"))
        .then(|| fixture::his_books(&master));
    // The second books only add records, so their names name every record of both.
    let names = his.as_ref().unwrap_or(&master).names.clone();
    let flush = |done: &[Value], spent: f64| {
        std::fs::write(
            &out,
            json!({"model": model, "offline": offline, "asked": rows.len(), "spent_usd": spent,
                   "names": names, "results": done})
            .to_string(),
        )
        .expect("results");
    };
    run_all(
        &master,
        his.as_ref(),
        &rows,
        threads,
        &model,
        offline,
        budget,
        replay,
        &flush,
    );
}

#[test]
#[ignore = "live: calls the real model with the key saved in the app; run it with scripts/ai-eval/gate.mjs"]
fn live_gate() {
    gate(false, None);
}

/// The same path with a model that never answers: no key, no network. `gate.mjs --offline`.
#[test]
#[ignore = "run it with scripts/ai-eval/gate.mjs --offline"]
fn offline_gate() {
    gate(true, None);
}

/// The saved calls of an earlier run through the current code: no key, no network (plan 114
/// Section 19 E1). `gate.mjs --replay`.
#[test]
#[ignore = "run it with scripts/ai-eval/gate.mjs --replay <results.json>"]
fn replay_gate() {
    let path = fixture::path_of("MANDI_GATE_REPLAY").expect("MANDI_GATE_REPLAY");
    let run: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("the saved run"))
        .expect("the saved run is JSON");
    let rows: HashMap<String, Value> = run["results"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|r| (r["id"].as_str().unwrap_or_default().to_owned(), r.clone()))
        .collect();
    gate(true, Some(&rows));
}

/// A model that gives out the replies it was given, in order. No network.
struct Scripted {
    replies: Mutex<Vec<Reply>>,
}

impl ModelClient for Scripted {
    fn call(&self, _key: &str, _body: &Value, _timeout: Duration) -> Result<Reply, CallError> {
        Ok(self.replies.lock().expect("replies").remove(0))
    }

    fn retry_wait(&self) -> Duration {
        Duration::ZERO
    }
}

fn reply_of(text: Option<&str>, tools: Vec<ToolCall>) -> Reply {
    Reply {
        finish_reason: if tools.is_empty() {
            "stop"
        } else {
            "tool_calls"
        }
        .to_owned(),
        content: text.map(str::to_owned),
        tool_calls: tools,
        usage: Usage {
            prompt_tokens: 100,
            cached_tokens: 40,
            completion_tokens: 12,
            reasoning_tokens: 0,
        },
        model: Some("scripted".to_owned()),
        message: json!({"role": "assistant"}),
    }
}

/// The notes a run would save for these replies, made by the real recorder.
fn recorded(replies: Vec<Reply>) -> Vec<Value> {
    let count = replies.len();
    let recorder = Recorder {
        inner: Box::new(Scripted {
            replies: Mutex::new(replies),
        }),
        calls: Mutex::new(Vec::new()),
        spent: Arc::new(AtomicU64::new(0)),
        offline: true,
    };
    for _ in 0..count {
        recorder
            .call(
                "sk-or-secret-key-123",
                &json!({"model": "m"}),
                Duration::ZERO,
            )
            .expect("a scripted reply");
    }
    recorder.calls.lock().expect("notes").clone()
}

/// The saved calls given back to the current code, and what the code was served.
fn replayed(saved: &[Value], calls: usize) -> (Vec<Reply>, Vec<Made>) {
    let made = Arc::new(Mutex::new(Vec::new()));
    let client = ReplayClient {
        saved: saved.to_vec(),
        made: Arc::clone(&made),
    };
    let served = (0..calls)
        .map(|_| {
            client
                .call("", &json!({}), Duration::ZERO)
                .expect("a saved reply")
        })
        .collect();
    let made = std::mem::take(&mut *made.lock().expect("made"));
    (served, made)
}

/// Plan 114 Section 21: the words of every text reply are saved, and a replay serves exactly them.
#[test]
fn a_text_reply_is_saved_and_served_back_word_for_word() {
    let words = "{\"kind\":\"answer\",\"text\":\"میں اندراج نہیں کرتا \\\" \\n 'x'\"}";
    let tool = ToolCall {
        id: "call_9".to_owned(),
        name: "prepare_entry".to_owned(),
        arguments: "{\"amount\":\"q.n1\"}".to_owned(),
    };
    let notes = recorded(vec![
        reply_of(Some(words), Vec::new()),
        reply_of(None, vec![tool.clone()]),
    ]);
    assert_eq!(notes[0]["text"], json!(words));
    assert!(
        notes[1]["text"].is_null(),
        "a reply with no words saves null"
    );
    // Nothing new is saved: the same fields as before, and plus the words. No key, no header.
    let mut fields: Vec<&str> = notes[0]
        .as_object()
        .expect("a note")
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "cached", "finish", "millis", "out", "prompt", "text", "tools"
        ]
    );
    assert!(
        !serde_json::to_string(&notes)
            .expect("json")
            .contains("sk-or-secret-key-123"),
        "the key is never saved"
    );

    let (served, made) = replayed(&notes, 2);
    assert_eq!(served[0].content.as_deref(), Some(words));
    assert!(served[0].tool_calls.is_empty());
    assert_eq!(served[0].message["content"], json!(words));
    assert!(served[1].content.is_none());
    assert_eq!(served[1].tool_calls, vec![tool]);
    assert!(made[0].text && !made[0].text_unsaved);
    assert!(!made[1].text && !made[1].text_unsaved);
}

/// A saved reply with no words at all (finish `length`) comes back with no words, not a blank card.
#[test]
fn a_saved_reply_with_no_words_is_served_with_no_words() {
    let notes = recorded(vec![reply_of(None, Vec::new())]);
    assert!(notes[0]["text"].is_null());
    let (served, made) = replayed(&notes, 1);
    assert!(served[0].content.is_none());
    assert!(!made[0].text_unsaved);
}

/// Old runs replay as before: a blank reply is served, and the row is marked, not counted as wrong.
#[test]
fn a_text_reply_of_an_older_run_is_served_blank_and_marked() {
    // The notes of a run made before the words were saved: no `text` field.
    let old = |tools: Value| json!({"millis": 5, "prompt": 100, "cached": 40, "out": 12, "finish": "stop", "tools": tools});
    let tool = ToolCall {
        id: "call_2".to_owned(),
        name: "prepare_entry".to_owned(),
        arguments: "{}".to_owned(),
    };
    let forced = old(json!([format!("{tool:?}")]));
    let calls = vec![old(json!([])), forced];

    let (served, made) = replayed(&calls[..1], 1);
    let blank: Value =
        serde_json::from_str(served[0].content.as_deref().expect("a blank reply")).expect("JSON");
    assert_eq!(blank["kind"], "not_understood");
    assert_eq!(blank["text"], "");
    assert!(made[0].text && made[0].text_unsaved);

    // The saved run called again after the text reply (a forced call): the replay stops at the
    // blank one. That row is "reply text not saved", not a wrong answer.
    let saved = json!({"calls": calls, "reply": "then"});
    let mut out = json!({"reply": "now"});
    note_replay(&mut out, &saved, &made);
    assert_eq!(out["replay"]["problem"], "reply text not saved");
    assert_eq!(out["replay"]["text_unsaved"], true);

    // When the calls do match, the row takes the saved result, as it always did.
    let only_text = json!({"calls": [old(json!([]))], "reply": "then", "preview": ["p"]});
    let mut out = json!({"reply": "now"});
    note_replay(&mut out, &only_text, &made);
    assert!(out["replay"]["problem"].is_null());
    assert_eq!(out["replay"]["text_unsaved"], true);
    assert_eq!(out["reply"], "then");
    assert_eq!(out["preview"], json!(["p"]));
}

/// With the words saved, nothing is borrowed from the saved result: what the app made is the row.
#[test]
fn a_replay_with_the_words_keeps_what_the_app_made() {
    let notes = recorded(vec![reply_of(Some("{\"kind\":\"answer\"}"), Vec::new())]);
    let (_, made) = replayed(&notes, 1);
    let saved = json!({"calls": notes, "reply": "then", "preview": ["p"]});
    let mut out = json!({"reply": "now"});
    note_replay(&mut out, &saved, &made);
    assert!(out["replay"]["problem"].is_null());
    assert_eq!(out["replay"]["text_unsaved"], false);
    assert_eq!(out["reply"], "now");
}

#[test]
fn a_saved_call_is_read_back_as_it_was() {
    let call = ToolCall {
        id: "call_1".to_owned(),
        name: "prepare_entry".to_owned(),
        arguments: "{\"who\":\"عثمان\u{200c} \\ 'a'\",\n\t\"amount\":\"q.n1\"}".to_owned(),
    };
    assert_eq!(saved_tool(&format!("{call:?}")), Some(call));
}

/// The fixture itself: the books balance, the parties are there, and a copy opens and signs in.
#[test]
fn the_gate_books_are_the_dev_databases() {
    let master = fixture::build();
    let (dir, env, _owner) = fixture::copy(&master);
    let conn = common::raw(&dir);
    let balance = |code: &str| -> i64 {
        conn.query_row(
            "SELECT COALESCE(SUM(l.dr_paisa - l.cr_paisa), 0) / 100 FROM journal_lines l
             JOIN accounts a ON a.id = l.account_id WHERE a.code = ?1",
            [code],
            |r| r.get(0),
        )
        .expect("a balance")
    };
    for (code, expected) in [
        ("0010", -40),
        ("0011", -449_560),
        ("0012", -32_160),
        ("0020", 422_840),
        ("0021", 316_730),
        ("0022", 257_260),
        ("0023", 152_900),
        ("0024", 21_600),
        ("02010001", -15_500),
        ("02010002", -31_000),
        ("02010004", -900),
    ] {
        assert_eq!(balance(code), expected, "{code}");
    }
    let closed: String = conn
        .query_row("SELECT closed_up_to_date FROM day_state", [], |r| r.get(0))
        .expect("the closed day");
    assert_eq!(closed, "2026-12-10");
    common::assert_chain_ok(&dir);
    for setup in ["today_receipt_haroon_10000", "open_trip_goods"] {
        let (_d, env2, owner) = fixture::copy(&master);
        fixture::apply_setup(&env2, &owner, &master.ids, setup);
    }
    drop(env);
}

#[test]
fn the_second_books_hold_the_parties_the_fresh_bank_names() {
    let master = fixture::build();
    let his = fixture::his_books(&master);
    let accounts = his.names["accounts"].as_object().expect("accounts");
    for (en, code) in [
        ("Ali", "0013"),
        ("Ahsan", "0014"),
        ("Hamid", "0015"),
        ("Yasir", "0016"),
        ("Ghulam Rasool", "0017"),
        ("Akbar Ali", "0018"),
        ("Kashif", "0019"),
        ("Usman", "0025"),
        ("Imran", "0026"),
        ("Umar", "0027"),
        ("Rasheed", "0028"),
        ("Rashid", "0029"),
        ("Hamza", "00210"),
        ("Aslam", "00211"),
        ("Akram", "00212"),
        ("Bilal", "00213"),
        ("Shafiq", "00214"),
        ("Mansoor", "00215"),
    ] {
        assert!(
            accounts.values().any(|v| v[2] == en && v[0] == code),
            "no {en} with code {code}"
        );
    }
}
