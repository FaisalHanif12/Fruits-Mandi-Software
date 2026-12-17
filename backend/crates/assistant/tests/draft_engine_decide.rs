//! Plan 114 Section 18.1 B and C: the model only hears the message (the frame), the app picks the
//! entry from the books, and four guards hold: nothing the message gave is asked, nothing understood
//! is dropped, a جنرل اندراج is made only when it is named, and there is one round of questions.
//! Umar's three messages come first.
//!
//! The books are the worked day (sellers رحیم and کریم, buyers اکرم and ارشد) with a buyer Haroon
//! and a person of ادھار رقم, Aslam. The app's own reader is on, as in the app.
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
use mandi_assistant::ask::{AskOutcome, AskReply};
use mandi_assistant::client::RecordedClient;
use mandi_assistant::draft::{
    AssistantDraftAnswerInput, DraftAction, DraftCard, DraftQuestion, engine,
};
use mandi_services::ServiceError;
use mandi_services::accounts;
use mandi_services::core::accounts::{AccountInput, AccountType};
use mandi_services::core::error::{ErrorCode, ErrorValue};
use mandi_services::core::masters::{MasterInput, StaffInput};
use mandi_services::masters;
use serde_json::{Value, json};

fn account(h: &Harness, kind: AccountType, ur: &str, en: &str) -> i64 {
    let input = AccountInput {
        id: None,
        version: None,
        account_type: kind,
        control_id: None,
        code: String::new(),
        name_ur: ur.into(),
        name_en: en.into(),
        confirmed_rules_words: Vec::new(),
        father_or_firm_ur: String::new(),
        father_or_firm_en: String::new(),
        city_id: None,
        adda_id: None,
        phone1: String::new(),
        phone2: String::new(),
        address: String::new(),
        linked_account_id: None,
        opening_date: String::new(),
        opening_dr: String::new(),
        opening_cr: String::new(),
        opening_is_advance: false,
        credit_allowed: true,
        credit_limit: String::new(),
        default_marka_id: None,
        collector_staff_id: None,
        is_active: true,
        note: String::new(),
        tag: String::new(),
    };
    accounts::save(&h.world.env.ctx, &h.world.owner, &input)
        .unwrap()
        .id
}

struct Books {
    h: Harness,
    haroon: i64,
    aslam: i64,
}

fn books() -> Books {
    let h = Harness::day();
    h.runtime.set_local(true);
    let haroon = account(&h, AccountType::Buyer, "ہارون", "Haroon");
    let aslam = account(&h, AccountType::MoneyLent, "اسلم", "Aslam");
    Books { h, haroon, aslam }
}

/// A model reply with one frame.
fn heard(frame: Value) -> Value {
    json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function", "function": {
                "name": "prepare_entry",
                "arguments": json!({"entries": [frame]}).to_string()}}]}}],
        "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
    })
}

fn frame(who: &str, amount: &str, direction: &str, kind: &str) -> Value {
    json!({"who": who, "amount": amount, "direction": direction, "kind": kind,
        "step": "", "role": "", "date": "", "entry": "", "words": []})
}

fn say(h: &Harness, text: &str, model: Value) -> AskReply {
    h.ask(text, None, vec![model]).0
}

fn card_of(reply: &AskReply) -> &DraftCard {
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
    reply.draft.as_ref().expect("a card")
}

fn boxed<'a>(card: &'a DraftCard, key: &str) -> &'a str {
    &card
        .fields
        .iter()
        .find(|f| f.key == key)
        .unwrap_or_else(|| panic!("no box {key}: {card:#?}"))
        .text
}

fn choices(question: &DraftQuestion) -> Vec<&str> {
    question.choices.iter().map(|c| c.value.as_str()).collect()
}

/// The one question of the card, about `key`.
fn only_question<'a>(card: &'a DraftCard, key: &str) -> &'a DraftQuestion {
    assert_eq!(card.missing, [key], "{card:#?}");
    assert_eq!(card.questions.len(), 1, "{card:#?}");
    &card.questions[0]
}

fn answer(h: &Harness, reply: &AskReply, key: &str, choice: &str) -> DraftCard {
    let client = RecordedClient::new(Vec::new());
    let emit = |_| {};
    let draft_id = card_of(reply).draft_id.clone();
    let answered = engine::answer(
        &h.deps(&client, &emit),
        &AssistantDraftAnswerInput {
            conversation_id: reply.conversation_id.clone(),
            draft_id,
            key: key.to_owned(),
            text: None,
            choice: Some(choice.to_owned()),
        },
    )
    .unwrap();
    card_of(&answered).clone()
}

#[test]
fn add_to_a_khata_is_an_advance_with_nothing_asked() {
    let b = books();
    let reply = say(
        &b.h,
        "haroon ke khate main 50k add krdo",
        heard(frame("haroon", "q.n1", "add", "")),
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Advance, "{card:#?}");
    assert_eq!(boxed(card, "party"), format!("a{}", b.haroon));
    assert_eq!(boxed(card, "amount"), "50000");
    assert!(card.missing.is_empty(), "{card:#?}");
}

#[test]
fn a_new_buyer_with_his_amount_asks_nothing() {
    let b = books();
    let mut said = frame("boon", "q.n1", "", "account");
    said["role"] = json!("buyer");
    let reply = say(
        &b.h,
        "boon gahaq ke naam ka aik khata banao or uske account main initial amount 20k krdordo",
        heard(said),
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Account, "{card:#?}");
    assert_eq!(boxed(card, "kind"), "buyer", "{card:#?}");
    assert_eq!(boxed(card, "name_en"), "Boon", "{card:#?}");
    assert_eq!(boxed(card, "opening_amount"), "20000", "{card:#?}");
    // The side follows the role (PRD FR-7.98 v1.79).
    assert_eq!(boxed(card, "opening_side"), "dr", "{card:#?}");
    assert!(card.missing.is_empty(), "{card:#?}");
}

#[test]
fn a_bare_new_khata_asks_its_type_and_name_only() {
    let b = books();
    let reply = say(&b.h, "khata add krdo", heard(frame("", "", "", "account")));
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Account, "{card:#?}");
    assert!(
        card.missing
            .iter()
            .all(|k| k == "kind" || k.starts_with("name_")),
        "{card:#?}"
    );
}

#[test]
fn a_name_and_a_number_ask_the_type_once_with_the_choices_of_his_role() {
    let b = books();
    for (words, who, types, pick, action) in [
        (
            "rahim wala 5000 darj karo",
            "rahim",
            ["payment", "advance"],
            "payment",
            DraftAction::Payment,
        ),
        (
            "haroon wala 5000 darj karo",
            "haroon",
            ["receipt", "advance"],
            "receipt",
            DraftAction::Receipt,
        ),
    ] {
        let reply = say(&b.h, words, heard(frame(who, "q.n1", "", "")));
        let card = card_of(&reply);
        assert_eq!(card.action, DraftAction::Entry, "{words}: {card:#?}");
        assert_eq!(choices(only_question(card, "type")), types, "{words}");
        assert_eq!(boxed(card, "amount"), "5000", "{words}");
        // His one answer is the last: the card is ready, with the name and the amount.
        let chosen = answer(&b.h, &reply, "type", pick);
        assert_eq!(chosen.action, action, "{words}");
        assert!(chosen.missing.is_empty(), "{words}: {chosen:#?}");
        assert_eq!(boxed(&chosen, "amount"), "5000", "{words}");
    }
}

#[test]
fn a_person_of_money_lent_keeps_his_name_through_the_type_question() {
    let b = books();
    let reply = say(
        &b.h,
        "aslam wala 700 darj karo",
        heard(frame("aslam", "q.n1", "", "")),
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Entry, "{card:#?}");
    assert_eq!(
        choices(only_question(card, "type")),
        ["money_lent", "money_lent_return"]
    );
    let chosen = answer(&b.h, &reply, "type", "money_lent_return");
    assert_eq!(chosen.action, DraftAction::MoneyLentReturn, "{chosen:#?}");
    assert_eq!(boxed(&chosen, "person"), format!("a{}", b.aslam));
    assert_eq!(boxed(&chosen, "amount"), "700");
}

#[test]
fn a_seller_who_gave_money_is_refused_as_a_receipt_with_the_reason() {
    let b = books();
    let reply = say(
        &b.h,
        "rahim ne 5000 bheje hain",
        heard(frame("rahim", "q.n1", "took", "")),
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt, "{card:#?}");
    assert_eq!(boxed(card, "party"), "", "{card:#?}");
    assert_eq!(boxed(card, "amount"), "5000", "{card:#?}");
    assert_eq!(card.missing, ["party"], "{card:#?}");
}

#[test]
fn a_general_entry_is_made_only_when_it_is_named() {
    let b = books();
    let reply = say(
        &b.h,
        "haroon ke khate main 900 add karna hai",
        heard(frame("haroon", "q.n1", "add", "jornal")),
    );
    assert_ne!(card_of(&reply).action, DraftAction::General, "{reply:#?}");
    let reply = say(
        &b.h,
        "jornal entry haroon 900",
        heard(frame("haroon", "q.n1", "", "jornal")),
    );
    assert_eq!(card_of(&reply).action, DraftAction::General, "{reply:#?}");
}

#[test]
fn the_opening_balance_is_asked_only_when_he_speaks_of_one() {
    let b = books();
    let mut said = frame("Bilal", "", "", "account");
    said["role"] = json!("buyer");
    let reply = say(&b.h, "naya gahak Bilal banao", heard(said.clone()));
    let card = card_of(&reply);
    assert_eq!(boxed(card, "opening_side"), "none", "{card:#?}");
    assert!(card.missing.is_empty(), "{card:#?}");
    let reply = say(
        &b.h,
        "naya gahak Bilal banao, purana baqaya bhi hai",
        heard(said),
    );
    let card = card_of(&reply);
    assert!(
        card.missing.iter().any(|k| k == "opening_side"),
        "{card:#?}"
    );
}

#[test]
fn a_name_that_is_a_seller_and_a_partner_asks_which_once() {
    let b = books();
    let seller = account(&b.h, AccountType::Seller, "ب", "Partner B");
    let reply = say(
        &b.h,
        "partner b ko 5000 diye",
        heard(frame("Partner B", "q.n1", "gave", "")),
    );
    let card = card_of(&reply);
    assert_eq!(card.missing, ["party"], "{card:#?}");
    let offered = choices(&card.questions[0]);
    assert!(
        offered.contains(&format!("a{seller}").as_str()),
        "{card:#?}"
    );
    assert!(offered.iter().any(|v| v.starts_with('s')), "{card:#?}");
    let partner = offered.iter().find(|v| v.starts_with('s')).unwrap();
    let chosen = answer(&b.h, &reply, "party", partner);
    assert_eq!(chosen.action, DraftAction::PersonalExpense, "{chosen:#?}");
    assert_eq!(boxed(&chosen, "amount"), "5000", "{chosen:#?}");
}

/// Robustness's gate: a write with no wish to read is not answered as a read. Either the app
/// opens its card or the model reads it.
#[test]
fn a_write_in_few_words_is_never_answered_as_a_read() {
    let b = books();
    for said in [
        "wasooli likhni hai",
        "haroon sahab se 6000 ugrahi",
        "ehsan ko adaigi karni hai",
        "adnan sarmaya jama",
    ] {
        // The model gives the amount the message has (G1): "6000" is q.n1.
        let amount = if said.chars().any(|c| c.is_ascii_digit()) {
            "q.n1"
        } else {
            ""
        };
        let reply = say(&b.h, said, heard(frame("haroon", amount, "took", "")));
        assert_eq!(reply.outcome, AskOutcome::Draft, "{said}: {reply:#?}");
    }
}

#[test]
fn with_no_open_trip_there_is_no_card() {
    let b = books();
    let mut said = frame("", "q.n1", "gave", "safar");
    said["step"] = json!("cost");
    let reply = say(&b.h, "safar ka kharcha 5000 truck", heard(said));
    assert!(reply.draft.is_none(), "{reply:#?}");
    assert_eq!(
        reply.edit_refusal.map(|r| r.error.code),
        Some(ErrorCode::ErrAssistantNoOpenTrip)
    );
    assert_eq!(
        reply.entry_route.and_then(|r| r.start),
        Some(DraftAction::TripNew)
    );
}

#[test]
fn shares_over_a_hundred_and_a_change_to_zero_are_refused() {
    let b = books();
    let mut model = frame("", "", "", "safar");
    model["step"] = json!("new");
    model["words"] = json!([{"key": "market", "value": "لاہور"}]);
    let first = say(&b.h, "naya safar banao lahore", heard(model));
    let custom = answer(&b.h, &first, "shares", "custom");
    assert_eq!(custom.action, DraftAction::TripNew);
    let said =
        b.h.ask(
            "الف 70 دکان سے، ب 40 دکان سے",
            Some(&first.conversation_id),
            Vec::new(),
        )
        .0;
    assert!(said.draft.is_none(), "{said:#?}");
    assert_eq!(
        said.edit_refusal.map(|r| r.error.code),
        Some(ErrorCode::ErrSharesNot100)
    );

    let reply = say(
        &b.h,
        "akram ki 10000 wasooli 0 kar do",
        heard(frame("akram", "", "", "")),
    );
    assert!(reply.draft.is_none(), "{reply:#?}");
    assert_eq!(
        reply.edit_refusal.map(|r| r.error.code),
        Some(ErrorCode::ErrMustBeMoreThanZero)
    );
}

/// Lines the app reads alone take the same table: no model call and no question the message
/// already answered (plan 114 18; the real user bank RU-W08, RU-K30, RU-E23).
#[test]
fn a_line_read_alone_takes_the_decision_table() {
    let b = books();
    let (received, requests) = b.h.ask("akram se 10,000/- liye", None, Vec::new());
    assert!(requests.is_empty(), "received");
    assert_eq!(received.outcome, AskOutcome::Draft, "received");
    assert_eq!(card_of(&received).action, DraftAction::Receipt);

    account(&b.h, AccountType::Seller, "احسان", "Ehsan");
    let (paid, _) = b.h.ask("ehsan ko 10000 adaigi", None, Vec::new());
    assert_eq!(paid.outcome, AskOutcome::Draft, "paid");
    assert_eq!(card_of(&paid).action, DraftAction::Payment);
    let (advance, requests) =
        b.h.ask("ye peshgi hai", Some(&paid.conversation_id), Vec::new());
    assert!(requests.is_empty(), "advance");
    assert_eq!(advance.outcome, AskOutcome::Draft, "advance");
    let advance = card_of(&advance);
    assert_eq!(advance.action, DraftAction::Advance);
    assert!(advance.missing.is_empty(), "{advance:#?}");

    // A name that is a seller and a partner: one "which one" question, with no model call.
    let seller = account(&b.h, AccountType::Seller, "ب", "Partner B");
    let (which, requests) = b.h.ask("Partner B ne 5000 liye", None, Vec::new());
    assert!(requests.is_empty());
    let which = card_of(&which);
    let keys: Vec<String> = which
        .questions
        .iter()
        .find(|q| q.key == "party")
        .expect("which one")
        .choices
        .iter()
        .map(|c| c.value.clone())
        .collect();
    assert!(keys.contains(&format!("a{seller}")), "{keys:?}");
    assert!(
        keys.contains(&format!("s{}", b.h.world.partners[1])),
        "{keys:?}"
    );
    // "ne ... liye": he took it, so no وصولی is offered; the partner's button makes his خرچہ.
    assert_eq!(which.action, DraftAction::Payment);
    assert_eq!(which.missing, ["party"], "{which:#?}");
}

/// The live gate (RU-K06, RU-K09, RU-S09): a head with "bill" beside it, a payable khata, and a
/// name that is no partner.
#[test]
fn a_decorated_head_a_payable_khata_and_a_missing_partner() {
    let b = books();
    // Electricity is a head of the books: "bijli bill" finds it.
    let reply = say(
        &b.h,
        "bijli bill 12,500/- ada kiya",
        heard(frame("bijli bill", "q.n1", "gave", "")),
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::ShopExpense, "{card:#?}");
    assert!(!card.missing.iter().any(|k| k == "head"), "{card:#?}");

    // The payable khata کرایہ is found by its Roman word, and an ادائیگی to it is its own card.
    let reply = say(
        &b.h,
        "kiraya khata 5000 ada kro",
        heard(frame("kiraya khata", "q.n1", "gave", "adaigi")),
    );
    assert_eq!(card_of(&reply).action, DraftAction::PayableKhataPayment);
    assert!(!card_of(&reply).missing.iter().any(|k| k == "khata"));

    // A name that is no partner is told so, with the box left empty.
    let reply = say(
        &b.h,
        "kashif ne 1 lakh sarmaya dala",
        heard(frame("kashif", "q.n1", "took", "sarmaya")),
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::CapitalIn);
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "partner")
        .expect("asks the partner");
    assert_eq!(question.ask, "assistant-ask-not-found", "{card:#?}");
}

/// Lead 11-12-2026 and Umar's 18.5: a named kind whose record the name is not, a head that is not
/// in the books, a staff member for ادھار رقم, and "khate main jama" (RU-U01, RU-K, RU-L).
#[test]
fn the_name_wins_over_a_kind_and_a_missing_record_is_told() {
    let b = books();
    // Haroon is a buyer: "ke khate main add" is a پیشگی, not a missing الگ کھاتہ.
    let reply = say(
        &b.h,
        "haroon ke khate main 50k add krdo",
        heard(frame("haroon", "q.n1", "add", "alag_khata")),
    );
    assert_eq!(card_of(&reply).action, DraftAction::Advance, "{reply:#?}");
    // "jama" is "add" for a buyer, whatever direction the model wrote (Umar, 18.5).
    let reply = say(
        &b.h,
        "haroon ke khate main 5000 jama",
        heard(frame("haroon", "q.n1", "took", "")),
    );
    assert_eq!(card_of(&reply).action, DraftAction::Advance, "{reply:#?}");

    // The same for a seller: "khate main jama" is a پیشگی (Umar, 18.5).
    account(&b.h, AccountType::Seller, "احسان", "Ehsan");
    let reply = say(
        &b.h,
        "ehsan ke khate main 5000 jama",
        heard(frame("ehsan", "q.n1", "took", "")),
    );
    assert_eq!(card_of(&reply).action, DraftAction::Advance, "{reply:#?}");

    // A head that is in no list: not found with its own question, the box empty.
    let reply = say(
        &b.h,
        "chai ka kharcha 300",
        heard(frame("chai", "q.n1", "gave", "kharcha")),
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::ShopExpense);
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "head")
        .expect("asks the head");
    assert_eq!(question.ask, "assistant-ask-not-found-head", "{card:#?}");

    // A staff member is no person of ادھار رقم.
    let mut words: Vec<String> = Vec::new();
    for _ in 0..4 {
        let input = MasterInput::Staff(StaffInput {
            id: None,
            version: None,
            name_ur: "رفیق".into(),
            name_en: "Rafiq".into(),
            code: String::new(),
            job: "munshi".into(),
            phone: "0311-7654321".into(),
            confirmed_rules_words: words.clone(),
        });
        match masters::save(&b.h.world.env.ctx, &b.h.world.owner, &input) {
            Ok(_) => break,
            Err(ServiceError::Rejected(items))
                if items
                    .iter()
                    .all(|i| i.code == ErrorCode::ErrSpellingUnconfirmed) =>
            {
                for item in items {
                    if let Some(ErrorValue::Text(text)) = item.values.get("words") {
                        words.extend(text.split(' ').map(str::to_owned));
                    }
                }
            }
            Err(other) => panic!("{other:?}"),
        }
    }
    let reply = say(
        &b.h,
        "rafiq ko 5000 udhar diye",
        heard(frame("rafiq", "q.n1", "gave", "udhar")),
    );
    assert!(reply.draft.is_none(), "{reply:#?}");
    assert_eq!(
        reply.edit_refusal.as_ref().map(|r| r.error.code),
        Some(ErrorCode::ErrAssistantStaffNotLent),
        "a staff member: {reply:#?}"
    );
}
