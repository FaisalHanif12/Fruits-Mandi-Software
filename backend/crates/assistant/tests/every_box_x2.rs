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
use mandi_assistant::draft::{
    AssistantDraftAnswerInput, AssistantDraftStartInput, DraftAction, DraftCard, engine,
};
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
        self.say_counted(message, rows).0
    }

    /// The same, with the number of calls the model got.
    fn say_counted(&self, message: &str, rows: &[Value]) -> (AskReply, usize) {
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
        let reply = run::ask(
            &deps,
            &AssistantAskInput {
                text: message.to_owned(),
                conversation_id: None,
            },
        )
        .unwrap_or_else(|e| panic!("{message}: {e:?}"));
        (reply, client.requests().len())
    }

    /// He types one box of the open card. An answer is no model call.
    fn answer(&self, reply: &AskReply, key: &str, text: &str) -> AskReply {
        let card = reply.draft.as_ref().expect("the reply holds a card");
        let client = RecordedClient::new(Vec::new());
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
        let answered = engine::answer(
            &deps,
            &AssistantDraftAnswerInput {
                conversation_id: reply.conversation_id.clone(),
                draft_id: card.draft_id.clone(),
                key: key.to_owned(),
                text: Some(text.to_owned()),
                choice: None,
            },
        )
        .expect("the answer is read");
        assert!(client.requests().is_empty(), "an answer is no model call");
        answered
    }
}

impl Books {
    /// The entry that waited behind the shown card comes on screen (the panel does this when the
    /// card before it is saved).
    fn next_card(&self, reply: &AskReply, action: DraftAction) -> AskReply {
        let client = RecordedClient::new(Vec::new());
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
        engine::start(
            &deps,
            &AssistantDraftStartInput {
                action,
                conversation_id: Some(reply.conversation_id.clone()),
            },
        )
        .expect("the waiting entry opens")
    }
}

/// The lines of the notes "a number you said is in no box" on the card of a reply.
fn note_lines(reply: &AskReply) -> Vec<String> {
    reply
        .draft
        .iter()
        .flat_map(|card| card.warnings.iter().flatten())
        .filter(|w| w.code == mandi_services::core::error::ErrorCode::ErrAssistantNumberLeftOut)
        .filter_map(|w| match w.values.get("line") {
            Some(mandi_services::core::error::ErrorValue::Text(line)) => Some(line.clone()),
            _ => None,
        })
        .collect()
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

/// The model leaves the labour 600 out (it gives only the freight). The app asks it: the card comes
/// after ONE model call with the labour box in `missing`, the 600 in no box and in no note. It is
/// never guessed into a box.
#[test]
fn a_labour_left_out_next_to_an_asked_freight_is_asked() {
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
    let (reply, calls) = b.say_counted(MESSAGE, &[buy]);
    let card = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&reply)));
    assert_eq!(calls, 1, "{}", shown(&reply));
    assert!(
        card.missing.iter().any(|k| k == "l1_labour"),
        "the labour is asked: {}",
        shown(&reply)
    );
    assert!(
        card.fields.iter().all(|f| f.text != "600"),
        "the 600 is in no box, never guessed: {}",
        shown(&reply)
    );
    assert!(
        card.warnings.iter().flatten().all(|w| {
            w.code != mandi_services::core::error::ErrorCode::ErrAssistantNumberLeftOut
        }),
        "the ask is the question, no note: {}",
        shown(&reply)
    );
}

/// A number no box can ask is told to the model once; when it loses it again the card comes with
/// the number on a note (plan 114 point 25).
#[test]
fn a_number_no_box_can_ask_is_told_once_and_then_noted() {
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
    let message = "safar pe 30 peti saib 900 rate kharide, kiraya 50 fi peti aur 2000 bhi";
    let (reply, calls) = b.say_counted(message, &[buy]);
    let kept = reply
        .draft
        .as_ref()
        .is_some_and(|card| card.fields.iter().any(|f| f.text == "2000"));
    let noted = reply.draft.as_ref().is_some_and(|card| {
        card.warnings.iter().flatten().any(|w| {
            w.code == mandi_services::core::error::ErrorCode::ErrAssistantNumberLeftOut
                && matches!(
                    w.values.get("line"),
                    Some(mandi_services::core::error::ErrorValue::Text(line)) if line.contains("2000")
                )
        })
    });
    // The model was told once and lost the 2000 again: two calls, and the 2000 is on the note.
    assert_eq!(calls, 2, "{}", shown(&reply));
    assert!(
        noted && !kept,
        "the 2000 must be on the note of the card: {}",
        shown(&reply)
    );
}

/// Two labours for one asked box: BOTH are told and noted, none is excused for good. He types one in
/// the box, and the note of the other stays: a number is never lost after his answer (money
/// recheck, risk 1). The same for two freights and one asked freight box.
#[test]
fn two_numbers_for_one_asked_box_stay_on_the_note_until_each_is_in_a_box() {
    let buy = row(
        &[("kind", "safar"), ("step", "purchase")],
        &[("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")],
    );
    let message =
        "safar pe 30 peti saib 900 rate kharide, utarwai ki mazdoori 600, charhwai ki mazdoori 400";
    let b = Books::new("open_trip_goods");
    let (reply, calls) = b.say_counted(message, std::slice::from_ref(&buy));
    assert_eq!(calls, 2, "{}", shown(&reply));
    let lines = note_lines(&reply);
    assert!(
        lines.iter().any(|l| l.contains("600")) && lines.iter().any(|l| l.contains("400")),
        "both labours are on the note: {lines:?} {}",
        shown(&reply)
    );
    // He types 400: the 600 is still on the note.
    let answered = b.answer(&reply, "l1_labour", "400");
    let lines = note_lines(&answered);
    assert!(
        lines.iter().any(|l| l.contains("600")),
        "the 600 stays: {lines:?} {}",
        shown(&answered)
    );
    assert!(
        !lines.iter().any(|l| l.contains("400")),
        "the 400 is in the box: {lines:?}"
    );
    // The same for a small labour that stands first (it is no number to skip): "80" and "600".
    let message =
        "safar pe 30 peti saib 900 rate kharide, utarwai mazdoori 80, charhwai mazdoori 600";
    let b = Books::new("open_trip_goods");
    let (reply, _) = b.say_counted(message, std::slice::from_ref(&buy));
    let answered = b.answer(&reply, "l1_labour", "600");
    let lines = note_lines(&answered);
    assert!(
        lines.iter().any(|l| l.contains("80")),
        "the 80 stays: {lines:?} {}",
        shown(&answered)
    );
}

/// A freight per pack ("kiraya 50 fi peti") that the purchase asks is no number lost, also when an
/// entry waits behind the purchase (a trip cost "mazdoori 600"). No model call is spent on it and no
/// note is made for it (money recheck, risk 6).
#[test]
fn an_asked_freight_is_no_loss_when_an_entry_waits_behind() {
    let b = Books::new("open_trip_goods");
    let buy = row(
        &[("kind", "safar"), ("step", "purchase")],
        &[("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")],
    );
    let cost = row(
        &[("amount", "q.n4"), ("kind", "safar"), ("step", "cost")],
        &[("reason", "mazdoori")],
    );
    let message = "safar pe 30 peti saib 900 rate kharide, kiraya 50 fi peti, mazdoori 600";
    let (reply, calls) = b.say_counted(message, &[buy, cost]);
    let card = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&reply)));
    assert!(
        card.missing.iter().any(|k| k.ends_with("freight")),
        "the freight is asked: {}",
        shown(&reply)
    );
    assert_eq!(calls, 1, "{}", shown(&reply));
    assert!(
        note_lines(&reply).is_empty(),
        "no note: {:?} {}",
        note_lines(&reply),
        shown(&reply)
    );
}

/// The labour is said first and is its own entry (a trip cost on screen); the purchase waits behind
/// it. The purchase does not ask the labour box for the same number: it would be paid twice (money
/// recheck, risk 3).
#[test]
fn a_purchase_that_waits_does_not_ask_the_labour_of_the_cost_before_it() {
    let b = Books::new("open_trip_goods");
    let cost = row(
        &[("amount", "q.n1"), ("kind", "safar"), ("step", "cost")],
        &[("reason", "mazdoori")],
    );
    let buy = row(
        &[("kind", "safar"), ("step", "purchase")],
        &[("item", "saib"), ("qty", "q.n2"), ("rate", "q.n3")],
    );
    let message = "safar ki mazdoori 600 di, aur 30 peti saib 900 rate kharide";
    let (reply, calls) = b.say_counted(message, &[cost, buy]);
    let first = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&reply)));
    assert_eq!(first.action, DraftAction::TripCost, "{}", shown(&reply));
    assert_eq!(calls, 1, "{}", shown(&reply));
    let next = b.next_card(&reply, DraftAction::TripPurchase);
    let purchase = next
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&next)));
    assert_eq!(purchase.action, DraftAction::TripPurchase);
    assert_eq!(text(purchase, "l1_qty"), "30", "{}", shown(&next));
    assert_eq!(text(purchase, "l1_rate"), "900", "{}", shown(&next));
    assert!(
        purchase.missing.iter().all(|k| !k.ends_with("labour")),
        "the labour is the cost's: {}",
        shown(&next)
    );
}

/// A small labour with a word of men after it ("mazdoori 80 mazdoor ko di") is the labour itself:
/// it is in a box, asked, or on the note (money recheck 2, loss 1).
#[test]
fn a_small_labour_followed_by_a_word_of_men_is_still_checked() {
    let b = Books::new("open_trip_goods");
    let buy = row(
        &[("kind", "safar"), ("step", "purchase")],
        &[("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")],
    );
    let message = "safar pe 30 peti saib 900 rate kharide, mazdoori 80 mazdoor ko di";
    let (reply, calls) = b.say_counted(message, &[buy]);
    assert_eq!(calls, 2, "{}", shown(&reply));
    assert!(
        note_lines(&reply).iter().any(|l| l.contains("80")),
        "the 80 is on the note: {}",
        shown(&reply)
    );
}

/// One labour number and two purchases that wait for it: no card asks it for the other. It is told
/// and noted, as no card is known to own it (money recheck 2, risk 4).
#[test]
fn one_labour_is_not_asked_on_two_cards() {
    let b = Books::new("open_trip_goods");
    let buy = |qty: &str, rate: &str| {
        row(
            &[("kind", "safar"), ("step", "purchase")],
            &[("item", "saib"), ("qty", qty), ("rate", rate)],
        )
    };
    let message = "lahore safar pe 30 peti saib 900 rate kharide, mazdoori 600, aur multan safar pe 20 peti saib 800 rate kharide";
    let (reply, _) = b.say_counted(message, &[buy("q.n1", "q.n2"), buy("q.n4", "q.n5")]);
    let first = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&reply)));
    let next = b.next_card(&reply, DraftAction::TripPurchase);
    let second = next
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&next)));
    let asking = [first, second]
        .iter()
        .filter(|card| card.missing.iter().any(|k| k.ends_with("labour")))
        .count();
    assert!(
        asking <= 1,
        "the 600 is asked on one card at most: {} / {}",
        shown(&reply),
        shown(&next)
    );
    // With no ask at all the 600 is on the note of the card on screen.
    assert!(
        asking == 1 || note_lines(&reply).iter().any(|l| l.contains("600")),
        "{}",
        shown(&reply)
    );
}

/// The same for the freight: one freight number he said is asked on ONE card at most. Two
/// purchases that each ask it could be typed twice and paid twice.
#[test]
fn one_freight_is_not_asked_on_two_cards() {
    let b = Books::new("open_trip_goods");
    let buy = |qty: &str, rate: &str| {
        row(
            &[("kind", "safar"), ("step", "purchase")],
            &[("item", "saib"), ("qty", qty), ("rate", rate)],
        )
    };
    let message = "lahore safar pe 30 peti saib 900 rate kharide, kiraya 1500, aur multan safar pe 20 peti saib 800 rate kharide";
    let (reply, _) = b.say_counted(message, &[buy("q.n1", "q.n2"), buy("q.n4", "q.n5")]);
    let first = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&reply)));
    let next = b.next_card(&reply, DraftAction::TripPurchase);
    let second = next
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&next)));
    let asking = [first, second]
        .iter()
        .filter(|card| card.missing.iter().any(|k| k.ends_with("freight")))
        .count();
    assert!(
        asking <= 1,
        "the 1500 is asked on one card at most: {} / {}",
        shown(&reply),
        shown(&next)
    );
    // The card holds the 1500 or asks it once; with no ask at all it is on the note.
    let held = [first, second]
        .iter()
        .any(|card| card.fields.iter().any(|f| f.text == "1500"));
    assert!(
        asking == 1 || held || note_lines(&reply).iter().any(|l| l.contains("1500")),
        "{}",
        shown(&reply)
    );
}

/// The double-ask rule counts only labour numbers of 100 or more (the ones that are asked): a
/// count before the word ("2 din ki mazdoori 1200") is no second labour (recheck 3, R1).
#[test]
fn a_count_before_the_labour_word_does_not_hide_a_double_ask() {
    let b = Books::new("open_trip_goods");
    let buy = |qty: &str, rate: &str| {
        row(
            &[("kind", "safar"), ("step", "purchase")],
            &[("item", "saib"), ("qty", qty), ("rate", rate)],
        )
    };
    let message = "lahore safar pe 30 peti saib 900 rate kharide, 2 din ki mazdoori 1200, aur multan safar pe 20 peti saib 800 rate kharide";
    let (reply, _) = b.say_counted(message, &[buy("q.n1", "q.n2"), buy("q.n5", "q.n6")]);
    let first = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&reply)));
    let next = b.next_card(&reply, DraftAction::TripPurchase);
    let second = next
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&next)));
    let asking = [first, second]
        .iter()
        .filter(|card| card.missing.iter().any(|k| k.ends_with("labour")))
        .count();
    assert!(
        asking <= 1,
        "the 1200 is asked on one card at most: {} / {}",
        shown(&reply),
        shown(&next)
    );
    assert!(
        asking == 1 || note_lines(&reply).iter().any(|l| l.contains("1200")),
        "{}",
        shown(&reply)
    );
}

/// A labour a card holds is not asked again, and another labour that no box holds is asked on one
/// card only (recheck 3, R2): "aam ... mazdoori 600, saib ... mazdoori 400, kele ...".
#[test]
fn a_labour_held_by_one_card_does_not_let_two_others_ask_the_second() {
    let b = Books::new("open_trip_goods");
    let first_buy = row(
        &[("kind", "safar"), ("step", "purchase")],
        &[
            ("item", "saib"),
            ("qty", "q.n1"),
            ("rate", "q.n2"),
            ("mazdoori", "q.n3"),
        ],
    );
    let buy = |qty: &str, rate: &str| {
        row(
            &[("kind", "safar"), ("step", "purchase")],
            &[("item", "saib"), ("qty", qty), ("rate", rate)],
        )
    };
    let message = "aam 30 peti 900 rate mazdoori 600, saib 20 peti 800 rate mazdoori 400, kele 10 peti 500 rate";
    let (reply, _) = b.say_counted(
        message,
        &[first_buy, buy("q.n4", "q.n5"), buy("q.n7", "q.n8")],
    );
    let first = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&reply)));
    let second_reply = b.next_card(&reply, DraftAction::TripPurchase);
    let third_reply = b.next_card(&second_reply, DraftAction::TripPurchase);
    let second = second_reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&second_reply)));
    let third = third_reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&third_reply)));
    let asking = [first, second, third]
        .iter()
        .filter(|card| card.missing.iter().any(|k| k.ends_with("labour")))
        .count();
    assert!(
        asking <= 1,
        "the 400 is asked on one card at most: {} / {} / {}",
        shown(&reply),
        shown(&second_reply),
        shown(&third_reply)
    );
}

/// One purchase card of two lines and ONE freight and ONE labour number he said, with a model that
/// puts the same number in the boxes of both lines. No two boxes ask the same number: he could type
/// it twice and pay it twice (lead's order, "one card asking two lines for one number").
#[test]
fn one_number_is_not_asked_in_the_boxes_of_two_lines() {
    let message = "safar pe 30 peti saib 900 rate aur 20 peti saib 800 rate kharide, kiraya 1500, mazdoori 600";
    let two_lines = |extra: &[(&str, &str)]| {
        let mut words = vec![
            ("item", "saib"),
            ("qty", "q.n1"),
            ("rate", "q.n2"),
            ("l2_item", "saib"),
            ("l2_qty", "q.n3"),
            ("l2_rate", "q.n4"),
        ];
        words.extend_from_slice(extra);
        row(&[("kind", "safar"), ("step", "purchase")], &words)
    };
    let shapes: Vec<(&str, Vec<(&str, &str)>)> = vec![
        ("nothing", vec![]),
        (
            "both lines freight and labour",
            vec![
                ("l1_freight", "q.n5"),
                ("l2_freight", "q.n5"),
                ("l1_labour", "q.n6"),
                ("l2_labour", "q.n6"),
            ],
        ),
        (
            "freight in line 2 only, labour in line 1 and 2",
            vec![
                ("l2_freight", "q.n5"),
                ("l1_labour", "q.n6"),
                ("l2_labour", "q.n6"),
            ],
        ),
    ];
    let mut report = Vec::new();
    for (name, extra) in shapes {
        let b = Books::new("open_trip_goods");
        let (reply, calls) = b.say_counted(message, &[two_lines(&extra)]);
        let Some(card) = reply.draft.as_ref() else {
            report.push(format!("{name}: no card: {}", shown(&reply)));
            continue;
        };
        let asked = |word: &str| {
            card.missing
                .iter()
                .filter(|k| k.as_str() == word || k.ends_with(&format!("_{word}")))
                .count()
        };
        // How many boxes hold the number, how many ask for it.
        let holds = |digits: &str| card.fields.iter().filter(|f| f.text == digits).count();
        let places = |digits: &str, word: &str| asked(word) + holds(digits);
        if places("1500", "freight") > 1 || places("600", "labour") > 1 {
            report.push(format!(
                "{name}: calls {calls}, 1500 in {} places, 600 in {} places: {}",
                places("1500", "freight"),
                places("600", "labour"),
                shown(&reply)
            ));
        }
    }
    assert!(report.is_empty(), "{report:#?}");
}

/// A small labour (under 100) beside its word and a model that gave none: the app never lets it go
/// silently. It is told once and then on the note (money review, R4). When the model gives it, the
/// labour box holds it and nothing is asked.
#[test]
fn a_small_labour_is_in_a_box_or_on_the_note() {
    let b = Books::new("open_trip_goods");
    let message = "safar pe 30 peti saib 900 rate kharide, mazdoori 80";
    let words = [("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")];
    let buy = row(&[("kind", "safar"), ("step", "purchase")], &words);
    let (reply, calls) = b.say_counted(message, &[buy]);
    let card = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&reply)));
    let noted = card.warnings.iter().flatten().any(|w| {
        w.code == mandi_services::core::error::ErrorCode::ErrAssistantNumberLeftOut
            && matches!(
                w.values.get("line"),
                Some(mandi_services::core::error::ErrorValue::Text(line)) if line.contains("80")
            )
    });
    assert_eq!(calls, 2, "{}", shown(&reply));
    assert!(noted, "the 80 is on the note: {}", shown(&reply));
    // The model gives the labour: it is in its box, one call, no note.
    let words = [
        ("item", "saib"),
        ("qty", "q.n1"),
        ("rate", "q.n2"),
        ("mazdoori", "q.n3"),
    ];
    let buy = row(&[("kind", "safar"), ("step", "purchase")], &words);
    let (reply, calls) = Books::new("open_trip_goods").say_counted(message, &[buy]);
    let card = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&reply)));
    assert_eq!(calls, 1, "{}", shown(&reply));
    assert_eq!(text(card, "l1_labour"), "80", "{}", shown(&reply));
}

/// Two labour amounts and a model that gave neither: one labour box is asked, and it takes ONE of
/// them. The other is told once and then on the note, never excused by the same question (money
/// review, R1).
#[test]
fn two_labours_with_one_box_asked_never_lose_the_second() {
    let b = Books::new("open_trip_goods");
    let buy = row(
        &[("kind", "safar"), ("step", "purchase")],
        &[("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")],
    );
    let message =
        "safar pe 30 peti saib 900 rate kharide, utarwai ki mazdoori 600, charhwai ki mazdoori 400";
    let (reply, calls) = b.say_counted(message, &[buy]);
    let card = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{}", shown(&reply)));
    assert!(
        card.missing.iter().any(|k| k == "l1_labour"),
        "{}",
        shown(&reply)
    );
    assert!(
        card.fields
            .iter()
            .all(|f| f.text != "600" && f.text != "400"),
        "never guessed into a box: {}",
        shown(&reply)
    );
    let noted = card.warnings.iter().flatten().any(|w| {
        w.code == mandi_services::core::error::ErrorCode::ErrAssistantNumberLeftOut
            && matches!(
                w.values.get("line"),
                Some(mandi_services::core::error::ErrorValue::Text(line)) if line.contains("400")
            )
    });
    assert_eq!(calls, 2, "{}", shown(&reply));
    assert!(noted, "the second labour is on the note: {}", shown(&reply));
}
