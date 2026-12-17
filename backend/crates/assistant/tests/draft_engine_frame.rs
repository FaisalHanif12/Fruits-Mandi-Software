//! The frame the model fills (plan 114 Section 18.1 A and C, PRD FR-7.94): the app puts each value
//! in its box, takes an amount only from the message, and never refuses a frame for its form. The
//! decision table and Umar's three messages are in `draft_engine_decide.rs`.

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
use mandi_assistant::draft::{DraftAction, DraftCard};
use mandi_services::accounts;
use mandi_services::core::accounts::{AccountInput, AccountType};
use mandi_services::core::masters::{CityInput, MasterInput};
use mandi_services::masters;
use serde_json::{Value, json};

fn books() -> Harness {
    let h = Harness::day();
    h.runtime.set_local(true);
    h
}

/// The books with the model asked first: the app reads no message itself.
fn model_books() -> Harness {
    let h = Harness::day();
    h.runtime.set_local(false);
    h
}

fn frame(who: &str, amount: &str, direction: &str, kind: &str) -> Value {
    json!({"who": who, "amount": amount, "direction": direction, "kind": kind,
        "step": "", "role": "", "date": "", "entry": "", "words": []})
}

/// Sends `text` with the model's frames: one model call.
fn say(h: &Harness, text: &str, frames: &[Value]) -> AskReply {
    let model = json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function", "function": {
                "name": "prepare_entry",
                "arguments": json!({"entries": frames}).to_string()}}]}}],
        "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
    });
    let (reply, requests) = h.ask(text, None, vec![model]);
    assert_eq!(requests.len(), 1, "{text:?}");
    reply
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

#[test]
fn a_word_the_app_does_not_know_is_left_out_and_the_frame_is_not_refused() {
    let h = books();
    let mut said = frame("akram", "q.n1", "sideways", "something");
    said["words"] = json!([{"key": "colour", "value": "red"}, {"key": "", "value": ""}]);
    said["extra"] = json!(true);
    let reply = say(&h, "akram bhai ka 5000 wala kaam likho", &[said]);
    let card = card_of(&reply);
    assert_eq!(boxed(card, "party"), format!("a{}", h.world.akram));
    assert_eq!(boxed(card, "amount"), "5000");
}

#[test]
fn a_number_typed_by_the_model_is_taken_only_when_the_message_has_it() {
    let h = books();
    let text = "akram bhai se 50k pakar liye aaj";
    let reply = say(&h, text, &[frame("akram", "50,000", "took", "")]);
    assert_eq!(boxed(card_of(&reply), "amount"), "50000", "{reply:#?}");

    let h = books();
    let reply = say(&h, text, &[frame("akram", "99999", "took", "")]);
    let card = card_of(&reply);
    assert_eq!(boxed(card, "amount"), "", "{card:#?}");
    assert_eq!(card.missing, ["amount"], "{card:#?}");
}

#[test]
fn the_head_he_said_keeps_the_name_as_who_was_paid() {
    let h = books();
    let mut said = frame("chai wale", "q.n1", "gave", "kharcha");
    said["words"] = json!([{"key": "head", "value": "bijli"}]);
    let reply = say(&h, "chai wale ke haath bijli ka 500 kharcha bheja", &[said]);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::ShopExpense, "{card:#?}");
    assert!(boxed(card, "head").starts_with('h'), "{card:#?}");
    assert_eq!(boxed(card, "paid_to"), "chai wale", "{card:#?}");
    assert_eq!(boxed(card, "amount"), "500");
}

/// Two names and two numbers with no word for the entry: one list, and each line asks its type.
#[test]
fn list_lines_with_no_type_each_ask_it() {
    let h = books();
    let reply = say(
        &h,
        "akram 5000, arshad 3000",
        &[
            frame("akram", "q.n1", "none", ""),
            frame("arshad", "q.n2", "none", ""),
        ],
    );
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
    let list = reply.list.as_ref().expect("a list");
    assert_eq!(list.rows.len(), 2, "{list:#?}");
    for row in &list.rows {
        assert_eq!(row.card.action, DraftAction::Entry, "{list:#?}");
        assert_eq!(row.card.missing, ["type"], "{list:#?}");
        let question = row.card.question.as_ref().expect("the type question");
        assert!(question.choices.len() >= 2, "{question:#?}");
    }
    assert_eq!(boxed(&list.rows[0].card, "amount"), "5000");
    assert_eq!(boxed(&list.rows[1].card, "amount"), "3000");
}

/// The real-user gate of 11-12-2026: these were answered as reads, drafted as a new entry or
/// answered "not found" without the model. Each is the model's now.
#[test]
fn a_write_the_reader_does_not_understand_goes_to_the_model() {
    for text in [
        "akram sahab se 6000 ugrahi",
        "akram sarmaya jama",
        "عثمان نے گھر کے خرچ کے لیے 15 ہزار لیے",
        "safar ka 10 peti malta 18000 mein lahore wali dukan pe becha",
        "bagh wala maal mandi mein bech diya 5 peti 6000",
    ] {
        let h = books();
        let model = json!({
            "model": "openai/gpt-6-luna",
            "choices": [{"finish_reason": "stop", "message": {"role": "assistant",
                "content": "-"}}],
            "usage": {"prompt_tokens": 1, "completion_tokens": 1},
        });
        let (reply, requests) = h.ask(text, None, vec![model.clone(), model]);
        assert!(!requests.is_empty(), "{text:?}: {reply:#?}");
        assert!(reply.draft.is_none(), "{text:?}: {reply:#?}");
    }
}

/// "likhni hai" and "karni hai" ask to write: the card, with only what is missing.
#[test]
fn i_have_to_write_it_opens_the_card() {
    for (text, action, missing) in [
        (
            "wasooli likhni hai",
            DraftAction::Receipt,
            &["party", "amount"][..],
        ),
        (
            "karim ko adaigi karni hai",
            DraftAction::Payment,
            &["amount"][..],
        ),
    ] {
        let h = books();
        let (reply, requests) = h.ask(text, None, Vec::new());
        assert!(requests.is_empty(), "{text:?}");
        let card = card_of(&reply);
        assert_eq!(card.action, action, "{text:?}: {card:#?}");
        assert_eq!(card.missing, missing, "{text:?}: {card:#?}");
    }
}

/// The number the model calls the amount may be a whole value: a fruit rate comes only from the
/// word "rate".
#[test]
fn a_fruit_rate_is_never_taken_from_the_amount() {
    let text = "5 peti kinu 400 rate se ghar le gaye, kul 2000";
    let h = books();
    let mut said = frame("", "q.n3", "none", "phal");
    said["words"] = json!([{"key": "qty", "value": "q.n1"}, {"key": "rate", "value": "q.n2"}]);
    let reply = say(&h, text, &[said]);
    assert_eq!(boxed(card_of(&reply), "rate"), "400", "{reply:#?}");

    let h = books();
    let reply = say(
        &h,
        "5 peti kinu 2000 ke ghar le gaye hain",
        &[frame("", "q.n2", "none", "phal")],
    );
    assert_eq!(boxed(card_of(&reply), "rate"), "", "{reply:#?}");
}

/// "limit 50000" is the credit limit: no opening balance is made from it.
#[test]
fn a_limit_is_never_an_opening_balance() {
    let h = books();
    let mut said = frame("bilal", "q.n1", "none", "account");
    said["role"] = json!("buyer");
    let reply = say(&h, "naya gahak bilal banao, limit 50000", &[said]);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Account, "{card:#?}");
    assert_eq!(boxed(card, "opening_amount"), "", "{card:#?}");
    assert_eq!(boxed(card, "credit_limit"), "50000", "{card:#?}");
}

/// The money review's two cases: "pehle" beside a limit is no opening, and a limit the model gives
/// twice fills one box.
#[test]
fn a_limit_given_twice_or_beside_pehle_fills_only_the_limit() {
    for (text, amount) in [
        (
            "naya gahak bilal banao, limit 50000, pehle bhi aata tha",
            "q.n1",
        ),
        ("naya gahak bilal banao, limit 50000", "q.n1"),
    ] {
        let h = books();
        let mut said = frame("bilal", amount, "none", "account");
        said["role"] = json!("buyer");
        said["words"] = json!([{"key": "credit_limit", "value": "q.n1"}]);
        let reply = say(&h, text, &[said]);
        let card = card_of(&reply);
        assert_eq!(boxed(card, "opening_amount"), "", "{text}: {card:#?}");
        assert_eq!(boxed(card, "credit_limit"), "50000", "{text}: {card:#?}");
    }
}

/// "hisab likho" with an amount writes an entry: it is not a balance to set.
#[test]
fn hisab_likho_with_an_amount_goes_to_the_model() {
    let h = books();
    let reply = say(
        &h,
        "akram ka 5000 ka hisab likho",
        &[frame("akram", "q.n1", "none", "")],
    );
    assert_eq!(boxed(card_of(&reply), "amount"), "5000", "{reply:#?}");
}

/// Live gate RU-U01, RU-V28, RU-W06, RU-P08: a kind the message does not say is not taken from the
/// model, and a title after the name is dropped. The books decide, as with no kind.
#[test]
fn a_kind_he_did_not_say_is_left_to_the_books_and_a_title_is_dropped() {
    for (text, direction, kind) in [
        ("akram ke khate main 50k add krdo", "add", "alag_khata"),
        ("akram ko 5000 de diye hain", "gave", "adaigi"),
        ("akram ne 5000 ada kiye", "took", "adaigi"),
        ("akram ne 5000 diye", "took", "wasooli"),
        ("akram bhai ko 5000 de diye", "gave", ""),
    ] {
        let none = say(&books(), text, &[frame("akram", "q.n1", direction, "")]);
        let named = say(
            &books(),
            text,
            &[frame("akram bhai", "q.n1", direction, kind)],
        );
        let (none, named) = (card_of(&none), card_of(&named));
        assert_eq!(named.action, none.action, "{text}: {named:#?}");
        assert_eq!(boxed(named, "party"), boxed(none, "party"), "{text}");
        assert_eq!(
            boxed(named, "party"),
            format!("a{}", books().world.akram),
            "{text}"
        );
    }
    // "ne ada kiye" is the party paying us: a وصولی.
    let said = say(
        &books(),
        "akram ne 5000 ada kiye",
        &[frame("akram", "q.n1", "took", "adaigi")],
    );
    assert_eq!(card_of(&said).action, DraftAction::Receipt, "{said:#?}");
    // The words he did say still name the kind.
    let said = say(
        &books(),
        "alag khate me 5000 jama kiye",
        &[frame("", "q.n1", "add", "alag_khata")],
    );
    assert!(
        matches!(
            card_of(&said).action,
            DraftAction::KhataIn | DraftAction::KhataOut
        ),
        "{said:#?}"
    );
}

/// Live gate RU-N16: a phone number he typed is a number of the message the model may point to.
#[test]
fn a_phone_number_he_typed_goes_in_its_box() {
    let h = books();
    let mut said = frame("naveed", "", "none", "account");
    said["role"] = json!("buyer");
    said["words"] = json!([{"key": "phone1", "value": "q.n1"}]);
    let reply = say(&h, "grahak naveed 0300-4455667 ka khata khol do", &[said]);
    assert_eq!(
        boxed(card_of(&reply), "phone1"),
        "0300-4455667",
        "{reply:#?}"
    );
}

/// Live gate RU-T02 and RU-S06: a new trip named in a word of its own, and fruit a person took
/// told by its item.
#[test]
fn a_new_trip_name_and_a_fruit_item_are_read_from_the_words() {
    let h = books();
    let mut said = frame("", "", "none", "safar");
    said["step"] = json!("new");
    said["words"] = json!([{"key": "trip", "value": "multan"}]);
    let reply = say(&h, "naya market safar banao multan", &[said]);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::TripNew, "{card:#?}");
    assert_eq!(boxed(card, "market"), "multan", "{card:#?}");

    let h = books();
    let mut said = frame("B", "", "none", "");
    said["words"] = json!([{"key": "item", "value": "malta"}]);
    let reply = say(&h, "B ke ghar 2 peti malta bhej di", &[said]);
    // Fruit a partner took: the card is the fruit card, and the name is the partner.
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Fruit, "{card:#?}");
    assert!(!boxed(card, "partner").is_empty(), "{card:#?}");
}

/// Live gate RU-K12, RU-N29, RU-T02: a reason, a city, a market and the partners' shares he said
/// are in their boxes. (The phone is in `a_phone_number_he_typed_goes_in_its_box`, the item, the
/// pieces and the packing in `draft_engine_c`.)
#[test]
fn the_reason_the_city_the_market_and_the_shares_he_said_reach_their_boxes() {
    // A reason, typed as he typed it.
    let h = books();
    let mut said = frame("B", "q.n1", "took", "kharcha");
    said["words"] = json!([{"key": "reason", "value": "ghar ke liye"}]);
    let reply = say(&h, "B ne ghar ke liye 5000 liye", &[said]);
    assert_eq!(
        boxed(card_of(&reply), "reason"),
        "ghar ke liye",
        "{reply:#?}"
    );

    // A city that is in the books.
    let h = books();
    masters::save(
        &h.world.env.ctx,
        &h.world.owner,
        &MasterInput::City(CityInput {
            id: None,
            version: None,
            code: String::new(),
            name_ur: "اسلام آباد".into(),
            name_en: "Islamabad".into(),
            confirmed_rules_words: Vec::new(),
        }),
    )
    .ok();
    let mut said = frame("shahid", "", "none", "account");
    said["role"] = json!("buyer");
    said["words"] = json!([{"key": "city", "value": "islamabad"}]);
    let reply = say(&h, "buyer shahid islamabad wala add kar dena", &[said]);
    assert!(!boxed(card_of(&reply), "city").is_empty(), "{reply:#?}");

    // A market, and shares for two of the three partners.
    let h = books();
    let mut said = frame("", "", "none", "safar");
    said["step"] = json!("new");
    said["words"] = json!([{"key": "market", "value": "multan"},
        {"key": "partner", "value": "A"}, {"key": "share", "value": "q.n1"}]);
    let reply = say(&h, "naya safar multan A 60 B 40", &[said]);
    let card = card_of(&reply);
    assert_eq!(boxed(card, "market"), "multan", "{card:#?}");
    assert_eq!(boxed(card, "shares"), "custom", "{card:#?}");
    assert_eq!(boxed(card, "p1_share"), "60", "{card:#?}");
    assert_eq!(boxed(card, "p2_share"), "40", "{card:#?}");
}

/// Live gate RU-N35: "udhar wala naya banda Rafiq" is a person of ادھار رقم, whatever the model
/// calls it.
#[test]
fn an_udhar_wala_new_person_is_a_person_of_money_lent() {
    let h = books();
    let mut said = frame("Rafiq", "", "none", "account");
    said["role"] = json!("buyer");
    let reply = say(&h, "udhar wala naya banda Rafiq add kar lo", &[said]);
    assert_eq!(
        card_of(&reply).action,
        DraftAction::MoneyLentPerson,
        "{reply:#?}"
    );
}

/// Plan 114 18.5, live gate 1 (V15): his own words "kaat lo" tick a seller's advance taken off what
/// he is owed, and the model's own tick with no such word stays off.
#[test]
fn cut_words_tick_a_sellers_advance() {
    let h = model_books();
    let mut said = frame("rahim", "q.n1", "add", "peshgi");
    said["words"] = json!([{"key": "take_off_balance", "value": "true"}]);
    let reply = say(
        &h,
        "rahim ko 40 hazar peshgi pichle baqaye se kaat lo",
        &[said],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Advance);
    assert_eq!(boxed(card, "take_off_balance"), "true");
    // Without his words the box stays off, whatever the model says.
    let mut said = frame("rahim", "q.n1", "add", "peshgi");
    said["words"] = json!([{"key": "take_off_balance", "value": "true"}]);
    let reply = say(&h, "rahim ko 40 hazar peshgi", &[said]);
    assert_eq!(boxed(card_of(&reply), "take_off_balance"), "false");
}

/// A kind with no word of its own in the message is no kind: the books decide, and a buyer's money
/// with no way is asked (live gate 1, K29 and S14 went wrong this way).
#[test]
fn a_kind_the_message_does_not_say_leaves_the_decision_to_the_books() {
    let h = model_books();
    let reply = say(
        &h,
        "akram 5000",
        &[frame("akram", "q.n1", "none", "peshgi")],
    );
    assert_eq!(card_of(&reply).action, DraftAction::Entry);
    let reply = say(
        &h,
        "akram 5000",
        &[frame("akram", "q.n1", "none", "sarmaya")],
    );
    assert_eq!(card_of(&reply).action, DraftAction::Entry);
}

/// "akram ne 5000 liye" is money that went out of the shop, whatever way the model wrote.
#[test]
fn money_a_name_took_goes_out_even_when_the_model_wrote_it_the_other_way() {
    let h = model_books();
    let reply = say(
        &h,
        "akram ne 5000 liye",
        &[frame("akram", "q.n1", "took", "")],
    );
    assert_eq!(card_of(&reply).action, DraftAction::Advance);
}

/// A line that is a bill, beside lines of money in and out, is not read by the app with the kind of
/// the others: the model has the whole message (live gate 1, M05).
#[test]
fn a_bill_beside_other_lines_is_left_to_the_model() {
    let h = books();
    let mut bill = frame("bijli bill", "q.n3", "none", "kharcha");
    bill["words"] = json!([{"key": "head", "value": "bijli"}]);
    let model = json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function", "function": {
                "name": "prepare_entry",
                "arguments": json!({"entries": [
                    frame("akram", "q.n1", "took", "wasooli"),
                    frame("rahim", "q.n2", "gave", "peshgi"),
                    bill,
                ]}).to_string()}}]}}],
        "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
    });
    let (reply, requests) = h.ask(
        "akram 5000 wasooli, rahim ko 10000 peshgi aur bijli bill 800",
        None,
        vec![model],
    );
    assert_eq!(requests.len(), 1, "the model was asked");
    let list = reply.list.as_ref().expect("a list");
    let actions: Vec<DraftAction> = list.rows.iter().map(|r| r.card.action).collect();
    assert_eq!(
        actions,
        [
            DraftAction::Receipt,
            DraftAction::Advance,
            DraftAction::ShopExpense
        ]
    );
}

/// Live gate 1 (E18, E19, G03): the words that change a saved entry send the model to find it first,
/// and a garden named with "wala" is no change.
#[test]
fn the_earlier_entry_and_adding_into_one_are_changes_and_a_garden_is_not() {
    use mandi_assistant::draft::hear::says_edit;
    for text in [
        "ans ki pichli wasooli 5000 kar do",
        "ans ki pichli wasooli 5000 karo",
        "ans ki wasooli mein 2000 aur jor do",
        "ans ki wasooli mein 2000 jod do",
        "ans ki wasooli mein 2000 add kar do",
    ] {
        assert!(says_edit(text), "{text}");
    }
    for text in [
        "ans ki wasooli 5000",
        "pump wala bagh ki qist 50000",
        "پومپ والے باغ پر سپرے کا خرچہ 3000",
        "ans ki pichli wasooli kitni thi",
    ] {
        assert!(!says_edit(text), "{text}");
    }
}

fn lent_person(h: &Harness, ur: &str, en: &str) -> i64 {
    let input = AccountInput {
        id: None,
        version: None,
        account_type: AccountType::MoneyLent,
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

/// Live gate 1 (L08): "tankhwah se kaat lo" on money lent coming back is the salary way, though the
/// card's default is cash; with no such word the default stays.
#[test]
fn a_word_of_pay_changes_the_default_way_of_a_return_to_salary() {
    let h = model_books();
    lent_person(&h, "سعید", "Saeed");
    let reply = say(
        &h,
        "saeed ki tankhwah se 5000 kaat lo udhar wale",
        &[frame("saeed", "q.n1", "took", "")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::MoneyLentReturn, "{card:#?}");
    assert_eq!(boxed(card, "mode"), "salary");
    let reply = say(
        &h,
        "saeed ne 5000 udhar wapis kiye",
        &[frame("saeed", "q.n1", "took", "")],
    );
    assert_eq!(boxed(card_of(&reply), "mode"), "cash");
}

/// A model reply that calls `prepare_entry` with these frames.
/// A reply of the model in words only.
fn text_reply() -> Value {
    json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "stop", "message": {"role": "assistant",
            "content": "-"}}],
        "usage": {"prompt_tokens": 1, "completion_tokens": 1},
    })
}

fn heard(frames: &[Value]) -> Value {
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

/// Break run V01, M03: "3000 nahi 4000" takes the 3000 back, whichever number the model names.
#[test]
fn a_number_he_took_back_is_no_amount_and_the_next_one_is() {
    let h = model_books();
    for amount in ["q.n1", "q.n2"] {
        let reply = say(
            &h,
            "akram ko peshgi 3000, nahi ruko 4000",
            &[frame("akram", amount, "gave", "peshgi")],
        );
        let card = card_of(&reply);
        assert_eq!(card.action, DraftAction::Advance, "{amount}");
        assert_eq!(boxed(card, "amount"), "4000", "{amount}");
    }
    // The model made an entry for each of the two numbers: one remains.
    let reply = say(
        &h,
        "akram ko peshgi 3000, nahi ruko 4000",
        &[
            frame("akram", "q.n1", "gave", "peshgi"),
            frame("akram", "q.n2", "gave", "peshgi"),
        ],
    );
    assert_eq!(boxed(card_of(&reply), "amount"), "4000");
    // In a list the taken back number of one line is gone and the other lines stay.
    let reply = say(
        &h,
        "akram se 5000, arshad se 3000 nahi 4000 wasooli",
        &[
            frame("akram", "q.n1", "took", "wasooli"),
            frame("arshad", "q.n2", "took", "wasooli"),
        ],
    );
    let list = reply.list.as_ref().expect("a list");
    let amounts: Vec<&str> = list
        .rows
        .iter()
        .map(|row| boxed(&row.card, "amount"))
        .collect();
    assert_eq!(amounts, ["5000", "4000"]);
}

/// Break run G04, G01 (G1): an amount he said that is in no box of a card is never saved over. The
/// model is told, and the card the second call makes has it.
#[test]
fn an_amount_in_no_entry_sends_the_model_back() {
    let h = model_books();
    // An amount in no box and no line given back is refused: the model is told once.
    let text = "akram ko 5000 diye 3000 bhi";
    let (reply, requests) = h.ask(
        text,
        None,
        vec![
            heard(&[frame("akram", "q.n1", "gave", "")]),
            heard(&[
                frame("akram", "q.n1", "gave", ""),
                frame("akram", "q.n2", "gave", ""),
            ]),
        ],
    );
    assert_eq!(requests.len(), 2, "the model was told once: {reply:#?}");
    assert!(requests[1].to_string().contains("3000"), "{}", requests[1]);
    // Money he says is for later is no entry: "3000 baad mein" is a part not done, so the message
    // is a mixed one and gets no card, not even for the 5,000 (lead, plan B). The model answers in
    // words.
    let (reply, _) = h.ask(
        "akram ko 5000 diye 3000 baad mein",
        None,
        vec![
            heard(&[frame("akram", "q.n1", "gave", "")]),
            heard(&[
                frame("akram", "q.n1", "gave", ""),
                frame("akram", "q.n2", "gave", ""),
            ]),
            text_reply(),
        ],
    );
    assert!(
        reply.draft.is_none() && reply.list.is_none(),
        "no card for a part that is for later: {reply:#?}"
    );
    // A line of the message the model left out is given back to the owner, not lost: the list
    // holds the row and the line, and the model is not called again.
    let text = "akram ko 5000 diye aur arshad ko 3000 diye";
    let (reply, requests) = h.ask(
        text,
        None,
        vec![heard(&[frame("akram", "q.n1", "gave", "")])],
    );
    assert_eq!(requests.len(), 1);
    let list = reply.list.as_ref().expect("a list");
    assert_eq!(list.rows.len(), 1);
    assert!(
        list.unread.iter().any(|line| line.contains("3000")),
        "{list:#?}"
    );
    // A card that holds every amount needs no second call.
    let reply = say(
        &h,
        "akram ko 5000 diye",
        &[frame("akram", "q.n1", "gave", "")],
    );
    card_of(&reply);
}

/// Break run K04, N05, W03, L04 (G3): it was not done, must not be done, or he asks "how much". The
/// model's entry is refused, and no card is made.
#[test]
fn a_thing_not_done_or_a_how_much_question_makes_no_card() {
    let h = model_books();
    for text in [
        "bijli ka bill abhi nahi diya, 3000 baaki hai",
        "akram ne kitne diye 5000?",
        "akram ko 5000 nahi diye",
    ] {
        let (reply, requests) = h.ask(
            text,
            None,
            vec![heard(&[frame("akram", "q.n1", "gave", "")])],
        );
        assert!(
            reply.draft.is_none() && reply.list.is_none(),
            "{text}: {reply:#?}"
        );
        assert!(
            requests
                .get(1)
                .is_some_and(|r| r.to_string().contains("no entry")),
            "{text}: the model was told"
        );
    }
}

/// Live gate M09, M15: a party named twice keeps each amount with its own line, and one amount said
/// for every row of one line is every row's amount.
#[test]
fn a_party_named_twice_and_equal_amounts_for_all_keep_their_amounts() {
    let h = model_books();
    let reply = say(
        &h,
        "akram 1000, arshad 2000, akram 3000 wasooli hui",
        &[
            frame("akram", "q.n1", "took", "wasooli"),
            frame("arshad", "q.n2", "took", "wasooli"),
            frame("akram", "q.n3", "took", "wasooli"),
        ],
    );
    let list = reply.list.as_ref().expect("a list");
    let amounts: Vec<&str> = list
        .rows
        .iter()
        .map(|row| boxed(&row.card, "amount"))
        .collect();
    assert_eq!(amounts, ["1000", "2000", "3000"]);
    let reply = say(
        &h,
        "akram aur arshad se 5000 5000 wasooli",
        &[
            frame("akram", "q.n1", "took", "wasooli"),
            frame("arshad", "q.n2", "took", "wasooli"),
        ],
    );
    let list = reply.list.as_ref().expect("a list");
    let amounts: Vec<&str> = list
        .rows
        .iter()
        .map(|row| boxed(&row.card, "amount"))
        .collect();
    assert_eq!(amounts, ["5000", "5000"]);
}

/// Money review: "ne ... diye" is money in only when nothing but a kind word stands between, and
/// an installment or a bill he paid is never read as money that came in.
#[test]
fn money_paid_for_something_is_never_read_as_money_that_came_in() {
    let h = model_books();
    let mut said = frame("akram", "q.n1", "gave", "");
    said["words"] = json!([]);
    // A bill he paid: the way stays what the model said (out).
    let reply = say(&h, "akram ne bijli ka bill 5000 diya", &[said]);
    assert_ne!(card_of(&reply).action, DraftAction::Receipt);
}

/// Break run N01: "gahak banao, nahi nahi seller banao" is a seller, whatever the model first said.
#[test]
fn the_role_he_settled_on_after_a_nahi_is_the_kind_of_the_new_account() {
    let h = model_books();
    let mut said = frame("rashid", "", "none", "account");
    said["role"] = json!("buyer");
    let reply = say(
        &h,
        "naya gahak Rashid banao, nahi nahi seller banao, Rashid Lahore",
        &[said],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Account, "{card:#?}");
    assert_eq!(boxed(card, "kind"), "seller");
}

/// Break run S08: fruit a partner took ("usman ke liye 2 peti aam ... 1500 rate") is the fruit card
/// of the partner, even when the model called it a change of a sale.
#[test]
fn fruit_with_a_partner_name_is_fruit_taken_never_a_sale_or_a_change() {
    for (kind, entry, step) in [("", "r1", ""), ("", "", "sale"), ("phal", "bikri", "")] {
        let h = books();
        let mut said = frame("B", "", "none", kind);
        said["entry"] = json!(entry);
        said["step"] = json!(step);
        said["words"] = json!([{"key": "item", "value": "malta"}]);
        let reply = say(
            &h,
            "B ke liye 2 peti malta al rehman dukan se 1500 rate",
            &[said],
        );
        let card = card_of(&reply);
        assert_eq!(
            card.action,
            DraftAction::Fruit,
            "{kind}/{entry}/{step}: {card:#?}"
        );
        assert!(!boxed(card, "partner").is_empty(), "{card:#?}");
    }
}

/// Break run V02: "25 hazar 500" is one amount, 25,500, and the card holds all of it.
#[test]
fn an_amount_of_hazar_and_hundreds_is_one_amount_in_the_box() {
    let h = model_books();
    let said = frame("akram", "q.n1", "gave", "peshgi");
    let reply = say(&h, "akram ke khate mein 25 hazar 500 jama karo", &[said]);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Advance, "{card:#?}");
    assert_eq!(boxed(card, "amount"), "25500", "{card:#?}");
}

/// Break run T04 (PRD FR-12.29): "aadha aadha" on a new trip is 50 and 50 between the two partners
/// named. With none named and more than two partners in the firm, no share is made up.
#[test]
fn aadha_aadha_is_fifty_fifty_between_the_two_partners_named() {
    let h = books();
    let mut said = frame("", "", "none", "safar");
    said["step"] = json!("new");
    said["words"] = json!([{"key": "market", "value": "multan"}]);
    let reply = say(&h, "naya safar multan A aur B aadha aadha", &[said]);
    let card = card_of(&reply);
    assert_eq!(boxed(card, "market"), "multan", "{card:#?}");
    assert_eq!(boxed(card, "shares"), "custom", "{card:#?}");
    assert_eq!(boxed(card, "p1_share"), "50", "{card:#?}");
    assert_eq!(boxed(card, "p2_share"), "50", "{card:#?}");
    assert_eq!(boxed(card, "p3_share"), "0", "{card:#?}");
    // None named, three partners in the firm: the shares are not made up.
    let h = books();
    let mut said = frame("", "", "none", "safar");
    said["step"] = json!("new");
    said["words"] = json!([{"key": "market", "value": "multan"}]);
    let reply = say(&h, "naya safar multan aadha aadha", &[said]);
    let card = card_of(&reply);
    assert_ne!(boxed(card, "p1_share"), "50", "{card:#?}");
}

/// Live gate RU-N33, RU-T22 and the default shares (FR-12.29): "munshi rakh lo naya amla" is a new
/// member of the staff, a market is no "naya safar", and a new trip takes the default shares with
/// no question.
#[test]
fn staff_a_market_and_the_default_shares_of_a_new_trip() {
    let h = model_books();
    let mut said = frame("akram", "", "none", "item");
    said["words"] = json!([{"key": "staff", "value": "munshi"}]);
    let reply = say(&h, "akram ko munshi rakh lo naya amla", &[said]);
    assert_eq!(card_of(&reply).action, DraftAction::Staff, "{reply:#?}");

    let h = model_books();
    let mut said = frame("", "", "none", "safar");
    said["step"] = json!("new");
    said["words"] = json!([{"key": "trip", "value": "naya safar"},
        {"key": "city", "value": "karachi"}, {"key": "reason", "value": "note: zafar jayega"}]);
    let reply = say(&h, "naya safar karachi ke liye note: zafar jayega", &[said]);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::TripNew, "{card:#?}");
    assert_eq!(boxed(card, "market"), "karachi", "{card:#?}");
    assert_eq!(boxed(card, "shares"), "default", "{card:#?}");
    assert!(!boxed(card, "p1_share").is_empty(), "{card:#?}");
    assert!(card.missing.is_empty(), "{:?}", card.missing);
}

/// Live break gate BK-M05: three parts joined by "aur", one amount in each. A name the books do not
/// hold (a misspelling) keeps its amount, because the one part with that amount is its own.
#[test]
fn parts_joined_by_aur_keep_their_amounts_even_with_a_name_the_books_lack() {
    let h = books();
    let reply = say(
        &h,
        "akram se 3000 wasooli aur eshan ko 6000 adaigi aur arshad se 700 wasooli",
        &[
            frame("akram", "q.n1", "took", "wasooli"),
            frame("eshan", "q.n2", "gave", "adaigi"),
            frame("arshad", "q.n3", "took", "wasooli"),
        ],
    );
    let list = reply.list.as_ref().expect("a list");
    assert_eq!(list.rows.len(), 3, "{list:#?}");
    assert_eq!(boxed(&list.rows[0].card, "amount"), "3000", "{list:#?}");
    assert_eq!(boxed(&list.rows[1].card, "amount"), "6000", "{list:#?}");
    assert_eq!(boxed(&list.rows[2].card, "amount"), "700", "{list:#?}");
}

/// Live gate batch 3 (G03, W28): a garden's cost has the shape of an edit and is none; "pura baqaya
/// wasool ho gaya" fills the amount from the balance, as the screen's button does.
#[test]
fn a_garden_cost_and_a_whole_balance_received() {
    let h = model_books();
    let mut cost = frame("پومپ", "q.n1", "none", "");
    cost["step"] = json!("cost");
    cost["words"] =
        json!([{"key": "garden", "value": "پومپ والے باغ"}, {"key": "reason", "value": "سپرے"}]);
    // One model call only: the app never sends this back as a change of a saved entry.
    let reply = say(&h, "پومپ والے باغ پر سپرے کا خرچہ 3000", &[cost]);
    assert_ne!(reply.outcome, AskOutcome::Error, "{reply:#?}");

    let h = model_books();
    let reply = say(
        &h,
        "akram ka pura baqaya wasool ho gaya",
        &[frame("akram", "", "took", "wasooli")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt, "{card:#?}");
    // The amount is filled by the button of the screen, never left for him to type.
    assert!(!boxed(card, "amount").is_empty(), "{card:#?}");
}
