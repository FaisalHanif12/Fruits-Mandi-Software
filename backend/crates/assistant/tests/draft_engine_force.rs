//! Plan 114 Section 18.5 (PRD FR-7.94): a message the app reads as a write, in any tense, reaches
//! the model with `tool_choice` forced to `prepare_entry`, and a text reply to it is tried once
//! more, forced. A question is never forced.

#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/worked.rs"]
mod worked;
#[allow(dead_code)]
#[path = "../../services/tests/bikri_preview/support.rs"]
mod world;

use harness::Harness;
use mandi_assistant::ask::AskOutcome;
use serde_json::{Value, json};

fn books() -> Harness {
    let h = Harness::day();
    h.runtime.set_local(true);
    h
}

fn frame(who: &str, amount: &str) -> Value {
    json!({"who": who, "amount": amount, "direction": "none", "kind": "",
        "step": "", "role": "", "date": "", "entry": "", "words": []})
}

fn prepare(frames: &[Value]) -> Value {
    json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function", "function": {
                "name": "prepare_entry",
                "arguments": json!({"entries": frames}).to_string()}}]}}],
        "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
    })
}

/// A reply in text: the model answers a write with words.
fn text_reply() -> Value {
    json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "stop", "message": {"role": "assistant", "content": json!({
            "kind": "change_request", "text": "", "show": [], "next": [], "choose": null,
            "entry": {"screen": "wasooli", "party": null}, "nearest": null
        }).to_string()}}],
        "usage": {"prompt_tokens": 5000, "completion_tokens": 40},
    })
}

fn forced() -> Value {
    json!({"type": "function", "function": {"name": "prepare_entry"}})
}

#[test]
fn a_write_in_any_tense_forces_the_first_call() {
    let mut missed = Vec::new();
    for text in [
        "ehsan ko kal 5000 diye thay",
        "faisal ko kal peshgi 5000 di thi",
        "haroon se parson wasooli 5000 hui thi",
        "bagh ki qist 20 hazar kal di thi",
        "mani se 15 دسمبر والی تاریخ پر 5000 وصولی",
        "akram 5000 wasooli",
        "naya safar lahore mandi",
        "naya bagh banao shah pur bagh theka 5 lakh",
        "bagh ki qist deni hai",
        "haroon sahab se 6000 ugrahi",
        "saeed 5000",
        "ehsan bhai ko 5 hazar de diye",
        "usman ke 5000",
        "bijli ka bill 3000",
        "safar ka kharcha",
        "ans ki wasooli 9000 kar do",
    ] {
        let h = books();
        let (_, requests) = h.ask(text, None, vec![prepare(&[frame("akram", "q.n1")])]);
        // A message the app reads itself makes no model call: nothing to force.
        if requests
            .first()
            .is_some_and(|r| r["tool_choice"] != forced())
        {
            missed.push(text);
        }
    }
    assert!(missed.is_empty(), "not forced: {missed:#?}");
}

#[test]
fn a_question_is_never_forced() {
    for text in [
        "haroon ka baqaya kitna hai",
        "aaj kitni wasooli hui",
        "kal kis ne diye thay",
    ] {
        let h = books();
        let (_, requests) = h.ask(text, None, vec![text_reply()]);
        for request in &requests {
            assert_eq!(request["tool_choice"], "auto", "{text}");
        }
    }
}

#[test]
fn a_write_answered_in_text_is_tried_once_more_forced() {
    let h = books();
    let (reply, requests) = h.ask(
        "haroon sahab se 6000 ugrahi",
        None,
        vec![text_reply(), prepare(&[frame("akram", "q.n1")])],
    );
    assert_eq!(requests.len(), 2, "{reply:#?}");
    assert_eq!(requests[0]["tool_choice"], forced());
    assert_eq!(requests[1]["tool_choice"], forced());
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");

    // Text twice: the question ends there, no third call.
    let h = books();
    let (_, requests) = h.ask(
        "haroon sahab se 6000 ugrahi",
        None,
        vec![
            text_reply(),
            text_reply(),
            prepare(&[frame("akram", "q.n1")]),
        ],
    );
    assert_eq!(requests.len(), 2);
}
