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
        "ehsan bhai ko 5 hazar de diye",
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

/// Plan 114 root round: only a clear write forces the first call. A message with no record and no
/// word of a kind, or a command with no amount ("ans ka khata band kar do"), is the model's to
/// answer in words.
#[test]
fn an_unclear_message_is_not_forced() {
    for text in [
        "asdkj qwe 123",
        "partner share 60 40 kar do",
        "ans ka khata band kar do",
    ] {
        let h = books();
        let (_, requests) = h.ask(text, None, vec![text_reply()]);
        assert_eq!(requests[0]["tool_choice"], "auto", "{text}");
    }
}

/// A frame with nothing in it is never a card that waits for a type, a party and an amount: it is
/// refused, so the model answers in words (X10, X13, X16), or the app reads a record and the one
/// amount of his words (W48).
#[test]
fn a_frame_with_nothing_in_it_is_refused_or_read_from_his_words() {
    let blank = frame("", "");
    let h = books();
    h.runtime.set_local(false);
    let (reply, requests) = h.ask(
        "asdkj qwe 123",
        None,
        vec![prepare(std::slice::from_ref(&blank)), text_reply()],
    );
    assert_eq!(requests.len(), 2, "{reply:#?}");
    assert!(reply.draft.is_none() && reply.list.is_none(), "{reply:#?}");

    // A frame with nothing beside a real one is dropped: one receipt, no list of two (X05).
    let h = books();
    h.runtime.set_local(false);
    let mut receipt = frame("akram", "q.n1");
    receipt["kind"] = json!("wasooli");
    receipt["direction"] = json!("took");
    let (reply, _) = h.ask(
        "akram ka bakaya batao aur 5000 wasooli likh do",
        None,
        vec![prepare(&[receipt, blank])],
    );
    assert!(reply.list.is_none(), "{reply:#?}");
    let card = reply.draft.as_ref().expect("the receipt");
    assert!(
        card.fields
            .iter()
            .any(|f| f.key == "amount" && f.text == "5000"),
        "{card:#?}"
    );
}
