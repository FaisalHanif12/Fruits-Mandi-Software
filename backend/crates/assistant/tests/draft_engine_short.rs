//! Plan 114 (PRD v1.72 FR-7.94, FR-7.98, FR-7.101): the short lines. Backend part T1: every form of an
//! amount is read (C1, S3, S4), a missing amount asks alone (C2, S2), a name that is not in the books
//! gives close names and holds no other line (C3, S9), a list takes up to 50 lines.
//!
//! The row ids of Section 11 are in the test names: `s1_`, `s2_` ... `l5_`.
//!
//! The world is the worked day (cash 58,484). A recorded model with NO replies is enough for the
//! app's own reader; a test of the model's `prepare_entry` records its call.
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
use mandi_assistant::draft::list::{DraftList, ListRowState};
use mandi_assistant::draft::{
    AssistantDraftAnswerInput, DraftAction, DraftCard, DraftMode, DraftQuestion, engine,
};
use mandi_assistant::step::AssistantStep;
use mandi_services::ServiceError;
use mandi_services::core::accounts::AccountType;
use mandi_services::core::error::ErrorCode;
use mandi_services::core::vouchers::{PaymentInput, RemovedPaymentFields};
use mandi_services::vouchers;
use serde_json::{Value, json};
use told::{told, told_many};

fn ready() -> Harness {
    let h = Harness::day();
    h.runtime.set_local(true);
    h
}

/// A message the app reads itself: no model call and nothing counted.
fn say(h: &Harness, text: &str) -> AskReply {
    let (reply, requests) = h.ask(text, None, Vec::new());
    assert!(requests.is_empty(), "the model was called for {text:?}");
    assert_eq!(reply.count_today, 0, "{text:?} must not count");
    reply
}

fn card_of(reply: &AskReply) -> &DraftCard {
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
    reply.draft.as_ref().expect("a card")
}

fn list_of(reply: &AskReply) -> &DraftList {
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
    reply.list.as_ref().expect("a list")
}

fn text<'a>(card: &'a DraftCard, key: &str) -> &'a str {
    card.fields
        .iter()
        .find(|f| f.key == key)
        .map_or("", |f| f.text.as_str())
}

fn question_of(card: &DraftCard) -> &DraftQuestion {
    card.question.as_ref().expect("a question")
}

/// The Owner's answer to the question of a card: a button or typed words. It never calls the model.
fn answer(
    h: &Harness,
    reply: &AskReply,
    key: &str,
    typed: Option<&str>,
    choice: Option<&str>,
) -> Result<AskReply, ServiceError> {
    let card = reply.draft.as_ref().expect("a card to answer");
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let deps = h.deps(&client, &emit);
    let result = engine::answer(
        &deps,
        &AssistantDraftAnswerInput {
            conversation_id: reply.conversation_id.clone(),
            draft_id: card.draft_id.clone(),
            key: key.to_owned(),
            text: typed.map(str::to_owned),
            choice: choice.map(str::to_owned),
        },
    );
    assert!(
        client.requests().is_empty(),
        "an answer never calls the model"
    );
    result
}

fn paisa(rupees: i64) -> i64 {
    world::rupees(rupees).as_paisa()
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

fn entry(action: &str, fields: &[(&str, &str)]) -> Value {
    told::frame(action, fields)
}

// ---- Umar's two messages, as he typed them (10-12-2026) -----------------------------------------

/// S1: "haroon ki wasooli 10k add krdo": one ready line, 10,000, no question.
#[test]
fn s1_umars_first_message_is_one_ready_line_of_10000() {
    let h = ready();
    let reply = say(&h, "akram ki wasooli 10k add krdo");
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt);
    assert_eq!(text(card, "party"), format!("a{}", h.world.akram));
    assert_eq!(text(card, "amount"), "10000");
    assert!(card.missing.is_empty(), "{:?}", card.missing);
    assert!(card.question.is_none());
}

/// L1, L2: "X ki wasooli 10k or Y ki 20k or Z ki 50k add krdo": three lines with their amounts. The
/// name that is in no account says so on its own line and holds no other line (S9, C3).
#[test]
fn l1_umars_second_message_is_three_lines_and_the_unknown_one_holds_no_other() {
    let h = ready();
    let reply = told_many(
        &h,
        "akram ki wasooli 10k or arshad ki 20k or faraz ki 50k add krdo",
        None,
        &[
            ("receipt", &[("party", "akram"), ("amount", "q.n1")]),
            ("receipt", &[("party", "arshad"), ("amount", "q.n2")]),
            ("receipt", &[("party", "faraz"), ("amount", "q.n3")]),
        ],
    );
    let list = list_of(&reply);
    assert_eq!(list.rows.len(), 3, "{list:#?}");
    assert_eq!(list.rows[0].amount, Some(paisa(10_000)));
    assert_eq!(list.rows[1].amount, Some(paisa(20_000)));
    assert_eq!(list.rows[2].amount, Some(paisa(50_000)));
    assert_eq!(list.rows[0].state, ListRowState::Ready);
    assert_eq!(list.rows[1].state, ListRowState::Ready);
    assert_eq!(list.rows[2].state, ListRowState::NotFound);
    // Only the two ready lines are in the totals: 58,484 + 10,000 + 20,000.
    assert_eq!(list.totals.count, 2);
    assert_eq!(list.totals.money_in, paisa(30_000));
    assert_eq!(list.totals.cash_after, paisa(88_484));
}

// ---- C1: every form of an amount, in both readers (S3, S4) ---------------------------------------

/// S3: the app's own reader.
#[test]
fn s3_every_amount_form_is_read_by_the_app_reader() {
    let h = ready();
    for (form, rupees) in [
        ("10k", "10000"),
        ("10K", "10000"),
        ("1.5k", "1500"),
        ("10 hazar", "10000"),
        ("das hazar", "10000"),
        ("1.5 lakh", "150000"),
        ("dedh lakh", "150000"),
        ("10,000", "10000"),
        ("10000/-", "10000"),
        ("۱۰۰۰۰", "10000"),
        ("دس ہزار", "10000"),
    ] {
        let reply = say(&h, &format!("akram se {form} wasooli"));
        let card = card_of(&reply);
        assert_eq!(text(card, "amount"), rupees, "{form}");
        assert_eq!(text(card, "party"), format!("a{}", h.world.akram), "{form}");
    }
}

/// S3: the model's `q.n1`.
#[test]
fn s3_every_amount_form_is_a_number_the_model_may_name() {
    let h = ready();
    for (form, rupees) in [("10k", "10000"), ("dedh lakh", "150000"), ("1.5k", "1500")] {
        let question = format!("akram ne {form} diye");
        let (reply, requests) = h.ask(
            &question,
            None,
            vec![call(
                "prepare_entry",
                &json!({"entries": [entry("receipt", &[("party", "akram"), ("amount", "q.n1")])]}),
            )],
        );
        assert_eq!(requests.len(), 1, "{form}");
        assert_eq!(
            text(card_of(&reply), "amount"),
            rupees,
            "{form}: {reply:#?}"
        );
    }
}

/// S4: not whole rupees, zero, negative, too large: not read, the line asks the amount.
#[test]
fn s4_an_amount_that_cannot_be_read_is_asked_never_guessed() {
    let h = ready();
    let reply = say(&h, "akram se 1.2345k wasooli");
    let card = card_of(&reply);
    assert_eq!(text(card, "amount"), "", "{card:#?}");
    assert_eq!(card.missing, ["amount"]);
    // Zero, a minus and a number past the books are no entry: no card, with the reason (plan 114
    // 17.6).
    for (form, code) in [
        ("0", ErrorCode::ErrMustBeMoreThanZero),
        ("0k", ErrorCode::ErrMustBeMoreThanZero),
        ("-5000", ErrorCode::ErrNegativeNotAllowed),
        ("99999999999999999", ErrorCode::ErrAmountTooLarge),
    ] {
        let reply = say(&h, &format!("akram se {form} wasooli"));
        assert_eq!(reply.outcome, AskOutcome::ChangeRefused, "{form}");
        assert!(reply.draft.is_none(), "{form}");
        assert_eq!(
            reply.edit_refusal.map(|r| r.error.code),
            Some(code),
            "{form}"
        );
    }
}

/// A dash between a name and its amount is a dash, not a minus.
#[test]
fn s3_a_dash_between_a_name_and_an_amount_is_not_a_minus() {
    let h = ready();
    let reply = say(&h, "akram - 5000 wasooli");
    assert_eq!(text(card_of(&reply), "amount"), "5000");
}

/// The words "add" and "naya" make a voucher new only where they say so (money agent, plan 114 C1):
/// a change to a saved entry is never a second new voucher.
#[test]
fn e6_a_change_to_a_saved_entry_is_never_read_as_a_new_voucher() {
    use mandi_assistant::draft::hear::{hear, says_new};
    for change in [
        "akram ki wasooli ko 3000 kar do",
        "akram ki wasooli ko naya amount 3000 kar do",
        "akram ki wasooli mein 2000 add kar do",
    ] {
        assert!(!says_new(change), "{change}");
        assert!(hear(change).is_none(), "{change}");
    }
    assert!(says_new("haroon ki wasooli 10k add krdo"));
    assert!(says_new("akram ki naya wasooli 3000"));
}

// ---- the limit of 50 lines (plan 114 L5) ---------------------------------------------------------

/// The reply of the model for 50 lines, as the model writes it: a party and an amount for each line
/// (a day or a narration only when the Owner names one). It is measured with the tokenizer of the
/// prompt test, and must fit one model call with room for the reasoning (the budget is in `limits`).
#[test]
fn l5_a_fifty_line_reply_fits_one_model_call() {
    use mandi_assistant::limits::{
        MAX_CALL_OUTPUT_TOKENS, MAX_LIST_ROWS, MAX_OUTPUT_TOKENS, MAX_QUESTION_CHARS,
    };
    let tokens_of = |party: &str, extra: bool| {
        let entries: Vec<Value> = (1..=50)
            .map(|n| {
                let amount = format!("q.n{n}");
                let day = format!("q.n{}", n + 50);
                let mut fields = vec![("party", party), ("amount", amount.as_str())];
                if extra {
                    fields.push(("date", day.as_str()));
                    fields.push(("narration", "پچھلے حساب کی وصولی"));
                }
                entry("receipt", &fields)
            })
            .collect();
        tiktoken_rs::o200k_base()
            .expect("tokenizer")
            .encode_with_special_tokens(&json!({ "entries": entries }).to_string())
            .len()
    };
    let roman = tokens_of("haroon", false);
    let urdu = tokens_of("عبدالرحمٰن ٹریڈرز", false);
    let worst = tokens_of("عبدالرحمٰن ٹریڈرز لاہور", true);
    eprintln!("50 lines: roman {roman}, urdu {urdu}, with day and narration {worst} tokens");
    assert_eq!(MAX_LIST_ROWS, 50);
    // The reasoning of a call (100 to 600 tokens, plan 82) counts in the same limit.
    let room = usize::try_from(MAX_CALL_OUTPUT_TOKENS.saturating_sub(600)).expect("fits");
    assert!(urdu <= room, "{urdu} tokens of 50 Urdu lines, room {room}");
    // 50 lines of the form "haroon ki wasooli 10k" with a connector fit the question box.
    const {
        assert!(50 * "haroon ki wasooli 10000 or ".len() <= MAX_QUESTION_CHARS);
        assert!(MAX_CALL_OUTPUT_TOKENS < MAX_OUTPUT_TOKENS);
    };
}

// ---- the short question of each state (plan 114 C2, Section 11.1) ---------------------------------

/// S2: the amount is missing. The line asks the amount alone, and names the party.
#[test]
fn s2_a_missing_amount_asks_alone_and_names_the_party() {
    let h = ready();
    // The model reads "akram ki wasooli likho" and prepares a line with the party only.
    let (reply, _) = h.ask(
        "akram ki wasooli likho",
        None,
        vec![call(
            "prepare_entry",
            &json!({"entries": [entry("receipt", &[("party", "akram")])]}),
        )],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt);
    assert_eq!(card.missing, vec!["amount"]);
    let question = question_of(card);
    assert_eq!(question.key, "amount");
    assert_eq!(question.ask, "assistant-ask-amount");
    assert!(question.choices.is_empty() && question.typed.is_none());
    assert!(
        card.name
            .as_ref()
            .is_some_and(|n| n.name_en.starts_with("Akram"))
    );
}

/// S5: two numbers and none said to be the amount. The line asks which, with each number a button;
/// nothing is guessed. A number that is the party's code is the code, not an amount.
#[test]
fn s5_two_numbers_ask_which_is_the_amount_and_a_code_is_no_amount() {
    let h = ready();
    let reply = say(&h, "akram 3000 5000 wasooli");
    let card = card_of(&reply);
    assert_eq!(text(card, "amount"), "", "never guessed: {card:#?}");
    let question = question_of(card);
    assert_eq!(
        (question.key.as_str(), question.ask.as_str()),
        ("amount", "assistant-ask-which-amount")
    );
    let numbers: Vec<&str> = question.choices.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(numbers, ["3000", "5000"]);
    // The button is the amount.
    let after = answer(&h, &reply, "amount", None, Some("5000")).unwrap();
    let card = card_of(&after);
    assert_eq!(text(card, "amount"), "5000");
    assert!(card.missing.is_empty(), "{card:#?}");
    // A code beside the amount: the code names the party, the other number is the amount.
    let code: String = common::raw(&h.world.dir)
        .query_row(
            "SELECT code FROM accounts WHERE id = ?1",
            [h.world.akram],
            |r| r.get(0),
        )
        .unwrap();
    let coded = say(&h, &format!("akram {code} 5000 wasooli"));
    assert_eq!(text(card_of(&coded), "amount"), "5000", "{coded:#?}");
}

/// S6: the party is missing. The line asks who.
#[test]
fn s6_a_missing_party_asks_who() {
    let h = ready();
    let reply = say(&h, "wasooli 5000");
    let card = card_of(&reply);
    assert_eq!(card.missing, vec!["party"]);
    let question = question_of(card);
    assert_eq!(
        (question.key.as_str(), question.ask.as_str()),
        ("party", "assistant-ask-party")
    );
    assert_eq!(text(card, "amount"), "5000");
    assert!(card.name.is_none());
}

/// S7: the name fits two to five accounts. The line asks which, with a button for each.
#[test]
fn s7_a_name_two_accounts_have_asks_which_with_buttons() {
    let w = worked::worked_day();
    worked::events_1_to_5(&w);
    let second = world::add_account_tagged(
        &w.env,
        &w.owner,
        AccountType::Buyer,
        ("اکرم", "Akram"),
        (true, ""),
        "K",
    );
    let first = w.akram;
    let h = Harness::over(w);
    h.runtime.set_local(true);
    let reply = say(&h, "akram se 5000 wasooli");
    let card = card_of(&reply);
    let question = question_of(card);
    assert_eq!(
        (question.key.as_str(), question.ask.as_str()),
        ("party", "assistant-ask-which")
    );
    let offered: Vec<&str> = question.choices.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(offered.len(), 2, "{offered:?}");
    assert!(offered.contains(&format!("a{first}").as_str()));
    assert!(offered.contains(&format!("a{second}").as_str()));
    assert!(question.choices.iter().all(|c| c.option.is_some()));
    // "انس کون سا؟": the words the Owner typed for the name come with the question.
    assert_eq!(question.typed.as_deref(), Some("akram"));
    assert_eq!(text(card, "amount"), "5000");
}

/// S8: the name fits more than five accounts. The line asks for more of the name, in a box, and
/// shows no button; the words he typed are told back; the second answer finds the one account.
#[test]
fn s8_a_name_more_than_five_accounts_have_asks_for_more_of_it() {
    let w = worked::worked_day();
    worked::events_1_to_5(&w);
    let mut last = 0;
    for tag in ["B", "C", "D", "E", "F"] {
        last = world::add_account_tagged(
            &w.env,
            &w.owner,
            AccountType::Buyer,
            ("اکرم", "Akram"),
            (true, ""),
            tag,
        );
    }
    let h = Harness::over(w);
    h.runtime.set_local(true);
    let reply = say(&h, "akram se 5000 wasooli");
    let card = card_of(&reply);
    let question = question_of(card);
    assert_eq!(
        (question.key.as_str(), question.ask.as_str()),
        ("party", "assistant-ask-narrow")
    );
    assert!(question.choices.is_empty(), "{question:#?}");
    assert_eq!(question.typed.as_deref(), Some("akram"));
    assert_eq!(text(card, "amount"), "5000");
    let after = answer(&h, &reply, "party", Some("akram f"), None).unwrap();
    assert_eq!(
        text(card_of(&after), "party"),
        format!("a{last}"),
        "{after:#?}"
    );
}

/// S9, C3: a name that is in no account and nothing close to it. The line is kept, with its amount;
/// the party box asks "not found" with the words he typed; no new account is offered, nothing is
/// made, and a button or a name typed again finishes the line.
#[test]
fn s9_a_name_not_in_the_books_asks_not_found_and_makes_nothing() {
    let h = ready();
    let accounts: i64 = common::raw(&h.world.dir)
        .query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))
        .unwrap();
    let reply = told(
        &h,
        "zulfiqar se 5000 wasooli",
        None,
        "receipt",
        &[("party", "zulfiqar"), ("amount", "q.n1")],
    );
    assert!(reply.entry_route.is_none(), "{reply:#?}");
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt);
    assert_eq!(text(card, "party"), "");
    assert_eq!(text(card, "amount"), "5000");
    let question = question_of(card);
    assert_eq!(
        (question.key.as_str(), question.ask.as_str()),
        ("party", "assistant-ask-not-found")
    );
    assert_eq!(question.typed.as_deref(), Some("zulfiqar"));
    assert!(question.choices.is_empty());
    // The Owner types the right name: the line is ready, the amount kept.
    let after = answer(&h, &reply, "party", Some("akram"), None).unwrap();
    let card = card_of(&after);
    assert_eq!(text(card, "party"), format!("a{}", h.world.akram));
    assert_eq!(text(card, "amount"), "5000");
    assert!(card.missing.is_empty(), "{card:#?}");
    let now: i64 = common::raw(&h.world.dir)
        .query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(now, accounts, "no account was made");
}

/// S18: a name the app cannot place but one account is close to it. One question, "کیا آپ کا مطلب
/// ... ہے؟", with that account as the button. Never "no such name" for a name that exists; the
/// button is never taken for him.
#[test]
fn s18_a_close_name_is_asked_as_what_did_you_mean() {
    let h = ready();
    let reply = told(
        &h,
        "arshadiya se 5000 wasooli",
        None,
        "receipt",
        &[("party", "arshadiya"), ("amount", "q.n1")],
    );
    let card = card_of(&reply);
    assert_eq!(text(card, "party"), "", "never picked for him");
    assert_eq!(text(card, "amount"), "5000");
    let question = question_of(card);
    assert_eq!(
        (question.key.as_str(), question.ask.as_str()),
        ("party", "assistant-ask-meant")
    );
    assert_eq!(question.typed.as_deref(), Some("arshadiya"));
    let arshad = format!("a{}", h.world.arshad);
    let buttons: Vec<&str> = question.choices.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(buttons, [arshad.as_str()]);
    let after = answer(&h, &reply, "party", None, Some(&arshad)).unwrap();
    let card = card_of(&after);
    assert_eq!(text(card, "party"), arshad);
    assert!(
        card.missing.is_empty() && card.question.is_none(),
        "{card:#?}"
    );
}

/// S11: a name and an amount and no word for the kind. The card asks the type; the answer turns it
/// into that entry and keeps the party and the amount.
#[test]
fn s11_a_name_and_an_amount_ask_the_type() {
    let h = ready();
    let reply = say(&h, "akram 5000");
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Entry);
    assert_eq!(text(card, "amount"), "5000");
    assert!(
        card.name
            .as_ref()
            .is_some_and(|n| n.name_en.starts_with("Akram"))
    );
    let question = question_of(card);
    assert_eq!(
        (question.key.as_str(), question.ask.as_str()),
        ("type", "assistant-ask-type")
    );
    let types: Vec<&str> = question.choices.iter().map(|c| c.value.as_str()).collect();
    // Akram is a buyer: only what fits a buyer is offered (plan 114 18).
    assert_eq!(types, ["receipt", "advance"]);
    let after = answer(&h, &reply, "type", None, Some("receipt")).unwrap();
    let card = card_of(&after);
    assert_eq!(card.action, DraftAction::Receipt);
    assert_eq!(text(card, "party"), format!("a{}", h.world.akram));
    assert_eq!(text(card, "amount"), "5000");
    assert!(card.missing.is_empty(), "{card:#?}");
}

/// S12: the words disagree with the kind ("akram ko 5000 wasooli": "ko" says the money goes to him).
/// The card asks the type, never guesses; a verb that settles the way is no conflict.
#[test]
fn s12_type_words_that_conflict_ask_the_type() {
    let h = ready();
    let reply = say(&h, "akram ko 5000 wasooli");
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Entry, "{card:#?}");
    assert_eq!(question_of(card).ask, "assistant-ask-type");
    assert_eq!(text(card, "amount"), "5000");
    let paid = say(&h, "akram se 5000 adaigi");
    assert_eq!(card_of(&paid).action, DraftAction::Entry, "{paid:#?}");
    // The right words ask nothing: "ko" with a payment and "se" with a receipt.
    let right = say(&h, "akram ko 5000 adaigi");
    assert_eq!(card_of(&right).action, DraftAction::Payment);
    let right = say(&h, "akram se 5000 wasooli");
    assert_eq!(card_of(&right).action, DraftAction::Receipt);
}

/// S13: no date is today; a day said ("kal", "05-10") is read; a day the app cannot read is asked.
#[test]
fn s13_the_day_is_read_or_asked() {
    let h = ready();
    let today = say(&h, "akram se 5000 wasooli");
    assert_eq!(text(card_of(&today), "date"), "2026-10-10");
    // The books are closed to 09-10: yesterday and 05-10 get no card, with the reason (plan 114
    // 17.6).
    for said in [
        "akram se 5000 wasooli kal",
        "05-10 ko akram se 5000 wasooli",
    ] {
        let reply = say(&h, said);
        assert_eq!(
            reply.edit_refusal.map(|r| r.error.code),
            Some(ErrorCode::ErrDateClosed),
            "{said}"
        );
    }
    // A day that cannot be read ("2-3 baar mein"): the date is asked, never filled in.
    let (reply, _) = h.ask(
        "akram se 2-3 baar mein 5000 aaye",
        None,
        vec![call(
            "prepare_entry",
            &json!({"entries": [entry("receipt", &[("party", "akram"), ("amount", "q.n1")])]}),
        )],
    );
    let card = card_of(&reply);
    assert_eq!(text(card, "date"), "");
    assert!(card.missing.contains(&"date".to_owned()), "{card:#?}");
    // With the amount given, the one question left is the day.
    let reply = answer(&h, &reply, "amount", Some("5000"), None).unwrap();
    let question = question_of(card_of(&reply));
    assert_eq!(
        (question.key.as_str(), question.ask.as_str()),
        ("date", "assistant-ask-date")
    );
}

/// S15: an expense head named is used; a head not named is asked ("کس مد میں؟").
#[test]
fn s15_an_expense_head_is_used_or_asked() {
    let h = ready();
    let named = say(&h, "bijli ka kharcha 1200");
    let card = card_of(&named);
    assert_eq!(card.action, DraftAction::ShopExpense);
    assert!(!text(card, "head").is_empty(), "{card:#?}");
    assert_eq!(text(card, "amount"), "1200");
    let unnamed = say(&h, "kharcha 1200");
    let card = card_of(&unnamed);
    let question = question_of(card);
    assert!(
        ["assistant-ask-head", "assistant-ask-type"].contains(&question.ask.as_str()),
        "{question:#?}"
    );
}

/// S17: a misspelt, Roman name is read by the app to the same line as the right spelling.
#[test]
fn s17_a_misspelt_roman_name_reads_to_the_same_line() {
    let h = ready();
    let good = say(&h, "akram ki wasooli 10k add krdo");
    let bad = say(&h, "akram ki wasoli 10 hazar add kr do");
    let (good, bad) = (card_of(&good), card_of(&bad));
    assert_eq!(bad.action, good.action);
    assert_eq!(text(bad, "party"), text(good, "party"));
    assert_eq!(text(bad, "amount"), "10000");
}

/// S16: the optional words the Owner gave (the collector, the narration) are filled and stay
/// visible as boxes of the line; words the model made up are not taken (rule W7).
#[test]
fn s16_optional_words_the_owner_gave_fill_their_boxes_and_made_up_words_do_not() {
    let h = ready();
    let (reply, _) = h.ask(
        "akram se 5000 wasooli, tafseel: bakaya ki qist",
        None,
        vec![call(
            "prepare_entry",
            &json!({"entries": [entry("receipt", &[
                ("party", "akram"), ("amount", "q.n1"), ("narration", "bakaya ki qist"),
            ])]}),
        )],
    );
    let card = card_of(&reply);
    assert_eq!(text(card, "narration"), "bakaya ki qist");
    let h = ready();
    let (reply, _) = h.ask(
        "akram se 5000 wasooli",
        None,
        vec![call(
            "prepare_entry",
            &json!({"entries": [entry("receipt", &[
                ("party", "akram"), ("amount", "q.n1"), ("narration", "gift for eid"),
            ])]}),
        )],
    );
    assert_eq!(
        text(card_of(&reply), "narration"),
        "",
        "never the model's words"
    );
}

/// Money agent, plan 114 round 4: a part that changes a saved entry is never read as a second new
/// receipt because another part of the message says "nayi" or "add"; and a number word right after an
/// amount ("10 hazar das bagh") is left to the model, so a name word is never taken for a number.
#[test]
fn e6_an_edit_part_in_a_list_and_a_number_word_after_an_amount_are_never_guessed() {
    for text in [
        "akram ki wasooli ko 3000 kar do, haroon ki nayi wasooli 5000",
        "akram ki wasooli mein 2000 add kar do, arshad ki 5000 add",
    ] {
        let h = ready();
        let (reply, _) = h.ask(text, None, Vec::new());
        let new_edit_row = reply.list.as_ref().is_some_and(|list| {
            list.rows
                .iter()
                .any(|row| text.contains("ko 3000") && row.amount == Some(paisa(3_000)))
                || list
                    .rows
                    .iter()
                    .any(|row| text.contains("mein 2000") && row.amount == Some(paisa(2_000)))
        });
        assert!(!new_edit_row, "{text}: {reply:#?}");
    }
    // A number word right after an amount: the app drafts nothing, so no party is guessed from the
    // words left over.
    let h = ready();
    let (reply, _) = h.ask("10 hazar das bagh ko adaigi", None, Vec::new());
    assert!(reply.draft.is_none() && reply.list.is_none(), "{reply:#?}");
}

// ---- وصولی only from a buyer, ادائیگی only to a seller (plan 114 Section 14, Umar 10-12-2026) -----

fn choice_values(card: &DraftCard) -> Vec<String> {
    question_of(card)
        .choices
        .iter()
        .map(|c| c.value.clone())
        .collect()
}

fn wrong_side(card: &DraftCard, typed: &str, amount: &str) {
    assert_eq!(
        text(card, "party"),
        "",
        "never drafted on the wrong side: {card:#?}"
    );
    assert_eq!(text(card, "amount"), amount);
    let question = question_of(card);
    assert_eq!(
        (question.key.as_str(), question.ask.as_str()),
        ("party", "assistant-ask-wrong-side")
    );
    assert_eq!(question.typed.as_deref(), Some(typed));
}

/// A worked day with a seller who is also a buyer by name, and a close buyer of the seller Rahim.
fn two_sides() -> (Harness, i64, i64) {
    let w = worked::worked_day();
    worked::events_1_to_5(&w);
    let seller_akram = world::add_account_tagged(
        &w.env,
        &w.owner,
        AccountType::Seller,
        ("اکرم ٹول ٹیکس", "Akram Toll Tax"),
        (true, ""),
        "S",
    );
    let raheem = world::add_account(
        &w.env,
        &w.owner,
        AccountType::Buyer,
        "رحیم الدین",
        "Raheem",
        true,
        "",
    );
    let h = Harness::over(w);
    h.runtime.set_local(true);
    (h, seller_akram, raheem)
}

/// R1, R2: the right side is taken with no question, also when the name is on both sides.
#[test]
fn r1_r2_the_right_side_is_taken_with_no_question() {
    let (h, seller_akram, _) = two_sides();
    let receipt = say(&h, "akram se 5000 wasooli");
    let card = card_of(&receipt);
    assert_eq!(text(card, "party"), format!("a{}", h.world.akram));
    assert!(
        card.missing.is_empty() && card.question.is_none(),
        "{card:#?}"
    );
    let payment = say(&h, "akram ko 3000 adaigi");
    let card = card_of(&payment);
    assert_eq!(card.action, DraftAction::Payment);
    assert_eq!(text(card, "party"), format!("a{seller_akram}"));
    assert!(
        card.missing.is_empty() && card.question.is_none(),
        "{card:#?}"
    );
}

/// R3: a وصولی from a name that is only a seller. The line is never drafted on him: it says so and
/// offers only close buyers; his own account is not taken even if picked.
#[test]
fn r3_a_wasooli_from_a_seller_is_never_drafted_on_him() {
    let (h, _, raheem) = two_sides();
    let reply = say(&h, "rahim se 5000 wasooli");
    let card = card_of(&reply);
    wrong_side(card, "rahim", "5000");
    assert_eq!(choice_values(card), vec![format!("a{raheem}")]);
    let refused = answer(
        &h,
        &reply,
        "party",
        None,
        Some(&format!("a{}", h.world.rahim)),
    );
    assert!(refused.is_err(), "{refused:?}");
    let after = answer(&h, &reply, "party", None, Some(&format!("a{raheem}"))).unwrap();
    let card = card_of(&after);
    assert_eq!(text(card, "party"), format!("a{raheem}"));
    assert!(card.missing.is_empty(), "{card:#?}");
}

/// R4: an ادائیگی to a name that is only a buyer: close sellers and a "پیشگی بنائیں" button, which
/// makes the buyer's پیشگی with the amount kept. Never an ادائیگی to him.
#[test]
fn r4_an_adaigi_to_a_buyer_offers_the_advance_instead() {
    let h = ready();
    let reply = say(&h, "arshad ko 3000 adaigi");
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Payment);
    wrong_side(card, "arshad", "3000");
    assert_eq!(
        choice_values(card).last().map(String::as_str),
        Some("advance")
    );
    assert!(
        !choice_values(card).contains(&format!("a{}", h.world.arshad)),
        "{card:#?}"
    );
    let after = answer(&h, &reply, "party", None, Some("advance")).unwrap();
    let card = card_of(&after);
    assert_eq!(card.action, DraftAction::Advance);
    assert_eq!(text(card, "party"), format!("a{}", h.world.arshad));
    assert_eq!(text(card, "amount"), "3000");
    assert!(card.missing.is_empty(), "{card:#?}");
}

/// R5: "which one" and close names come only from the right side.
#[test]
fn r5_which_one_offers_only_the_right_side() {
    let (h, seller_akram, _) = two_sides();
    let second = world::add_account_tagged(
        &h.world.env,
        &h.world.owner,
        AccountType::Buyer,
        ("اکرم", "Akram"),
        (true, ""),
        "K",
    );
    let reply = say(&h, "akram se 5000 wasooli");
    let card = card_of(&reply);
    assert_eq!(question_of(card).ask, "assistant-ask-which");
    let mut offered = choice_values(card);
    offered.sort();
    let mut buyers = vec![format!("a{}", h.world.akram), format!("a{second}")];
    buyers.sort();
    assert_eq!(offered, buyers);
    assert!(!offered.contains(&format!("a{seller_akram}")));
}

/// R6: the model's entry that names the other side is refused the same way, and an entry whose
/// type is asked cannot be turned onto the wrong side.
#[test]
fn r6_the_models_entry_and_the_answered_type_never_reach_the_wrong_side() {
    let h = ready();
    let (reply, _) = h.ask(
        "rahim ne 5000 pakraye",
        None,
        vec![call(
            "prepare_entry",
            &json!({"entries": [entry("receipt", &[("party", "rahim"), ("amount", "q.n1")])]}),
        )],
    );
    wrong_side(card_of(&reply), "rahim", "5000");
    let h = ready();
    let reply = say(&h, "akram 5000");
    let after = answer(&h, &reply, "type", None, Some("payment")).unwrap();
    let card = card_of(&after);
    assert_eq!(card.action, DraftAction::Payment);
    wrong_side(card, "akram", "5000");
}

/// L8: an answer typed in the chat goes to the one line it fills; when two lines could take it,
/// nothing is filled.
#[test]
fn l8_a_typed_answer_goes_to_the_one_line_it_fills() {
    let h = ready();
    let rows = [
        entry("receipt", &[("party", "akram")]),
        entry("receipt", &[("party", "arshad"), ("amount", "q.n1")]),
    ];
    let (first, _) = h.ask(
        "akram ki wasooli aur arshad ki 2000",
        None,
        vec![call("prepare_entry", &json!({ "entries": rows }))],
    );
    assert_eq!(
        list_of(&first)
            .rows
            .iter()
            .map(|r| r.state)
            .collect::<Vec<_>>(),
        [ListRowState::Asks, ListRowState::Ready]
    );
    let (second, requests) = h.ask("5000", Some(&first.conversation_id), Vec::new());
    assert!(requests.is_empty(), "the app fills it itself");
    let list = list_of(&second);
    assert_eq!(list.rows[0].amount, Some(paisa(5_000)), "{list:#?}");
    assert_eq!(list.rows[1].amount, Some(paisa(2_000)), "{list:#?}");

    let h = ready();
    let rows = [
        entry("receipt", &[("party", "akram")]),
        entry("receipt", &[("party", "arshad")]),
    ];
    let (first, _) = h.ask(
        "akram aur arshad ki wasooli",
        None,
        vec![call("prepare_entry", &json!({ "entries": rows }))],
    );
    let (second, _) = h.ask("5000", Some(&first.conversation_id), Vec::new());
    let list = list_of(&second);
    assert!(
        list.rows.iter().all(|r| r.amount.is_none()),
        "two lines could take it, so neither is guessed: {list:#?}"
    );
}

/// S10: an inactive account is no party, as on its own screen: nothing is drafted on it.
#[test]
fn s10_an_inactive_account_is_never_drafted() {
    let h = ready();
    mandi_services::accounts::set_active(&h.world.env.ctx, &h.world.owner, h.world.akram, false)
        .unwrap();
    // His inactive account is no name the app can draft, so the model reads the message.
    let reply = told(
        &h,
        "akram se 5000 wasooli",
        None,
        "receipt",
        &[("party", "akram"), ("amount", "q.n1")],
    );
    let card = card_of(&reply);
    assert_ne!(
        text(card, "party"),
        format!("a{}", h.world.akram),
        "{card:#?}"
    );
    assert!(card.missing.contains(&"party".to_owned()), "{card:#?}");
}

/// R5: a close name of the other side is never a button, and cannot be picked.
#[test]
fn r5_a_close_name_of_the_other_side_is_never_offered() {
    let h = ready();
    // A name that is no whole name of the books is read by the model (W1), and the card asks what he
    // meant: it never takes the name that only sounds like his (plan 114 18.6).
    for (message, action, party, amount, other) in [
        (
            "rahm se 5000 wasooli",
            "receipt",
            "rahm",
            "q.n1",
            h.world.rahim,
        ),
        (
            "arshd ko 3000 adaigi",
            "payment",
            "arshd",
            "q.n1",
            h.world.arshad,
        ),
    ] {
        let (reply, _) = h.ask(
            message,
            None,
            vec![call(
                "prepare_entry",
                &json!({"entries": [entry(action, &[("party", party), ("amount", amount)])]}),
            )],
        );
        let card = card_of(&reply);
        let wrong = format!("a{other}");
        assert!(
            !choice_values(card).contains(&wrong),
            "{message}: {card:#?}"
        );
        let picked = answer(&h, &reply, "party", None, Some(&wrong));
        assert!(picked.is_err(), "{message}: {picked:#?}");
    }
}

/// R4: the reason he gave for the ادائیگی stays on the پیشگی.
#[test]
fn r4_the_reason_stays_when_the_line_becomes_an_advance() {
    let h = ready();
    let fields = [
        ("party", "arshad"),
        ("amount", "q.n1"),
        ("reason", "bachon ki fees"),
    ];
    let (reply, _) = h.ask(
        "arshad ko 3000 ada kiye bachon ki fees",
        None,
        vec![call(
            "prepare_entry",
            &json!({"entries": [entry("payment", &fields)]}),
        )],
    );
    assert_eq!(text(card_of(&reply), "reason"), "bachon ki fees");
    let after = answer(&h, &reply, "party", None, Some("advance")).unwrap();
    let card = card_of(&after);
    assert_eq!(card.action, DraftAction::Advance);
    assert_eq!(text(card, "reason"), "bachon ki fees");
}

/// Q1 (lead, 10-12-2026): the other side has the exact whole name and this side only a longer one.
/// Nothing is filled; the longer name is a button, and for an ادائیگی the پیشگی of the exact one.
#[test]
fn r3_the_whole_name_of_the_other_side_is_never_swapped_for_a_longer_one() {
    let w = worked::worked_day();
    worked::events_1_to_5(&w);
    world::add_account_tagged(
        &w.env,
        &w.owner,
        AccountType::Seller,
        ("اکرم", "Akram"),
        (true, ""),
        "S",
    );
    let khan = world::add_account(
        &w.env,
        &w.owner,
        AccountType::Seller,
        "انس خان",
        "Anas Khan",
        true,
        "",
    );
    let anas = world::add_account(
        &w.env,
        &w.owner,
        AccountType::Buyer,
        "انس",
        "Anas",
        true,
        "",
    );
    let h = Harness::over(w);
    h.runtime.set_local(true);

    let reply = say(&h, "akram se 5000 wasooli");
    let card = card_of(&reply);
    wrong_side(card, "akram", "5000");
    assert_eq!(choice_values(card), vec![format!("a{}", h.world.akram)]);
    let after = answer(
        &h,
        &reply,
        "party",
        None,
        Some(&format!("a{}", h.world.akram)),
    )
    .unwrap();
    assert_eq!(
        text(card_of(&after), "party"),
        format!("a{}", h.world.akram)
    );

    let reply = say(&h, "anas ko 3000 adaigi");
    let card = card_of(&reply);
    wrong_side(card, "anas", "3000");
    assert_eq!(
        choice_values(card),
        vec![format!("a{khan}"), "advance".to_owned()]
    );
    let after = answer(&h, &reply, "party", None, Some("advance")).unwrap();
    let card = card_of(&after);
    assert_eq!(card.action, DraftAction::Advance);
    assert_eq!(text(card, "party"), format!("a{anas}"));
    assert_eq!(text(card, "amount"), "3000");
}

/// Q2 (lead, 10-12-2026): an edit of a saved entry keeps its party, also one of the other side. A
/// party typed anew is held to the rule.
#[test]
fn r3_an_edit_keeps_the_saved_party_and_a_new_one_is_held_to_the_rule() {
    let h = ready();
    // Cash lent to a buyer, saved on the ادائیگی screen (PRD FR-15.11).
    let saved = PaymentInput {
        date: "10-10-2026".into(),
        account_id: h.world.arshad,
        amount: "500".into(),
        removed: RemovedPaymentFields::default(),
        reason: String::new(),
        narration: String::new(),
        confirm_cash_below_zero: false,
    };
    vouchers::save_payment(&h.world.env.ctx, &h.world.owner, &saved).unwrap();
    let reply = say(&h, "arshad ki aaj wali adaigi 700 kar do");
    let card = card_of(&reply);
    assert_eq!(card.mode, DraftMode::Edit, "{card:#?}");
    assert_eq!(text(card, "party"), format!("a{}", h.world.arshad));
    assert_eq!(text(card, "amount"), "700");

    let after = answer(&h, &reply, "party", Some("akram"), None).unwrap();
    let card = card_of(&after);
    assert_eq!(text(card, "party"), "");
    assert_eq!(question_of(card).ask, "assistant-ask-wrong-side");
}
