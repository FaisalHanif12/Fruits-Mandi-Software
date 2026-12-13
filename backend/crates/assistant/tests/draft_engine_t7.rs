//! Plan 113 T7 (PRD FR-7.94, FR-7.96, Code Standards Q2, Q12, M14): a write the app's own reader
//! does not catch goes to the model, which asks for a card with `prepare_entry`. The model's
//! replies are recorded; no test calls the network.
//!
//! The books are the worked day after Events 1 to 5, today 10-10-2026: وصولی 1 is 10,000 from اکرم.
#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/told.rs"]
mod told;
#[path = "support/worked.rs"]
mod worked;
#[allow(dead_code)]
#[path = "../../services/tests/bikri_preview/support.rs"]
mod world;

use harness::Harness;
use mandi_assistant::ask::{AskOutcome, AskReply};
use mandi_assistant::client::RecordedClient;
use mandi_assistant::draft::engine;
use mandi_assistant::draft::{
    AssistantDraftAnswerInput, DraftAction, DraftCard, DraftMode, FieldSource,
};
use mandi_assistant::step::AssistantStep;
use mandi_services::assistant;
use mandi_services::core::error::{ErrorCode, ErrorValue};
use mandi_services::core::expenses::ShopExpenseInput;
use mandi_services::core::lent::LentPersonCreateInput;
use mandi_services::core::origin::Origin;
use mandi_services::core::vouchers::{DayReopenInput, VoucherCancelInput};
use mandi_services::{ServiceError, lent, origin, vouchers as voucher_saves};
use serde_json::{Value, json};
use told::told;

/// The books opened again from 2025, so that a past day read from the words gets its card: a
/// closed day gets none (plan 114 17.6).
fn open_books(h: &Harness) {
    mandi_services::day::reopen(
        &h.world.env.ctx,
        &h.world.owner,
        &DayReopenInput {
            date: "01-01-2025".to_owned(),
            reason: "test".to_owned(),
            sign: "adnan".to_owned(),
        },
    )
    .unwrap();
}

/// The reason of a day after today: no card (plan 114 17.6).
fn future_day(reply: &AskReply) {
    assert!(reply.draft.is_none(), "{reply:#?}");
    let code = reply.edit_refusal.as_ref().map(|r| r.error.code);
    assert_eq!(code, Some(ErrorCode::ErrDateInFuture), "{reply:#?}");
}

/// The app's own reader is on, as in the app: it reads first, and the model gets what it misses.
fn ready() -> Harness {
    let h = Harness::day();
    open_books(&h);
    h.runtime.set_local(true);
    h
}

fn usage() -> Value {
    json!({"prompt_tokens": 5000, "completion_tokens": 60,
        "prompt_tokens_details": {"cached_tokens": 0},
        "completion_tokens_details": {"reasoning_tokens": 20}})
}

fn call(name: &str, args: &Value) -> Value {
    json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function",
                "function": {"name": name, "arguments": args.to_string()}}]}}],
        "usage": usage(),
    })
}

fn change_request(screen: &str) -> Value {
    json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "stop", "message": {"role": "assistant", "content": json!({
            "kind": "change_request", "text": "", "show": [], "next": [], "choose": null,
            "entry": {"screen": screen, "party": null}, "nearest": null
        }).to_string()}}],
        "usage": usage(),
    })
}

fn entry(action: &str, fields: &[(&str, &str)]) -> Value {
    told::frame(action, fields)
}

fn prepare_many(entries: &[Value]) -> Value {
    call("prepare_entry", &json!({ "entries": entries }))
}

fn prepare(action: &str, fields: &[(&str, &str)]) -> Value {
    prepare_many(&[entry(action, fields)])
}

fn card_of(reply: &AskReply) -> &DraftCard {
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
    reply.draft.as_ref().expect("a card")
}

fn boxed<'a>(card: &'a DraftCard, key: &str) -> (&'a str, FieldSource) {
    let field = card
        .fields
        .iter()
        .find(|f| f.key == key)
        .unwrap_or_else(|| panic!("no box {key} in {card:#?}"));
    (field.text.as_str(), field.source)
}

fn vouchers(h: &Harness) -> i64 {
    common::raw(&h.world.dir)
        .query_row("SELECT COUNT(*) FROM vouchers", [], |r| r.get(0))
        .unwrap()
}

/// Plan 114 D8: a card with several boxes open carries a question for each, in the order of
/// `missing`. A later one may be answered first: it is filled and the earlier ones stay.
#[test]
fn every_open_box_has_its_question_and_they_are_answered_in_any_order() {
    let h = ready();
    let reply = say(&h, "wasooli add krdo");
    let card = card_of(&reply);
    let keys = |card: &DraftCard| -> Vec<String> {
        card.questions.iter().map(|q| q.key.clone()).collect()
    };
    assert_eq!(card.missing, ["party", "amount"], "{card:#?}");
    assert_eq!(keys(card), card.missing);
    assert_eq!(card.questions.first(), card.question.as_ref());
    let asks: Vec<&str> = card.questions.iter().map(|q| q.ask.as_str()).collect();
    assert_eq!(asks, ["assistant-ask-party", "assistant-ask-amount"]);

    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let answered = engine::answer(
        &h.deps(&client, &emit),
        &AssistantDraftAnswerInput {
            conversation_id: reply.conversation_id.clone(),
            draft_id: card.draft_id.clone(),
            key: "amount".to_owned(),
            text: Some("5000".to_owned()),
            choice: None,
        },
    )
    .unwrap();
    let card = card_of(&answered);
    assert_eq!(boxed(card, "amount").0, "5000");
    assert_eq!(card.missing, ["party"], "the earlier question stays");
    assert_eq!(keys(card), ["party"]);
}

/// Plan 114 E6 and E7: "edit" on an entry that can no longer be changed (cancelled after the
/// question) keeps the asking card, with the reason: it is never dead, and nothing is saved.
#[test]
fn an_edit_that_is_refused_keeps_the_card_asking_with_the_reason() {
    let h = ready();
    let reply = say(&h, "bijli ka kharcha 1200 kar do");
    let asking = card_of(&reply).draft_id.clone();
    let w = &h.world;
    let (id, version): (i64, i64) = common::raw(&w.dir)
        .query_row(
            "SELECT id, version FROM vouchers WHERE type = 'shop_expense' AND amount_paisa = 300000",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    voucher_saves::cancel(
        &w.env.ctx,
        &w.owner,
        &VoucherCancelInput {
            id,
            version,
            reason: "غلط".to_owned(),
            confirm_cash_below_zero: true,
        },
    )
    .unwrap();
    let refused = press(&h, &reply, "mode", "edit");
    let card = card_of(&refused);
    assert_eq!(card.draft_id, asking, "the same card");
    assert_eq!(card.missing, ["mode"], "it still asks");
    assert!(refused.edit_refusal.is_some(), "{refused:#?}");
    let chosen = press(&h, &refused, "mode", "new");
    assert!(card_of(&chosen).missing.is_empty(), "{chosen:#?}");
}

/// The save of the card's own screen, as F10 on a شاپ خرچہ card sends it.
fn save_expense_of(h: &Harness, card: &DraftCard) -> Result<(), ErrorCode> {
    let w = &h.world;
    let code = |e: ServiceError| match e {
        ServiceError::Rejected(items) => items[0].code,
        other => panic!("{other:?}"),
    };
    let head = boxed(card, "head")
        .0
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>();
    let _scope = origin::enter(
        &w.env.ctx,
        Some(Origin::Assistant {
            draft_id: card.draft_id.clone(),
            reason: None,
            sign: None,
            code: None,
        }),
    )
    .map_err(code)?;
    voucher_saves::save_shop_expense(
        &w.env.ctx,
        &w.owner,
        &ShopExpenseInput {
            date: "10-10-2026".to_owned(),
            expense_head_id: head.parse().ok(),
            amount: boxed(card, "amount").0.to_owned(),
            paid_to: None,
            narration: None,
            confirm_cash_below_zero: false,
        },
    )
    .map(|_| ())
    .map_err(code)
}

/// The tools the question log kept for the newest question.
fn logged_tools(h: &Harness) -> String {
    let (rows, _, _) = assistant::list_questions(&h.world.env.ctx, 0, 100).unwrap();
    rows.into_iter()
        .max_by_key(|r| r.id)
        .unwrap()
        .tool_calls_json
}

/// Plan 114 S19: a read question and a write in one message give both, the figure that was read
/// and the line. A write alone shows no figure beside its card, even when the books were read.
#[test]
fn a_question_and_an_entry_in_one_message_give_the_answer_and_the_line() {
    let turns = || {
        vec![
            call("find", &json!({"text": "akram", "role": "any_party"})),
            call("party_card", &json!({"party": "r1.matches.0"})),
            prepare("receipt", &[("party", "akram"), ("amount", "q.n1")]),
        ]
    };
    let h = ready();
    let before = vouchers(&h);
    let (reply, requests) = h.ask(
        "akram ka bakaya batao aur 5000 wasooli likh do",
        None,
        turns(),
    );
    assert_eq!(requests.len(), 3, "the model found, read and prepared");
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt);
    assert_eq!(boxed(card, "amount").0, "5000");
    let answer = reply.answer.as_ref().expect("the figure beside the line");
    assert!(!answer.sources.is_empty(), "{answer:#?}");
    assert!(
        !answer.parts.is_empty() || !answer.tables.is_empty(),
        "{answer:#?}"
    );
    assert_eq!(vouchers(&h), before, "a card saves nothing");

    // A write alone, in words only the model reads: the same reads, and no figure beside the card.
    let h = ready();
    let (reply, requests) = h.ask("akram ne 5000 diye the wo likh lo", None, turns());
    assert_eq!(requests.len(), 3, "the model found, read and prepared");
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
    assert!(reply.answer.is_none(), "{reply:#?}");
}

/// Plan 114 S18: an amount beside words the app cannot place ("das" may be ten) is never answered
/// "not found" by the app itself. The model reads the message.
#[test]
fn an_amount_beside_an_unclear_name_goes_to_the_model_not_to_not_found() {
    let h = ready();
    let (reply, requests) = h.ask(
        "10 hazar das bagh ko adaigi",
        None,
        vec![prepare(
            "payment",
            &[("party", "das bagh"), ("amount", "q.n1")],
        )],
    );
    assert_eq!(requests.len(), 1, "the model was asked: {reply:#?}");
    assert_ne!(reply.outcome, AskOutcome::NotFound, "{reply:#?}");
}

/// Answers one box of a card by a typed text or a button, and gives the card that comes back.
fn answer_box(
    h: &Harness,
    conversation_id: &str,
    draft_id: &str,
    key: &str,
    text: Option<&str>,
    choice: Option<&str>,
) -> DraftCard {
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let reply = engine::answer(
        &h.deps(&client, &emit),
        &AssistantDraftAnswerInput {
            conversation_id: conversation_id.to_owned(),
            draft_id: draft_id.to_owned(),
            key: key.to_owned(),
            text: text.map(str::to_owned),
            choice: choice.map(str::to_owned),
        },
    )
    .unwrap();
    card_of(&reply).clone()
}

/// Plan 114 W4, W6, W7 (Umar's test): "khata add krdo" offers the three types, asks the name
/// once, and after بنام asks how much with that side. No question is a general one.
#[test]
fn a_new_account_asks_each_thing_once_and_by_name() {
    let h = ready();
    let asks = |card: &DraftCard| -> Vec<(String, String)> {
        card.questions
            .iter()
            .map(|q| (q.key.clone(), q.ask.clone()))
            .collect()
    };
    // Nothing said about an opening balance: it is not asked (plan 114 18.4).
    let (plain, _) = h.ask("khata add krdo", None, vec![]);
    assert_eq!(
        asks(&plain.draft.expect("a new account card")),
        [
            ("kind", "assistant-ask-account-type"),
            ("name_ur", "assistant-ask-name"),
        ]
        .map(|(k, a)| (k.to_owned(), a.to_owned()))
    );
    let (first, _) = h.ask("khata add krdo opening", None, vec![]);
    let conv = first.conversation_id.clone();
    let card = first.draft.expect("a new account card");
    assert_eq!(
        asks(&card),
        [
            ("kind", "assistant-ask-account-type"),
            ("name_ur", "assistant-ask-name"),
            ("opening_side", "assistant-ask-opening-side"),
        ]
        .map(|(k, a)| (k.to_owned(), a.to_owned()))
    );
    let values = |card: &DraftCard, key: &str| -> Vec<String> {
        card.questions
            .iter()
            .find(|q| q.key == key)
            .expect("asked")
            .choices
            .iter()
            .map(|c| c.value.clone())
            .collect()
    };
    assert_eq!(values(&card, "kind"), ["seller", "buyer", "khata"]);
    assert_eq!(values(&card, "opening_side"), ["none", "dr", "cr"]);
    let answer = |key: &str, text: Option<&str>, choice: Option<&str>| {
        answer_box(&h, &conv, &card.draft_id, key, text, choice)
    };
    answer("kind", None, Some("buyer"));
    answer("name_ur", Some("Boon"), None);
    let card = answer("opening_side", None, Some("dr"));
    assert_eq!(
        asks(&card),
        [(
            "opening_amount".to_owned(),
            "assistant-ask-opening-dr".to_owned()
        )]
    );
    let ready = answer_box(
        &h,
        &conv,
        &card.draft_id,
        "opening_amount",
        Some("20k"),
        None,
    );
    assert!(ready.missing.is_empty(), "{ready:#?}");
}

/// Plan 114 W7: an opening amount that was given is filled, and the one question left is its side,
/// with no "no opening balance" button. The side is never guessed.
#[test]
fn a_new_account_with_an_amount_asks_only_its_side() {
    let h = ready();
    let (reply, _) = h.ask(
        "Boon naam ka naya gahak khata banao 20000",
        None,
        vec![prepare(
            "account",
            &[
                ("kind", "buyer"),
                ("name_en", "Boon"),
                ("opening_amount", "q.n1"),
            ],
        )],
    );
    let card = reply.draft.as_ref().expect("a new account card");
    assert_eq!(boxed(card, "kind").0, "buyer", "{card:#?}");
    assert_eq!(boxed(card, "name_en").0, "Boon", "{card:#?}");
    assert_eq!(boxed(card, "opening_amount").0, "20000", "{card:#?}");
    assert_eq!(boxed(card, "opening_side").0, "", "{card:#?}");
    let questions: Vec<(&str, &str)> = card
        .questions
        .iter()
        .map(|q| (q.key.as_str(), q.ask.as_str()))
        .collect();
    assert_eq!(questions, [("opening_side", "assistant-ask-opening-side")]);
    let values: Vec<&str> = card.questions[0]
        .choices
        .iter()
        .map(|c| c.value.as_str())
        .collect();
    assert_eq!(values, ["dr", "cr"]);
    // "koi nahi" would throw the 20,000 away: it is no answer, and nothing changes.
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let refused = engine::answer(
        &h.deps(&client, &emit),
        &AssistantDraftAnswerInput {
            conversation_id: reply.conversation_id.clone(),
            draft_id: card.draft_id.clone(),
            key: "opening_side".to_owned(),
            text: Some("koi nahi".to_owned()),
            choice: None,
        },
    );
    assert!(
        matches!(refused, Err(ServiceError::Rejected(_))),
        "{refused:?}"
    );
    let card_after = answer_box(
        &h,
        &reply.conversation_id,
        &card.draft_id,
        "opening_side",
        None,
        Some("dr"),
    );
    assert_eq!(boxed(&card_after, "opening_amount").0, "20000");
    assert!(card_after.missing.is_empty(), "{:?}", card_after.missing);
}

#[test]
fn a_write_the_app_reader_misses_gets_a_card() {
    let h = ready();
    let before = vouchers(&h);
    // The app's reader does not know this wording, so it leaves it to the model.
    let (reply, requests) = h.ask(
        "akram ne kal 5000 diye the wo likh lo",
        None,
        vec![prepare(
            "receipt",
            &[("party", "akram"), ("amount", "q.n1")],
        )],
    );
    assert_eq!(requests.len(), 1, "one call: the card ends the question");
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt);
    assert_eq!(card.mode, DraftMode::New);
    assert_eq!(boxed(card, "amount"), ("5000", FieldSource::Question));
    assert!(boxed(card, "party").0.starts_with('a'), "{card:#?}");
    assert_eq!(boxed(card, "date"), ("2026-10-09", FieldSource::Question));
    assert!(card.missing.is_empty(), "{card:#?}");
    // A write is not one of the day's 40 questions (plan 114 17.5).
    assert_eq!(reply.count_today, 0);
    assert_eq!(vouchers(&h), before, "a card saves nothing");
    let row = logged_tools(&h);
    assert!(row.contains("prepare_entry"), "{row}");
}

#[test]
fn a_value_the_model_made_up_never_reaches_a_box() {
    for amount in ["7000", "5000", "q.n9", "pura"] {
        let h = ready();
        let (reply, requests) = h.ask(
            "akram ne kal 5000 diye the wo likh lo",
            None,
            vec![prepare(
                "receipt",
                &[
                    ("party", "arshad"),
                    ("amount", amount),
                    ("narration", "cheque mila"),
                ],
            )],
        );
        assert_eq!(requests.len(), 1, "the model was asked");
        let card = card_of(&reply);
        // "5000" is the message's own number, so it is taken even without its q.n name.
        let taken = if amount == "5000" { "5000" } else { "" };
        assert_eq!(boxed(card, "amount").0, taken, "{amount}: {card:#?}");
        assert_eq!(boxed(card, "party").0, "", "a name he did not type");
        assert_eq!(boxed(card, "narration").0, "", "words he did not type");
        assert_eq!(
            card.missing.iter().any(|k| k == "amount"),
            taken.is_empty(),
            "{card:#?}"
        );
    }
}

#[test]
fn a_date_a_phone_or_a_code_is_never_an_amount() {
    for question in [
        "05-10-2026 ko akram ne paise diye the",
        "kal akram 0300-1234567 ne paise diye",
    ] {
        let h = ready();
        let (reply, requests) = h.ask(
            question,
            None,
            vec![prepare(
                "receipt",
                &[("party", "akram"), ("amount", "q.n1")],
            )],
        );
        assert_eq!(requests.len(), 1, "{question}: the model was asked");
        let card = card_of(&reply);
        assert_eq!(boxed(card, "amount").0, "", "{question}: {card:#?}");
    }
}

#[test]
fn a_day_the_app_cannot_read_is_left_for_the_owner() {
    let h = ready();
    let (reply, requests) = h.ask(
        // No word of the past: "parson" may be two days back or ahead, so the day is his (a "hui thi"
        // makes it the day before yesterday, RU-W39).
        "parson akram se 5000 wasooli, likh lo",
        None,
        vec![prepare(
            "receipt",
            &[("party", "akram"), ("amount", "q.n1")],
        )],
    );
    assert_eq!(requests.len(), 1, "the model was asked");
    assert_eq!(boxed(card_of(&reply), "date"), ("", FieldSource::Card));
}

#[test]
fn a_box_the_entry_lacks_is_left_out_and_the_card_asks() {
    let h = ready();
    let (reply, requests) = h.ask(
        "akram ne kal 5000 diye the wo likh lo",
        None,
        vec![prepare("receipt", &[("customer", "akram")])],
    );
    assert_eq!(requests.len(), 1, "a key the app does not know is no error");
    assert_eq!(boxed(card_of(&reply), "amount").0, "");
    assert!(
        card_of(&reply).missing.iter().any(|k| k == "amount"),
        "{reply:#?}"
    );
}

#[test]
fn a_cancel_is_refused_in_its_fixed_words() {
    let h = ready();
    let before = vouchers(&h);
    let (reply, _) = h.ask(
        "akram ki wasooli mita do",
        None,
        vec![change_request("wasooli")],
    );
    assert_eq!(reply.outcome, AskOutcome::ChangeRefused, "{reply:#?}");
    let refusal = reply.edit_refusal.as_ref().expect("the fixed words");
    assert_eq!(refusal.error.code, ErrorCode::ErrAssistantCannotCancel);
    assert!(reply.draft.is_none());
    assert_eq!(vouchers(&h), before);
}

#[test]
fn a_bikri_is_refused_in_its_fixed_words() {
    let h = ready();
    let (reply, _) = h.ask(
        "akram ke naam 5000 ki bikri charha do",
        None,
        vec![change_request("bikri")],
    );
    assert_eq!(reply.outcome, AskOutcome::ChangeRefused, "{reply:#?}");
    let refusal = reply.edit_refusal.as_ref().expect("the fixed words");
    assert_eq!(refusal.error.code, ErrorCode::ErrAssistantNoBikri);
    assert!(reply.draft.is_none());
}

#[test]
fn an_edit_through_find_entry_opens_the_saved_entry() {
    let h = Harness::day();
    let search = json!({"type": "receipt", "number": null, "party_ref": null, "date": null,
        "amount_ref": "q.n1"});
    let (reply, requests) = h.ask(
        "10000 wali wasooli asal mein 9000 ki thi",
        None,
        vec![
            call("find_entry", &search),
            prepare("receipt", &[("entry", "r1"), ("amount", "q.n2")]),
        ],
    );
    assert_eq!(requests.len(), 2);
    let card = card_of(&reply);
    assert_eq!(card.mode, DraftMode::Edit);
    assert_eq!(card.action, DraftAction::Receipt);
    let amount = card.fields.iter().find(|f| f.key == "amount").unwrap();
    assert_eq!(amount.text, "9000");
    assert_eq!(amount.old.as_deref(), Some("10000"));
}

#[test]
fn an_edit_needs_a_search_of_this_question() {
    let h = Harness::day();
    let (reply, requests) = h.ask(
        "10000 wali wasooli asal mein 9000 ki thi",
        None,
        vec![
            prepare("receipt", &[("entry", "r1"), ("amount", "q.n2")]),
            change_request("wasooli"),
        ],
    );
    assert_eq!(requests.len(), 2);
    assert!(reply.draft.is_none(), "{reply:#?}");
}

// The model path alone (the app's own reader off), for what must hold whatever the reader does.

#[test]
fn a_typed_date_and_a_percent_are_read_from_the_owners_words() {
    let h = Harness::day();
    open_books(&h);
    let (reply, _) = h.ask(
        "05-10-2026 ko akram se 5000 aaye",
        None,
        vec![prepare(
            "receipt",
            &[
                ("party", "akram"),
                ("amount", "q.n4"),
                ("date", "2026-12-31"),
            ],
        )],
    );
    let card = card_of(&reply);
    assert_eq!(boxed(card, "date"), ("2026-10-05", FieldSource::Question));
    assert_eq!(boxed(card, "amount").0, "5000", "{card:#?}");

    let h = Harness::day();
    let (reply, _) = h.ask(
        "kharidaron ka commission 6% rakhna hai",
        None,
        vec![prepare(
            "commission_rule",
            &[
                ("side", "buyer"),
                ("charge", "commission"),
                ("method", "per_unit"),
                ("value", "q.n1"),
            ],
        )],
    );
    let card = card_of(&reply);
    assert_eq!(boxed(card, "value").0, "6", "{card:#?}");
    assert_eq!(boxed(card, "method").0, "percent", "6% is never 6 rupees");
}

#[test]
fn a_name_that_is_not_in_the_books_is_said_not_drafted() {
    let h = Harness::day();
    let (reply, _) = h.ask(
        "zulfiqar ne 5000 pakraye",
        None,
        vec![prepare(
            "receipt",
            &[("party", "zulfiqar"), ("amount", "q.n1")],
        )],
    );
    // Plan 114 S9, U4: the line is kept with its amount; the party box asks "not found" with the
    // close names; no new account is offered and nothing is made.
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
    assert!(reply.entry_route.is_none());
    let card = card_of(&reply);
    assert_eq!(boxed(card, "party").0, "", "{card:#?}");
    assert_eq!(boxed(card, "amount").0, "5000", "{card:#?}");
    let question = card.question.as_ref().expect("a question");
    assert_eq!(question.key, "party");
    assert_eq!(question.ask, "assistant-ask-not-found");
    assert_eq!(question.typed.as_deref(), Some("zulfiqar"));
}

#[test]
fn a_record_of_the_index_is_changed_by_its_name() {
    let h = Harness::day();
    let (reply, _) = h.ask(
        "rahim ke khate mein phone 0301-7654321 likhna hai",
        None,
        vec![prepare(
            "account",
            &[("entry", "rahim"), ("phone1", "0301-7654321")],
        )],
    );
    let card = card_of(&reply);
    assert_eq!(card.mode, DraftMode::Edit);
    assert_eq!(boxed(card, "phone1").0, "0301-7654321", "{card:#?}");
}

#[test]
fn nothing_of_a_drafted_question_is_sent_to_the_model_again_or_logged() {
    let h = Harness::day();
    let (first, _) = h.ask(
        "naya khareedar nadeem, phone 0300-1234567",
        None,
        vec![prepare(
            "account",
            &[
                ("kind", "buyer"),
                ("name_en", "nadeem"),
                ("phone1", "0300-1234567"),
            ],
        )],
    );
    assert_eq!(boxed(card_of(&first), "phone1").0, "0300-1234567");
    // The log names the boxes, never what was in them.
    let log = logged_tools(&h);
    assert!(
        log.contains("prepare_entry") && log.contains("phone1"),
        "{log}"
    );
    assert!(!log.contains("1234567"), "{log}");
    let (_, requests) = h.ask(
        "aur aaj ka commission?",
        Some(&first.conversation_id),
        vec![change_request("wasooli")],
    );
    let sent = requests[0].to_string();
    assert!(!sent.contains("1234567"), "{sent}");
}

#[test]
fn what_named_an_entry_is_never_its_new_value() {
    for (search, named) in [
        (
            json!({"type": "receipt", "number": "q.n1", "party_ref": null, "date": null,
                "amount_ref": null}),
            "q.n1",
        ),
        (
            json!({"type": "receipt", "number": null, "party_ref": null, "date": null,
                "amount_ref": "q.n2"}),
            "q.n2",
        ),
    ] {
        let h = Harness::day();
        let (reply, _) = h.ask(
            "wasooli 1 mein 10000 ghalat likha gaya",
            None,
            vec![
                call("find_entry", &search),
                prepare("receipt", &[("entry", "r1"), ("amount", named)]),
            ],
        );
        let card = card_of(&reply);
        let amount = card.fields.iter().find(|f| f.key == "amount").unwrap();
        assert_eq!(amount.text, "10000", "unchanged: {card:#?}");
    }
}

#[test]
fn the_model_ticks_no_box_and_total_is_not_taken_for_yesterday() {
    let h = Harness::day();
    let (reply, _) = h.ask(
        "رحیم کو کل 5000 پیشگی دی",
        None,
        vec![prepare(
            "advance",
            &[
                ("party", "رحیم"),
                ("amount", "q.n1"),
                ("take_off_balance", "true"),
            ],
        )],
    );
    let card = card_of(&reply);
    assert_eq!(boxed(card, "amount").0, "5000");
    assert_ne!(boxed(card, "take_off_balance").0, "true", "{card:#?}");
    assert_eq!(boxed(card, "date"), ("", FieldSource::Card), "{card:#?}");
}

// The findings of the money review.

/// Asks the model path with one recorded call and returns the card.
fn prepared(question: &str, action: &str, fields: &[(&str, &str)]) -> DraftCard {
    let h = Harness::day();
    open_books(&h);
    let (reply, _) = h.ask(question, None, vec![prepare(action, fields)]);
    card_of(&reply).clone()
}

fn unchanged(card: &DraftCard, key: &str) -> bool {
    card.fields
        .iter()
        .find(|f| f.key == key)
        .is_none_or(|f| f.old.as_deref().is_none_or(|old| old == f.text))
}

#[test]
fn an_edit_takes_no_choice_or_tick_of_the_models() {
    let card = prepared(
        "rahim ke khate mein phone 0301-7654321 likhna hai",
        "account",
        &[
            ("entry", "rahim"),
            ("phone1", "0301-7654321"),
            ("opening_side", "cr"),
            ("credit_allowed", "false"),
        ],
    );
    assert!(unchanged(&card, "opening_side"), "{card:#?}");
    assert!(unchanged(&card, "credit_allowed"), "{card:#?}");
}

#[test]
fn a_choice_that_moves_money_is_only_the_owners_word() {
    let card = prepared(
        "akram aur arshad ka 5000 ka general bana do",
        "general",
        &[("l1_side", "cr"), ("l2_side", "dr")],
    );
    assert_eq!(boxed(&card, "l1_side").0, "", "{card:#?}");
    assert_eq!(boxed(&card, "l2_side").0, "", "{card:#?}");

    let card = prepared(
        "kharidaron ka commission 6 rupay fi peti rakhna hai",
        "commission_rule",
        &[("side", "buyer"), ("method", "percent"), ("value", "q.n1")],
    );
    assert_ne!(boxed(&card, "method").0, "percent", "{card:#?}");
}

#[test]
fn a_number_beside_a_name_is_not_the_amount() {
    let card = prepared(
        "akram 2 peti wale paise de gaya 5000",
        "receipt",
        &[("party", "akram 2")],
    );
    assert_eq!(boxed(&card, "amount").0, "", "{card:#?}");
}

#[test]
fn a_range_or_a_total_is_never_read_as_a_day() {
    for (question, amount) in [
        ("akram se 2-3 din pehle 5000 aaye the", "q.n1"),
        ("اکرم کا کل بقایا 5000 وصول ہوا", "q.n1"),
        ("اکرم نے کل حساب کے 5000 دیے", "q.n1"),
        ("akram se 3 din pehle 5000 aaye", "q.n1"),
        // The days of the range are numbers of the message: the amount is the last one.
        ("akram se 1 se 15 October tak 5000 aaye", "q.n3"),
        ("akram se 15 October se 5000 aaye", "q.n2"),
    ] {
        let card = prepared(question, "receipt", &[("amount", amount)]);
        assert_eq!(boxed(&card, "date"), ("", FieldSource::Card), "{question}");
    }
    let card = prepared("کل اکرم سے 5000 آئے", "receipt", &[("amount", "q.n1")]);
    assert_eq!(boxed(&card, "date"), ("2026-10-09", FieldSource::Question));
}

/// A day said with a month name is read: "5 October", "october 5", "5 oct 2025", "5 اکتوبر".
#[test]
fn a_day_in_words_is_read() {
    // The day's number is a number of the question, but never the amount: the amount is the other.
    for (question, date, amount) in [
        ("5 October ko akram se 5000 aaye", "2026-10-05", "q.n2"),
        ("akram se 5000 aaye october 5 ko", "2026-10-05", "q.n1"),
        ("5 oct 2025 ko akram se 5000 aaye", "2025-10-05", "q.n3"),
        ("5 اکتوبر کو اکرم سے 5000 آئے", "2026-10-05", "q.n2"),
    ] {
        let card = prepared(question, "receipt", &[("amount", amount)]);
        assert_eq!(
            boxed(&card, "date"),
            (date, FieldSource::Question),
            "{question}"
        );
        assert_eq!(boxed(&card, "amount").0, "5000", "{question}");
    }
    // A day still to come is read, and stops the card.
    let h = Harness::day();
    let (reply, _) = h.ask(
        "اکرم سے 5000 آئے 15 دسمبر کو",
        None,
        vec![prepare("receipt", &[("amount", "q.n1")])],
    );
    future_day(&reply);
    // No day of the calendar: the box is left for the Owner.
    let card = prepared(
        "31 november ko akram se 5000 aaye",
        "receipt",
        &[("amount", "q.n2")],
    );
    assert_eq!(boxed(&card, "date"), ("", FieldSource::Card));
    // The day is never the amount.
    let card = prepared(
        "5 October ko akram se 5000 aaye",
        "receipt",
        &[("amount", "q.n1")],
    );
    assert_eq!(boxed(&card, "amount").0, "");
}

/// The app's own reader reads the same days, so no model is needed for them (WS23).
#[test]
fn the_app_reader_reads_a_day_in_words() {
    for (question, date) in [
        ("3 اکتوبر کو اکرم سے 1000 وصولی", "2026-10-03"),
        ("kal akram se 5000 wasooli", "2026-10-09"),
        ("5-10-2026 ko akram se 5000 wasooli", "2026-10-05"),
    ] {
        let h = ready();
        let (reply, requests) = h.ask(question, None, Vec::new());
        assert!(requests.is_empty(), "the model was called for {question:?}");
        let card = card_of(&reply);
        assert_eq!(card.action, DraftAction::Receipt, "{question}");
        assert_eq!(
            boxed(card, "date"),
            (date, FieldSource::Question),
            "{question}"
        );
        assert_eq!(
            boxed(card, "amount").0,
            if question.contains("1000") {
                "1000"
            } else {
                "5000"
            },
            "{question}"
        );
        assert!(boxed(card, "party").0.starts_with('a'), "{question}");
    }
    // A day the app cannot read goes to the model; the box is not guessed.
    for question in [
        "15 december ko akram se 5000 wasooli",
        "akram se 5000 wasooli 15 dec ko",
    ] {
        let h = ready();
        let (reply, requests) = h.ask(question, None, Vec::new());
        assert!(requests.is_empty(), "the model was called for {question:?}");
        future_day(&reply);
    }
    let h = ready();
    let (_, requests) = h.ask("parson akram se 5000 wasooli", None, Vec::new());
    assert_eq!(requests.len(), 1, "the model reads a day the app cannot");
}

#[test]
fn a_day_said_in_the_message_before_is_not_replaced_by_today() {
    let h = Harness::day();
    let (first, _) = h.ask(
        "kal akram ne kuch paise diye the",
        None,
        vec![change_request("wasooli")],
    );
    let (reply, _) = h.ask(
        "5000",
        Some(&first.conversation_id),
        vec![prepare(
            "receipt",
            &[("party", "akram"), ("amount", "q.n1")],
        )],
    );
    assert_eq!(boxed(card_of(&reply), "date"), ("", FieldSource::Card));
}

fn search(kind: Value, number: Value, amount: Value) -> Value {
    call(
        "find_entry",
        &json!({"type": kind, "number": number, "party_ref": null, "date": null,
            "amount_ref": amount}),
    )
}

/// Plan 114 18.3: a change keeps the found entry's own kind, whatever the model calls it.
#[test]
fn a_change_keeps_the_kind_of_the_entry_found() {
    let h = Harness::day();
    let (reply, requests) = h.ask(
        "10000 wali raqam asal mein 9000 thi",
        None,
        vec![
            search(Value::Null, Value::Null, json!("q.n1")),
            prepare("payment", &[("entry", "r1"), ("amount", "q.n2")]),
        ],
    );
    assert_eq!(requests.len(), 2);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt, "{card:#?}");
    assert_eq!(boxed(card, "amount").0, "9000", "{card:#?}");
}

#[test]
fn a_search_that_names_nothing_of_his_asks_which_one() {
    let h = Harness::day();
    let (reply, _) = h.ask(
        "ek wasooli 9000 ki karni hai",
        None,
        vec![
            search(json!("receipt"), Value::Null, Value::Null),
            prepare("receipt", &[("entry", "r1"), ("amount", "q.n1")]),
        ],
    );
    let card = card_of(&reply);
    assert!(card.question.is_some(), "he is asked: {card:#?}");
    assert_eq!(card.entity_id, None, "{card:#?}");
}

#[test]
fn an_entry_number_given_as_a_number_is_not_the_new_amount() {
    let h = Harness::day();
    let (reply, _) = h.ask(
        "wasooli 1 mein 10000 ghalat likha gaya",
        None,
        vec![
            search(json!("receipt"), json!(1), Value::Null),
            prepare("receipt", &[("entry", "r1"), ("amount", "q.n1")]),
        ],
    );
    let card = card_of(&reply);
    let amount = card.fields.iter().find(|f| f.key == "amount").unwrap();
    assert_eq!(amount.text, "10000", "unchanged: {card:#?}");
}

#[test]
fn a_box_of_a_weight_or_a_code_takes_no_date_and_no_amount() {
    let card = prepared(
        "02-10 ko ghar ke liye 10 peti aam 120 rate",
        "fruit",
        &[("weight", "02-10")],
    );
    assert_eq!(boxed(&card, "weight").0, "", "{card:#?}");
    let card = prepared(
        "naya khareedar nadeem, 5000 lene hain",
        "account",
        &[("name_en", "nadeem"), ("code", "5000")],
    );
    assert_ne!(boxed(&card, "code").0, "5000", "{card:#?}");
}

#[test]
fn a_cancel_asked_through_the_card_call_is_refused_too() {
    let h = Harness::day();
    let before = vouchers(&h);
    let (reply, _) = h.ask(
        "wasooli 1 mita do",
        None,
        vec![
            search(json!("receipt"), json!("q.n1"), Value::Null),
            prepare("receipt", &[("entry", "r1")]),
        ],
    );
    assert_eq!(reply.outcome, AskOutcome::ChangeRefused, "{reply:#?}");
    assert_eq!(
        reply.edit_refusal.as_ref().map(|r| r.error.code),
        Some(ErrorCode::ErrAssistantCannotCancel)
    );
    assert!(reply.draft.is_none());
    assert_eq!(vouchers(&h), before);
}

#[test]
fn money_the_words_send_out_is_not_entered_as_received() {
    let h = Harness::day();
    let (reply, requests) = h.ask(
        "akram ko 5000 diye",
        None,
        vec![
            prepare("receipt", &[("party", "akram"), ("amount", "q.n1")]),
            prepare("payment", &[("party", "akram"), ("amount", "q.n1")]),
        ],
    );
    // His words say it went out, and the app's reading wins over the model's "receipt": no second
    // call is needed. He did not say ادائیگی, so the books decide: money given to a buyer is a
    // پیشگی.
    assert_eq!(requests.len(), 1);
    assert_eq!(card_of(&reply).action, DraftAction::Advance);
}

#[test]
fn a_message_handed_to_the_model_leaves_the_open_card_open() {
    let h = ready();
    let (first, requests) = h.ask("akram se 5000 wasooli likh do", None, Vec::new());
    assert!(requests.is_empty());
    let open = card_of(&first).draft_id.clone();
    let (_, requests) = h.ask(
        "rahim bhai ko 20000 peshgi pakra di hai",
        Some(&first.conversation_id),
        vec![change_request("peshgi")],
    );
    // A write the model answers in text is asked once more, with the tool forced (plan 114 18.5).
    assert_eq!(requests.len(), 2, "the model was asked twice");
    let live = h.runtime.card_of_conversation(&first.conversation_id);
    assert_eq!(live.map(|c| c.draft_id), Some(open));
}

#[test]
fn plain_money_words_are_not_turned_against_themselves() {
    let mut wrong = Vec::new();
    for (question, action, expected) in [
        (
            "rahim ne dukan se 20000 peshgi liye",
            "advance",
            DraftAction::Advance,
        ),
        // No name and no word of ادائیگی: the books cannot pick, so the type is asked.
        ("ہم نے 5000 دیے", "payment", DraftAction::Entry),
        ("rahim ko 5000 mile", "payment", DraftAction::Entry),
        ("akram payment 5000", "receipt", DraftAction::Receipt),
        (
            "rahim ko 5000 diye the wo wapas aa gaye",
            "receipt",
            DraftAction::Receipt,
        ),
    ] {
        let card = prepared(question, action, &[("amount", "q.n1")]);
        if card.action != expected {
            wrong.push((question, card.action));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

// One card on screen (plan 113 Section 6), and several entries of one message (FR-7.101).

fn outcome_of(h: &Harness, draft_id: &str) -> String {
    common::raw(&h.world.dir)
        .query_row(
            "SELECT outcome FROM assistant_drafts WHERE draft_id = ?1",
            [draft_id],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn a_new_request_closes_nothing_until_the_owner_chooses() {
    let h = ready();
    let (first, _) = h.ask("akram se 5000 wasooli likh do", None, Vec::new());
    let conversation = first.conversation_id.clone();
    let open = card_of(&first).draft_id.clone();
    // The second card waits behind the panel's question: the first can still be saved.
    let (second, _) = h.ask(
        "akram se 3000 wasooli likh do",
        Some(&conversation),
        Vec::new(),
    );
    let waiting = card_of(&second).draft_id.clone();
    assert_ne!(open, waiting);
    assert_eq!(outcome_of(&h, &open), "open");
    assert_eq!(outcome_of(&h, &waiting), "open");
    let shown = h.runtime.card_of_conversation(&conversation).unwrap();
    assert_eq!(shown.draft_id, open, "the chat talks to the card on screen");
    // A third takes the place of the one that waited, never of the first.
    let (third, _) = h.ask(
        "akram se 2000 wasooli likh do",
        Some(&conversation),
        Vec::new(),
    );
    assert_eq!(outcome_of(&h, &open), "open");
    assert_eq!(outcome_of(&h, &waiting), "left");
    assert_eq!(outcome_of(&h, &card_of(&third).draft_id), "open");
}

#[test]
fn several_entries_are_one_call_and_a_change_goes_alone() {
    let h = Harness::day();
    let rows = [
        entry("receipt", &[("party", "akram"), ("amount", "q.n1")]),
        entry("receipt", &[("party", "arshad"), ("amount", "q.n2")]),
    ];
    let (reply, requests) = h.ask(
        "akram 5000 aur arshad 3000, dono ki wasooli",
        None,
        vec![prepare_many(&rows)],
    );
    assert_eq!(requests.len(), 1);
    // One list card with a row for each entry (PRD FR-7.101).
    let list = reply.list.as_ref().expect("a list");
    assert_eq!(list.rows.len(), 2);
    assert_eq!(boxed(&list.rows[0].card, "amount").0, "5000");
    assert_eq!(boxed(&list.rows[1].card, "amount").0, "3000");

    let h = Harness::day();
    let change = [
        entry("receipt", &[("entry", "r1"), ("amount", "q.n1")]),
        entry("receipt", &[("party", "akram"), ("amount", "q.n1")]),
    ];
    let too_many: Vec<Value> = (0..51).map(|_| entry("receipt", &[])).collect();
    let (reply, requests) = h.ask(
        "5000 wali dono theek karo",
        None,
        vec![
            prepare_many(&change),
            prepare_many(&too_many),
            change_request("wasooli"),
        ],
    );
    assert_eq!(requests.len(), 3);
    assert!(requests[1].to_string().contains("goes alone"));
    assert!(requests[2].to_string().contains("1 to 50 entries"));
    assert!(reply.draft.is_none());
}

#[test]
fn the_second_money_check_cases() {
    for question in [
        "akram se 2-3 baar mein 5000 aaye",
        "akram se 1/2 peti ke 500 aaye",
        "5-6 log aaye the, akram se 5000 aaye",
    ] {
        let card = prepared(question, "receipt", &[("amount", "q.n1")]);
        assert_eq!(boxed(&card, "date"), ("", FieldSource::Card), "{question}");
    }
    let card = prepared("05-10 ko akram se 5000 aaye", "receipt", &[]);
    assert_eq!(boxed(&card, "date"), ("2026-10-05", FieldSource::Question));
    for (question, action) in [
        ("akram ko maal diya tha, uske 5000 aaye", "receipt"),
        ("karim se maal mila tha usay 5000 bhej do", "payment"),
        ("akram ko 5000 ki raseed di", "receipt"),
        (
            "ali ne ghar ke liye 5000 liye, agle mahine wapas karega",
            "personal_expense",
        ),
    ] {
        let fields: &[(&str, &str)] = if action == "payment" {
            &[("party", "karim")]
        } else {
            &[]
        };
        let card = prepared(question, action, fields);
        assert_eq!(card.action.word(), action, "{question}");
    }
    // "usko 5000 lena hai" is what we owe him: the side is asked, never بنام.
    let card = prepared(
        "naya bechne wala zahid, usko 5000 lena hai",
        "account",
        &[("name_en", "zahid")],
    );
    assert_ne!(boxed(&card, "opening_side").0, "dr", "{card:#?}");
    let card = prepared(
        "naya khareedar zahid, us se 5000 lena hai",
        "account",
        &[("name_en", "zahid")],
    );
    assert_eq!(boxed(&card, "opening_side").0, "dr", "{card:#?}");
}

// ---- plan 113 batch: edits said as "kar do", the list types, W15, the sides of a جنرل ---------------

/// The new text of a box beside the saved one.
fn pair<'a>(card: &'a DraftCard, key: &str) -> (&'a str, &'a str) {
    let field = card
        .fields
        .iter()
        .find(|f| f.key == key)
        .unwrap_or_else(|| panic!("no box {key}: {card:#?}"));
    (field.text.as_str(), field.old.as_deref().unwrap_or("-"))
}

fn say(h: &Harness, question: &str) -> AskReply {
    let (reply, requests) = h.ask(question, None, Vec::new());
    assert!(requests.is_empty(), "the model was called for {question:?}");
    reply
}

/// WE03: "bijli ke kharche ko 3500 kar do" changes the saved expense, never opens a new one.
#[test]
fn a_kharcha_set_with_ko_is_an_edit_of_the_saved_one() {
    let h = ready();
    let before = vouchers(&h);
    let reply = say(&h, "bijli ke kharche ko 3500 kar do");
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::ShopExpense, DraftMode::Edit)
    );
    assert_eq!(pair(card, "amount"), ("3500", "3000"));
    assert!(
        card.edit.as_ref().is_some_and(|e| e.entry.is_some()),
        "{card:#?}"
    );
    assert_eq!(vouchers(&h), before, "nothing is saved before the press");
}

/// WE04: the same for a partner's personal expense.
#[test]
fn a_zaati_kharcha_set_with_ko_is_an_edit_of_the_saved_one() {
    let h = ready();
    let reply = say(&h, "partner A ke zaati kharche ko 2500 kar do");
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::PersonalExpense, DraftMode::Edit)
    );
    assert_eq!(boxed(card, "amount").0, "2500");
    assert!(
        card.edit.as_ref().is_some_and(|e| e.entry.is_some()),
        "{card:#?}"
    );
}

/// A new expense is still a new one: an amount with no "kar do" makes no edit.
#[test]
fn a_new_kharcha_is_not_taken_for_an_edit() {
    for question in ["bijli ka kharcha 1200", "chai ka kharcha 1200 kar do"] {
        let h = ready();
        // "chai" is no head of the books, so the model reads that one (plan 114 17.5).
        let reply = if question.starts_with("chai") {
            told(&h, question, None, "shop_expense", &[("amount", "q.n1")])
        } else {
            say(&h, question)
        };
        let card = card_of(&reply);
        assert_eq!(card.mode, DraftMode::New, "{question}");
        assert_eq!(boxed(card, "amount").0, "1200", "{question}");
    }
}

/// The Owner presses a button of the card's question.
fn press(h: &Harness, reply: &AskReply, key: &str, choice: &str) -> AskReply {
    let card = card_of(reply);
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    engine::answer(
        &h.deps(&client, &emit),
        &AssistantDraftAnswerInput {
            conversation_id: reply.conversation_id.clone(),
            draft_id: card.draft_id.clone(),
            key: key.to_owned(),
            text: None,
            choice: Some(choice.to_owned()),
        },
    )
    .unwrap()
}

/// Plan 114 E6: "bijli ka kharcha 1200 kar do" is two-way, a new expense or the saved one set to
/// 1200. With a saved bijli expense today (3000) the card asks which, with two buttons: it is a
/// new line with the amount kept, it is not ready, and nothing is saved. "new" makes the new line,
/// "edit" opens the edit card of the saved one (old and new side by side), never a second expense
/// that would post the money twice. With none saved ("chai") it is a new line and no question.
#[test]
fn a_kharcha_said_with_ka_and_kar_do_asks_new_or_edit_when_one_is_saved() {
    let h = ready();
    let before = vouchers(&h);
    let reply = say(&h, "bijli ka kharcha 1200 kar do");
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::ShopExpense, DraftMode::New),
        "{card:#?}"
    );
    assert_eq!(boxed(card, "amount").0, "1200");
    assert_eq!(card.missing, ["mode"], "not ready while it asks");
    let question = card.question.as_ref().expect("the question");
    assert_eq!(question.key, "mode");
    assert_eq!(question.ask, "assistant-ask-new-or-edit");
    let values: Vec<&str> = question.choices.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(values, ["new", "edit"]);
    assert_eq!(vouchers(&h), before, "nothing is saved");
    // F10 on the asking card saves nothing: it would be a second expense beside the saved one.
    let refused = save_expense_of(&h, card);
    assert_eq!(refused, Err(ErrorCode::ErrDraftNotOpen));
    assert_eq!(vouchers(&h), before, "nothing is saved");

    // "edit": the saved expense opens as an edit, 1200 beside the old 3000.
    let edited = press(&h, &reply, "mode", "edit");
    let card = card_of(&edited);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::ShopExpense, DraftMode::Edit),
        "{card:#?}"
    );
    assert_eq!(pair(card, "amount"), ("1200", "3000"));
    assert_eq!(vouchers(&h), before, "nothing is saved before the press");

    // "new": the new line stays with its amount, and the question is gone.
    let h = ready();
    let reply = say(&h, "bijli ka kharcha 1200 kar do");
    let chosen = press(&h, &reply, "mode", "new");
    let card = card_of(&chosen);
    assert_eq!(card.mode, DraftMode::New, "{card:#?}");
    assert_eq!(boxed(card, "amount").0, "1200");
    assert!(!card.missing.iter().any(|key| key == "mode"), "{card:#?}");
    assert_eq!(save_expense_of(&h, card), Ok(()), "{card:#?}");
    assert_eq!(vouchers(&h), before + 1, "the new expense is saved once");

    // Any other button is no button of this question.
    let h = ready();
    let reply = say(&h, "bijli ka kharcha 1200 kar do");
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let refused = engine::answer(
        &h.deps(&client, &emit),
        &AssistantDraftAnswerInput {
            conversation_id: reply.conversation_id.clone(),
            draft_id: card_of(&reply).draft_id.clone(),
            key: "mode".to_owned(),
            text: None,
            choice: Some("both".to_owned()),
        },
    );
    assert!(refused.is_err());
}

/// Plan 114 S2 (WP006, WP084, WP088, WP092): a name, "se" or "ko" and the kind with no amount is a
/// line that asks "کتنی؟", never a read.
#[test]
fn a_name_and_a_kind_with_no_amount_is_a_line_that_asks_the_amount() {
    for (question, action) in [
        ("arshad se wasooli", DraftAction::Receipt),
        ("rahim ko adaigi", DraftAction::Payment),
        ("karim ko peshgi", DraftAction::Advance),
        ("اکرم سے وصولی", DraftAction::Receipt),
    ] {
        let h = ready();
        let reply = say(&h, question);
        let card = card_of(&reply);
        assert_eq!(card.action, action, "{question}: {card:#?}");
        assert_ne!(boxed(card, "party").0, "", "{question}: {card:#?}");
        assert_eq!(boxed(card, "amount").0, "", "{question}");
        let ask = card.question.as_ref().expect("a question");
        assert_eq!(
            (ask.key.as_str(), ask.ask.as_str()),
            ("amount", "assistant-ask-amount")
        );
    }
}

/// WE10: the name of a list record is set by "naam ... kar do", in the script the words say.
#[test]
fn the_name_of_a_list_record_is_set_with_naam() {
    let h = ready();
    let reply = say(&h, "kela item ka english naam Banana Special kar do");
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::Item, DraftMode::Edit)
    );
    assert_eq!(pair(card, "name_en"), ("Banana Special", "Banana"));
    assert_eq!(pair(card, "name_ur").0, "کیلا", "the Urdu name stays");
    // An English name typed in Urdu letters is not read: the Owner is asked on the card.
    let h = ready();
    let reply = say(&h, "kela item ka english naam کیلا خاص kar do");
    let card = card_of(&reply);
    assert_eq!(
        pair(card, "name_en").0,
        "Banana",
        "the English name is not changed"
    );
}

/// WE11: "rahim ke kele ka commission rule 6 percent kar do" changes his saved rule.
#[test]
fn a_rule_set_with_kar_do_is_an_edit() {
    let h = ready();
    let w = &h.world;
    mandi_services::rules::save(
        &w.env.ctx,
        &w.owner,
        &mandi_services::core::rules::RuleInput {
            id: None,
            version: None,
            side: mandi_services::core::rules::ChargeSide::Seller,
            charge_type: mandi_services::core::rules::ChargeType::Commission,
            account_id: Some(w.rahim),
            item_id: Some(w.banana),
            item_group: None,
            method: mandi_services::core::rules::ChargeMethod::Percent,
            value: "5".into(),
            from_date: "10-10-2026".into(),
            to_date: String::new(),
            is_active: true,
            note: String::new(),
        },
    )
    .unwrap();
    let reply = say(&h, "rahim ke kele ka commission rule 6 percent kar do");
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::CommissionRule, DraftMode::Edit)
    );
    assert_eq!(pair(card, "value"), ("6", "5"));
}

/// WI14: "naya adda Bhatti Adda, Kasur shehar mein" is an adda; the city is where it is.
#[test]
fn a_new_adda_in_a_city_is_an_adda_card() {
    let h = ready();
    let reply = told(
        &h,
        "naya adda Bhatti Adda, Kasur shehar mein",
        None,
        "adda",
        &[("name_en", "Bhatti Adda"), ("city", "Kasur")],
    );
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::Adda, DraftMode::New)
    );
    assert!(boxed(card, "name_en").0.contains("Bhatti"), "{card:#?}");
    assert!(!boxed(card, "name_en").0.contains("Kasur"), "{card:#?}");
    // A city with no other noun is still a new city.
    let h = ready();
    let reply = told(
        &h,
        "city add karo lahore",
        None,
        "city",
        &[("name_en", "lahore")],
    );
    assert_eq!(card_of(&reply).action, DraftAction::City);
}

/// WI19: "nayi aarhti dukan Madina Fruit Company, phone ..." is an آڑھتی دکان, not a fruit card.
#[test]
fn a_new_agent_shop_is_not_a_fruit_card() {
    let h = ready();
    let reply = told(
        &h,
        "nayi aarhti dukan Madina Fruit Company, phone 03007654321",
        None,
        "agent_shop",
        &[
            ("name_en", "Madina Fruit Company"),
            ("phone", "03007654321"),
        ],
    );
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::AgentShop, DraftMode::New)
    );
    assert_eq!(boxed(card, "phone").0, "03007654321");
    assert!(boxed(card, "name_en").0.contains("Madina"), "{card:#?}");
}

/// W15: a head named in the words settles the kind; nothing is asked when nothing is unclear.
#[test]
fn a_named_head_settles_the_kind_of_kharcha() {
    let h = ready();
    let reply = say(&h, "bijli ka kharcha 1200");
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::ShopExpense);
    assert_eq!(boxed(card, "kind").0, "shop");
    assert_eq!(boxed(card, "amount").0, "1200");
    assert!(card.missing.is_empty(), "{card:#?}");
    // No head and no partner: the kind is truly unclear, so it is asked.
    let h = ready();
    let reply = say(&h, "kharcha 700");
    assert_eq!(
        card_of(&reply).missing.first().map(String::as_str),
        Some("kind")
    );
}

/// WR25 and WR26: the side of each جنرل line is the one the words say for that line. The model's
/// side is kept only when it agrees; a side the words do not say is left for the Owner.
#[test]
fn the_sides_of_a_general_entry_are_the_ones_the_words_say() {
    let question = "general entry: akram dr 1000, arshad cr 1000";
    let card = prepared(
        question,
        "general",
        &[
            ("l1_account", "akram"),
            ("l1_side", "dr"),
            ("l1_amount", "q.n1"),
            ("l2_account", "arshad"),
            ("l2_side", "cr"),
            ("l2_amount", "q.n2"),
        ],
    );
    assert_eq!(boxed(&card, "l1_side"), ("dr", FieldSource::Question));
    assert_eq!(boxed(&card, "l2_side"), ("cr", FieldSource::Question));
    // The model swaps the sides: the words win, and the sides are the ones the words say.
    let card = prepared(
        question,
        "general",
        &[
            ("l1_account", "akram"),
            ("l1_side", "cr"),
            ("l1_amount", "q.n1"),
            ("l2_account", "arshad"),
            ("l2_side", "dr"),
            ("l2_amount", "q.n2"),
        ],
    );
    assert_eq!(boxed(&card, "l1_side"), ("dr", FieldSource::Question));
    assert_eq!(boxed(&card, "l2_side"), ("cr", FieldSource::Question));
    // Urdu words: بنام is debit, جمع is credit.
    let card = prepared(
        "جنرل اندراج: رحیم 500 بنام، کریم 500 جمع",
        "general",
        &[
            ("l1_account", "رحیم"),
            ("l1_side", "dr"),
            ("l2_account", "کریم"),
            ("l2_side", "cr"),
        ],
    );
    assert_eq!(boxed(&card, "l1_side").0, "dr");
    assert_eq!(boxed(&card, "l2_side").0, "cr");
    // No side word in the line: it is never filled from the model.
    let card = prepared(
        "general entry: akram 1000, arshad 1000",
        "general",
        &[("l1_account", "akram"), ("l1_side", "dr")],
    );
    assert_eq!(boxed(&card, "l1_side").0, "");
}

/// An edit never falls back to a new card (Umar: saved, it would post the money twice). The app does
/// not find the entry, so the model searches; a model that skips the search is told to.
#[test]
fn a_change_request_never_opens_a_new_entry_card() {
    let question = "akram se 5000 wasooli, 6000 kar do galat tha";
    // The app's own reader hands it to the model: no card of its own.
    let h = ready();
    let (reply, requests) = h.ask(question, None, Vec::new());
    assert_eq!(requests.len(), 1, "the model reads it: {reply:#?}");
    assert!(
        reply
            .draft
            .as_ref()
            .is_none_or(|card| card.mode == DraftMode::Edit),
        "{reply:#?}"
    );
    // The model tries a new card: it is told to find the entry first, and no card opens.
    let h = Harness::day();
    let before = vouchers(&h);
    let (reply, requests) = h.ask(
        question,
        None,
        vec![
            prepare("receipt", &[("party", "akram"), ("amount", "q.n2")]),
            change_request("wasooli"),
        ],
    );
    assert_eq!(requests.len(), 2);
    let sent = requests[1].to_string();
    assert!(sent.contains("find_entry"), "{sent}");
    assert!(reply.draft.is_none(), "{reply:#?}");
    assert_eq!(vouchers(&h), before);
}

/// The money review 3 (F2): a change with no word of "edit" in it ("ko 3000 kar do", "10000 wali",
/// "number 1") is also a change of an entry that exists: no new card, and no money posted twice.
#[test]
fn a_change_in_the_shape_of_an_edit_never_opens_a_new_entry_card() {
    for question in [
        "akram ki wasooli ko 3000 kar do",
        "akram ki 10000 wali wasooli ko 3000 kar do",
        "wasooli number 1 ko 3000 kar do",
    ] {
        let h = Harness::day();
        let before = vouchers(&h);
        let (reply, requests) = h.ask(
            question,
            None,
            vec![
                prepare("receipt", &[("party", "akram"), ("amount", "q.n1")]),
                change_request("wasooli"),
            ],
        );
        assert_eq!(requests.len(), 2, "{question}");
        let sent = requests[1].to_string();
        assert!(sent.contains("find_entry"), "{question}: {sent}");
        assert!(reply.draft.is_none(), "{question}: {reply:#?}");
        assert_eq!(vouchers(&h), before, "{question}");
    }
}

/// The money review 3 (F1): a count of days, the day of the month or the tail of a phone typed in
/// two parts is never the amount of a new card.
#[test]
fn a_day_count_a_day_number_or_a_phone_tail_is_never_an_amount() {
    for question in [
        "akram se 3 din pehle 5000 aaye",
        "2 tareekh ko akram se 5000 aaye",
        "5 ko akram se 5000 aaye",
    ] {
        let card = prepared(question, "receipt", &[("amount", "q.n1")]);
        assert_eq!(boxed(&card, "amount").0, "", "{question}: {card:#?}");
        let card = prepared(question, "receipt", &[("amount", "q.n2")]);
        assert_eq!(boxed(&card, "amount").0, "5000", "{question}: {card:#?}");
    }
    for number in ["q.n1", "q.n2"] {
        let card = prepared(
            "akram ka number 0300 1234567 hai uski wasooli",
            "receipt",
            &[("amount", number)],
        );
        assert_eq!(boxed(&card, "amount").0, "", "{number}: {card:#?}");
    }
}

/// Plan 114 E6 (WP110, WP114, WP118): the kind of a saved entry and "N kar do" change an entry. The
/// app never opens a new account, general or capital card for it: the model finds the entry.
#[test]
fn a_kind_ko_amount_kar_do_never_opens_a_new_card_of_any_kind() {
    for question in [
        "family khata ki entry ko 12000 kar do",
        "general entry ko 900 kar do",
        "partner A ka sarmaya 120000 kar do",
    ] {
        let h = ready();
        let before = vouchers(&h);
        let (reply, requests) = h.ask(question, None, Vec::new());
        assert_eq!(
            requests.len(),
            1,
            "the model reads it: {question}: {reply:#?}"
        );
        assert!(
            reply
                .draft
                .as_ref()
                .is_none_or(|card| card.mode == DraftMode::Edit),
            "{question}: {reply:#?}"
        );
        assert_eq!(vouchers(&h), before, "{question}");
    }
}

/// A partner is named by a one-letter name or by any one word, beside the words of the sentence
/// (WR16, WR17, WR18, WW19, WC03, WC05).
#[test]
fn a_partner_is_named_among_other_words() {
    for (question, action) in [
        (
            "B ne 5000 zaati kharcha wapas kiya",
            DraftAction::PersonalReturn,
        ),
        ("ب نے دو لاکھ سرمایہ جمع کروایا", DraftAction::CapitalIn),
        (
            "partner A ka 5000 sarmaya jama karo",
            DraftAction::CapitalIn,
        ),
    ] {
        let h = ready();
        let reply = say(&h, question);
        let card = card_of(&reply);
        assert_eq!(card.action, action, "{question}");
        assert!(
            boxed(card, "partner").0.starts_with('s'),
            "{question}: {card:#?}"
        );
    }
    // WR16, WR17: words beside the partner are a reason the app cannot place: the model reads them,
    // and the reason it gives is only taken from the Owner's own words.
    let h = ready();
    let (reply, requests) = h.ask(
        "partner B ka zaati kharcha 500, bachon ki fees",
        None,
        vec![prepare(
            "personal_expense",
            &[
                ("partner", "B"),
                ("amount", "q.n1"),
                ("reason", "bachon ki fees"),
            ],
        )],
    );
    assert_eq!(requests.len(), 1, "{reply:#?}");
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::PersonalExpense);
    assert!(boxed(card, "partner").0.starts_with('s'), "{card:#?}");
    assert_eq!(boxed(card, "reason").0, "bachon ki fees");
    // Two partners named: the Owner is asked, none is chosen.
    let h = ready();
    let reply = say(&h, "partner A aur partner B ka zaati kharcha 500");
    assert_eq!(boxed(card_of(&reply), "partner").0, "");
}

/// WS15: a misspelt voucher word is still the voucher.
#[test]
fn a_misspelt_voucher_word_is_read() {
    for (question, action) in [
        ("karim ko 1000 pashgi", DraftAction::Advance),
        ("karim ko 1000 peshgi", DraftAction::Advance),
        ("karim ko 1000 adaygi", DraftAction::Payment),
        // WR07, WR05: the amount stands before "ki", so it is a new voucher and no saved entry.
        ("karim ko 100 ki adaigi", DraftAction::Payment),
        ("karim se 10000 ki wasooli likho", DraftAction::Receipt),
    ] {
        let h = ready();
        let reply = say(&h, question);
        assert_eq!(card_of(&reply).action, action, "{question}");
    }
}

fn lent_person(h: &Harness, name_ur: &str, name_en: &str) {
    let mut words: Vec<String> = Vec::new();
    loop {
        let made = lent::person_create(
            &h.world.env.ctx,
            &h.world.owner,
            &LentPersonCreateInput {
                name_ur: name_ur.to_owned(),
                name_en: name_en.to_owned(),
                phone: None,
                staff_id: None,
                confirmed_rules_words: words.clone(),
            },
        );
        match made {
            Ok(_) => return,
            Err(ServiceError::Rejected(items))
                if items
                    .iter()
                    .all(|i| i.code == ErrorCode::ErrSpellingUnconfirmed) =>
            {
                for item in &items {
                    if let Some(ErrorValue::Text(found)) = item.values.get("words") {
                        words.extend(found.split(' ').map(str::to_owned));
                    }
                }
            }
            Err(other) => panic!("{other:?}"),
        }
    }
}

/// WR21: words left beside a person of ادھار رقم ("bimari ke liye") are no name: the app never says
/// "no such name" for them, the model reads the message.
#[test]
fn words_left_beside_a_lent_person_go_to_the_model() {
    let h = ready();
    lent_person(&h, "اسلم", "Aslam");
    let (reply, requests) = h.ask(
        "aslam ko 3000 udhar diye, bimari ke liye",
        None,
        vec![prepare(
            "money_lent",
            &[
                ("person", "aslam"),
                ("amount", "q.n1"),
                ("reason", "bimari ke liye"),
            ],
        )],
    );
    assert_eq!(requests.len(), 1, "{reply:#?}");
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::MoneyLent);
    assert!(boxed(card, "person").0.starts_with('a'), "{card:#?}");
    assert_eq!(boxed(card, "reason").0, "bimari ke liye");
}
