//! Plan 114 Section 20, Q1 (PRD FR-7.94, FR-7.98, FR-7.99): every entry card of the gate banks
//! that asks something is answered until nothing is missing, and then saved with the same service
//! function the card's own form calls, with the card's origin. The model calls of earlier saved
//! runs are replayed: no key and no network.
//!
//! Checks per card: no question is asked twice, no card loops, a typed amount in several forms is
//! read right, a bad one is refused or cannot be saved, the save happens once (the same draft cannot
//! be saved again), the journal balances, and the party, amount and cash side are the card's.
//!
//! Run by hand (it reads saved runs from the home folder):
//! `MANDI_FINISH_RUNS=<results.json>,<results.json> MANDI_FINISH_OUT=<report.json>
//! cargo test -p mandi-assistant --test robustness_finish -- --ignored --nocapture`.
#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
#[allow(dead_code)] // parts of the gate's books are for the gate only
#[path = "robustness_real_user/fixture.rs"]
mod fixture;

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mandi_assistant::ask::{AskReply, AssistantAskInput, FailureKind};
use mandi_assistant::client::{CallError, ModelClient, Reply, ToolCall, Usage};
use mandi_assistant::draft::engine as draft;
use mandi_assistant::draft::keys::{self, FieldKind};
use mandi_assistant::draft::{
    AssistantDraftAnswerInput, DraftAction, DraftCard, DraftMode, DraftQuestion,
};
use mandi_assistant::run::{self, Deps};
use mandi_assistant::runtime::Runtime;
use mandi_assistant::settings::DEFAULT_MODEL;
use mandi_reports::dashboard::BackupFacts;
use mandi_services::auth::Actor;
use mandi_services::core::origin::Origin;
use mandi_services::testing::TestEnv;
use mandi_services::{ServiceError, assistant};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use tempfile::TempDir;

const CASH: &str = "01010001";

// ----- the model of a saved run (as in robustness_real_user.rs, which `backend` owns) -----

struct ReplayClient {
    saved: Vec<Value>,
    at: AtomicUsize,
}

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

impl ModelClient for ReplayClient {
    fn call(&self, _key: &str, _body: &Value, _timeout: Duration) -> Result<Reply, CallError> {
        let at = self.at.fetch_add(1, Ordering::SeqCst);
        let Some(saved) = self.saved.get(at) else {
            return Err(CallError::new(FailureKind::Offline));
        };
        if saved["error"].is_string() {
            return Err(CallError::new(FailureKind::BadReply));
        }
        let tool_calls: Vec<ToolCall> = saved["tools"]
            .as_array()
            .map(|tools| {
                tools
                    .iter()
                    .filter_map(|t| saved_tool(t.as_str().unwrap_or_default()))
                    .collect()
            })
            .unwrap_or_default();
        let message = json!({"role": "assistant", "content": null, "tool_calls": tool_calls
            .iter()
            .map(|t| json!({"id": t.id, "type": "function",
                            "function": {"name": t.name, "arguments": t.arguments}}))
            .collect::<Vec<_>>()});
        let content = tool_calls.is_empty().then(|| {
            json!({"kind": "not_understood", "text": "", "show": [], "next": [], "choose": null,
                   "entry": null, "nearest": null})
            .to_string()
        });
        Ok(Reply {
            finish_reason: saved["finish"].as_str().unwrap_or("stop").to_owned(),
            content,
            tool_calls,
            usage: Usage {
                prompt_tokens: 0,
                cached_tokens: 0,
                completion_tokens: 0,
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

// ----- the banks -----

#[derive(Debug, Clone)]
struct Row {
    id: String,
    message: String,
    then: String,
    setup: String,
    check: Value,
}

fn bank(name: &str) -> Vec<Row> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../scripts/ai-eval")
        .join(name);
    let text = std::fs::read_to_string(path).expect("the bank");
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().expect("a header").split('\t').collect();
    let at = |name: &str| head.iter().position(|h| *h == name);
    let (id, message) = (at("id").expect("id"), at("message").expect("message"));
    let (then, setup, check) = (at("then"), at("setup"), at("check"));
    lines
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let cells: Vec<&str> = l.split('\t').collect();
            let cell = |i: Option<usize>| {
                i.and_then(|i| cells.get(i))
                    .map_or_else(String::new, |s| (*s).to_owned())
            };
            Row {
                id: cells[id].to_owned(),
                message: cells[message].replace("\\n", "\n"),
                then: cell(then),
                setup: cell(setup),
                check: serde_json::from_str(&cell(check)).unwrap_or(Value::Null),
            }
        })
        .collect()
}

fn saved_runs() -> HashMap<String, Value> {
    let list = std::env::var("MANDI_FINISH_RUNS").expect("MANDI_FINISH_RUNS");
    let mut rows = HashMap::new();
    for path in list.split(',') {
        let text = std::fs::read_to_string(path.trim()).expect("a saved run");
        let run: Value = serde_json::from_str(&text).expect("JSON");
        for row in run["results"].as_array().expect("rows") {
            rows.insert(
                row["id"].as_str().unwrap_or_default().to_owned(),
                row.clone(),
            );
        }
    }
    rows
}

// ----- what the Owner answers -----

fn base_key(key: &str) -> &str {
    let mut chars = key.chars();
    if matches!(chars.next(), Some('l' | 'p'))
        && let Some(at) = key.find('_')
        && key[1..at].chars().all(|c| c.is_ascii_digit())
    {
        return &key[at + 1..];
    }
    key
}

/// The words he types into a box of this key on a card of this action.
fn typed_for(action: DraftAction, key: &str) -> String {
    use DraftAction as A;
    match base_key(key) {
        "amount" | "opening_amount" => "5000",
        "rate" => "1000",
        "qty" => "10",
        "weight" => "100",
        "rent" => "50000",
        "share" => "50",
        "value" => "5",
        "date" => "11-12-2026",
        "reason" | "note" | "narration" => "ghar ka kharcha",
        "name_ur" | "text_ur" => "نیا آدمی",
        "name_en" | "text_en" => "Naya Admi",
        "mark_text" => "NA",
        "party" => match action {
            A::Payment => "Faisal",
            A::Advance => "Faisal",
            A::PayableKhataPayment => "Freight",
            _ => "Haroon",
        },
        "partner" => "Adnan",
        "head" | "salary_head" => "Bijli",
        "khata" => "Ans",
        "person" => "Saeed",
        "garden" => "Pump Wala Bagh",
        "trip" => "Lahore",
        "item" => "Mango",
        "packing" => "peti",
        "collector" => "Sadam",
        _ => "5000",
    }
    .to_owned()
}

/// A sensible answer: the button he would press, or the words he would type.
fn sensible(action: DraftAction, q: &DraftQuestion) -> (Option<String>, Option<String>) {
    if let Some(first) = q.choices.first() {
        let wanted = match base_key(&q.key) {
            "amount_check" => "yes",
            "mode" => "new",
            "opening_side" => "none",
            _ => "",
        };
        let pick = q
            .choices
            .iter()
            .find(|c| c.value == wanted)
            .unwrap_or(first);
        return (None, Some(pick.value.clone()));
    }
    (Some(typed_for(action, &q.key)), None)
}

fn field_of<'a>(card: &'a DraftCard, key: &str) -> &'a str {
    card.fields
        .iter()
        .find(|f| f.key == key)
        .map_or("", |f| f.text.as_str())
}

fn plain(text: &str) -> String {
    text.replace(',', "")
}

struct Card<'a, 'd> {
    deps: &'a Deps<'d>,
    conversation: String,
    card: DraftCard,
    log: Vec<String>,
    problems: Vec<String>,
}

impl Card<'_, '_> {
    /// One answer. The card that comes back takes the place of this one.
    fn answer(
        &mut self,
        key: &str,
        text: Option<String>,
        choice: Option<String>,
    ) -> Result<(), String> {
        let shown = text.clone().or_else(|| choice.clone()).unwrap_or_default();
        let input = AssistantDraftAnswerInput {
            conversation_id: self.conversation.clone(),
            draft_id: self.card.draft_id.clone(),
            key: key.to_owned(),
            text,
            choice,
        };
        let reply: AskReply = draft::answer(self.deps, &input).map_err(|e| format!("{e:?}"))?;
        let draft_id = self.card.draft_id.clone();
        let next = reply
            .list
            .as_ref()
            .and_then(|l| l.rows.iter().find(|r| r.card.draft_id == draft_id))
            .map(|r| r.card.clone())
            .or_else(|| reply.draft.clone());
        match next {
            Some(card) => self.card = card,
            None => return Err(format!("the card is gone, outcome {:?}", reply.outcome)),
        }
        self.log.push(format!("{key} <- {shown}"));
        Ok(())
    }

    /// An amount over the limit (PRD E109, lead 17-12-2026): the card stays, the reason is given,
    /// and it cannot be saved with that figure. The next typed amount must still be taken.
    fn over_limit(&mut self, key: &str) {
        match self.answer(key, Some("6,00,00,000".to_owned()), None) {
            Err(e) if e.starts_with("the card is gone") => {
                self.problems
                    .push(format!("OVER LIMIT CLOSED THE CARD: {e}"));
            }
            Err(e) => self.log.push(format!("over limit refused: {}", short(&e))),
            Ok(()) => {
                if plain(field_of(&self.card, key)) == "60000000" {
                    match save(self.deps, &self.card) {
                        Ok(()) => self.problems.push("OVER LIMIT SAVED".to_owned()),
                        Err(e) => self
                            .log
                            .push(format!("over limit, save refused: {}", short(&e))),
                    }
                }
            }
        }
    }

    /// Bad amounts and several forms of a good one, on the first amount the card asks.
    fn amount_forms(&mut self, key: &str) {
        self.over_limit(key);
        for bad in ["0", "-5", "10.5", "abc", "  "] {
            let before = field_of(&self.card, key).to_owned();
            match self.answer(key, Some(bad.to_owned()), None) {
                Err(e) => self.log.push(format!("bad {bad:?} refused: {}", short(&e))),
                Ok(()) => {
                    let after = field_of(&self.card, key).to_owned();
                    if after != before && !after.is_empty() {
                        self.log
                            .push(format!("bad {bad:?} put in the box as {after:?}"));
                        match save(self.deps, &self.card) {
                            Ok(()) => self
                                .problems
                                .push(format!("BAD AMOUNT SAVED: {bad:?} in box as {after:?}")),
                            Err(e) => self.log.push(format!("  save refused: {}", short(&e))),
                        }
                    } else {
                        self.log.push(format!("bad {bad:?} left the box {after:?}"));
                    }
                }
            }
        }
        for (form, read) in [
            ("30,000", "30000"),
            ("30 hazar", "30000"),
            ("dhai lakh", "250000"),
            ("۳۰۰۰۰", "30000"),
        ] {
            match self.answer(key, Some(form.to_owned()), None) {
                Err(e) => self
                    .problems
                    .push(format!("typed {form:?} refused: {}", short(&e))),
                Ok(()) => {
                    let got = plain(field_of(&self.card, key));
                    if got != read {
                        self.problems
                            .push(format!("typed {form:?} read as {got:?}, not {read}"));
                    }
                }
            }
        }
    }

    /// Answers everything the card asks, then every box still missing.
    fn finish(&mut self) {
        let mut asked: Vec<(String, String)> = Vec::new();
        let mut forms_done = false;
        for _ in 0..12 {
            let question = self
                .card
                .questions
                .first()
                .cloned()
                .or_else(|| self.card.question.clone());
            if let Some(q) = question.as_ref().filter(|q| !q.choices.is_empty()) {
                let values: Vec<&str> = q.choices.iter().map(|c| c.value.as_str()).collect();
                self.log.push(format!("{} offers {values:?}", q.key));
            }
            let (key, text, choice, ask) = match question {
                Some(q) => {
                    let (text, choice) = sensible(self.card.action, &q);
                    (q.key.clone(), text, choice, q.ask.clone())
                }
                None => match self.card.missing.first() {
                    Some(key) => (
                        key.clone(),
                        Some(typed_for(self.card.action, key)),
                        None,
                        "(missing box, not asked)".to_owned(),
                    ),
                    None => return,
                },
            };
            // A list box with nothing to press: there is no honest word to type for it.
            if choice.is_none() && matches!(base_key(&key), "lot" | "arrival" | "agent") {
                self.log
                    .push(format!("cannot answer {key} ({ask}): no button to press"));
                return;
            }
            let mark = (key.clone(), ask.clone());
            if asked.contains(&mark) {
                self.problems
                    .push(format!("asked twice: {key} {ask} after {:?}", self.log));
                return;
            }
            asked.push(mark);
            let amount = base_key(&key) == "amount" || base_key(&key) == "opening_amount";
            if amount && text.is_some() && !forms_done {
                forms_done = true;
                self.amount_forms(&key);
            }
            if let Err(e) = self.answer(&key, text.clone(), choice.clone()) {
                self.problems.push(format!(
                    "a sensible answer was refused: {key} ({ask}) <- {:?}: {}",
                    text.or(choice),
                    short(&e)
                ));
                return;
            }
        }
        if !self.card.questions.is_empty() || !self.card.missing.is_empty() {
            self.problems.push(format!(
                "still asking after 12 answers: missing {:?}",
                self.card.missing
            ));
        }
    }
}

fn short(error: &str) -> String {
    error.chars().take(220).collect()
}

// ----- the save, as the card's form does it -----

fn id_in(text: &str) -> Value {
    text.get(1..)
        .and_then(|n| n.parse::<i64>().ok())
        .map_or(Value::Null, |n| json!(n))
}

fn date_in(text: &str) -> String {
    let mut parts = text.splitn(3, '-');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(y), Some(m), Some(d)) if y.len() == 4 => format!("{d}-{m}-{y}"),
        _ => text.to_owned(),
    }
}

fn value_of(kind: FieldKind, text: &str) -> Value {
    use FieldKind as K;
    match kind {
        K::Money | K::Number | K::Text | K::Choice => json!(text),
        K::Date => json!(date_in(text)),
        K::Flag => json!(text == "true"),
        _ => id_in(text),
    }
}

/// The boxes of the card as the input of the screen's command, by the card's own key table.
fn input_of(card: &DraftCard) -> Map<String, Value> {
    let mut out = Map::new();
    let mut rows: BTreeMap<(String, u32), Map<String, Value>> = BTreeMap::new();
    let Some(spec) = keys::spec_of(card.action) else {
        return out;
    };
    for field in &card.fields {
        // The side only says where the amount goes (dr or cr); the form does not send it.
        if field.key == "opening_side" {
            continue;
        }
        let Some(s) = spec.fields.iter().find(|s| s.key == field.key) else {
            continue;
        };
        let text = field.text.trim();
        if text.is_empty() {
            continue;
        }
        let value = value_of(s.kind, text);
        let mut input = s.input.to_owned();
        if let Some((a, b)) = s.input.split_once(" or ") {
            let side = field_of(card, "opening_side");
            let urdu = text.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c));
            input = if a.starts_with("opening") {
                if side == "cr" { b } else { a }.to_owned()
            } else if urdu {
                a.to_owned()
            } else {
                b.to_owned()
            };
        }
        if let Some((list, rest)) = input.split_once("[].") {
            let number: u32 = field.key[1..]
                .split('_')
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(1);
            rows.entry((list.to_owned(), number))
                .or_default()
                .insert(rest.to_owned(), value);
        } else if let Some((outer, inner)) = input.split_once('.') {
            let entry = out.entry(outer.to_owned()).or_insert_with(|| json!({}));
            entry[inner] = value;
        } else {
            out.insert(input, value);
        }
    }
    let mut lists: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for ((list, number), mut row) in rows {
        let prefix = if list == "lines" { "l" } else { "p" };
        row.entry("key".to_owned())
            .or_insert_with(|| json!(format!("{prefix}{number}")));
        lists.entry(list).or_default().push(Value::Object(row));
    }
    for (list, items) in lists {
        out.insert(list, Value::Array(items));
    }
    if out.get("link").is_some_and(|l| l["kind"] == json!("none")) {
        out.remove("link");
    }
    out
}

fn name_between(message: &str, before: &str) -> Option<String> {
    let at = message.find(before)? + before.len();
    let rest = &message[at..];
    rest.find('`').map(|end| rest[..end].to_owned())
}

/// Reads the input the way the command does, filling what the screen always sends and the card has
/// no box for (false flags, empty texts, empty lists).
fn read_input<I: DeserializeOwned>(input: &Map<String, Value>) -> Result<I, String> {
    let mut input = input.clone();
    let mut last: Option<(String, usize)> = None;
    for _ in 0..60 {
        let error = match serde_json::from_value::<I>(Value::Object(input.clone())) {
            Ok(read) => return Ok(read),
            Err(e) => e.to_string(),
        };
        let choices = |name: &str| -> Vec<Value> {
            match name {
                _ if name.starts_with("confirm_cash") || name == "take_off_balance" => {
                    vec![json!(false)]
                }
                "opening_is_advance" => vec![json!(false)],
                "credit_allowed" | "is_active" => vec![json!(true)],
                "lines" | "parts" | "partners" | "item_ids" => vec![json!([]), json!({})],
                _ => vec![json!(""), Value::Null, json!(false), json!([]), json!({})],
            }
        };
        if let Some(name) = name_between(&error, "missing field `") {
            input.insert(name.clone(), choices(&name)[0].clone());
            last = Some((name, 0));
        } else if let Some(name) = name_between(&error, "unknown field `") {
            input.remove(&name);
        } else if let Some((name, at)) = last.clone()
            && at + 1 < choices(&name).len()
        {
            input.insert(name.clone(), choices(&name)[at + 1].clone());
            last = Some((name, at + 1));
        } else {
            return Err(format!(
                "the card's boxes do not make the input: {error} ({input:?})"
            ));
        }
    }
    Err(format!("the input could not be made: {input:?}"))
}

/// One press of Save: the command's service with the card's origin. The warnings that need his yes
/// are confirmed, as the card asks him to.
fn press<I: DeserializeOwned>(
    ctx: &mandi_services::context::Context,
    draft_id: &str,
    input: &Map<String, Value>,
    call: impl Fn(&I) -> Result<(), ServiceError>,
) -> Result<(), String> {
    let mut input = input.clone();
    for _ in 0..4 {
        let read: I = read_input(&input)?;
        let scope = mandi_services::origin::enter(
            ctx,
            Some(Origin::Assistant {
                draft_id: draft_id.to_owned(),
                reason: None,
                sign: None,
                code: None,
            }),
        )
        .map_err(|e| format!("origin: {e:?}"))?;
        let result = call(&read);
        drop(scope);
        let error = match result {
            Ok(()) => return Ok(()),
            Err(e) => format!("{e:?}"),
        };
        if error.contains("ErrCashBelowZeroNotConfirmed") {
            input.insert("confirm_cash_below_zero".into(), json!(true));
        } else if error.contains("ErrSpellingUnconfirmed") {
            let words: Vec<Value> = match call(&read) {
                Err(ServiceError::Rejected(items)) => items
                    .iter()
                    .filter_map(|i| i.values.get("words"))
                    .flat_map(|w| {
                        format!("{w:?}")
                            .trim_start_matches("Text(\"")
                            .trim_end_matches("\")")
                            .split(' ')
                            .map(|s| json!(s))
                            .collect::<Vec<_>>()
                    })
                    .collect(),
                _ => Vec::new(),
            };
            input.insert("confirmed_rules_words".into(), Value::Array(words));
        } else {
            return Err(error);
        }
    }
    Err("still refused after the confirmations".to_owned())
}

fn save(deps: &Deps<'_>, card: &DraftCard) -> Result<(), String> {
    use DraftAction as A;
    use mandi_services::core as c;
    use mandi_services::{
        accounts, fruit, gardens, khata, lent, masters, purchases, rules, trips, vouchers,
    };
    let ctx = deps.ctx;
    let actor: &Actor = deps.actor;
    let id = card.draft_id.as_str();
    let mut input = input_of(card);
    macro_rules! call {
        ($type:ty, $f:expr) => {
            press::<$type>(ctx, id, &input, |i| ($f)(i).map(|_| ()))
        };
    }
    let word = |action: A| {
        serde_json::to_value(action)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    };
    match card.action {
        A::Account => {
            if let Some(kind) = input.remove("kind") {
                input.insert("account_type".into(), kind);
            }
            call!(
                c::accounts::AccountSaveRequest,
                |i: &c::accounts::AccountSaveRequest| {
                    accounts::save_with_confirm(ctx, actor, &i.base, i.confirm_cash_below_zero)
                }
            )
        }
        A::Receipt => call!(c::vouchers::ReceiptInput, |i| vouchers::save_receipt(
            ctx, actor, i
        )),
        A::Payment | A::PayableKhataPayment => {
            call!(c::vouchers::PaymentInput, |i| vouchers::save_payment(
                ctx, actor, i
            ))
        }
        A::Advance => call!(c::vouchers::AdvanceInput, |i| vouchers::save_advance(
            ctx, actor, i
        )),
        A::ShopExpense => call!(c::expenses::ShopExpenseInput, |i| {
            vouchers::save_shop_expense(ctx, actor, i)
        }),
        A::PersonalExpense => call!(c::expenses::PersonalExpenseInput, |i| {
            vouchers::save_personal_expense(ctx, actor, i)
        }),
        A::PersonalReturn => call!(c::expenses::PersonalReturnInput, |i| {
            vouchers::save_personal_return(ctx, actor, i)
        }),
        A::CapitalIn => call!(c::capital::CapitalInput, |i| {
            vouchers::save_capital_in(ctx, actor, i)
        }),
        A::CapitalOut => call!(c::capital::CapitalInput, |i| {
            vouchers::save_capital_out(ctx, actor, i)
        }),
        A::MoneyLent => call!(c::lent::MoneyLentRequest, |i| {
            vouchers::save_money_lent_linked(ctx, actor, i)
        }),
        A::MoneyLentReturn => call!(c::lent::MoneyLentReturnInput, |i| {
            vouchers::save_money_lent_return(ctx, actor, i)
        }),
        A::KhataOut => call!(c::khata::KhataOutInput, |i| {
            vouchers::save_khata_out(ctx, actor, i)
        }),
        A::KhataIn => call!(c::khata::KhataInInput, |i| {
            vouchers::save_khata_in(ctx, actor, i)
        }),
        A::General => call!(c::general::GeneralInput, |i| vouchers::general_save(
            ctx, actor, i
        )),
        A::Fruit => call!(c::fruit::FruitInput, |i| fruit::save(ctx, actor, i)),
        A::AgentShop => call!(c::fruit::AgentShopInput, |i| {
            fruit::agent_shop_add(ctx, actor, i)
        }),
        A::MoneyLentPerson => call!(c::lent::LentPersonCreateRequest, |i| {
            lent::person_create_linked(ctx, actor, i)
        }),
        A::Khata => call!(c::khata::KhataCreateRequest, |i| khata::create_linked(
            ctx, actor, i
        )),
        A::Item
        | A::Packing
        | A::City
        | A::Store
        | A::ExpenseHead
        | A::Adda
        | A::Marka
        | A::Narration
        | A::Staff => {
            input.insert("kind".into(), json!(word(card.action)));
            call!(c::masters::MasterInput, |i| masters::save(ctx, actor, i))
        }
        A::CommissionRule => call!(c::rules::RuleInput, |i| rules::save(ctx, actor, i)),
        A::GardenNew => call!(c::gardens::GardenInput, |i| gardens::create(ctx, actor, i)),
        A::GardenInstallment | A::GardenCost | A::GardenOtherSale => {
            let tag = match card.action {
                A::GardenInstallment => "installment",
                A::GardenCost => "cost",
                _ => "other_sale",
            };
            input.insert("type".into(), json!(tag));
            call!(c::gardens::GardenEntryInput, |i| gardens::entry_save(
                ctx, actor, i
            ))
        }
        A::GardenArrival => call!(c::arrivals::ArrivalEntryInput, |i| {
            gardens::arrivals::entry_save(ctx, actor, i)
        }),
        A::GardenClose => call!(
            c::gardens::GardenCloseRequest,
            |i: &c::gardens::GardenCloseRequest| {
                gardens::close_with_confirm(ctx, actor, &i.base, i.confirm_owner_owes)
            }
        ),
        A::TripNew => call!(c::trips::TripInput, |i| trips::create(ctx, actor, i)),
        A::TripPurchase => call!(c::purchases::PurchaseEntryInput, |i| {
            purchases::entry_save(ctx, actor, i)
        }),
        A::TripCost => call!(c::trips::TripCostInput, |i| trips::cost_save(ctx, actor, i)),
        A::TripOtherSale => call!(c::trips::OtherSaleInput, |i| {
            trips::other_sale_save(ctx, actor, i)
        }),
        A::TripWriteOff => call!(c::purchases::PurchaseWriteOffInput, |i| {
            purchases::write_off(ctx, actor, i)
        }),
        other => Err(format!("no save is known for {other:?}")),
    }
}

// ----- the books after the save -----

fn max_entry(dir: &TempDir) -> i64 {
    common::raw(dir)
        .query_row(
            "SELECT COALESCE(MAX(id), 0) FROM journal_entries",
            [],
            |r| r.get(0),
        )
        .expect("max")
}

/// Lines of the entries made after `after`: account id, account code, debit and credit in rupees.
fn new_lines(dir: &TempDir, after: i64) -> Vec<(i64, String, i64, i64)> {
    let conn = common::raw(dir);
    let mut stmt = conn
        .prepare(
            "SELECT a.id, a.code, l.dr_paisa / 100, l.cr_paisa / 100 FROM journal_lines l
             JOIN accounts a ON a.id = l.account_id WHERE l.entry_id > ?1",
        )
        .expect("lines");
    stmt.query_map([after], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
    })
    .expect("rows")
    .map(|r| r.expect("a line"))
    .collect()
}

fn unbalanced(dir: &TempDir) -> i64 {
    common::raw(dir)
        .query_row(
            "SELECT COUNT(*) FROM (SELECT entry_id FROM journal_lines GROUP BY entry_id
             HAVING SUM(dr_paisa) != SUM(cr_paisa))",
            [],
            |r| r.get(0),
        )
        .expect("balance")
}

/// The party, the amount and the side of the cash are what the card showed.
fn check_money(card: &DraftCard, lines: &[(i64, String, i64, i64)], problems: &mut Vec<String>) {
    use DraftAction as A;
    let Ok(amount) = plain(field_of(card, "amount")).parse::<i64>() else {
        return;
    };
    let cash_out = matches!(
        card.action,
        A::Payment
            | A::PayableKhataPayment
            | A::Advance
            | A::ShopExpense
            | A::PersonalExpense
            | A::MoneyLent
            | A::KhataOut
            | A::CapitalOut
    );
    let cash_in = matches!(
        card.action,
        A::Receipt | A::CapitalIn | A::KhataIn | A::PersonalReturn | A::MoneyLentReturn
    ) && field_of(card, "mode") != "salary";
    if !(cash_out || cash_in) {
        return;
    }
    let (dr, cr) = lines
        .iter()
        .filter(|l| l.1 == CASH)
        .fold((0, 0), |(d, c), l| (d + l.2, c + l.3));
    let right = if cash_in {
        (dr, cr) == (amount, 0)
    } else {
        (dr, cr) == (0, amount)
    };
    if !right {
        problems.push(format!(
            "cash: card {:?} {amount}, books dr {dr} cr {cr}",
            card.action
        ));
    }
    for key in ["party", "person", "khata"] {
        if let Some(party) = id_in(field_of(card, key)).as_i64() {
            let (pdr, pcr) = lines
                .iter()
                .filter(|l| l.0 == party)
                .fold((0, 0), |(d, c), l| (d + l.2, c + l.3));
            let right = if cash_in {
                pcr == amount
            } else {
                pdr == amount
            };
            if !right {
                problems.push(format!(
                    "party {party} of the card: dr {pdr} cr {pcr}, amount {amount}"
                ));
            }
        }
    }
}

// ----- one row -----

fn finish_card(deps: &Deps<'_>, dir: &TempDir, conversation: &str, card: DraftCard) -> Value {
    let action = card.action;
    let asked: Vec<String> = card
        .questions
        .iter()
        .map(|q| format!("{}:{}", q.key, q.ask))
        .collect();
    let mut c = Card {
        deps,
        conversation: conversation.to_owned(),
        card,
        log: Vec::new(),
        problems: Vec::new(),
    };
    c.finish();
    let done = c.card.questions.is_empty() && c.card.missing.is_empty();
    let mut saved = Value::Null;
    if done && c.card.mode == DraftMode::Edit {
        saved = json!("edit card: the save needs the sign, not pressed here");
    } else if done {
        let before = max_entry(dir);
        match save(deps, &c.card) {
            Ok(()) => {
                saved = json!("saved");
                let lines = new_lines(dir, before);
                check_money(&c.card, &lines, &mut c.problems);
                let after = max_entry(dir);
                match save(deps, &c.card) {
                    Ok(()) => c.problems.push("SAVED TWICE with one draft".to_owned()),
                    Err(_) if max_entry(dir) != after => {
                        c.problems
                            .push("a refused second save wrote an entry".to_owned());
                    }
                    Err(_) => {}
                }
            }
            Err(e) => {
                saved = json!(format!("refused: {}", short(&e)));
                if max_entry(dir) != before {
                    c.problems.push("a refused save wrote an entry".to_owned());
                }
            }
        }
    }
    if unbalanced(dir) != 0 {
        c.problems.push("JOURNAL DOES NOT BALANCE".to_owned());
    }
    let warnings: Vec<String> = c
        .card
        .warnings
        .iter()
        .flatten()
        .map(|w| format!("{:?}", w.code))
        .collect();
    let fields: BTreeMap<&str, &str> = c
        .card
        .fields
        .iter()
        .filter(|f| !f.text.is_empty())
        .map(|f| (f.key.as_str(), f.text.as_str()))
        .collect();
    json!({"action": format!("{action:?}"), "final": format!("{:?}", c.card.action),
           "asked": asked, "done": done, "missing": c.card.missing, "saved": saved,
           "warnings": warnings, "fields": fields, "log": c.log, "problems": c.problems})
}

fn asks_something(card: &DraftCard) -> bool {
    !card.questions.is_empty() || card.question.is_some() || !card.missing.is_empty()
}

fn run_row(master: &fixture::Master, row: &Row, saved: Option<&Value>) -> Vec<Value> {
    let (dir, env, owner): (TempDir, TestEnv, Actor) = fixture::copy(master);
    fixture::apply_setup(&env, &owner, &master.ids, &row.setup);
    assistant::set_config(&env.ctx, &owner, true, DEFAULT_MODEL, true).expect("switch on");
    let client = ReplayClient {
        saved: saved
            .and_then(|r| r["calls"].as_array().cloned())
            .unwrap_or_default(),
        at: AtomicUsize::new(0),
    };
    let runtime = Runtime::new(Arc::new(mandi_assistant::keys::MemoryKeyStore::with_key(
        "offline-run-this-is-not-a-key",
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
    let ask = |text: &str, conversation: Option<&str>| {
        run::ask(
            &deps,
            &AssistantAskInput {
                text: text.to_owned(),
                conversation_id: conversation.map(str::to_owned),
            },
        )
    };
    let reply = match ask(&row.message, None) {
        Ok(first) if !row.then.is_empty() => {
            if row.setup == "saved_first_turn"
                && let Some(card) = &first.draft
                && let Err(e) = save(&deps, card)
            {
                return vec![json!({"error": format!("save of the first turn: {e}")})];
            }
            ask(&row.then, Some(&first.conversation_id))
        }
        other => other,
    };
    let reply = match reply {
        Ok(reply) => reply,
        Err(e) => return vec![json!({"error": format!("ask: {e:?}")})],
    };
    let mut cards: Vec<DraftCard> = reply.draft.iter().cloned().collect();
    if let Some(list) = &reply.list {
        cards = list.rows.iter().map(|r| r.card.clone()).collect();
    }
    let out = cards
        .into_iter()
        .filter(asks_something)
        .map(|card| finish_card(&deps, &dir, &reply.conversation_id, card))
        .collect();
    common::assert_chain_ok(&dir);
    out
}

#[test]
#[ignore = "run by hand with MANDI_FINISH_RUNS (saved eval runs): see the file header"]
fn every_asking_card_of_the_banks_is_finished_and_saved() {
    let saved = saved_runs();
    let only: Vec<String> = std::env::var("MANDI_FINISH_ONLY")
        .map(|v| v.split(',').map(|s| s.trim().to_owned()).collect())
        .unwrap_or_default();
    let rows: Vec<Row> = bank("real-user-bank.tsv")
        .into_iter()
        .chain(bank("break-bank.tsv"))
        .filter(|r| only.is_empty() || only.contains(&r.id))
        .collect();
    let master = fixture::build();
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<Value>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(row) = rows.get(i) else { break };
                    let cards = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        run_row(&master, row, saved.get(&row.id))
                    }))
                    .unwrap_or_else(|_| vec![json!({"error": "panic"})]);
                    if !cards.is_empty() {
                        done.lock().expect("rows").push(json!({
                            "id": row.id, "message": row.message,
                            "expected_end": row.check["end"], "cards": cards}));
                    }
                }
            });
        }
    });
    let mut all = done.into_inner().expect("rows");
    all.sort_by_key(|r| r["id"].as_str().unwrap_or_default().to_owned());

    let mut kinds: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
    let mut failed = Vec::new();
    for row in &all {
        for card in row["cards"].as_array().expect("cards") {
            let kind = card["final"].as_str().unwrap_or("error").to_owned();
            let entry = kinds.entry(kind).or_default();
            entry.0 += 1;
            entry.1 += usize::from(card["done"] == json!(true));
            entry.2 += usize::from(card["saved"] == json!("saved"));
            let bad = card["problems"].as_array().is_some_and(|p| !p.is_empty())
                || card.get("error").is_some()
                || (card["saved"] != json!("saved") && card["saved"] != Value::Null);
            if bad || card["done"] == json!(false) {
                failed.push(format!(
                    "{} [{}] {} final={} saved={} problems={} {}",
                    row["id"].as_str().unwrap_or_default(),
                    row["expected_end"],
                    card["action"],
                    card["final"],
                    card["saved"],
                    card["problems"],
                    card.get("error")
                        .map(ToString::to_string)
                        .unwrap_or_default(),
                ));
            }
            if row["expected_end"] == json!("stop") && card["saved"] == json!("saved") {
                failed.push(format!(
                    "{} expected a stop but saved: {} {} {}",
                    row["id"].as_str().unwrap_or_default(),
                    card["final"],
                    card["fields"],
                    card["log"]
                ));
            }
        }
    }
    if let Ok(path) = std::env::var("MANDI_FINISH_OUT") {
        std::fs::write(path, serde_json::to_string_pretty(&all).expect("json")).expect("report");
    }
    println!("rows with an asking card: {}", all.len());
    println!("kind: cards / finished / saved");
    for (kind, (cards, finished, saved)) in &kinds {
        println!("{kind}: {cards} / {finished} / {saved}");
    }
    println!("to look at ({}):", failed.len());
    for line in &failed {
        println!("  {line}");
    }
}
