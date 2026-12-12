//! The recorded model of the writes the app's own reader leaves to it (plan 114 17.5 and 18): the
//! model fills one frame for each entry; the app picks the entry, finds the names, takes every
//! amount from the message and checks every value. No test calls the network.
#![allow(dead_code)]

use mandi_assistant::ask::AskReply;
use serde_json::{Value, json};

use crate::harness::Harness;

/// One entry as a test names it: the card it means and what the message gave.
pub type Told<'a> = (&'a str, &'a [(&'a str, &'a str)]);

/// The words a model hears for a card: the kind he named, the step of a garden or a trip, and which
/// way the money went.
fn heard(action: &str) -> (&str, &'static str, &'static str) {
    match action {
        "receipt" => ("wasooli", "", "took"),
        "payment" => ("adaigi", "", "gave"),
        "advance" => ("peshgi", "", "gave"),
        "shop_expense" | "personal_expense" | "payable_khata_payment" => ("kharcha", "", "gave"),
        "personal_return" => ("kharcha", "", "took"),
        "money_lent" => ("udhar", "", "gave"),
        "money_lent_return" => ("udhar", "", "took"),
        "khata_out" => ("alag_khata", "", "gave"),
        "khata_in" => ("alag_khata", "", "took"),
        "general" => ("jornal", "", "none"),
        "fruit" => ("phal", "", "none"),
        "capital_in" => ("sarmaya", "", "took"),
        "capital_out" => ("sarmaya", "", "gave"),
        "garden_new" => ("bagh", "new", "none"),
        "garden_installment" => ("bagh", "qist", "gave"),
        "garden_cost" => ("bagh", "cost", "gave"),
        "garden_other_sale" => ("bagh", "sale", "took"),
        "garden_arrival" => ("bagh", "arrival", "none"),
        "garden_close" => ("bagh", "close", "none"),
        "trip_new" => ("safar", "new", "none"),
        "trip_purchase" => ("safar", "purchase", "none"),
        "trip_cost" => ("safar", "cost", "gave"),
        "trip_other_sale" => ("safar", "sale", "took"),
        "trip_write_off" => ("safar", "loss", "none"),
        "money_lent_person" => ("udhar_person", "", "none"),
        "khata" => ("account", "", "none"),
        other => (other, "", "none"),
    }
}

/// The boxes whose value is the one name of the frame.
fn naming(action: &str) -> &'static [&'static str] {
    match action {
        "receipt" | "payment" | "advance" => &["party"],
        "shop_expense" => &["head"],
        "personal_expense" | "personal_return" | "capital_in" | "capital_out" => &["partner"],
        "payable_khata_payment" | "khata_in" | "khata_out" => &["khata"],
        "money_lent" | "money_lent_return" => &["person"],
        "fruit" => &["agent"],
        "general" => &[],
        "trip_new" => &["market"],
        "garden_installment" | "garden_cost" | "garden_other_sale" | "garden_arrival"
        | "garden_close" => &["garden"],
        "trip_purchase" | "trip_cost" | "trip_other_sale" | "trip_write_off" => &["trip"],
        _ => &["name_en", "name_ur"],
    }
}

/// The frame of one entry. A change names its entry, so every new value of it stays a word.
pub fn frame(action: &str, fields: &[(&str, &str)]) -> Value {
    let (kind, step, direction) = heard(action);
    let change = fields.iter().any(|(key, _)| *key == "entry");
    let (mut who, mut amount, mut date, mut entry) = ("", "", "", "");
    let mut role = if action == "khata" { "khata" } else { "" };
    let mut words = Vec::new();
    for (key, value) in fields {
        match *key {
            "entry" => entry = value,
            "date" => date = value,
            "amount" | "opening_amount" | "rent" | "value" if amount.is_empty() => amount = value,
            "kind" if matches!(*value, "buyer" | "seller" | "khata") => role = value,
            key if !change && who.is_empty() && naming(action).contains(&key) => who = value,
            _ => words.push(json!({"key": key, "value": value})),
        }
    }
    json!({"who": who, "amount": amount, "direction": direction, "kind": kind, "step": step,
        "role": role, "date": date, "entry": entry, "words": words})
}

/// The model's `prepare_entry` call.
pub fn prepare(entries: &[Told<'_>]) -> Value {
    let entries: Vec<Value> = entries
        .iter()
        .map(|(action, fields)| frame(action, fields))
        .collect();
    json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function", "function": {
                "name": "prepare_entry",
                "arguments": json!({"entries": entries}).to_string()}}]}}],
        "usage": {"prompt_tokens": 1000, "completion_tokens": 50,
            "prompt_tokens_details": {"cached_tokens": 0},
            "completion_tokens_details": {"reasoning_tokens": 20}},
    })
}

/// Sends `text` with the model's reply for these entries: one model call, and a write is not
/// counted (PRD FR-7.81).
pub fn told_many(
    h: &Harness,
    text: &str,
    conversation: Option<&str>,
    entries: &[Told<'_>],
) -> AskReply {
    let (reply, requests) = h.ask(text, conversation, vec![prepare(entries)]);
    assert_eq!(requests.len(), 1, "{text:?} goes to the model");
    assert_eq!(reply.count_today, 0, "a write is not counted: {text}");
    reply
}

/// [`told_many`] for one entry.
pub fn told(
    h: &Harness,
    text: &str,
    conversation: Option<&str>,
    action: &str,
    fields: &[(&str, &str)],
) -> AskReply {
    told_many(h, text, conversation, &[(action, fields)])
}
