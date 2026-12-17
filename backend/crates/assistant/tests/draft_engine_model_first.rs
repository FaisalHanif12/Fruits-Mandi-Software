//! Plan 114 Section 17.5: the model reads, the app checks. The app's own reader takes a write only
//! when it is short and it understands every word; every other write goes to the model, which only
//! names the kind, the role, the name as typed and the amount. The app takes every amount from the
//! message, the side from its words, and never makes a name from a sentence. Writes are not counted
//! (PRD FR-7.81). Each case prints the number of model calls it made.
//!
//! The world is the worked day. The model is recorded: no test calls the network.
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
use mandi_assistant::draft::{DraftAction, DraftCard};
use mandi_assistant::limits::DAILY_LIMIT;
use serde_json::{Value, json};

fn ready() -> Harness {
    let h = Harness::day();
    h.runtime.set_local(true);
    h
}

fn usage() -> Value {
    json!({"prompt_tokens": 1000, "completion_tokens": 50,
        "prompt_tokens_details": {"cached_tokens": 0},
        "completion_tokens_details": {"reasoning_tokens": 20}})
}

/// The model's `prepare_entry` call for one entry.
fn prepare(action: &str, fields: &[(&str, &str)]) -> Value {
    let args = json!({"entries": [told::frame(action, fields)]});
    json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function",
                "function": {"name": "prepare_entry", "arguments": args.to_string()}}]}}],
        "usage": usage(),
    })
}

/// A reply that is no answer and no entry (cut off): it counts as a question.
fn cut_off() -> Value {
    json!({"model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "length", "message": {"role": "assistant", "content": "{"}}],
        "usage": usage()})
}

/// The reply and the number of model calls, printed for the report.
fn heard(h: &Harness, text: &str, replies: Vec<Value>) -> (AskReply, usize) {
    let (reply, requests) = h.ask(text, None, replies);
    eprintln!("model calls {} | {text}", requests.len());
    (reply, requests.len())
}

fn card_of(reply: AskReply, text: &str) -> DraftCard {
    reply
        .draft
        .unwrap_or_else(|| panic!("a card for {text:?}: {:?}", reply.outcome))
}

/// A card the app reads by itself, with no model call.
fn read_alone(h: &Harness, text: &str) -> DraftCard {
    let (reply, calls) = heard(h, text, Vec::new());
    assert_eq!(calls, 0, "{text:?} needs no model");
    assert_eq!(reply.count_today, 0);
    card_of(reply, text)
}

/// A card the model reads: one call, not counted.
fn read_by_model(h: &Harness, text: &str, fields: &[(&str, &str)]) -> DraftCard {
    let (reply, calls) = heard(h, text, vec![prepare("account", fields)]);
    assert_eq!(calls, 1, "{text:?} goes to the model");
    assert_eq!(reply.count_today, 0, "a write is not counted: {text}");
    card_of(reply, text)
}

fn field<'a>(card: &'a DraftCard, key: &str) -> &'a str {
    card.fields
        .iter()
        .find(|f| f.key == key)
        .map_or("", |f| f.text.as_str())
}

fn assert_new_buyer(card: &DraftCard, amount: &str, side: &str, text: &str) {
    assert_eq!(card.action, DraftAction::Account, "{text}: {card:#?}");
    assert_eq!(field(card, "kind"), "buyer", "{text}: {card:#?}");
    assert!(
        field(card, "name_en") == "Boon" || field(card, "name_ur") == "بون",
        "{text}: {card:#?}"
    );
    assert_eq!(field(card, "opening_amount"), amount, "{text}: {card:#?}");
    assert_eq!(field(card, "opening_side"), side, "{text}: {card:#?}");
}

const UMAR: &str =
    "boon gahaq ke naam ka aik khata banao or uske account main initial amount 20k krdordo";

/// Umar's two messages of 10-12-2026.
#[test]
fn umars_two_messages() {
    let h = ready();
    let card = read_by_model(
        &h,
        UMAR,
        &[
            ("kind", "buyer"),
            ("name_en", "boon"),
            ("opening_amount", "q.n1"),
        ],
    );
    // Nothing is asked: a new buyer's amount is what he owes (PRD FR-7.98 v1.79).
    assert_new_buyer(&card, "20000", "dr", UMAR);
    assert!(card.missing.is_empty(), "{card:#?}");

    let h = ready();
    let second = read_alone(&h, "khata add krdo");
    assert_eq!(second.action, DraftAction::Account);
    assert_eq!(field(&second, "name_en"), "");
    assert_eq!(field(&second, "name_ur"), "");
}

/// W2: a name from the model is checked: never the sentence, never words that ask for something.
#[test]
fn the_model_cannot_make_a_name_from_a_sentence() {
    let h = ready();
    for name in [
        "boon gahaq ke naam ka aik khata banao",
        "boon ke naam ka khata",
        "initial amount",
        "krdordo",
    ] {
        let card = read_by_model(&h, UMAR, &[("name_en", name), ("opening_amount", "q.n1")]);
        assert_eq!(field(&card, "name_en"), "", "{name}: {card:#?}");
        assert_eq!(field(&card, "name_ur"), "", "{name}: {card:#?}");
    }
}

/// W5: the role the model names stands when the Owner's own word says it, in any spelling.
#[test]
fn every_word_for_a_buyer_and_a_seller_gives_the_role() {
    let buyers = [
        "gahak",
        "gahik",
        "gahaq",
        "gaahak",
        "gaahik",
        "grahak",
        "graahak",
        "khareedar",
        "kharidar",
        "khuridar",
        "kharedar",
        "buyer",
        "customer",
        "گاہک",
        "خریدار",
    ];
    let sellers = [
        "beopari",
        "bepari",
        "byopari",
        "bypari",
        "biopari",
        "beopaari",
        "vyapari",
        "zamindar",
        "zamidar",
        "zimidar",
        "zimindar",
        "kisan",
        "kissan",
        "seller",
        "بیوپاری",
    ];
    let h = ready();
    for (words, kind) in [(buyers, "buyer"), (sellers, "seller")] {
        for word in words {
            let text = format!("boon {word} ke naam ka khata banao");
            let card = read_by_model(&h, &text, &[("kind", kind), ("name_en", "boon")]);
            assert_eq!(field(&card, "kind"), kind, "{text}: {card:#?}");
            assert_eq!(field(&card, "name_en"), "Boon", "{text}: {card:#?}");
        }
    }
}

/// The amount is the app's own reading of the message's number, in every way of saying it.
#[test]
fn every_way_of_saying_an_amount_is_read_from_the_message() {
    let forms = [
        ("10k", "10000"),
        ("10K", "10000"),
        ("10 hazar", "10000"),
        ("10 hazaar", "10000"),
        ("das hazar", "10000"),
        ("1.5k", "1500"),
        ("1 lakh", "100000"),
        ("sawa lakh", "125000"),
        ("dedh lakh", "150000"),
        ("ڈیڑھ لاکھ", "150000"),
        ("۱۰۰۰۰", "10000"),
        ("10,000", "10000"),
        ("10000/-", "10000"),
        ("2 lac", "200000"),
        ("10 thousand", "10000"),
    ];
    let h = ready();
    for (said, amount) in forms {
        let text = format!("boon gahak ka khata banao opening {said}");
        let card = read_by_model(
            &h,
            &text,
            &[
                ("kind", "buyer"),
                ("name_en", "boon"),
                ("opening_amount", "q.n1"),
            ],
        );
        // PRD v1.79: a new buyer's amount is what he owes.
        assert_new_buyer(&card, amount, "dr", &text);
    }
}

/// W7: the side is the app's reading of the words, never the model's guess. With no word of a side
/// it follows the role (PRD FR-7.98 v1.79).
#[test]
fn the_side_comes_only_from_the_words() {
    let cases = [
        // With no word of a side the role gives it: "dr" for a buyer (PRD v1.79).
        ("boon gahak ka khata banao 5000", "dr"),
        ("boon gahak ka khata banao opening 5000", "dr"),
        ("boon gahak ka khata banao 5000 purana", "dr"),
        ("boon gahak ka khata banao us ne 5000 dene hain", "dr"),
        ("boon gahak ka khata banao usne 5000 dene hain", "dr"),
        ("boon gahak ka khata banao 5000 lene hain", "dr"),
        (
            "boon gahak ka khata banao hum ne us se 5000 lene hain",
            "dr",
        ),
        ("boon gahak ka khata banao 5000 banam", "dr"),
        ("boon gahak ka khata banao hum ne dene hain 5000", "cr"),
        (
            "boon gahak ka khata banao hum ne us ke 5000 dene hain",
            "cr",
        ),
        ("boon gahak ka khata banao 5000 us ke hain", "cr"),
        ("boon gahak ka khata banao us ko 5000 dene hain", "cr"),
        ("boon gahak ka khata banao 5000 jama", "cr"),
        ("boon gahak ka khata banao lene dene ke 5000", "dr"),
        ("boon gahak ka khata banao dene wale 5000", "dr"),
    ];
    let h = ready();
    for (text, side) in cases {
        // The model guesses "dr" every time; the app takes the side from the words alone.
        let card = read_by_model(
            &h,
            text,
            &[
                ("kind", "buyer"),
                ("name_en", "boon"),
                ("opening_amount", "q.n1"),
                ("opening_side", "dr"),
            ],
        );
        assert_new_buyer(&card, "5000", side, text);
    }
    // The model's guess is ignored for both roles (PRD v1.79). A new buyer, guessed "cr":
    let text = "boon gahak ka khata banao 5000";
    let card = read_by_model(
        &h,
        text,
        &[
            ("kind", "buyer"),
            ("name_en", "boon"),
            ("opening_amount", "q.n1"),
            ("opening_side", "cr"),
        ],
    );
    assert_new_buyer(&card, "5000", "dr", text);
    // A seller's amount is what we owe, whatever side the model guesses.
    let text = "boon beopari ka khata banao 5000";
    let card = read_by_model(
        &h,
        text,
        &[
            ("kind", "seller"),
            ("name_en", "boon"),
            ("opening_amount", "q.n1"),
            ("opening_side", "dr"),
        ],
    );
    assert_eq!(field(&card, "opening_side"), "cr", "{card:#?}");
}

/// Long sentences, as Umar types them: each goes to the model once and opens the right card.
#[test]
fn long_account_sentences_are_read_by_the_model_and_checked() {
    let texts = [
        "boon gahak ke naam ka ek khata banao aur uske khate mein initial amount 20 hazar kar do",
        "ek naya khata banao boon gahak ke naam ka aur us me opening balance 20k likh do",
        "bhai boon gahak ka khata khol do aur 20000 pehle ka baqaya daal do",
        "mujhe boon naam ke gahak ka naya khata chahiye opening 20k",
        "boon grahak ka khata banao us ke account main purana baqaya 20000 hai",
        "naya gahak boon add kar do uska opening amount 20000 rakho",
        "ذرا بون گاہک کے نام کا کھاتہ بنا دو اور اس میں ابتدائی رقم 20000 لکھ دو",
        "boon khareedar ke naam se khata kholein jis ka purana baqaya 20k hai",
        "kindly boon buyer ka account create kar dein opening balance 20,000",
        "sir boon gahak ka account bana dein, initial 20k",
        "boon ke naam ka gahak khata banado aur initial amount 20k add krdo",
        "aik naya account banao jiska naam boon ho aur wo gahak hai opening 20 hazar",
        "boon gahaq ka khata bana do account main 20k initial raqam dalo",
        "boon gahak ka khata banao or usme 20 hazar pehle ka add karo",
        "yaar boon naam ka ek gahak hai us ka khata khol ke 20000 shuru ka likh do",
    ];
    let h = ready();
    for text in texts {
        let name = if text.contains("بون") {
            ("name_ur", "بون")
        } else {
            ("name_en", "boon")
        };
        let card = read_by_model(
            &h,
            text,
            &[("kind", "buyer"), name, ("opening_amount", "q.n1")],
        );
        // PRD v1.79: a new buyer's amount is what he owes.
        assert_new_buyer(&card, "20000", "dr", text);
    }
}

#[test]
fn short_writes_are_read_by_the_app() {
    let receipts = [
        "wasooli",
        "wasuli",
        "wasoli",
        "wusooli",
        "wasooly",
        "vasooli",
        "vasuli",
        "wasool",
        "vasool",
        "recovery",
        "وصولی",
    ];
    let payments = [
        "adaigi",
        "adayegi",
        "adaegi",
        "adayigi",
        "adaygi",
        "adagi",
        "adaygee",
        "payment",
        "ادائیگی",
    ];
    let advances = [
        "peshgi",
        "pishgi",
        "pashgi",
        "peshagi",
        "paishgi",
        "pesgi",
        "advance",
        "پیشگی",
    ];
    let expenses = [
        "kharcha", "kharch", "kharche", "kharchah", "karcha", "expense", "خرچہ",
    ];
    let h = ready();
    let mut cases: Vec<(String, DraftAction)> = receipts
        .iter()
        .map(|w| (format!("akram se 5000 {w}"), DraftAction::Receipt))
        .collect();
    cases.extend(
        payments
            .iter()
            .map(|w| (format!("rahim ko 3000 {w}"), DraftAction::Payment)),
    );
    cases.extend(
        advances
            .iter()
            .map(|w| (format!("rahim ko 5000 {w} likh do"), DraftAction::Advance)),
    );
    cases.extend(
        expenses
            .iter()
            .map(|w| (format!("bijli {w} 1200 kar do"), DraftAction::ShopExpense)),
    );
    for (text, action) in cases {
        let card = read_alone(&h, &text);
        assert_eq!(card.action, action, "{text}: {card:#?}");
    }
    // No word for the kind and no way the money went: the card asks it, and guesses none.
    let card = read_alone(&h, "akram 5000");
    assert_eq!(card.action, DraftAction::Entry, "{card:#?}");
    // Money taken from a buyer says the kind by itself (plan 114 18).
    let card = read_alone(&h, "akram se 5000 liye");
    assert_eq!(card.action, DraftAction::Receipt, "{card:#?}");
}

/// A word the reader cannot place, a new record with a name, a negation, a long message: the model
/// reads it and the app makes no card of its own.
#[test]
fn every_other_write_goes_to_the_model() {
    let messages = [
        "boon gahak ka khata banao",
        "naya gahak boon khata",
        "boon ka khata banao",
        "boon ke bete ko gahak bana ke khata kholo",
        "boon gahak ka khata mat banao",
        "akram ne 5000 diye",
        "rahim ko 3000 diye",
        "akram se 5000 wasooli mat likhna",
        "akram se 5000 wasooli lekin cheque abhi clear nahi",
        "zulfiqar ki wasooli 5000 add kar do",
        "rahim ne 5000 pakraye",
        "multan wale ko 5000 pakra di adaigi likho",
        "akram dukan pe aaya tha 5000 rupay de gaya wasooli likh do",
        "naya shehr multan add karo",
        "naya item aloo add karo",
        "naya bagh sultan 50000 ka",
        "azlan zamindar ka khata khol ke uski fasal ka hisab likh do",
    ];
    for text in messages {
        let h = ready();
        let (reply, calls) = heard(&h, text, vec![cut_off()]);
        assert_eq!(calls, 1, "the model reads {text:?}: {reply:#?}");
        assert!(
            reply.draft.is_none() && reply.list.is_none(),
            "{text}: {reply:#?}"
        );
    }
}

/// PRD FR-7.81: a write is not counted and the daily limit never stops it; a question stops at 40.
#[test]
fn writes_are_not_counted_and_pass_the_daily_limit() {
    let h = Harness::day();
    for _ in 0..DAILY_LIMIT {
        h.ask("ikram", None, vec![cut_off()]);
    }
    h.runtime.set_local(true);
    let (question, calls) = heard(&h, "ikram", Vec::new());
    assert_eq!((question.outcome, calls), (AskOutcome::LimitReached, 0));
    assert_eq!(question.count_today, DAILY_LIMIT);

    let text = "boon gahak ke naam ka khata banao";
    let (write, calls) = heard(
        &h,
        text,
        vec![prepare(
            "account",
            &[("kind", "buyer"), ("name_en", "boon")],
        )],
    );
    assert_eq!(calls, 1);
    assert_eq!(write.count_today, DAILY_LIMIT, "not counted");
    assert_eq!(card_of(write, text).action, DraftAction::Account);

    // A short write the app reads alone.
    let (short, calls) = heard(&h, "akram se 5000 wasooli", Vec::new());
    assert_eq!(calls, 0);
    assert_eq!(card_of(short, "short").action, DraftAction::Receipt);

    // A message that looks like a write and is none: the limit holds, nothing more is counted.
    let (no_write, calls) = heard(&h, "akram ka bakaya clear karo", vec![cut_off()]);
    assert_eq!(calls, 1);
    assert_eq!(no_write.outcome, AskOutcome::LimitReached);
    assert_eq!(no_write.count_today, DAILY_LIMIT);
}
