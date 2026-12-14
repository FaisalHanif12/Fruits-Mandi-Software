//! Plan 114 Section 18 and 18.5, the batch of 12-12-2026: the kind he named picks the record of that
//! kind, a misspelt name is asked as "کیا مطلب X؟", the cut from the old balance is the tick, "baqi
//! kal" is no day, and a list reads the same amount or the same name twice. Every frame below is one
//! the live model wrote (BK-S02, BK-A01, BK-A03, BK-A05, BK-V04, BK-M02, RU-M09, RU-M15, RU-M16).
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
use mandi_assistant::draft::{AssistantDraftAnswerInput, DraftAction, DraftCard, engine};
use mandi_services::ServiceError;
use mandi_services::accounts;
use mandi_services::core::accounts::{AccountInput, AccountType};
use mandi_services::core::error::{ErrorCode, ErrorValue};
use mandi_services::core::khata::KhataCreateInput;
use mandi_services::khata;
use serde_json::{Value, json};

/// An الگ کھاتہ.
fn khata_of(h: &Harness, ur: &str, en: &str) -> i64 {
    let mut words: Vec<String> = Vec::new();
    for _ in 0..4 {
        let input = KhataCreateInput {
            name_ur: ur.into(),
            name_en: en.into(),
            note: None,
            confirmed_rules_words: words.clone(),
        };
        match khata::create(&h.world.env.ctx, &h.world.owner, &input) {
            Ok(saved) => return saved.account.id,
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
    panic!("the spelling of {en} was never confirmed")
}

fn account(h: &Harness, kind: AccountType, ur: &str, en: &str) -> i64 {
    if kind == AccountType::Other {
        return khata_of(h, ur, en);
    }
    let mut words: Vec<String> = Vec::new();
    for _ in 0..4 {
        let input = AccountInput {
            id: None,
            version: None,
            account_type: kind,
            control_id: None,
            code: String::new(),
            name_ur: ur.into(),
            name_en: en.into(),
            confirmed_rules_words: words.clone(),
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
        match accounts::save(&h.world.env.ctx, &h.world.owner, &input) {
            Ok(saved) => return saved.id,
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
    panic!("the spelling of {en} was never confirmed")
}

/// The books of the batch: buyers, sellers, an الگ کھاتہ named like a buyer (Ans), and a seller named
/// like a partner (Partner B).
struct Books {
    h: Harness,
    ids: std::collections::HashMap<&'static str, i64>,
}

fn books() -> Books {
    let h = Harness::day();
    h.runtime.set_local(true);
    let mut ids = std::collections::HashMap::new();
    for (key, kind, ur, en) in [
        ("haroon", AccountType::Buyer, "ہارون", "Haroon"),
        ("mani", AccountType::Buyer, "مانی", "Mani"),
        ("noman", AccountType::Buyer, "نعمان", "Noman"),
        ("abdul", AccountType::Buyer, "عبدالرحمن", "Abdul Rehman"),
        ("ans", AccountType::Buyer, "انس", "Ans"),
        ("ans_khata", AccountType::Other, "انس", "Ans"),
        ("faisal", AccountType::Seller, "فیصل", "Faisal"),
        ("adnan", AccountType::Seller, "عدنان", "Adnan"),
        ("ehsan", AccountType::Seller, "احسان", "Ehsan"),
        ("partner_b", AccountType::Seller, "ب", "Partner B"),
    ] {
        ids.insert(key, account(&h, kind, ur, en));
    }
    Books { h, ids }
}

fn model(frames: Vec<Value>) -> Value {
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

fn frame(who: &str, amount: &str, direction: &str, kind: &str) -> Value {
    json!({"who": who, "amount": amount, "direction": direction, "kind": kind,
        "step": "", "role": "", "date": "", "entry": "", "words": []})
}

fn with(mut frame: Value, key: &str, value: Value) -> Value {
    frame[key] = value;
    frame
}

fn say(h: &Harness, text: &str, frames: Vec<Value>) -> AskReply {
    h.ask(text, None, vec![model(frames)]).0
}

fn card_of(reply: &AskReply) -> &DraftCard {
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
    reply.draft.as_ref().expect("a card")
}

fn boxed<'a>(card: &'a DraftCard, key: &str) -> &'a str {
    card.fields
        .iter()
        .find(|f| f.key == key)
        .map_or("", |f| f.text.as_str())
}

fn rows_of(reply: &AskReply) -> Vec<&DraftCard> {
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
    reply
        .list
        .as_ref()
        .expect("a list")
        .rows
        .iter()
        .map(|row| &row.card)
        .collect()
}

/// BK-S02, BK-A01, BK-A03, BK-A05, BK-V04: the kind he named picks the record, the words say the
/// way, a new khata is made when it is asked, and the cut is the tick.
#[test]
fn the_named_kind_picks_the_record_and_his_words_set_the_way() {
    let b = books();
    // "adnan ne 50 hazar sarmaya nikala": the partner, never the seller of the same name.
    let reply = say(
        &b.h,
        "partner b ne 50 hazar sarmaya nikala",
        vec![frame("partner b", "q.n1", "gave", "sarmaya")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::CapitalOut, "{card:#?}");
    assert!(boxed(card, "partner").starts_with('s'), "{card:#?}");

    // "ans ke alag khate se 3000 nikale": the khata of Ans, out, with no question of which Ans.
    let mut said = with(
        frame("ans", "", "none", "alag_khata"),
        "role",
        json!("khata"),
    );
    said["words"] = json!([{"key": "amount", "value": "q.n1"}]);
    let reply = say(&b.h, "ans ke alag khate se 3000 nikale", vec![said]);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::KhataOut, "{card:#?}");
    assert_eq!(
        boxed(card, "khata"),
        format!("a{}", b.ids["ans_khata"]),
        "{card:#?}"
    );
    assert_eq!(boxed(card, "amount"), "3000");

    // BK-A01: the model said "took" for money taken OUT. His word "nikale" says out and wins.
    let wrong_way = with(
        frame("ans", "q.n1", "took", "alag_khata"),
        "role",
        json!("khata"),
    );
    let reply = say(&b.h, "ans ke alag khate se 3000 nikale", vec![wrong_way]);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::KhataOut, "{card:#?}");
    assert_eq!(boxed(card, "amount"), "3000");

    // "alag khate main ans ke 8000 aaye kiraye ki wajah se": the same khata, in.
    let mut said = with(
        frame("ans", "q.n1", "took", "alag_khata"),
        "role",
        json!("khata"),
    );
    said["words"] = json!([{"key": "reason", "value": "kiraye ki wajah se"}]);
    let reply = say(
        &b.h,
        "alag khate main ans ke 8000 aaye kiraye ki wajah se",
        vec![said],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::KhataIn, "{card:#?}");
    assert_eq!(
        boxed(card, "khata"),
        format!("a{}", b.ids["ans_khata"]),
        "{card:#?}"
    );
    assert!(card.missing.is_empty(), "{card:#?}");

    // "ek alag khata banao naam Zameen": a new khata, the model gave no step.
    let said = with(
        frame("Zameen", "", "none", "alag_khata"),
        "role",
        json!("khata"),
    );
    let reply = say(&b.h, "ek alag khata banao naam Zameen", vec![said]);
    assert_eq!(card_of(&reply).action, DraftAction::Khata, "{reply:#?}");

    // "faisal ko 5000 peshgi, pichle baqaye mein se kat jaye": for a seller the cut is set, and the
    // words are no reason (a buyer has no tick: see `the_cut_is_ticked_for_a_seller_never_for_a_buyer`).
    let mut said = frame("faisal", "q.n1", "none", "peshgi");
    said["words"] = json!([{"key": "reason", "value": "pichle baqaye mein se kat jaye"}]);
    let reply = say(
        &b.h,
        "faisal ko 5000 peshgi, pichle baqaye mein se kat jaye",
        vec![said],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Advance, "{card:#?}");
    assert_eq!(boxed(card, "take_off_balance"), "true", "{card:#?}");
    assert_eq!(boxed(card, "reason"), "", "{card:#?}");
}

/// Umar 12-12-2026, BK-Y01 to BK-Y05: a misspelt name is never picked and never a bare "not found":
/// the card is filled and one question "کیا مطلب X؟" has the closest name first, only of the right
/// side. With no close name at all, it is "not found".
#[test]
fn a_misspelt_name_asks_what_he_meant_with_the_closest_first() {
    let b = books();
    // One close buyer.
    let reply = say(
        &b.h,
        "haron se 5k wasooli",
        vec![frame("haron", "q.n1", "took", "wasooli")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt, "{card:#?}");
    assert_eq!(boxed(card, "amount"), "5000");
    assert_eq!(boxed(card, "party"), "", "never picked alone: {card:#?}");
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "party")
        .expect("asks");
    assert_eq!(question.ask, "assistant-ask-meant", "{card:#?}");
    assert_eq!(question.choices[0].value, format!("a{}", b.ids["haroon"]));

    // Two close sellers: still "what did you mean", the closest first, and no buyer among them.
    let reply = say(
        &b.h,
        "adsan ko 5000 adaigi",
        vec![frame("adsan", "q.n1", "gave", "adaigi")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Payment, "{card:#?}");
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "party")
        .expect("asks");
    assert_eq!(question.ask, "assistant-ask-meant", "{card:#?}");
    let values: Vec<&str> = question.choices.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(values[0], format!("a{}", b.ids["adnan"]), "{values:?}");
    assert!(
        values.contains(&format!("a{}", b.ids["ehsan"]).as_str()),
        "{values:?}"
    );
    assert!(values.len() <= 4, "{values:?}");
    assert!(
        !values.contains(&format!("a{}", b.ids["haroon"]).as_str()),
        "{values:?}"
    );

    // A name no one is close to: "not found" and no names.
    let reply = say(
        &b.h,
        "kamraan ko 5000 adaigi",
        vec![frame("kamraan", "q.n1", "gave", "adaigi")],
    );
    let card = card_of(&reply);
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "party")
        .expect("asks");
    assert_eq!(question.ask, "assistant-ask-not-found", "{card:#?}");
    assert!(question.choices.is_empty(), "{card:#?}");
}

/// BK-M02, RU-M16: "baqi kal" and "pehle ... phir" are no day, and a role word beside a name is
/// dropped. (RU-M09 and RU-M15, the same amount or name twice, are `backend`'s.)
#[test]
fn a_list_takes_story_words_for_no_day_and_drops_a_role_word() {
    let b = books();
    let reply = say(
        &b.h,
        "bhai aaj ka hisab likh lo: pehle noman ne 2000 diye, phir bijli wale ko 1200 diye, baqi kal",
        vec![
            with(
                frame("noman", "q.n1", "took", "wasooli"),
                "date",
                json!("aaj"),
            ),
            with(
                frame("bijli wale", "q.n2", "gave", "adaigi"),
                "date",
                json!("aaj"),
            ),
        ],
    );
    for card in rows_of(&reply) {
        assert!(!card.missing.contains(&"date".to_owned()), "{card:#?}");
    }

    let reply = say(
        &b.h,
        "faisal ko 500 diye\nehsan ko 600 diye\nadnan beopari ko 700 diye",
        vec![
            frame("faisal", "q.n1", "gave", "adaigi"),
            frame("ehsan", "q.n2", "gave", "adaigi"),
            frame("adnan beopari", "q.n3", "gave", "adaigi"),
        ],
    );
    let rows = rows_of(&reply);
    assert_eq!(rows.len(), 3, "{reply:#?}");
    assert_eq!(
        boxed(rows[2], "party"),
        format!("a{}", b.ids["adnan"]),
        "{reply:#?}"
    );
}

/// The lead 12-12-2026: a partner with no way written never opens a card unasked: one question,
/// "capital put in, or money taken?", with his name and the amount filled; the answer makes the card.
#[test]
fn a_partner_with_no_way_asks_capital_in_or_money_taken() {
    let b = books();
    world::new_partner(&b.h.world.env, &b.h.world.owner, "عثمان", "Usman");
    let reply = say(&b.h, "usman 5000", vec![frame("usman", "q.n1", "none", "")]);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Entry, "{card:#?}");
    assert_eq!(boxed(card, "amount"), "5000", "{card:#?}");
    assert!(boxed(card, "party").starts_with('s'), "{card:#?}");
    assert_eq!(card.missing, ["type"], "{card:#?}");
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "type")
        .expect("asks the type");
    let values: Vec<&str> = question.choices.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(values, ["capital_in", "personal_expense"], "{card:#?}");

    for (choice, action) in [
        ("capital_in", DraftAction::CapitalIn),
        ("personal_expense", DraftAction::PersonalExpense),
    ] {
        let reply = say(&b.h, "usman 5000", vec![frame("usman", "q.n1", "none", "")]);
        let chosen = answer(&b.h, &reply, "type", choice);
        assert_eq!(chosen.action, action, "{chosen:#?}");
        assert!(boxed(&chosen, "partner").starts_with('s'), "{chosen:#?}");
        assert_eq!(boxed(&chosen, "amount"), "5000", "{chosen:#?}");
    }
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

/// RU-M17: "faraz wali hata do" takes the row of a name that is in no book off the list: it is no
/// cancel of an entry.
#[test]
fn a_row_of_a_name_in_no_book_is_taken_off_the_list_by_its_name() {
    let b = books();
    let first = say(
        &b.h,
        "mani ki 5000 wasooli, haroon ki 3000, faraz ki 500",
        vec![
            frame("mani", "q.n1", "took", "wasooli"),
            frame("haroon", "q.n2", "took", "wasooli"),
            frame("faraz", "q.n3", "took", "wasooli"),
        ],
    );
    assert_eq!(rows_of(&first).len(), 3, "{first:#?}");
    let (after, requests) = b.h.ask(
        "faraz wali hata do",
        Some(&first.conversation_id),
        Vec::new(),
    );
    assert!(requests.is_empty(), "no model call");
    let rows = rows_of(&after);
    assert_eq!(rows.len(), 2, "{after:#?}");
    assert_eq!(boxed(rows[0], "amount"), "5000");
    assert_eq!(boxed(rows[1], "amount"), "3000");
}

/// BK-W04: a name that is a seller and a partner, said for a وصولی: the wrong-side question carries
/// the partner's button, which makes his entry.
#[test]
fn a_seller_who_is_a_partner_offers_the_partner_on_the_wrong_side() {
    let b = books();
    let reply = say(
        &b.h,
        "partner b se 5000 wasooli",
        vec![frame("partner b", "q.n1", "took", "wasooli")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt, "{card:#?}");
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "party")
        .expect("asks");
    assert_eq!(question.ask, "assistant-ask-wrong-side", "{card:#?}");
    let partner = question
        .choices
        .iter()
        .find(|c| c.value.starts_with('s'))
        .expect("the partner's button");
    let chosen = answer(&b.h, &reply, "party", &partner.value);
    assert_eq!(chosen.action, DraftAction::CapitalIn, "{chosen:#?}");
    assert_eq!(boxed(&chosen, "amount"), "5000");
}

/// BK-Y07: a misspelt partner is asked, the closest first, never picked.
#[test]
fn a_misspelt_partner_asks_what_he_meant() {
    let b = books();
    let usman = world::new_partner(&b.h.world.env, &b.h.world.owner, "عثمان", "Usman");
    let reply = say(
        &b.h,
        "usmaan ne 50 hazar sarmaya dala",
        vec![frame("usmaan", "q.n1", "took", "sarmaya")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::CapitalIn, "{card:#?}");
    assert_eq!(boxed(card, "partner"), "", "never picked alone: {card:#?}");
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "partner")
        .expect("asks");
    assert_eq!(question.ask, "assistant-ask-meant", "{card:#?}");
    assert_eq!(question.choices[0].value, format!("s{usman}"), "{card:#?}");
}

/// The lead 15-12-2026: "diye" is in or out by the word beside it, never alone. "X ne ... diye" is
/// money X put in, "X ko ... diye" and "khate se ... diye" are money out. Anything else is the
/// model's way. "nikale" is out whoever says it (BK-A01).
#[test]
fn diye_is_in_or_out_by_the_word_beside_it() {
    let b = books();
    world::new_partner(&b.h.world.env, &b.h.world.owner, "عثمان", "Usman");
    // "usman ne 50000 diye": the partner put it in, whatever way the model wrote.
    for way in ["gave", "none", "took"] {
        let reply = say(
            &b.h,
            "usman ne 50000 diye",
            vec![frame("usman", "q.n1", way, "sarmaya")],
        );
        let card = card_of(&reply);
        assert_eq!(card.action, DraftAction::CapitalIn, "{way}: {card:#?}");
        assert_eq!(boxed(card, "amount"), "50000", "{way}");
    }
    // "ans ne alag khate mein 3000 diye": money into the khata.
    for way in ["gave", "none"] {
        let said = with(
            frame("ans", "q.n1", way, "alag_khata"),
            "role",
            json!("khata"),
        );
        let reply = say(&b.h, "ans ne alag khate mein 3000 diye", vec![said]);
        let card = card_of(&reply);
        assert_eq!(card.action, DraftAction::KhataIn, "{way}: {card:#?}");
        assert_eq!(boxed(card, "amount"), "3000", "{way}");
    }
    // "ans ke alag khate se 3000 diye" is out, whatever the model wrote.
    for way in ["took", "none"] {
        let said = with(
            frame("ans", "q.n1", way, "alag_khata"),
            "role",
            json!("khata"),
        );
        let reply = say(&b.h, "ans ke alag khate se 3000 diye", vec![said]);
        let card = card_of(&reply);
        assert_eq!(card.action, DraftAction::KhataOut, "{way}: {card:#?}");
    }
    // "usman ko 50000 diye": out. Both "ne" and "se" in one message say nothing: the model's way.
    let reply = say(
        &b.h,
        "usman ko 50000 diye",
        vec![frame("usman", "q.n1", "took", "sarmaya")],
    );
    // No word says capital, so the app may ask what the money was: it is money out, never capital in.
    let action = card_of(&reply).action;
    assert!(
        matches!(
            action,
            DraftAction::CapitalOut | DraftAction::PersonalExpense
        ),
        "{reply:#?}"
    );
    let reply = say(
        &b.h,
        "usman ko 50000 sarmaya diye",
        vec![frame("usman", "q.n1", "took", "sarmaya")],
    );
    assert_eq!(
        card_of(&reply).action,
        DraftAction::CapitalOut,
        "{reply:#?}"
    );
    let said = with(
        frame("ans", "q.n1", "took", "alag_khata"),
        "role",
        json!("khata"),
    );
    let reply = say(&b.h, "ans ne alag khate se 3000 diye", vec![said]);
    assert_eq!(card_of(&reply).action, DraftAction::KhataIn, "{reply:#?}");
}

/// The lead 12-12-2026: a garden write-off, a trip close and money back on an expense head are no
/// ERR_NOT_IMPLEMENTED: a stop with its reason and the screen of the full form.
#[test]
fn what_the_chat_cannot_make_is_a_stop_with_the_form_screen() {
    use mandi_assistant::answer::EntryScreen;
    use mandi_services::core::error::ErrorCode;
    let b = books();
    for (text, said, screen) in [
        (
            "pump wale bagh ka nuqsan likh do",
            with(
                frame("pump wala", "", "none", "bagh"),
                "step",
                json!("loss"),
            ),
            EntryScreen::Gardens,
        ),
        (
            "lahore wala safar band karo",
            with(frame("lahore", "", "none", "safar"), "step", json!("close")),
            EntryScreen::MarketTrips,
        ),
        (
            "bijli walon se 500 wapas aaye",
            frame("bijli", "q.n1", "took", "kharcha"),
            EntryScreen::Kharcha,
        ),
    ] {
        let reply = say(&b.h, text, vec![said]);
        assert_eq!(
            reply.edit_refusal.as_ref().map(|r| r.error.code),
            Some(ErrorCode::ErrAssistantFormOnly),
            "{text}: {reply:#?}"
        );
        assert_eq!(
            reply.entry_route.as_ref().map(|r| r.screen),
            Some(screen),
            "{text}"
        );
        assert!(reply.draft.is_none(), "{text}");
    }
}

/// BK-E05, RU-E12: an entry that is not there ends with the reason "no such entry", no card.
#[test]
fn an_edit_of_an_entry_that_is_not_there_is_told_so() {
    let b = books();
    for (text, kind, party, entry_kind) in [
        ("noman ki wasooli 500 kar do", "receipt", "noman", "wasooli"),
        (
            "mani ki aaj ki payment 7000 kar do",
            "payment",
            "mani",
            "adaigi",
        ),
    ] {
        let find = json!({
            "model": "openai/gpt-6-luna",
            "choices": [{"finish_reason": "tool_calls", "message": {
                "role": "assistant", "content": null,
                "tool_calls": [{"id": "call_0", "type": "function", "function": {
                    "name": "find_entry",
                    "arguments": json!({"type": kind, "number": null, "party_ref": null,
                        "date": null, "amount_ref": "q.n1"}).to_string()}}]}}],
            "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
        });
        let said = with(frame(party, "q.n1", "", entry_kind), "entry", json!("r1"));
        let (reply, _) = b.h.ask(text, None, vec![find, model(vec![said])]);
        assert_eq!(reply.outcome, AskOutcome::NotFound, "{text}: {reply:#?}");
        assert_eq!(
            reply.edit_refusal.as_ref().map(|r| r.error.code),
            Some(ErrorCode::ErrNotFound),
            "{text}: {reply:#?}"
        );
        assert!(reply.draft.is_none(), "{text}");
    }
}

/// RU-S09: a name that is no partner: the partner box asks "not found", the amount stays, nothing is
/// made.
#[test]
fn a_name_that_is_no_partner_asks_not_found_for_the_partner() {
    let b = books();
    let reply = say(
        &b.h,
        "kashif ne 1 lakh sarmaya dala",
        vec![frame("kashif", "q.n1", "took", "sarmaya")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::CapitalIn, "{card:#?}");
    assert_eq!(boxed(card, "partner"), "", "{card:#?}");
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "partner")
        .expect("asks");
    assert_eq!(question.ask, "assistant-ask-not-found", "{card:#?}");
    assert_eq!(question.typed.as_deref(), Some("kashif"), "{card:#?}");
}

/// The money review of backend (12-12-2026): a word that says no way never picks one, and the way
/// of the words wins over a step of the model.
#[test]
fn no_way_is_picked_for_money_when_the_words_say_none() {
    let b = books();
    let usman = world::new_partner(&b.h.world.env, &b.h.world.owner, "عثمان", "Usman");
    // (a) an ادھار "wapis kiye" is money back (the way of the words), never money out; with no way
    // the frame can read, the type is asked.
    account(&b.h, AccountType::MoneyLent, "سعید", "Saeed");
    let reply = say(
        &b.h,
        "saeed ne 5000 udhar wapis kiye",
        vec![frame("saeed", "q.n1", "", "udhar")],
    );
    assert_ne!(card_of(&reply).action, DraftAction::MoneyLent, "{reply:#?}");
    // (b) money of the home: "laya" with the way "took" comes back; with no way the type is asked.
    let reply = say(
        &b.h,
        "usman ghar se 50000 laya",
        vec![frame("usman", "q.n1", "took", "kharcha")],
    );
    assert_eq!(
        card_of(&reply).action,
        DraftAction::PersonalReturn,
        "{reply:#?}"
    );
    let reply = say(
        &b.h,
        "usman ghar ke liye 50000",
        vec![frame("usman", "q.n1", "", "kharcha")],
    );
    assert_eq!(card_of(&reply).action, DraftAction::Entry, "{reply:#?}");
    let _ = usman;
    // (d) money that came in is no قسط: the words win over the step of the model.
    let reply = say(
        &b.h,
        "pomp wale bagh se 50000 aaye",
        vec![with(
            frame("pomp wala", "q.n1", "took", "bagh"),
            "step",
            json!("qist"),
        )],
    );
    assert_ne!(
        reply.draft.as_ref().map(|c| c.action),
        Some(DraftAction::GardenInstallment),
        "{reply:#?}"
    );
}

/// "baqaye se mat kaat" forbids the cut: the entry is made and the tick is not set (backend, G3).
#[test]
fn a_forbidden_cut_is_never_ticked() {
    let b = books();
    let reply = say(
        &b.h,
        "haroon ko 5000 peshgi pichle baqaye se mat kaat",
        vec![frame("haroon", "q.n1", "gave", "peshgi")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Advance, "{card:#?}");
    assert_ne!(boxed(card, "take_off_balance"), "true", "{card:#?}");
}

/// The lead 12-12-2026: every button of "کیا مطلب" tells what the record is.
#[test]
fn the_close_names_carry_their_role() {
    use mandi_assistant::answer::OptionRole;
    let b = books();
    let usman = world::new_partner(&b.h.world.env, &b.h.world.owner, "عثمان", "Usman");
    let reply = say(
        &b.h,
        "haron se 3000 wasooli",
        vec![frame("haron", "q.n1", "took", "wasooli")],
    );
    let card = card_of(&reply);
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "party")
        .expect("asks");
    let roles: Vec<_> = question
        .choices
        .iter()
        .map(|c| c.option.as_ref().and_then(|o| o.role))
        .collect();
    assert!(
        !roles.is_empty() && roles.iter().all(|r| *r == Some(OptionRole::Buyer)),
        "{roles:?}"
    );
    let reply = say(
        &b.h,
        "usmaan ne 50 hazar sarmaya dala",
        vec![frame("usmaan", "q.n1", "took", "sarmaya")],
    );
    let card = card_of(&reply);
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "partner")
        .expect("asks");
    let first = question.choices[0].option.as_ref().expect("an option");
    assert_eq!(first.key, format!("s{usman}"));
    assert_eq!(first.role, Some(OptionRole::Partner));
}

/// RU-G05: "aam" is آم (Mango), never امرود (Amrood), which only sounds like it.
#[test]
fn a_roman_item_word_is_the_whole_word_of_its_name() {
    let b = books();
    let mango = world::add_item(
        &b.h.world.env,
        &b.h.world.owner,
        "آم",
        "Mango",
        "fruit",
        "unit",
    );
    world::add_item(
        &b.h.world.env,
        &b.h.world.owner,
        "امرود",
        "Amrood",
        "fruit",
        "unit",
    );
    let reply = say(
        &b.h,
        "usman ke liye 20 peti aam",
        vec![with(
            frame("", "", "none", "phal"),
            "words",
            json!([{"key": "item", "value": "aam"}, {"key": "qty", "value": "q.n1"}]),
        )],
    );
    let card = card_of(&reply);
    let item = card
        .fields
        .iter()
        .find(|f| f.key == "item")
        .map(|f| f.text.as_str());
    assert_eq!(item, Some(format!("i{mango}").as_str()), "{card:#?}");
}

/// The lead 12-12-2026: a person of ادھار رقم is never a button of a وصولی. Said whole, he is the
/// money coming back (an ادھار card); said near, only buyers are offered and his key is refused.
#[test]
fn a_lent_person_is_never_offered_on_a_receipt() {
    let b = books();
    let mahi = account(&b.h, AccountType::MoneyLent, "ماہی", "Mahi");
    // His whole name: the right entry, the return of his money.
    let reply = say(
        &b.h,
        "mahi se 3000 wasooli",
        vec![frame("mahi", "q.n1", "took", "wasooli")],
    );
    assert_eq!(
        card_of(&reply).action,
        DraftAction::MoneyLentReturn,
        "{reply:#?}"
    );
    // A name near both a buyer and him: the buttons are buyers, and his key cannot be pressed.
    let reply = say(
        &b.h,
        "mahni se 3000 wasooli",
        vec![frame("mahni", "q.n1", "took", "wasooli")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt, "{card:#?}");
    if let Some(question) = card.questions.iter().find(|q| q.key == "party") {
        assert!(
            question
                .choices
                .iter()
                .all(|c| c.value != format!("a{mahi}")),
            "{card:#?}"
        );
    }
    let picked = engine::answer(
        &b.h.deps(&RecordedClient::new(Vec::new()), &|_| {}),
        &AssistantDraftAnswerInput {
            conversation_id: reply.conversation_id.clone(),
            draft_id: card.draft_id.clone(),
            key: "party".to_owned(),
            text: None,
            choice: Some(format!("a{mahi}")),
        },
    );
    assert!(picked.is_err(), "{picked:#?}");
}

/// The head of a bill, as the live model wrote it (RU-E25).
fn bill_frame(head: &str, amount: &str) -> Value {
    with(
        frame("", amount, "none", "kharcha"),
        "words",
        json!([{"key": "head", "value": head}, {"key": "reason", "value": "bill"}]),
    )
}

/// RU-E25: "sorry 3500 tha" is the amount he meant: the card changes, 3000 never stays.
#[test]
fn sorry_and_one_number_is_the_amount_he_meant() {
    let b = books();
    let first = say(&b.h, "bijli ka bill 3000", vec![bill_frame("بجلی", "q.n1")]);
    let card = card_of(&first);
    assert_eq!(boxed(card, "amount"), "3000", "{card:#?}");
    assert!(boxed(card, "head").starts_with('h'), "{card:#?}");
    let (second, requests) =
        b.h.ask("sorry 3500 tha", Some(&first.conversation_id), Vec::new());
    assert!(requests.is_empty(), "the model was called");
    assert_eq!(boxed(card_of(&second), "amount"), "3500", "{second:#?}");
    // Two numbers are no answer: nothing is guessed.
    let (third, _) = b.h.ask(
        "sorry 3500 ya 4000",
        Some(&first.conversation_id),
        Vec::new(),
    );
    if let Some(card) = third.draft.as_ref() {
        assert_ne!(boxed(card, "amount"), "4000", "{third:#?}");
    }
}

/// RU-W39: "parson ... hui thi" is the day before yesterday. The books are closed to 09-10, so it
/// is a stop with the reason, never a question about the date.
#[test]
fn a_past_parson_on_a_closed_day_is_the_closed_day_stop() {
    let b = books();
    let reply = say(
        &b.h,
        "haroon se parson wasooli 5000 hui thi",
        vec![with(
            frame("haroon", "q.n1", "took", "wasooli"),
            "date",
            json!("parson"),
        )],
    );
    assert_eq!(
        reply.edit_refusal.as_ref().map(|r| r.error.code),
        Some(ErrorCode::ErrDateClosed),
        "{reply:#?}"
    );
}

/// RU-A06: "ans alag khata 5000": the kind he named picks the khata of Ans, never "which Ans?".
#[test]
fn the_kind_alag_khata_picks_his_khata_and_asks_only_the_type() {
    let b = books();
    let reply = say(
        &b.h,
        "ans alag khata 5000",
        vec![with(
            frame("ans", "q.n1", "none", "alag_khata"),
            "role",
            json!("khata"),
        )],
    );
    let card = card_of(&reply);
    assert_eq!(
        boxed(card, "party"),
        format!("a{}", b.ids["ans_khata"]),
        "{card:#?}"
    );
    assert!(card.questions.iter().all(|q| q.key != "party"), "{card:#?}");
    assert!(card.questions.iter().any(|q| q.key == "type"), "{card:#?}");
}

/// BK-Y08: a misspelt person of ادھار رقم is asked as "کیا مطلب X؟", never stopped as staff.
#[test]
fn a_misspelt_lent_person_is_asked_never_stopped_as_staff() {
    let b = books();
    let saeed = account(&b.h, AccountType::MoneyLent, "سعید", "Saeed");
    let reply = say(
        &b.h,
        "saaeed ko 3000 udhar diye dawai ke liye",
        vec![frame("saaeed", "q.n1", "gave", "udhar")],
    );
    assert!(reply.edit_refusal.is_none(), "{reply:#?}");
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::MoneyLent, "{card:#?}");
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "person")
        .unwrap_or_else(|| panic!("asks the person: {card:#?}"));
    assert_eq!(question.ask, "assistant-ask-meant", "{card:#?}");
    assert_eq!(
        question.choices.first().map(|c| c.value.clone()),
        Some(format!("a{saeed}")),
        "{card:#?}"
    );
    assert_eq!(boxed(card, "person"), "", "never picked alone");
}

/// RU-K27, RU-W47, BK-Y10: a record and the kind of its entry, or money put into a khata, is a write:
/// the model's first call is forced to `prepare_entry`, so it cannot answer in text.
#[test]
fn a_bare_entry_or_money_into_a_khata_is_a_write_for_the_model() {
    let b = books();
    for (text, frames) in [
        (
            "ہارون کی وصولی",
            vec![frame("ہارون", "", "took", "wasooli")],
        ),
        ("bijli ka bill", vec![bill_frame("بجلی", "")]),
        (
            "ehsaan ke khate mein 4000 jama",
            vec![frame("ehsaan", "q.n1", "add", "")],
        ),
    ] {
        let (reply, requests) = b.h.ask(text, None, vec![model(frames)]);
        let forced = requests
            .first()
            .and_then(|r| r["tool_choice"]["function"]["name"].as_str());
        assert_eq!(forced, Some("prepare_entry"), "{text}: {requests:#?}");
        assert!(reply.draft.is_some(), "{text}: {reply:#?}");
    }
    // A question with the same words is a read, never forced.
    let (_, requests) = b.h.ask("haroon ki wasooli kitni hai?", None, Vec::new());
    assert!(
        requests
            .first()
            .is_none_or(|r| r["tool_choice"]["function"]["name"].as_str() != Some("prepare_entry")),
        "{requests:#?}"
    );
}

/// RU-K27, RU-W47: the live model gave an empty frame for "bijli ka bill" and "haroon ki wasooli". The
/// app reads the record and the kind from his words: the card asks only the amount.
#[test]
fn an_empty_frame_for_a_bare_entry_is_read_from_his_words() {
    let b = books();
    let empty = || frame("", "", "none", "");
    let reply = say(&b.h, "bijli ka bill", vec![empty()]);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::ShopExpense, "{card:#?}");
    assert!(boxed(card, "head").starts_with('h'), "{card:#?}");
    assert_eq!(card.missing, vec!["amount"], "{card:#?}");
    let reply = say(&b.h, "haroon ki wasooli", vec![empty()]);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt, "{card:#?}");
    assert_eq!(
        boxed(card, "party"),
        format!("a{}", b.ids["haroon"]),
        "{card:#?}"
    );
    assert_eq!(card.missing, vec!["amount"], "{card:#?}");
    // Words that are no record of the books are not read: the type is still asked.
    let reply = say(&b.h, "zzxq ki wasooli", vec![empty()]);
    if let Some(card) = reply.draft.as_ref() {
        assert_ne!(card.action, DraftAction::Receipt, "{card:#?}");
    }
}

/// BK-M05: the model wrote "eshan" in Urdu letters ("اشان"), which is no record. The row is asked
/// by the Owner's own spelling with the close names, never left with an empty party box.
#[test]
fn a_name_the_model_spelt_in_urdu_is_asked_with_the_close_names() {
    // "ایشن" is the spelling of the live model (retry 4), "اشان" of the one before.
    for spelt in ["ایشن", "اشان"] {
        let b = books();
        let reply = say(
            &b.h,
            "ہارون سے 3000 wasooli aur eshan ko 6000 adaigi aur bijle bill 700",
            vec![
                frame("ہارون", "q.n1", "took", "wasooli"),
                frame(spelt, "q.n2", "gave", "adaigi"),
                with(
                    frame("", "q.n3", "none", "kharcha"),
                    "words",
                    json!([{"key": "head", "value": "bijle bill"}]),
                ),
            ],
        );
        close_names_asked(&b, &reply, spelt);
    }
}

fn close_names_asked(b: &Books, reply: &AskReply, spelt: &str) {
    use mandi_assistant::draft::list::ListRowState;
    let list = reply.list.as_ref().expect("a list");
    let row = list.rows.get(1).expect("row 2");
    assert!(
        matches!(row.state, ListRowState::Asks | ListRowState::NotFound),
        "{row:#?}"
    );
    let question = row.card.question.as_ref().expect("a question");
    assert_eq!(question.key, "party", "{spelt}: {row:#?}");
    assert_ne!(question.ask, "assistant-ask-party", "{spelt}: {row:#?}");
    assert!(
        question
            .choices
            .iter()
            .any(|c| c.value == format!("a{}", b.ids["ehsan"])),
        "{spelt}: the close name Ehsan is offered: {row:#?}"
    );
    assert_eq!(boxed(&row.card, "amount"), "6000", "{spelt}: {row:#?}");
}

/// BK-W04: the receipt of a seller who is also a partner offers the پیشگی beside the partner's
/// button. A plain seller offers only close buyers (R3).
#[test]
fn a_receipt_of_a_seller_who_is_a_partner_offers_the_advance() {
    let b = books();
    let reply = say(
        &b.h,
        "partner b se 5000 wasooli",
        vec![frame("partner b", "q.n1", "took", "wasooli")],
    );
    let card = card_of(&reply);
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "party")
        .expect("wrong side");
    assert_eq!(question.ask, "assistant-ask-wrong-side", "{card:#?}");
    assert!(
        question.choices.iter().any(|c| c.value == "advance"),
        "{card:#?}"
    );
    assert!(
        question.choices.iter().any(|c| c.value.starts_with('s')),
        "{card:#?}"
    );
    let chosen = answer(&b.h, &reply, "party", "advance");
    assert_eq!(chosen.action, DraftAction::Advance, "{chosen:#?}");
    assert_eq!(boxed(&chosen, "amount"), "5000");
    assert_eq!(
        boxed(&chosen, "party"),
        format!("a{}", b.ids["partner_b"]),
        "{chosen:#?}"
    );
    // A plain seller: no پیشگی on a وصولی.
    let plain = say(
        &b.h,
        "faisal se 5000 wasooli",
        vec![frame("faisal", "q.n1", "took", "wasooli")],
    );
    let card = card_of(&plain);
    assert!(
        card.questions
            .iter()
            .all(|q| q.choices.iter().all(|c| c.value != "advance")),
        "{card:#?}"
    );
}

fn call_of(name: &str, args: &Value) -> Value {
    json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function", "function": {
                "name": name, "arguments": args.to_string()}}]}}],
        "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
    })
}

/// RU-E27: "haroon ki wasooli 10k" is saved, and "wo 10k nahi 9k thi" changes that very entry. An
/// older receipt of the same buyer and amount never makes it "which one?".
#[test]
fn the_entry_just_saved_is_the_one_he_corrects() {
    use mandi_services::core::origin::Origin;
    use mandi_services::{origin, vouchers};
    let b = books();
    let (ctx, owner) = (&b.h.world.env.ctx, &b.h.world.owner);
    let haroon = b.ids["haroon"];
    vouchers::save_receipt(ctx, owner, &worked::receipt(haroon, "10000")).unwrap();
    let first = say(
        &b.h,
        "haroon ki wasooli 10k",
        vec![frame("haroon", "q.n1", "took", "wasooli")],
    );
    let card = card_of(&first);
    {
        let _scope = origin::enter(
            ctx,
            Some(Origin::Assistant {
                draft_id: card.draft_id.clone(),
                reason: None,
                sign: None,
                code: None,
            }),
        )
        .unwrap();
        vouchers::save_receipt(ctx, owner, &worked::receipt(haroon, boxed(card, "amount")))
            .unwrap();
    }
    let find = call_of(
        "find_entry",
        &json!({"type": "receipt", "number": null, "party_ref": null, "date": null,
            "amount_ref": "q.n1"}),
    );
    let change = call_of(
        "prepare_entry",
        &json!({"entries": [with(with(frame("", "q.n2", "none", ""), "entry", json!("r1")),
            "amount", json!("q.n2"))]}),
    );
    let (second, _) = b.h.ask(
        "wo 10k nahi 9k thi",
        Some(&first.conversation_id),
        vec![find, change],
    );
    let edit = card_of(&second);
    assert!(edit.edit.is_some(), "{second:#?}");
    assert!(edit.entity_id.is_some(), "{second:#?}");
    assert_eq!(boxed(edit, "amount"), "9000", "{second:#?}");
}

/// RU-E27, as the live model did it (retry 4: no call at all for the second message). The app reads
/// "wo 10k nahi 9k thi" itself: the entry just saved is found by the first amount and set to the
/// second.
#[test]
fn a_correction_after_a_save_finds_the_entry_when_the_model_skips_the_search() {
    use mandi_services::core::origin::Origin;
    use mandi_services::{origin, vouchers};
    let b = books();
    let (ctx, owner) = (&b.h.world.env.ctx, &b.h.world.owner);
    let haroon = b.ids["haroon"];
    let first = say(
        &b.h,
        "haroon ki wasooli 10k",
        vec![frame("haroon", "q.n1", "took", "wasooli")],
    );
    let card = card_of(&first);
    {
        let _scope = origin::enter(
            ctx,
            Some(Origin::Assistant {
                draft_id: card.draft_id.clone(),
                reason: None,
                sign: None,
                code: None,
            }),
        )
        .unwrap();
        vouchers::save_receipt(ctx, owner, &worked::receipt(haroon, boxed(card, "amount")))
            .unwrap();
    }
    // The live model gave no call at all for these words (retry 4): the app reads them itself.
    let (second, requests) = b.h.ask(
        "wo 10k nahi 9k thi",
        Some(&first.conversation_id),
        Vec::new(),
    );
    assert!(requests.is_empty(), "the model was called: {second:#?}");
    let edit = card_of(&second);
    assert!(edit.edit.is_some(), "{second:#?}");
    assert!(edit.entity_id.is_some(), "{second:#?}");
    assert_eq!(boxed(edit, "amount"), "9000", "{second:#?}");
    // With nothing saved before it, the same words are no change of an entry (no new type card).
    let b = books();
    let (reply, _) = b.h.ask(
        "wo 10k nahi 9k thi",
        None,
        vec![call_of(
            "prepare_entry",
            &json!({"entries": [frame("", "q.n2", "none", "")]}),
        )],
    );
    assert!(
        reply.draft.as_ref().is_none_or(|d| d.edit.is_none()),
        "{reply:#?}"
    );
}

/// RU-L08: money back by salary starts with the head named salary, whichever road set the way.
#[test]
fn money_back_by_salary_starts_with_the_salary_head() {
    let b = books();
    let saeed = account(&b.h, AccountType::MoneyLent, "سعید", "Saeed");
    let head = worked::expense_head(&b.h.world, "تنخواہ", "Salary");
    let reply = say(
        &b.h,
        "saeed ki tankhwah se 5000 kaat lo udhar wale",
        vec![with(
            with(
                frame("saeed", "q.n1", "took", "udhar"),
                "words",
                json!([
                    {"key": "reason", "value": "tankhwah se kaat lo"},
                    {"key": "for", "value": "udhar wale"}
                ]),
            ),
            "role",
            json!(""),
        )],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::MoneyLentReturn, "{card:#?}");
    assert_eq!(boxed(card, "person"), format!("a{saeed}"), "{card:#?}");
    assert_eq!(boxed(card, "mode"), "salary", "{card:#?}");
    assert_eq!(boxed(card, "salary_head"), format!("h{head}"), "{card:#?}");
}

/// RU-S07: the model writes the item in Urdu ("آم") for the Owner's "aam": the item is taken when
/// a word of his own message finds the very same record.
#[test]
fn an_item_the_model_wrote_in_urdu_is_taken_by_the_word_he_said() {
    let b = books();
    let item = world::add_item(
        &b.h.world.env,
        &b.h.world.owner,
        "آم",
        "Mango",
        "fruit",
        "unit",
    );
    let reply = say(
        &b.h,
        "mehmanon ke liye 1 peti aam",
        vec![with(
            with(
                frame("آم", "", "none", "phal"),
                "words",
                json!([
                    {"key": "for", "value": "مہمان"},
                    {"key": "item", "value": "آم"},
                    {"key": "qty", "value": "q.n1"},
                    {"key": "packing", "value": "peti"}
                ]),
            ),
            "role",
            json!(""),
        )],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Fruit, "{card:#?}");
    assert_eq!(boxed(card, "item"), format!("i{item}"), "{card:#?}");
}

/// Saves a receipt of a buyer, as the screen's own save does.
fn saved_receipt(b: &Books, buyer: &str, amount: &str) {
    mandi_services::vouchers::save_receipt(
        &b.h.world.env.ctx,
        &b.h.world.owner,
        &worked::receipt(b.ids[buyer], amount),
    )
    .unwrap();
}

/// RU-E05, RU-E18, RU-E19, BK-E03: a "kar do" line with no "ko" changes an entry that is saved: one
/// is opened, several are asked "which", and no model is called. What is added is never typed in.
#[test]
fn a_kar_do_line_with_no_ko_changes_the_saved_entry() {
    let b = books();
    saved_receipt(&b, "ans", "4000");
    saved_receipt(&b, "ans", "6000");
    for text in [
        "ans ki wasooli 9000 kar do",
        "ans ki pichli wasooli 5000 kar do",
    ] {
        let (reply, requests) = b.h.ask(text, None, Vec::new());
        assert!(requests.is_empty(), "{text}: the model was called");
        let card = card_of(&reply);
        assert!(card.edit.is_some(), "{text}: {card:#?}");
        // Two receipts of his: asked which, none picked.
        assert!(card.entity_id.is_none(), "{text}: {card:#?}");
    }
    let (reply, requests) =
        b.h.ask("ans ki wasooli mein 2000 aur jor do", None, Vec::new());
    assert!(requests.is_empty(), "the model was called");
    let card = card_of(&reply);
    assert!(card.edit.is_some(), "{card:#?}");
    assert_ne!(boxed(card, "amount"), "2000", "{card:#?}");
    // No name said ("pichli"): the receipts of the books are searched. The day's books hold more
    // than one, so he is asked which; with one it would be that one with 18000 (BK-E03).
    let b = books();
    saved_receipt(&b, "haroon", "10000");
    let (reply, requests) = b.h.ask("pichli wasooli 18000 kar do", None, Vec::new());
    assert!(requests.is_empty(), "the model was called");
    let card = card_of(&reply);
    assert!(card.edit.is_some(), "{card:#?}");
}

/// BK-E05, RU-E12, RU-P05: with nothing saved, "X ki payment N kar do" is a new line, and a line that
/// names an entry ("aaj ki") says there is no such entry.
#[test]
fn a_kar_do_line_with_nothing_saved_is_new_unless_it_names_an_entry() {
    let b = books();
    let (reply, _) =
        b.h.ask("mani ki aaj ki payment 7000 kar do", None, Vec::new());
    assert_eq!(reply.outcome, AskOutcome::NotFound, "{reply:#?}");
    assert_eq!(
        reply.edit_refusal.as_ref().map(|r| r.error.code),
        Some(ErrorCode::ErrNotFound),
        "{reply:#?}"
    );
    let reply = say(
        &b.h,
        "ehsan ki payment 1 lakh kar do",
        vec![frame("ehsan", "q.n1", "gave", "adaigi")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Payment, "{card:#?}");
    assert!(card.edit.is_none(), "{card:#?}");
    assert_eq!(boxed(card, "amount"), "100000", "{card:#?}");
    assert_eq!(
        boxed(card, "party"),
        format!("a{}", b.ids["ehsan"]),
        "{card:#?}"
    );
}

/// RU-E01 (BK-E01), RU-E03: "A nahi B thi" and its Urdu form, and the Urdu "کر دیں", change the saved
/// entry. The app reads them itself: no model is asked and no new card is made.
#[test]
fn a_number_nahi_the_other_thi_and_the_urdu_kar_dein_open_the_saved_entry() {
    for (text, amount) in [
        ("haroon ki aaj ki wasooli 10000 nahi 12000 thi", "12000"),
        ("ہارون کی وصولی 10000 نہیں 12000 تھی", "12000"),
        ("ہارون کی آج کی وصولی 15 ہزار کر دیں", "15000"),
    ] {
        let b = books();
        saved_receipt(&b, "haroon", "10000");
        let (reply, requests) = b.h.ask(text, None, Vec::new());
        assert!(requests.is_empty(), "{text}: the model was called");
        let card = card_of(&reply);
        assert!(
            card.edit.is_some() && card.entity_id.is_some(),
            "{text}: {card:#?}"
        );
        assert_eq!(boxed(card, "amount"), amount, "{text}: {card:#?}");
    }
    // Nothing of that amount is saved: no such entry, never a new card.
    let b = books();
    saved_receipt(&b, "haroon", "7000");
    let (reply, _) =
        b.h.ask("haroon ki wasooli 10000 nahi 12000 thi", None, Vec::new());
    assert!(reply.draft.is_none(), "{reply:#?}");
    assert_eq!(
        reply.edit_refusal.as_ref().map(|r| r.error.code),
        Some(ErrorCode::ErrNotFound),
        "{reply:#?}"
    );
}

/// RU-E13: a new date for a saved entry is an edit of its date, and the date of a saved entry never
/// changes (PRD FR-7.96): the reason is given, nothing is read and no card is made.
#[test]
fn a_new_date_for_a_saved_entry_is_refused_with_its_reason() {
    for text in [
        "haroon ki wasooli ki tareekh kal kar do",
        "haroon ki wasooli ki date 12 kar do",
    ] {
        let b = books();
        saved_receipt(&b, "haroon", "10000");
        let (reply, requests) = b.h.ask(text, None, Vec::new());
        assert!(requests.is_empty(), "{text}: the model was called");
        assert_eq!(
            reply.edit_refusal.as_ref().map(|r| r.error.code),
            Some(ErrorCode::ErrEditDateFixed),
            "{text}: {reply:#?}"
        );
    }
}

/// RU-W26: "aj" is "aaj". The card has today's date and does not ask it.
#[test]
fn aj_is_aaj() {
    let b = books();
    let reply = say(
        &b.h,
        "aj noman ny 21000 jama krwaye",
        vec![with(
            frame("noman", "q.n1", "took", "wasooli"),
            "date",
            json!("aj"),
        )],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt, "{card:#?}");
    assert!(card.questions.iter().all(|q| q.key != "date"), "{card:#?}");
    assert_eq!(boxed(card, "date"), "2026-10-10", "{card:#?}");
}

/// RU-W06, BK-P04: a name that is spelt a little differently ("rahman" for "Rehman", "ehsaan" for
/// "Ehsan") gets the card and the question "کیا مطلب" with the close names of the card's own side, even
/// when a word of the name is a record by itself.
#[test]
fn a_misspelt_name_of_a_voucher_asks_the_close_names_of_its_side() {
    let b = books();
    // A buyer with the name of the seller: a payment never offers him.
    let buyer_ehsan = account(&b.h, AccountType::Buyer, "احسان", "Ehsan");
    let reply = say(
        &b.h,
        "ehsaan ko 12000 ada kr dya",
        vec![frame("ehsaan", "q.n1", "gave", "adaigi")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Payment, "{card:#?}");
    assert_eq!(boxed(card, "amount"), "12000", "{card:#?}");
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "party")
        .expect("asked");
    assert_eq!(question.ask, "assistant-ask-meant", "{card:#?}");
    let offered: Vec<&str> = question.choices.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(
        offered,
        [format!("a{}", b.ids["ehsan"])],
        "{buyer_ehsan}: {card:#?}"
    );
    // "rahman" for "Rehman": a receipt, with the buyer offered.
    let reply = say(
        &b.h,
        "abdul rahman ne dedh lakh ada kiye",
        vec![frame("abdul rahman", "q.n1", "took", "adaigi")],
    );
    let card = card_of(&reply);
    assert_eq!(boxed(card, "amount"), "150000", "{card:#?}");
    let question = card
        .questions
        .iter()
        .find(|q| q.key == "party")
        .expect("asked");
    assert_eq!(question.ask, "assistant-ask-meant", "{card:#?}");
    assert!(
        question
            .choices
            .iter()
            .any(|c| c.value == format!("a{}", b.ids["abdul"])),
        "{card:#?}"
    );
}

/// BK-V04: "baqaye mein se kat jaye" ticks the cut for a seller only. A buyer's advance already takes
/// off what the shop owes him, so nothing is ticked and the card can be saved.
#[test]
fn the_cut_is_ticked_for_a_seller_never_for_a_buyer() {
    let b = books();
    // A buyer is told why, with no card: his cut words are never ignored in a ready card.
    let reply = say(
        &b.h,
        "mani ko 5000 peshgi, pichle baqaye mein se kat jaye",
        vec![with(
            frame("mani", "q.n1", "none", "peshgi"),
            "words",
            json!([{"key": "reason", "value": "pichle baqaye mein se kat jaye"}]),
        )],
    );
    assert!(reply.draft.is_none(), "{reply:#?}");
    let refusal = reply.edit_refusal.as_ref().expect("the reason");
    assert_eq!(
        refusal.error.code,
        ErrorCode::ErrAssistantCutSellerOnly,
        "{reply:#?}"
    );
    assert_eq!(refusal.error.field, "take_off_balance", "{reply:#?}");
    // His peshgi with no cut words is a card as before.
    let reply = say(
        &b.h,
        "mani ko 5000 peshgi",
        vec![frame("mani", "q.n1", "none", "peshgi")],
    );
    assert_eq!(card_of(&reply).action, DraftAction::Advance, "{reply:#?}");
    // A seller gets the cut ticked, and the cut words are no reason.
    let reply = say(
        &b.h,
        "faisal ko 5000 peshgi, pichle baqaye mein se kat jaye",
        vec![with(
            frame("faisal", "q.n1", "none", "peshgi"),
            "words",
            json!([{"key": "reason", "value": "pichle baqaye mein se kat jaye"}]),
        )],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Advance, "{card:#?}");
    assert_eq!(boxed(card, "take_off_balance"), "true", "{card:#?}");
    assert_eq!(boxed(card, "reason"), "", "{card:#?}");
}

/// RU-W03, RU-V18: a spelling of the kind ("wasol") and money still to give ("peshgi deni hai") are
/// writes whatever the model first thought: its first call is forced to `prepare_entry`.
#[test]
fn a_spelling_of_the_kind_and_money_still_to_give_force_the_write() {
    let b = books();
    for (text, who, amount, kind, direction, action) in [
        (
            "ans sy das hazar wasol kiye",
            "ans",
            "q.n1",
            "wasooli",
            "took",
            DraftAction::Receipt,
        ),
        (
            "ehsan ko peshgi deni hai",
            "ehsan",
            "",
            "peshgi",
            "gave",
            DraftAction::Advance,
        ),
    ] {
        let (reply, requests) = b.h.ask(
            text,
            None,
            vec![model(vec![frame(who, amount, direction, kind)])],
        );
        let forced = requests
            .first()
            .and_then(|r| r["tool_choice"]["function"]["name"].as_str());
        assert_eq!(forced, Some("prepare_entry"), "{text}: {requests:#?}");
        assert_eq!(card_of(&reply).action, action, "{text}: {reply:#?}");
    }
}
