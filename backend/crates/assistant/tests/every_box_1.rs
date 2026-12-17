//! Plan 114 Section 19 (PRD FR-7.94), "every box": the model puts the same fact in a different box
//! from one run to the next, so the app reads every box, then his own words, before it asks. Boxes
//! that disagree still ask. One amount of his belongs to one entry.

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
use mandi_services::core::accounts::AccountType;
use serde_json::{Value, json};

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

/// The amount and the party of each row of the list of a reply.
fn rows(reply: &AskReply) -> Vec<(String, String)> {
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
    let list = reply.list.as_ref().expect("a list");
    list.rows
        .iter()
        .map(|row| {
            let text = |key: &str| {
                row.card
                    .fields
                    .iter()
                    .find(|f| f.key == key)
                    .map(|f| f.text.clone())
                    .unwrap_or_default()
            };
            (text("party"), text("amount"))
        })
        .collect()
}

/// The books with three sellers for a list of payments: the third is added here.
fn three_sellers() -> (Harness, [i64; 3]) {
    let h = model_books();
    let w = &h.world;
    let salim = world::add_account(
        &w.env,
        &w.owner,
        AccountType::Seller,
        "سلیم",
        "Salim",
        true,
        "",
    );
    let ids = [w.rahim, w.karim, salim];
    (h, ids)
}

/// The rows of a list of payments, `(party, amount)`.
fn paid_rows(ids: &[(i64, &str)]) -> Vec<(String, String)> {
    ids.iter()
        .map(|(id, amount)| {
            let party = if *id == 0 {
                String::new()
            } else {
                format!("a{id}")
            };
            (party, (*amount).to_owned())
        })
        .collect()
}

/// Plan 114 M15: the model sent the last entry twice, once with no name. One amount is one entry:
/// the row with the name keeps it, and no row takes a neighbour's name.
#[test]
fn an_amount_sent_twice_is_one_row_and_the_named_one_keeps_it() {
    let (h, [rahim, karim, salim]) = three_sellers();
    let text = "rahim 1000, karim 2000, salim 6000 ko adaigi ki";
    let named = |who: &str, amount: &str| frame(who, amount, "gave", "adaigi");
    let want = paid_rows(&[(rahim, "1000"), (karim, "2000"), (salim, "6000")]);
    // The twin with no name comes before the named row, after it, and with no kind at all.
    for twin in [named("", "q.n3"), frame("", "q.n3", "none", "")] {
        for before in [true, false] {
            let mut said = vec![named("rahim", "q.n1"), named("karim", "q.n2")];
            if before {
                said.extend([twin.clone(), named("salim", "q.n3")]);
            } else {
                said.extend([named("salim", "q.n3"), twin.clone()]);
            }
            assert_eq!(rows(&say(&h, text, &said)), want, "{said:?}");
        }
    }
}

#[test]
fn a_row_with_no_name_asks_and_takes_no_name_of_another_row() {
    let (h, [rahim, karim, _]) = three_sellers();
    let text = "rahim 1000, karim 2000, 3000 ko adaigi ki";
    let said = [
        frame("rahim", "q.n1", "gave", "adaigi"),
        frame("karim", "q.n2", "gave", "adaigi"),
        frame("", "q.n3", "gave", "adaigi"),
    ];
    assert_eq!(
        rows(&say(&h, text, &said)),
        paid_rows(&[(rahim, "1000"), (karim, "2000"), (0, "3000")])
    );
}

#[test]
fn two_amounts_of_one_value_stay_two_entries() {
    let (h, [rahim, karim, _]) = three_sellers();
    let text = "rahim 1000, karim 1000 ko adaigi ki";
    let said = [
        frame("rahim", "q.n1", "gave", "adaigi"),
        frame("karim", "q.n2", "gave", "adaigi"),
    ];
    assert_eq!(
        rows(&say(&h, text, &said)),
        paid_rows(&[(rahim, "1000"), (karim, "1000")])
    );
}

fn card_of(reply: &AskReply) -> &DraftCard {
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
    reply.draft.as_ref().expect("a card")
}

/// The text of a box of a card, "" when it has none.
fn boxed(card: &DraftCard, key: &str) -> String {
    card.fields
        .iter()
        .find(|f| f.key == key)
        .map(|f| f.text.clone())
        .unwrap_or_default()
}

/// A frame with words.
fn worded(who: &str, amount: &str, direction: &str, kind: &str, words: &[(&str, &str)]) -> Value {
    let mut said = frame(who, amount, direction, kind);
    said["words"] = words
        .iter()
        .map(|(key, value)| json!({"key": key, "value": value}))
        .collect::<Vec<_>>()
        .into();
    said
}

fn account(h: &Harness, kind: AccountType, ur: &str, en: &str) -> i64 {
    world::add_account(&h.world.env, &h.world.owner, kind, ur, en, true, "")
}

/// Plan 114 RU-A01 and RU-K15: the reason comes under another name each run.
#[test]
fn the_reason_is_read_from_the_box_the_model_chose() {
    for key in ["reason", "for", "purpose", "note"] {
        let h = model_books();
        let text = "Partner A ne ghar ke kharche ke liye 15000 liye";
        let said = worded(
            "Partner A",
            "q.n1",
            "gave",
            "kharcha",
            &[(key, "ghar ke kharche ke liye")],
        );
        let reply = say(&h, text, &[said]);
        let card = card_of(&reply);
        assert_eq!(
            card.action,
            DraftAction::PersonalExpense,
            "{key}: {card:#?}"
        );
        assert_eq!(boxed(card, "amount"), "15000", "{key}");
        assert_eq!(boxed(card, "reason"), "ghar ke kharche ke liye", "{key}");
    }
}

/// Plan 114 RU-N30: the new item's name in a word called "item" or "name".
#[test]
fn the_name_of_a_new_item_is_read_from_its_word() {
    for said in [
        frame("anar", "", "none", "item"),
        worded("", "", "none", "item", &[("item", "anar")]),
        worded("", "", "none", "item", &[("name", "anar")]),
    ] {
        let h = model_books();
        let reply = say(&h, "naya item anar add krdo", std::slice::from_ref(&said));
        let card = card_of(&reply);
        assert_eq!(card.action, DraftAction::Item, "{said}: {card:#?}");
        assert_eq!(boxed(card, "name_en"), "Anar", "{said}");
    }
}

/// Plan 114 RU-P32: "beopari" is his side, never a name. The card asks only the party.
#[test]
fn a_side_word_sent_as_the_name_asks_the_name() {
    for said in [
        frame("", "q.n1", "gave", "adaigi"),
        frame("beopari", "q.n1", "gave", "adaigi"),
        frame("beopari", "q.n1", "gave", ""),
        worded("", "q.n1", "gave", "adaigi", &[("name", "beopari")]),
        worded("", "q.n1", "gave", "adaigi", &[("side", "seller")]),
    ] {
        let h = model_books();
        let reply = say(&h, "beopari ko 20k diye", std::slice::from_ref(&said));
        let card = card_of(&reply);
        assert_eq!(card.action, DraftAction::Payment, "{said}: {card:#?}");
        assert_eq!(boxed(card, "amount"), "20000", "{said}");
        assert_eq!(boxed(card, "party"), "", "{said}");
        assert_eq!(card.missing, ["party"], "{said}");
    }
}

/// Plan 114 RU-L02: he typed "udhar" and the model sent no kind.
#[test]
fn a_kind_he_typed_is_read_when_the_model_sends_none() {
    let h = model_books();
    let aslam = account(&h, AccountType::MoneyLent, "اسلم", "Aslam");
    let reply = say(
        &h,
        "aslam ko 2000 udhar dawai ke liye",
        &[worded("aslam", "q.n1", "none", "", &[("reason", "dawai")])],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::MoneyLent, "{card:#?}");
    assert_eq!(boxed(card, "person"), format!("a{aslam}"));
    assert_eq!(boxed(card, "amount"), "2000");
}

/// Plan 114 RU-K08: the model wrote "freight wala" where he typed "freight wale".
#[test]
fn a_khata_said_in_another_form_is_found() {
    let h = model_books();
    let freight = world::id_of(&h.world.env, "02010002");
    let text = "freight wale ko 10000 diye kiraya khata se";
    for (who, head) in [("freight wale", "kiraya"), ("freight wala", "kiraya khata")] {
        let said = worded(who, "q.n1", "gave", "adaigi", &[("head", head)]);
        let reply = say(&h, text, &[said]);
        let card = card_of(&reply);
        assert_eq!(
            card.action,
            DraftAction::PayableKhataPayment,
            "{who}: {card:#?}"
        );
        assert_eq!(boxed(card, "khata"), format!("a{freight}"), "{who}");
        assert_eq!(boxed(card, "amount"), "10000", "{who}");
    }
}

/// Plan 114 E4 (RU-S02): he typed the name in English letters and the model wrote it in Urdu. The
/// exact name is taken. A name that is only near still asks.
#[test]
fn a_name_in_the_other_script_is_the_same_record() {
    let h = model_books();
    let salim = account(&h, AccountType::Seller, "سلیم", "Salim");
    let reply = say(
        &h,
        "salim ko 5000 diye",
        &[frame("سلیم", "q.n1", "gave", "adaigi")],
    );
    assert_eq!(boxed(card_of(&reply), "party"), format!("a{salim}"));
    // The other way round.
    let h = model_books();
    let salim = account(&h, AccountType::Seller, "سلیم", "Salim");
    let reply = say(
        &h,
        "سلیم کو 5000 دیے",
        &[frame("Salim", "q.n1", "gave", "adaigi")],
    );
    assert_eq!(boxed(card_of(&reply), "party"), format!("a{salim}"));
    // His word is only near the name the model wrote: no record is taken for him.
    let h = model_books();
    account(&h, AccountType::Seller, "سلیم", "Salim");
    let reply = say(
        &h,
        "saleem ko 5000 diye",
        &[frame("سلیم", "q.n1", "gave", "adaigi")],
    );
    assert_eq!(boxed(card_of(&reply), "party"), "", "{reply:#?}");
}

/// Plan 114 RU-K11: the model sent the head and no amount. His message holds one number.
#[test]
fn the_one_number_he_typed_is_the_amount_the_model_left_out() {
    let text = "munshiana 900 ada kar do";
    for said in [
        worded("", "", "none", "", &[("head", "munshiana")]),
        worded("", "", "gave", "adaigi", &[("head", "munshiana")]),
    ] {
        let h = model_books();
        let khata = world::id_of(&h.world.env, "02010004");
        let reply = say(&h, text, std::slice::from_ref(&said));
        let card = card_of(&reply);
        assert_eq!(
            card.action,
            DraftAction::PayableKhataPayment,
            "{said}: {card:#?}"
        );
        assert_eq!(boxed(card, "amount"), "900", "{said}");
        assert_eq!(boxed(card, "khata"), format!("a{khata}"), "{said}");
    }
}

/// With a second number the app cannot tell which is the amount, so the card asks.
#[test]
fn with_two_numbers_the_amount_is_asked() {
    let h = model_books();
    let reply = say(
        &h,
        "munshiana 900 aur 400 ada kar do",
        &[worded("", "", "gave", "adaigi", &[("head", "munshiana")])],
    );
    // No card takes either number: the call is refused so that none is lost.
    assert!(
        reply
            .draft
            .as_ref()
            .is_none_or(|card| boxed(card, "amount").is_empty()),
        "{reply:#?}"
    );
}

/// Two boxes that give different names are not guessed between: the card asks the name.
#[test]
fn two_boxes_that_disagree_on_a_name_ask_it() {
    let h = model_books();
    let said = worded(
        "",
        "",
        "none",
        "item",
        &[("item", "anar"), ("name", "krdo")],
    );
    let reply = say(&h, "naya item anar add krdo", &[said]);
    let card = card_of(&reply);
    assert_eq!(boxed(card, "name_en"), "", "{card:#?}");
}

/// Plan 114 RU-K27: the model sent the whole phrase as the name, and no kind.
#[test]
fn a_whole_phrase_sent_as_the_name_is_read_from_his_words() {
    for said in [
        frame("", "", "none", ""),
        frame("بجلی کا بل", "", "none", ""),
        frame("bijli ka bill", "", "none", ""),
    ] {
        let h = model_books();
        worked::expense_head(&h.world, "بجلی", "Bijli");
        let reply = say(&h, "bijli ka bill", std::slice::from_ref(&said));
        let card = card_of(&reply);
        assert_eq!(card.action, DraftAction::ShopExpense, "{said}: {card:#?}");
        assert_eq!(card.missing, ["amount"], "{said}");
    }
}

/// Plan 114 RU-N13: the opening balance of a new account sent as a word of goods.
#[test]
fn an_opening_balance_sent_in_a_word_of_goods_is_kept() {
    for said in [
        frame("sajid", "q.n1", "none", "account"),
        worded("sajid", "", "none", "account", &[("l1_item", "q.n1")]),
        worded("sajid", "", "none", "account", &[("balance", "q.n1")]),
    ] {
        let h = model_books();
        let reply = say(&h, "sajid ka khata banao 20k", std::slice::from_ref(&said));
        let card = card_of(&reply);
        assert_eq!(card.action, DraftAction::Account, "{said}: {card:#?}");
        assert_eq!(boxed(card, "opening_amount"), "20000", "{said}");
    }
}

/// Plan 114 Section 21: the card of a new person has no amount box. The loan waits behind it with
/// the amount, so the amount is not counted as lost.
#[test]
fn the_amount_of_a_loan_to_a_new_person_waits_behind_his_card() {
    let h = model_books();
    let reply = say(
        &h,
        "ali naam ka naya banda add kro jis ne udhar lena hai 5000",
        &[frame("ali", "q.n1", "none", "udhar_person")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::MoneyLentPerson, "{card:#?}");
    assert_eq!(card.then, Some(DraftAction::MoneyLent), "{card:#?}");
}

/// Plan 114 RU-N33: a word called "staff" says the kind.
#[test]
fn a_word_called_staff_makes_a_new_staff_card() {
    for said in [
        frame("akram", "", "none", "staff"),
        worded("akram", "", "none", "", &[("staff", "akram")]),
    ] {
        let h = model_books();
        let text = "akram ko munshi rakh lo naya amla";
        let reply = say(&h, text, std::slice::from_ref(&said));
        let card = card_of(&reply);
        assert_eq!(card.action, DraftAction::Staff, "{said}: {card:#?}");
    }
}

/// Plan 114 BK-M06: the message asks and writes, and the model dropped the amount of the write.
#[test]
fn the_amount_of_the_write_part_is_kept_beside_a_question() {
    let h = model_books();
    let ans = account(&h, AccountType::Buyer, "انس", "Ans");
    // The question is answered by a second call, so `say` (one call) is not used here.
    let model = json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function", "function": {
                "name": "prepare_entry",
                "arguments": json!({"entries": [frame("ans", "", "took", "wasooli")]})
                    .to_string()}}]}}],
        "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
    });
    let (reply, _) = h.ask(
        "ans ka baqaya batao aur 5000 wasooli likh do",
        None,
        vec![model.clone(), model.clone()],
    );
    let card = card_of(&reply);
    assert_eq!(boxed(card, "party"), format!("a{ans}"), "{card:#?}");
    assert_eq!(boxed(card, "amount"), "5000", "{card:#?}");
    // Money he says has not come yet is never written from the message.
    let h = model_books();
    account(&h, AccountType::Buyer, "انس", "Ans");
    let (reply, _) = h.ask(
        "ans se 5000 wasooli abhi nahi hui",
        None,
        vec![model.clone(), model],
    );
    assert!(
        reply
            .draft
            .as_ref()
            .is_none_or(|card| boxed(card, "amount").is_empty()),
        "{reply:#?}"
    );
}

/// Plan 114 C3: a message that says something was not done makes no new card, not even for the part
/// that was done (the lead's plan B: the parts cannot be told apart for certain). A part that is
/// only still owed ("baaki") keeps the card of the done part.
#[test]
fn a_part_not_done_makes_no_card_and_a_part_still_owed_keeps_the_done_one() {
    let reply_to = |text: &str, amount: &str| {
        let h = model_books();
        let model = json!({
            "model": "openai/gpt-6-luna",
            "choices": [{"finish_reason": "tool_calls", "message": {
                "role": "assistant", "content": null,
                "tool_calls": [{"id": "call_0", "type": "function", "function": {
                    "name": "prepare_entry",
                    "arguments": json!({"entries": [frame("akram", amount, "took", "wasooli")]})
                        .to_string()}}]}}],
            "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
        });
        h.ask(text, None, vec![model.clone(), model]).0
    };
    for amount in ["q.n1", "q.n2"] {
        let reply = reply_to("akram ne 5000 diye, haroon ne 3000 abhi nahi diye", amount);
        assert!(
            reply.draft.is_none() && reply.list.is_none(),
            "{amount}: {reply:#?}"
        );
    }
    // The amount still owed gets no card.
    let reply = reply_to("akram ne 5000 diye, 3000 baaki hai", "q.n2");
    assert!(
        reply
            .draft
            .as_ref()
            .is_none_or(|card| boxed(card, "amount") != "3000"),
        "{reply:#?}"
    );
}

/// The people the typed-kind tests name: a seller, a buyer and a person of ادھار رقم.
fn people() -> Harness {
    let h = model_books();
    account(&h, AccountType::Seller, "سلیم", "Salim");
    account(&h, AccountType::Buyer, "انس", "Ans");
    account(&h, AccountType::MoneyLent, "صدام", "Sadam");
    h
}

/// The card's kind for one frame of the model, with the kind it sent.
fn kind_of_card(text: &str, who: &str, direction: &str, model_kind: &str) -> DraftAction {
    let h = people();
    eprintln!("PROBE {text} {model_kind:?}");
    let reply = say(&h, text, &[frame(who, "q.n1", direction, model_kind)]);
    card_of(&reply).action
}

/// Plan 114 Section 19.1: he typed the kind. The model sends none, or one his words do not say:
/// his word wins (PRD FR-17.13 for پیشگی and ادائیگی).
#[test]
fn the_kind_he_typed_wins_over_an_empty_or_wrong_kind() {
    use DraftAction as A;
    for (text, who, direction, wrong, expected) in [
        (
            "salim ki peshgi 18000 kar do",
            "salim",
            "gave",
            "adaigi",
            A::Advance,
        ),
        (
            "سلیم کی پیشگی 18000 کر دو",
            "salim",
            "gave",
            "adaigi",
            A::Advance,
        ),
        (
            "salim ko 18000 adaigi likho",
            "salim",
            "gave",
            "peshgi",
            A::Payment,
        ),
        // A buyer paid with no word would be an advance: his word is ادائیگی.
        (
            "ans ko 5000 adaigi likho",
            "ans",
            "gave",
            "wasooli",
            A::Payment,
        ),
        ("انس کو 5000 ادائیگی", "ans", "gave", "wasooli", A::Payment),
        ("ans se 5000 wasooli", "ans", "none", "peshgi", A::Receipt),
        (
            "salim se peshgi wapas 5000",
            "salim",
            "took",
            "adaigi",
            A::Receipt,
        ),
        (
            "sadam ko 2000 udhar",
            "sadam",
            "gave",
            "peshgi",
            A::MoneyLent,
        ),
        (
            "sadam se udhar wapas 500",
            "sadam",
            "took",
            "peshgi",
            A::MoneyLentReturn,
        ),
    ] {
        for model_kind in ["", wrong] {
            assert_eq!(
                kind_of_card(text, who, direction, model_kind),
                expected,
                "{text} with kind {model_kind:?}"
            );
        }
    }
}

/// خرچہ and سرمایہ, typed and not sent.
#[test]
fn an_expense_and_a_capital_word_name_the_kind() {
    use DraftAction as A;
    for (text, who, direction, wrong, expected) in [
        (
            "bijli kharcha 800",
            "bijli",
            "gave",
            "adaigi",
            A::ShopExpense,
        ),
        ("بجلی خرچہ 800", "بجلی", "gave", "adaigi", A::ShopExpense),
        (
            "Partner A ka sarmaya 5000",
            "Partner A",
            "took",
            "wasooli",
            A::CapitalIn,
        ),
    ] {
        for model_kind in ["", wrong] {
            assert_eq!(
                kind_of_card(text, who, direction, model_kind),
                expected,
                "{text} with kind {model_kind:?}"
            );
        }
    }
}

/// The books have no open garden and no open trip: the reply says so, which shows that his word
/// was read as the kind.
#[test]
fn a_garden_and_a_trip_word_name_the_kind() {
    for (text, wrong, code) in [
        ("bagh ki qist 5000", "kharcha", "ErrAssistantNoOpenGarden"),
        ("باغ کی قسط 5000", "adaigi", "ErrAssistantNoOpenGarden"),
        ("safar ka kharcha 500", "adaigi", "ErrAssistantNoOpenTrip"),
    ] {
        for model_kind in ["", wrong] {
            let h = people();
            let reply = say(&h, text, &[frame("", "q.n1", "gave", model_kind)]);
            let refused = reply
                .edit_refusal
                .as_ref()
                .map(|r| format!("{:?}", r.error.code));
            assert_eq!(refused.as_deref(), Some(code), "{text} with {model_kind:?}");
        }
    }
}

/// Two kinds that clash, or a word against the way of the money, ask the type. Two words that say
/// one thing are left as they were.
#[test]
fn two_clashing_kinds_ask_the_type() {
    for (text, who, direction) in [
        ("salim ko 5000 peshgi udhar", "salim", "gave"),
        ("ans ko 5000 wasooli adaigi", "ans", "gave"),
        ("salim ko 500 wasooli", "salim", "gave"),
    ] {
        assert_eq!(
            kind_of_card(text, who, direction, ""),
            DraftAction::Entry,
            "{text}"
        );
    }
}

/// PRD FR-15.7: an advance is made only with پیشگی. When he writes it and money goes out, the card
/// is an advance, whatever kind the model gave (the lead's ruling: "peshgi wali adaigi" was a
/// payment here). Money coming in is a return, and "peshgi aur adaigi" is asked.
#[test]
fn the_word_peshgi_makes_an_advance_when_money_goes_out() {
    use DraftAction as A;
    let kinds = ["", "adaigi", "peshgi"];
    for text in [
        "salim ko peshgi wali adaigi 5000",
        "peshgi ki adaigi 5000 salim ko",
        "salim ko 5000 peshgi ada kar do",
        "سلیم کو 5000 پیشگی کی ادائیگی",
    ] {
        for model_kind in kinds {
            assert_eq!(
                kind_of_card(text, "salim", "gave", model_kind),
                A::Advance,
                "{text} with kind {model_kind:?}"
            );
        }
    }
    for model_kind in kinds {
        assert_eq!(
            kind_of_card(
                "salim ko 5000 peshgi aur adaigi",
                "salim",
                "gave",
                model_kind
            ),
            A::Entry,
            "{model_kind:?}"
        );
        assert_eq!(
            kind_of_card("salim se 5000 peshgi wasooli", "salim", "took", model_kind),
            A::Receipt,
            "{model_kind:?}"
        );
    }
}

/// Money review of the typed kinds: "ada" is a verb, not the kind, and a verb of money does not make
/// a head of expense or a partner a party.
#[test]
fn a_verb_is_no_kind_and_a_head_or_partner_stays_one() {
    use DraftAction as A;
    for (text, who, direction, expected) in [
        // Money that came in from a buyer, said with "ada".
        ("ans ne 5000 ada kiye", "ans", "took", A::Receipt),
        ("ans ne 5000 adaigi ki", "ans", "took", A::Receipt),
        (
            "salim ko 5000 peshgi ada kar do",
            "salim",
            "gave",
            A::Advance,
        ),
        (
            "salim ko 18000 peshgi de do safar se pehle",
            "salim",
            "gave",
            A::Advance,
        ),
        (
            "bijli bill 500 ada kiya",
            "bijli bill",
            "gave",
            A::ShopExpense,
        ),
        ("bijli ki adaigi 500", "bijli", "gave", A::ShopExpense),
        (
            "Partner A se 500 wasooli",
            "Partner A",
            "took",
            A::CapitalIn,
        ),
    ] {
        for model_kind in ["", "adaigi"] {
            // The model's own "adaigi" is kept when the words say it, so only the empty kind is
            // held to the books for a head.
            if model_kind == "adaigi" && text.starts_with("bijli ki") {
                continue;
            }
            assert_eq!(
                kind_of_card(text, who, direction, model_kind),
                expected,
                "{text} with kind {model_kind:?}"
            );
        }
    }
}

/// "peshgi nahi, adaigi": he denies the advance, so no advance card is made.
#[test]
fn a_denied_peshgi_is_no_advance() {
    for model_kind in ["", "adaigi"] {
        let h = people();
        let reply = say(
            &h,
            "salim ko 5000 peshgi nahi adaigi",
            &[frame("salim", "q.n1", "gave", model_kind)],
        );
        assert!(
            reply
                .draft
                .as_ref()
                .is_none_or(|card| card.action != DraftAction::Advance),
            "{model_kind:?}: {reply:#?}"
        );
    }
}

/// Money review: a turned-down or cut پیشگی makes no advance, and a person of ادھار رقم takes money
/// lent, never an advance.
#[test]
fn peshgi_put_aside_or_said_of_a_lent_person_is_no_advance() {
    for text in [
        "salim ki peshgi kaat kar baqi 20000 adaigi kar do",
        "salim ko peshgi ki jagah 5000 adaigi likho",
        "salim ko 5000 peshgi wali nahi adaigi likho",
    ] {
        let h = people();
        let reply = say(&h, text, &[frame("salim", "q.n1", "gave", "adaigi")]);
        assert!(
            reply
                .draft
                .as_ref()
                .is_none_or(|card| card.action != DraftAction::Advance),
            "{text}: {reply:#?}"
        );
    }
    for model_kind in ["", "adaigi"] {
        assert_eq!(
            kind_of_card(
                "sadam ko 5000 peshgi ada kar do",
                "sadam",
                "gave",
                model_kind
            ),
            DraftAction::MoneyLent,
            "{model_kind:?}"
        );
    }
}

/// Lead: "akram ne 5000 diye, 3000 baaki hai" is one receipt of 5,000, in either order, even when the
/// model also sends a row of the 3,000. The 3,000 is never a card and the model is not asked for it.
#[test]
fn money_still_owed_is_never_a_card() {
    for (text, done, owed) in [
        ("akram ne 5000 diye, 3000 baaki hai", "q.n1", "q.n2"),
        ("3000 baaki hai, akram ne 5000 diye", "q.n2", "q.n1"),
    ] {
        for extra in [false, true] {
            let h = model_books();
            let mut frames = vec![frame("akram", done, "took", "wasooli")];
            if extra {
                frames.push(frame("", owed, "none", ""));
            }
            let reply = say(&h, text, &frames);
            assert_eq!(
                reply.outcome,
                AskOutcome::Draft,
                "{text} {extra}: {reply:#?}"
            );
            let amounts: Vec<String> = match (&reply.draft, &reply.list) {
                (Some(card), _) => vec![boxed(card, "amount").to_owned()],
                (None, Some(_)) => rows(&reply).into_iter().map(|(_, a)| a).collect(),
                (None, None) => Vec::new(),
            };
            assert_eq!(amounts, ["5000"], "{text} {extra}: {reply:#?}");
        }
    }
}

/// Lead: a part of a whole balance in a list is asked, never the 500 and never the whole balance,
/// and the other row of the list is ready with its own 2,000.
#[test]
fn a_part_of_a_balance_in_a_list_is_asked_and_the_other_row_is_ready() {
    for akram_amount in ["q.n1", "pura", ""] {
        let h = model_books();
        let reply = say(
            &h,
            "akram pura bakaya minus 500, arshad 2000 ki wasooli",
            &[
                frame("akram", akram_amount, "took", "wasooli"),
                frame("arshad", "q.n2", "took", "wasooli"),
            ],
        );
        assert_eq!(
            reply.outcome,
            AskOutcome::Draft,
            "{akram_amount}: {reply:#?}"
        );
        let list = reply.list.as_ref().expect("a list");
        let [akram, arshad] = list.rows.as_slice() else {
            panic!("{akram_amount}: two rows: {list:#?}");
        };
        assert_eq!(
            boxed(&akram.card, "amount"),
            "",
            "{akram_amount}: {akram:#?}"
        );
        assert!(
            akram.card.missing.iter().any(|key| key == "amount"),
            "{akram_amount}: {akram:#?}"
        );
        assert_eq!(
            boxed(&arshad.card, "amount"),
            "2000",
            "{akram_amount}: {arshad:#?}"
        );
        assert!(
            arshad.card.missing.is_empty(),
            "{akram_amount}: {arshad:#?}"
        );
    }
}

/// Lead: Umar writes without commas. The number a "baaki" word speaks about is owed: it is no card
/// and no question, with or without a second row from the model.
#[test]
fn money_still_owed_without_a_comma_is_never_a_card() {
    for (text, done, owed) in [
        ("akram ne 5000 diye 3000 baaki", "q.n1", "q.n2"),
        ("akram ne 5000 diye 3000 baaki hai", "q.n1", "q.n2"),
        ("3000 baaki hai akram ne 5000 diye", "q.n2", "q.n1"),
        ("akram ne 5000 diye baaki 3000", "q.n1", "q.n2"),
    ] {
        for extra in [false, true] {
            let h = model_books();
            let mut frames = vec![frame("akram", done, "took", "wasooli")];
            if extra {
                frames.push(frame("", owed, "none", ""));
            }
            let reply = say(&h, text, &frames);
            assert_eq!(
                reply.outcome,
                AskOutcome::Draft,
                "{text} {extra}: {reply:#?}"
            );
            let amounts: Vec<String> = match (&reply.draft, &reply.list) {
                (Some(card), _) => vec![boxed(card, "amount").to_owned()],
                (None, Some(_)) => rows(&reply).into_iter().map(|(_, a)| a).collect(),
                (None, None) => Vec::new(),
            };
            assert_eq!(amounts, ["5000"], "{text} {extra}: {reply:#?}");
        }
    }
}

/// Here the owed money was paid: the number is never dropped in silence.
#[test]
fn owed_money_that_was_paid_is_not_dropped() {
    for (text, frames, wanted) in [
        (
            "akram ke 5000 baaki thay wo mil gaye",
            vec![frame("akram", "q.n1", "took", "wasooli")],
            vec!["5000"],
        ),
        (
            "akram ne baaki 3000 bhi de diye",
            vec![frame("akram", "q.n1", "took", "wasooli")],
            vec!["3000"],
        ),
        (
            "akram ne 5000 diye, baaki 3000 bhi de diye",
            vec![
                frame("akram", "q.n1", "took", "wasooli"),
                frame("akram", "q.n2", "took", "wasooli"),
            ],
            vec!["5000", "3000"],
        ),
    ] {
        let h = model_books();
        let reply = say(&h, text, &frames);
        let shown: Vec<String> = match (&reply.draft, &reply.list) {
            (Some(card), _) => vec![boxed(card, "amount").to_owned()],
            (None, Some(_)) => rows(&reply).into_iter().map(|(_, a)| a).collect(),
            (None, None) => Vec::new(),
        };
        assert_eq!(shown, wanted, "{text}: {reply:#?}");
    }
}
