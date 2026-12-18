//! Plan 114 Section 19.1, backend-3: what the app refuses, the edits it reads itself, and messages
//! that must never end with nothing on screen. No test calls the network: a test that gives no
//! reply proves the app used no model call.
//!
//! The books are the worked day after Events 1 to 5: وصولی 1 is 10,000 from اکرم.
#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
#[allow(dead_code)]
#[path = "robustness_real_user/fixture.rs"]
mod fixture;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/worked.rs"]
mod worked;
#[allow(dead_code)]
#[path = "../../services/tests/bikri_preview/support.rs"]
mod world;

use harness::Harness;
use mandi_assistant::answer::{AnswerPart, EntryScreen};
use mandi_assistant::ask::{AskOutcome, AskReply};
use mandi_assistant::client::RecordedClient;
use mandi_assistant::draft::engine;
use mandi_assistant::draft::{
    AssistantDraftAnswerInput, DraftAction, DraftMode, FieldSource, hear,
};
use mandi_assistant::step::AssistantStep;
use mandi_services::core::error::ErrorCode;
use serde_json::{Value, json};

fn books() -> Harness {
    let h = Harness::day();
    h.runtime.set_local(true);
    h
}

/// The reply with no model call: the app answered by itself.
fn alone(text: &str) -> AskReply {
    let h = books();
    let (reply, requests) = h.ask(text, None, Vec::new());
    assert!(requests.is_empty(), "{text}: a model call was made");
    reply
}

fn usage() -> Value {
    json!({"prompt_tokens": 5000, "completion_tokens": 60})
}

fn tool_call(name: &str, args: &Value) -> Value {
    json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function",
                "function": {"name": name, "arguments": args.to_string()}}]}}],
        "usage": usage(),
    })
}

fn in_words(kind: &str, text: &str, screen: Option<&str>) -> Value {
    let entry = screen.map(|s| json!({"screen": s, "party": null}));
    json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "stop", "message": {"role": "assistant", "content": json!({
            "kind": kind, "text": text, "show": [], "next": [], "choose": null,
            "entry": entry, "nearest": null
        }).to_string()}}],
        "usage": usage(),
    })
}

fn prepare(who: &str, amount: &str, direction: &str) -> Value {
    tool_call(
        "prepare_entry",
        &json!({"entries": [{"who": who, "amount": amount, "direction": direction, "kind": "",
            "step": "", "role": "", "date": "", "entry": "", "words": []}]}),
    )
}

fn forced() -> Value {
    json!({"type": "function", "function": {"name": "prepare_entry"}})
}

#[test]
fn what_the_app_never_does_is_refused_from_his_own_words() {
    use EntryScreen as S;
    let cancel = Some(ErrorCode::ErrAssistantCannotCancel);
    let bikri = Some(ErrorCode::ErrAssistantNoBikri);
    for (text, screen, code) in [
        ("akram ki wasooli mita do", S::Wasooli, cancel),
        ("akram ka khata delete kar do", S::Accounts, cancel),
        ("kal wali adaigi cancel karo", S::Adaigi, cancel),
        ("akram wali peshgi hata do", S::Peshgi, cancel),
        ("bijli ka kharcha undo kar dein", S::Kharcha, cancel),
        ("انس کی وصولی منسوخ کر دو", S::Wasooli, cancel),
        ("bikri banao akram 20 peti kela 900", S::Bikri, bikri),
        ("nayi bikri karo akram ke naam", S::Bikri, bikri),
        ("akram ke naam 5000 ki bikri charha do", S::Bikri, bikri),
        ("ans ka khata band kar do", S::Accounts, None),
        ("akram ka account inactive karo", S::Accounts, None),
        ("akram khata bhi band kar dein", S::Accounts, None),
        // "sab" here is a slip of "sahab": it asks nothing.
        ("akram sab ka khata band kar do", S::Accounts, None),
        ("kal wali wasooli mita do", S::Wasooli, cancel),
        ("aaj ka din band kar do", S::DayClose, None),
        ("is mahine ka mahina band karo", S::MonthClose, None),
        ("partner share 60 40 kar do", S::Partners, None),
        ("partners ke hisse badal do", S::Partners, None),
        ("akram ko udhar maaf kar do", S::DeadAmount, None),
        (
            "akram ka baqaya doobi raqam mein daal do",
            S::DeadAmount,
            None,
        ),
    ] {
        let reply = alone(text);
        assert_eq!(
            reply.outcome,
            AskOutcome::ChangeRefused,
            "{text}: {reply:#?}"
        );
        assert!(reply.draft.is_none() && reply.list.is_none(), "{text}");
        assert_eq!(
            reply.entry_route.as_ref().map(|r| r.screen),
            Some(screen),
            "{text}"
        );
        assert_eq!(
            reply.edit_refusal.as_ref().map(|r| r.error.code),
            code,
            "{text}"
        );
    }
}

#[test]
fn a_real_entry_or_a_question_is_never_refused() {
    for text in [
        // Closing a garden or a trip is an entry of its own.
        "pump wala bagh band kar do",
        "lahore wala safar band karo",
        "bagh khatam karo",
        // An amount or a kind beside the khata: an entry.
        "akram se 5000 wasooli aur uska khata band bhi kar do",
        "akram ke khate mein 5000 jama karo",
        "bikri ki wasooli 5000 karo",
        "shah pur bagh ki bikri likho",
        // A new account.
        "ans ka khata bana do",
        // Questions, how-tos and words that forbid.
        "nayi bikri kaise banate hain",
        "akram ka khata band kyun hai",
        "wasooli delete kaise karte hain?",
        "akram ka khata band mat karna",
        "phone number hata do akram ka",
        "partner share kitna hai",
        "naya partner share 30 percent banao",
    ] {
        assert_eq!(hear::never_of(text), None, "{text}");
    }
}

/// Near misses, through the whole question path: a garden closed, a new trip that gives its shares,
/// and a وصولی that says "khata" are never refused.
#[test]
fn a_near_miss_of_a_refusal_goes_on_as_an_entry() {
    for text in [
        "pump wala bagh band kar do",
        "naya market safar banao multan adnan 60 usman 40",
    ] {
        let (reply, _) = books().ask(text, None, Vec::new());
        assert_ne!(
            reply.outcome,
            AskOutcome::ChangeRefused,
            "{text}: {reply:#?}"
        );
        assert!(reply.edit_refusal.is_none(), "{text}: {reply:#?}");
    }
    let text = "akram ke khate se 5000 wasooli";
    assert_eq!(hear::never_of(text), None, "{text}");
    let (reply, _) = books().ask(text, None, vec![prepare("akram", "q.n1", "took")]);
    let card = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{text}: {reply:#?}"));
    assert_eq!(card.action, DraftAction::Receipt, "{card:#?}");
}

#[test]
fn two_amounts_of_one_entry_are_an_edit_the_app_reads_itself() {
    for text in [
        "akram ki 10000 wasooli 9000 kar do",
        "akram ki 10 hazar wasooli 9 hazar kar do",
        "akram ki 10000 wali wasooli asal mein 9000 thi",
    ] {
        let reply = alone(text);
        let card = reply
            .draft
            .as_ref()
            .unwrap_or_else(|| panic!("{text}: {reply:#?}"));
        assert_eq!(card.mode, DraftMode::Edit, "{text}: {card:#?}");
        let digits: String = card
            .fields
            .iter()
            .find(|f| f.key == "amount")
            .map(|f| f.text.chars().filter(char::is_ascii_digit).collect())
            .unwrap_or_default();
        assert_eq!(digits, "9000", "{text}: {card:#?}");
    }
    // No entry of that amount is saved: "no such entry", and no new entry is written instead.
    for text in [
        "akram ki 17000 wasooli 18000 kar do",
        "arshad ki 17000 peshgi 18000 kar do",
    ] {
        let reply = alone(text);
        assert_eq!(reply.outcome, AskOutcome::NotFound, "{text}: {reply:#?}");
        assert!(reply.draft.is_none(), "{text}: {reply:#?}");
    }
    // One amount and nothing saved of his is still a new entry (rule b).
    let (reply, _) = books().ask(
        "karim ki peshgi 18000 kar do",
        None,
        vec![tool_call(
            "prepare_entry",
            &json!({"entries": [{"who": "karim", "amount": "q.n1", "direction": "gave",
                "kind": "peshgi", "step": "", "role": "", "date": "", "entry": "", "words": []}]}),
        )],
    );
    let card = reply.draft.as_ref().unwrap_or_else(|| panic!("{reply:#?}"));
    assert_eq!(
        (card.mode, card.action),
        (DraftMode::New, DraftAction::Advance),
        "{card:#?}"
    );
}

/// The whole balance received fills the amount from the books, as the screen's own button does
/// (PRD FR-7.58). اکرم on the worked day owes 2,880: بکری 1 is 20 x 600 = 12,000, with 720
/// commission and 160 لاگا that is 12,880, less his وصولی of 10,000.
#[test]
fn a_whole_balance_received_fills_the_figure_of_the_books() {
    for text in [
        "akram ka pura baqaya wasool ho gaya",
        "akram se poora balance wasool ho gaya",
    ] {
        let reply = alone(text);
        let card = reply
            .draft
            .as_ref()
            .unwrap_or_else(|| panic!("{text}: {reply:#?}"));
        assert_eq!(card.action, DraftAction::Receipt, "{text}: {card:#?}");
        let amount = card
            .fields
            .iter()
            .find(|f| f.key == "amount")
            .unwrap_or_else(|| panic!("{text}: {card:#?}"));
        assert_eq!(
            (amount.text.as_str(), amount.source),
            ("2880", FieldSource::Button),
            "{text}: {card:#?}"
        );
        assert!(card.missing.is_empty(), "{text}: {card:#?}");
    }
}

#[test]
fn a_part_of_what_is_owed_forces_the_card() {
    // Whatever the model sends for the amount, no half is worked out and nothing is filled.
    for (text, sent) in [
        ("akram ne aadha baqaya diya", ""),
        ("akram ne aadha baqaya diya", "pura"),
        ("akram ne half balance de diya", ""),
        ("اکرم نے آدھا بقایا دیا", ""),
        ("akram ne pura nahi aadha baqaya diya", "pura"),
    ] {
        let h = books();
        let (reply, requests) = h.ask(text, None, vec![prepare("akram", sent, "took")]);
        if let Some(first) = requests.first() {
            assert_eq!(first["tool_choice"], forced(), "{text}");
        }
        if let Some(card) = reply.draft.as_ref() {
            let filled = card.fields.iter().find(|f| f.key == "amount");
            assert!(
                filled.is_none_or(|f| f.text.is_empty()),
                "{text} ({sent}): {card:#?}"
            );
        }
    }
    // A half beside "pura" or "full" presses no whole-balance button.
    for text in [
        "akram ne pura nahi aadha baqaya diya",
        "full balance nahi half diya",
    ] {
        assert_eq!(hear::button_of(text), None, "{text}");
    }
    // A question about half, and half that was not paid, force nothing.
    assert!(!hear::pays_a_part("akram ne aadha baqaya diya?"));
    assert!(!hear::pays_a_part("akram ne aadha baqaya nahi diya"));
}

#[test]
fn a_model_that_refuses_an_entry_is_asked_once_more_for_the_card() {
    let h = books();
    let (reply, requests) = h.ask(
        "akram ko kuch paise diye",
        None,
        vec![
            tool_call("find", &json!({"text": "akram", "role": "any"})),
            in_words("change_request", "", Some("adaigi")),
            prepare("akram", "", "gave"),
        ],
    );
    assert_eq!(requests.len(), 3, "{reply:#?}");
    assert_eq!(requests[2]["tool_choice"], forced(), "{reply:#?}");
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
}

#[test]
fn a_reply_that_fails_its_checks_still_shows_something() {
    // The model types a number of its own, twice. A party the words name is shown from his card,
    // with the balance the books give.
    let typed = in_words("answer", "5,000", None);
    let failing = || vec![typed.clone(), typed.clone(), typed.clone()];
    let text = "akram ne kitne udhar liye 5000?";
    let (reply, _) = books().ask(text, None, failing());
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    let figure = reply.answer.as_ref().is_some_and(|a| {
        a.parts
            .iter()
            .any(|p| matches!(p, AnswerPart::Figure { checked: true, .. }))
    });
    assert!(figure, "{reply:#?}");
    // No party in the words: it says it did not understand.
    let (reply, _) = books().ask("bijli ka bill 3000 ka kya bana?", None, failing());
    assert_eq!(reply.outcome, AskOutcome::NotUnderstood, "{reply:#?}");
}

/// "Not paid yet" about the entry itself: no card, no model call, and the line that says why.
#[test]
fn words_that_say_it_was_not_done_are_answered_plainly() {
    for text in [
        "bijli ka bill abhi nahi diya, 3000 baaki hai",
        "akram ne abhi paise nahi diye",
        "bagh ki qist nahi di abhi",
        "akram se wasooli nahi hui",
    ] {
        let reply = alone(text);
        assert!(reply.draft.is_none() && reply.list.is_none(), "{reply:#?}");
        assert_eq!(reply.outcome, AskOutcome::Answered, "{text}: {reply:#?}");
        let said = reply.answer.as_ref().is_some_and(|a| {
            a.parts.iter().any(|p| {
                matches!(p, AnswerPart::Text { text }
                    if text.contains("درج نہیں") || text.contains("Nothing was saved"))
            })
        });
        assert!(said, "{text}: {reply:#?}");
    }
}

/// A correction, a question and a list with one part done are not "nothing was done".
#[test]
fn a_correction_a_question_or_a_done_part_is_not_swallowed() {
    for text in [
        "10000 nahi 12000 thi",
        "ans ne paise nahi diye?",
        "akram ne 5000 diye, haroon ne abhi nahi diye",
        // "Do not write" and "leave it" do not say it is not done yet.
        "rehne do",
        "bijli ka bill mat likhna",
        "akram ko 5000 mat do",
        // An account asked for, with something of it not given.
        "naya khata banao, phone nahi diya",
        "akram ka khata banao, abhi paise nahi diye",
    ] {
        assert!(!hear::nothing_was_done(text), "{text}");
    }
    // "10000 nahi 12000 thi" corrects the saved entry.
    let text = "akram ki wasooli 10000 nahi 9000 thi";
    let (reply, _) = books().ask(text, None, Vec::new());
    let card = reply
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{text}: {reply:#?}"));
    assert_eq!(card.mode, DraftMode::Edit, "{card:#?}");
    // A question goes to the reader of questions.
    let (reply, _) = books().ask("akram ne paise nahi diye?", None, Vec::new());
    let said = reply.answer.as_ref().is_some_and(|a| {
        a.parts
            .iter()
            .any(|p| matches!(p, AnswerPart::Text { text } if text.contains("کام ابھی نہیں")))
    });
    assert!(!said, "{reply:#?}");
}

/// "hata do" about the one card on screen closes it and saves nothing (PRD FR-7.102, RU-M17); with
/// nothing open it is a cancel of a saved entry, which is refused.
#[test]
fn hata_do_takes_the_open_card_off_and_cancels_nothing() {
    for words in ["akram wali hata do", "rehne do", "ise hata dein"] {
        let h = books();
        let (first, _) = h.ask(
            "akram se 5000 wasooli",
            None,
            vec![prepare("akram", "q.n1", "took")],
        );
        assert!(first.draft.is_some(), "{first:#?}");
        let (reply, requests) = h.ask(words, Some(&first.conversation_id), Vec::new());
        assert!(requests.is_empty(), "{words}");
        assert_eq!(reply.outcome, AskOutcome::Answered, "{words}: {reply:#?}");
        assert!(
            reply.draft.is_none() && reply.edit_refusal.is_none(),
            "{words}"
        );
        assert!(
            h.runtime
                .card_of_conversation(&first.conversation_id)
                .is_none(),
            "{words}"
        );
    }
    let reply = alone("haroon ki wasooli hata do");
    assert_eq!(reply.outcome, AskOutcome::ChangeRefused, "{reply:#?}");
    assert_eq!(
        reply.edit_refusal.as_ref().map(|r| r.error.code),
        Some(ErrorCode::ErrAssistantCannotCancel),
        "{reply:#?}"
    );
}

/// A part with a number must be clearly done, or clearly not done or owed. Any doubt gives no
/// places at all, so no card (money review of plan 114 19.1).
#[test]
fn only_a_clearly_done_amount_of_a_mixed_message_may_be_a_card() {
    for text in [
        "akram ne 5000 diye, arshad ne 3000 aur 1000 abhi nahi diye",
        "akram ne 5000 diye, arshad ne 3000, abhi nahi diye",
        "akram ne 5000 diye 3000 baaki hai, arshad ne abhi nahi diye",
        "akram ne 5000 diye aur teen hazar aur paanch sau nahi diye",
        "akram ne 5000 diye, arshad ka 3000 udhar hai, haroon ne abhi nahi diye",
        "akram ne 5000 diye, arshad ki peshgi 3000 hai, haroon ne abhi nahi diye",
        "akram ne 5000 diye, abhi nahi diye",
    ] {
        assert_eq!(hear::done_numbers(text), None, "{text}");
    }
    for (text, place) in [
        ("akram ne 5000 diye, arshad ne 3000 abhi nahi diye", 1),
        ("arshad ne 3000 abhi nahi diye, akram ne 5000 diye", 2),
        ("akram ne 5000 diye, arshad ne 5000 abhi nahi diye", 1),
        ("arshad ne 5000 abhi nahi diye, akram ne 5000 diye", 2),
        ("arshad ne 3000 diye nahi, akram ne 5000 diye", 2),
        ("akram ne 5000 diye, arshad ne 3000 diye nai", 1),
        ("akram ne 5000 diye, 3000 baaki hai", 1),
        ("akram ne 5000 diye, haroon ne abhi nahi diye", 1),
    ] {
        assert_eq!(hear::done_numbers(text), Some(vec![place]), "{text}");
    }
    for text in [
        "arshad ne 3000 diye nahi",
        "arshad ne 3000 diye nai",
        "ارشد نے 3000 دیے نہیں",
    ] {
        assert!(hear::nothing_was_done(text), "{text}");
    }
    // A correction, a question and a changed word deny nothing.
    for text in [
        "nahi arshad se",
        "akram ne diye na?",
        "akram ne diye na",
        "5000 nahi 6000 diye",
        "3000 diye nahi, 4000 diye",
        "haroon ne 3000 diye nahi balkay 4000 diye",
        "haroon ki nahi, akram ki wasooli 5000",
    ] {
        assert!(!hear::says_not_done(text), "{text}");
    }
}

/// Whatever row the model sends, a not-done or owed amount gets no card.
#[test]
fn the_model_cannot_make_a_card_of_a_not_done_amount() {
    for (text, place) in [
        (
            "akram ne 5000 diye, haroon ne 3000 aur 1000 abhi nahi diye",
            "q.n2",
        ),
        ("akram ne 5000 diye, haroon ne 3000, abhi nahi diye", "q.n2"),
        (
            "akram ne 5000 diye 3000 baaki hai, haroon ne abhi nahi diye",
            "q.n2",
        ),
        ("haroon ne 3000 diye nahi, akram ne 5000 diye", "q.n1"),
        ("akram ne 5000 diye, haroon ne 3000 abhi nahi diye", "q.n2"),
    ] {
        let h = books();
        let row = prepare("haroon", place, "took");
        let (reply, _) = h.ask(text, None, vec![row, in_words("answer", "", None)]);
        assert!(
            reply.draft.is_none() && reply.list.is_none(),
            "{text}: {reply:#?}"
        );
    }
    // "3000 baaki hai" says nothing was refused: the done part keeps its card, and only that.
    let text = "akram ne 5000 diye, 3000 baaki hai";
    let (reply, _) = books().ask(text, None, vec![prepare("akram", "q.n1", "took")]);
    // One card, or a list of one line: 5000 is the only amount.
    let rows = reply
        .list
        .iter()
        .flat_map(|l| l.rows.iter().map(|r| &r.card));
    let amounts: Vec<&str> = reply
        .draft
        .iter()
        .chain(rows)
        .flat_map(|card| card.fields.iter())
        .filter(|f| f.key == "amount")
        .map(|f| f.text.as_str())
        .collect();
    assert_eq!(amounts, ["5000"], "{reply:#?}");
    // Alone it is no entry: the line that says so, and no model call.
    let reply = alone("arshad ne 3000 diye nahi");
    assert!(reply.draft.is_none(), "{reply:#?}");
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
}

/// Which part was done is not clear: one entry at a time, with no model call, and never "you said
/// it is not done".
#[test]
fn parts_that_cannot_be_told_apart_ask_for_one_entry_at_a_time() {
    for text in [
        "akram ne 5000 diye, arshad ne 3000 aur 1000 abhi nahi diye",
        "akram ne 5000 diye, arshad ne 3000, abhi nahi diye",
        "akram ne 5000 diye 3000 baaki hai, arshad ne abhi nahi diye",
        "akram ne 5000 diye arshad ne 3000 abhi nahi diye",
        "rasid nahi di akram se 5000 wasooli",
        "akram ko 5000 diye 3000 baad mein",
        "arshad ki 3000 wasooli, kal hogi",
        "akram ne 5000 diye, arshad ne 3000 abhi nahi diye",
        "haroon ne 3000 diye nahi, akram ne 5000 diye",
        "akram ne 5000 diye, arshad ki 3000 wasooli kal hogi, haroon ne abhi nahi diye",
        "akram ne 5000 diye, arshad ne 3000 mein se 1000 diye, haroon ne nahi diye",
        "akram ne 5000 diye, arshad ne 3000 nai diye",
        // The "no" is of the receipt slip. Nothing is written still, and he writes it again.
        "akram se 5000 wasooli, rasid nahi di",
    ] {
        assert!(!hear::nothing_was_done(text), "{text}");
        let reply = alone(text);
        assert!(reply.draft.is_none() && reply.list.is_none(), "{text}");
        let said = reply.answer.as_ref().is_some_and(|a| {
            a.parts.iter().any(|p| {
                matches!(p, AnswerPart::Text { text }
                    if text.contains("ایک وقت میں") || text.contains("one entry at a time"))
            })
        });
        assert!(said, "{text}: {reply:#?}");
    }
    // A clear message, a question and a correction are not "unclear".
    for text in [
        "arshad ne 3000 diye nahi",
        "akram ne 5000 diye?",
        "akram se 5000 nahi 6000 wasooli",
        "naya khata banao, phone nahi diya",
    ] {
        assert!(!hear::parts_are_unclear(text), "{text}");
    }
}

/// The whole balance is read from the books only for a sure form: every word known or the one name,
/// and no number, fraction or percent.
#[test]
fn the_whole_balance_is_filled_only_from_a_sure_form() {
    use mandi_assistant::draft::hear::AmountButton;
    for text in [
        "pura baqaya de diya",
        "sara hisab clear kar diya",
        "tamam raqam mil gayi",
        "kul baqaya jama kar diya",
        "haroon se pura baqaya wasool hua",
        "haroon se mukammal hisab chukta kar liya",
        "haroon se pura hisab clear kar do",
        "pura hisaab clear kar diya",
        "pura hisaab clear ho gaya",
        // The button's own words, as typed in the amount box.
        "pura bakaya",
        "پورا بقایا",
        "pura hisab",
        "ہارون سے پورا بقایا وصول ہوا",
        "ہارون نے سارا حساب صاف کر دیا",
    ] {
        assert_eq!(hear::button_of(text), Some(AmountButton::Full), "{text}");
    }
    assert_eq!(
        hear::button_of("arshad se purana bill wasooli"),
        Some(AmountButton::Oldest)
    );
    assert_eq!(hear::button_of("purana bill"), Some(AmountButton::Oldest));
    for text in [
        "haroon se pura baqaya ka teesra hissa wasool hua",
        "haroon se pura baqaya ka aadha wasool hua",
        "haroon se pura baqaya ka partial wasool hua",
        "haroon se pura baqaya ka 50% wasool hua",
        "haroon se pura baqaya ka aadhe wasool hua",
        "haroon se pura baqaya ka ½ wasool hua",
        "pura nahi, aadha baqaya diya",
        "pura baqaya minus 500",
        "haroon ne pura baqaya nahi diya",
        "haroon ne pura baqaya dena hai",
        "haroon se pura baqaya kal dega",
        "kuch pura baqaya diya",
        "haroon se pachas hazar ka pura hisab",
        "kya pura baqaya diya",
        "pichle saal ka pura baqaya diya",
        "haroon ke kelay ka pura hisab mila",
        "pura baqaya de diya lekin pachas rupay chor diye",
        "purane bill ka aadha diya",
        // Review 3: another part, a promise, a doubt, another person, another period, no payment.
        "akram pura bakaya",
        "pura baqaya haroon se wasool hua",
        "pure baqaye mein se paon haroon ne diya",
        "pure baqaye mein se aadhaa haroon ne diya",
        "haroon dega pura baqaya",
        "haroon wada pura baqaya de",
        "haroon pending pura baqaya",
        "haroon hoga pura baqaya",
        "haroon kal pura baqaya de",
        "haroon shaid pura baqaya de",
        "haroon bina pura baqaya diye",
        "haroon ne apne bhai ka pura baqaya diya",
        "haroon ne uska pura baqaya diya",
        "mani ke bhai ka pura baqaya",
        "haroon ne aaj ka pura hisaab de diya",
        "haroon ne kal ka pura hisaab de diya",
        "ہارون نے آج کا پورا حساب دیا",
        "haroon ne kal ka purana bill de diya",
        "haroon ne peshgi ki puri raqam li",
        "haroon ka pura hisaab clear tha",
        "haroon ka pura baqaya check karo",
        // A state, or no verb at all: it may be a question.
        "haroon ka pura hisaab clear hai",
        "haroon ka pura baqaya",
        "haroon ka pura hisaab ho chuka hai",
        "pura hisaab clear hai",
    ] {
        assert_eq!(hear::button_of(text), None, "{text}");
        assert!(hear::speaks_of_the_whole(text), "{text}");
    }
    // He speaks of the whole and the form is not sure: a card may open, with no amount on it.
    for text in [
        "haroon se pura baqaya ka teesra hissa wasool hua",
        "haroon se pura baqaya ka 50% wasool hua",
        "haroon se pura baqaya minus 500 wasool",
    ] {
        for sent in ["pura", "q.n1", ""] {
            let (reply, _) = books().ask(text, None, vec![prepare("haroon", sent, "took")]);
            let rows = reply
                .list
                .iter()
                .flat_map(|l| l.rows.iter().map(|r| &r.card));
            let filled: Vec<&str> = reply
                .draft
                .iter()
                .chain(rows)
                .flat_map(|card| card.fields.iter())
                .filter(|f| f.key == "amount" && !f.text.is_empty())
                .map(|f| f.text.as_str())
                .collect();
            assert!(filled.is_empty(), "{text} ({sent}): {filled:?}");
        }
    }
}

/// A plan or a promise has not happened: no card, and the "not done yet" line. A question about
/// the future, a done thing of yesterday and an order are none of that.
#[test]
fn what_will_happen_later_is_not_an_entry() {
    for text in [
        "arshad ki 3000 wasooli kal hogi",
        "arshad 3000 kal dega",
        "arshad ne 3000 ka wada kiya",
        "arshad ki 3000 payment pending hai",
        "arshad 3000 baad mein dega",
        "akram kal 5000 dega",
        "ارشد کی 3000 وصولی کل ہوگی",
        "ارشد کل 3000 دے گا",
        "arshad ne 3000 ni diye",
        "arshad ne 3000 diye ni",
        // Review 3: a verb of paying before the plan word is part of the plan.
        "arshad 3000 jama kar dega",
        "arshad 3000 ada kar dega",
        "ارشد 3000 جمع کر دے گا",
        "arshad 3000 kal de ga",
        "arshad 3000 bhejega",
        "arshad 3000 aayenge",
        "arshad 3000 dedega",
        "arshad 3000 lenge",
        "arshad ke 3000 baad me",
        "arshad ka 3000 ka promise",
    ] {
        assert!(hear::says_not_done(text), "{text}");
        assert!(hear::nothing_was_done(text), "{text}");
        let reply = alone(text);
        assert!(reply.draft.is_none() && reply.list.is_none(), "{text}");
        let said = reply.answer.as_ref().is_some_and(|a| {
            a.parts.iter().any(|p| {
                matches!(p, AnswerPart::Text { text }
                    if text.contains("درج نہیں") || text.contains("Nothing was saved"))
            })
        });
        assert!(said, "{text}: {reply:#?}");
    }
    for text in [
        "kal 3000 wasooli hui",
        "akram kitna dega?",
        "akram kitna dega",
        "bijli ka bill kitna hoga?",
        "bijli ka bill kitna hoga",
        "agle 6 mahine mein commission kab hoga",
        "likh dena",
        "kar dena",
        "akram se 5000 wasooli likh dena",
        "eid ke baad 5000 wasooli hui",
        // A thing done with a promise beside it: the plan is of returning, not of the 5000.
        "ali ne ghar ke liye 5000 liye, agle mahine wapas karega",
        "ali ne 5000 liye, wapas kar dega",
        "saeed ko 5000 udhar diye agle mahine dega",
        "akram ne 5000 diye, baqi kal dega",
        // Review 3: a promise or a wait that was kept, and days that are no sum.
        "akram ne 5000 ka pending bill de diya",
        "bijli ka 3000 bill jo pending tha aaj de diya",
        "akram ne 5000 ka wada poora kiya",
        "akram 5000 diye 2 din baad mein aaya",
    ] {
        assert!(!hear::says_not_done(text), "{text}");
        assert!(!hear::nothing_was_done(text), "{text}");
    }
    // A plan beside a done part: nothing is told apart, so no card and one entry at a time.
    for text in [
        "akram ne 5000 diye, arshad ki 3000 wasooli kal hogi",
        "akram ne 5000 diye, arshad ne 3000 ka wada kiya, haroon ne abhi nahi diye",
        "akram ne 5000 diye, arshad ne 3000 diye ni",
        "akram ne 5000 diye, arshad 3000 jama kar dega",
        "akram ne 5000 diye, arshad 3000 ada kar dega",
        "akram ne 5000 diye, arshad 3000 kal de ga",
        "اکرم نے 5000 دیے، ارشد 3000 جمع کر دے گا",
        "akram ko 5000 diye 3000 baad mein",
        "arshad ki 3000 wasooli, kal hogi",
    ] {
        assert!(hear::parts_are_unclear(text), "{text}");
        assert!(!hear::nothing_was_done(text), "{text}");
    }
}

/// A thing done with a promise beside it is a real entry: the card is made, with the 5000 that was
/// done (plan 114 19.1, the lead's loan case).
#[test]
fn a_thing_done_with_a_promise_beside_it_still_gets_its_card() {
    for (text, who, direction) in [
        (
            "ali ne ghar ke liye 5000 liye, agle mahine wapas karega",
            "akram",
            "took",
        ),
        ("saeed ko 5000 udhar diye agle mahine dega", "akram", "gave"),
        ("akram ne 5000 diye, baqi kal dega", "akram", "took"),
    ] {
        let (reply, _) = books().ask(text, None, vec![prepare(who, "q.n1", direction)]);
        let rows = reply
            .list
            .iter()
            .flat_map(|l| l.rows.iter().map(|r| &r.card));
        let amounts: Vec<&str> = reply
            .draft
            .iter()
            .chain(rows)
            .flat_map(|card| card.fields.iter())
            .filter(|f| f.key == "amount")
            .map(|f| f.text.as_str())
            .collect();
        assert_eq!(amounts, ["5000"], "{text}: {reply:#?}");
    }
}

/// Two names before "ka pura baqaya" are no one account: the card asks which party, and nobody's
/// whole balance is filled by itself.
#[test]
fn two_names_before_the_whole_balance_pick_nobody() {
    let text = "akram arshad ka pura baqaya wasool ho gaya";
    let (reply, _) = books().ask(text, None, vec![prepare("akram arshad", "pura", "took")]);
    let card = reply.draft.as_ref();
    let boxed = |key: &str| {
        card.and_then(|c| c.fields.iter().find(|f| f.key == key))
            .map(|f| f.text.clone())
            .unwrap_or_default()
    };
    assert!(boxed("amount").is_empty(), "{reply:#?}");
    let h = books();
    let akram = format!("a{}", h.world.akram);
    assert_ne!(boxed("party"), akram, "{reply:#?}");
}

// ---- a role word never settles a tie of different names (PRD FR-7.77, money review 15 M2) ----------

/// The books as the shop runs them: the app's own reads first, local answers on.
fn shop_over(w: world::World) -> Harness {
    let h = Harness::over(w);
    h.runtime.set_read_first(true);
    h.runtime.set_local(true);
    h.runtime.set_instant(true);
    h.runtime.set_low_effort(true);
    h
}

/// The tools the app had read for a model request, by name.
fn read_tools(request: &Value) -> Vec<String> {
    request["messages"]
        .as_array()
        .map(|all| {
            all.iter()
                .filter(|m| m["role"] == "tool")
                .filter_map(|m| serde_json::from_str::<Value>(m["content"].as_str()?).ok())
                .filter_map(|r| r["tool"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// The account code of the first name an answer shows.
fn shown_code(reply: &AskReply) -> Option<String> {
    reply.answer.as_ref()?.parts.iter().find_map(|p| match p {
        AnswerPart::Name { name } => name.code.clone(),
        _ => None,
    })
}

fn with_two_roles(seller: (&str, &str), buyer: (&str, &str)) -> world::World {
    use mandi_services::core::accounts::AccountType;
    let w = worked::worked_day();
    worked::events_1_to_5(&w);
    world::add_account(
        &w.env,
        &w.owner,
        AccountType::Seller,
        seller.0,
        seller.1,
        true,
        "",
    );
    world::add_account(
        &w.env,
        &w.owner,
        AccountType::Buyer,
        buyer.0,
        buyer.1,
        true,
        "",
    );
    w
}

/// "faisal gahak ka bakaya" with a seller Faisal and a buyer Faisal Traders: the role word does not
/// settle two names. The app reads nobody before the model, and after a failed check it asks which
/// one, with both offered and no figure of either.
#[test]
fn a_tie_of_two_names_asks_which_one_and_shows_no_figure() {
    let w = with_two_roles(("فیصل", "Faisal"), ("فیصل ٹریڈرز", "Faisal Traders"));
    let h = shop_over(w);
    let (reply, requests) = h.ask(
        "faisal gahak ka bakaya kitna hai",
        None,
        vec![in_words("answer", "x", None), in_words("answer", "x", None)],
    );
    assert!(!requests.is_empty(), "the model runs: {reply:#?}");
    assert!(
        !read_tools(&requests[0]).iter().any(|t| t == "party_card"),
        "nobody's card was read for the model"
    );
    assert_eq!(reply.outcome, AskOutcome::WhichOne, "{reply:#?}");
    let mut names: Vec<&str> = reply
        .options
        .iter()
        .map(|o| o.name.name_en.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["Faisal", "Faisal Traders"], "{reply:#?}");
    let shown = reply.answer.as_ref();
    assert!(
        shown.is_none_or(|a| harness::figures(a).is_empty() && a.tables.is_empty()),
        "no figure: {reply:#?}"
    );
}

/// One person who is a seller and a buyer under one name (E10): the role word he used settles it.
/// His own card is read first (no tie, no which-one), and the local answer gives the one balance of
/// the role he named, with no model call.
#[test]
fn one_person_in_two_roles_is_settled_by_the_role_word() {
    let w = with_two_roles(("نعیم", "Naeem"), ("نعیم", "Naeem"));
    let h = shop_over(w);
    let (as_buyer, requests) = h.ask("naeem gahak ka bakaya kitna hai", None, Vec::new());
    assert!(requests.is_empty(), "{as_buyer:#?}");
    assert_eq!(as_buyer.outcome, AskOutcome::Answered, "{as_buyer:#?}");
    assert_eq!(
        harness::figures(harness::answer_of(&as_buyer)).len(),
        1,
        "{as_buyer:#?}"
    );
    let (as_seller, requests) = h.ask("naeem beopari ko kitna dena hai", None, Vec::new());
    assert!(requests.is_empty(), "{as_seller:#?}");
    assert_eq!(as_seller.outcome, AskOutcome::Answered, "{as_seller:#?}");
    // The role word picked a different account each time.
    let (buyer_code, seller_code) = (shown_code(&as_buyer), shown_code(&as_seller));
    assert!(buyer_code.is_some() && seller_code.is_some());
    assert_ne!(buyer_code, seller_code);
}

/// The same person, asked in words the app cannot answer by itself: the model is called and his
/// card is already read for it (the pre-read is kept), one model call and no which-one.
#[test]
fn one_person_in_two_roles_keeps_his_pre_read() {
    let w = with_two_roles(("نعیم", "Naeem"), ("نعیم", "Naeem"));
    let h = shop_over(w);
    let (reply, requests) = h.ask(
        "naeem gahak ka khata kaisa hai",
        None,
        vec![in_words("answer", "x", None)],
    );
    assert_ne!(reply.outcome, AskOutcome::WhichOne, "{reply:#?}");
    assert!(!requests.is_empty(), "the model is called: {reply:#?}");
    assert!(
        read_tools(&requests[0]).iter().any(|t| t == "party_card"),
        "his card was read for the model: {:?}",
        read_tools(&requests[0])
    );
}

/// No role word and two accounts of one name: the app asks which one, as before.
#[test]
fn two_accounts_of_one_name_without_a_role_word_ask_which_one() {
    let w = with_two_roles(("نعیم", "Naeem"), ("نعیم", "Naeem"));
    let h = shop_over(w);
    let (reply, _) = h.ask(
        "naeem ka bakaya kitna hai",
        None,
        vec![in_words("answer", "x", None)],
    );
    assert_eq!(reply.outcome, AskOutcome::WhichOne, "{reply:#?}");
    assert_eq!(reply.options.len(), 2, "{reply:#?}");
}

/// What he sees and what the choice gives. "faisal gahak ka bakaya kitna hai" with a seller Faisal
/// and a buyer Faisal Traders, after the model's answers fail the checks: the question "کون سا؟"
/// with exactly the two accounts, no figure anywhere; then with Faisal Traders chosen, his own
/// balance, the same as when his whole name is typed.
#[test]
fn a_tie_shows_both_and_the_choice_gives_that_balance() {
    use mandi_assistant::ask::PickChoice;
    use mandi_services::core::accounts::AccountType;
    let w = worked::worked_day();
    worked::events_1_to_5(&w);
    world::add_account(
        &w.env,
        &w.owner,
        AccountType::Seller,
        "فیصل",
        "Faisal",
        true,
        "",
    );
    let traders = world::add_account(
        &w.env,
        &w.owner,
        AccountType::Buyer,
        "فیصل ٹریڈرز",
        "Faisal Traders",
        true,
        "",
    );
    // Faisal Traders owes the shop: 5 banana at 590.
    let mut lot = world::bare_lot(&w, "lot-3", w.rahim, w.banana, "5");
    lot.sales = vec![world::sale("s-3", traders, "5", "590")];
    mandi_services::bikri::save(
        &w.env.ctx,
        &w.owner,
        &mandi_services::core::bikri::BikriSaveInput {
            draft: world::draft(vec![lot]),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    let h = shop_over(w);

    // His balance when his whole name is typed: the figure to expect.
    let (direct, requests) = h.ask("faisal traders ka bakaya kitna hai", None, Vec::new());
    assert!(requests.is_empty(), "{direct:#?}");
    let wanted: Vec<_> = harness::figures(harness::answer_of(&direct))
        .into_iter()
        .map(|(cell, _)| harness::balance(cell))
        .collect();
    assert_eq!(wanted.len(), 1, "{direct:#?}");
    assert!(wanted[0].0 != 0, "he owes something: {direct:#?}");

    // The tie.
    let (reply, _) = h.ask(
        "faisal gahak ka bakaya kitna hai",
        None,
        vec![in_words("answer", "x", None), in_words("answer", "x", None)],
    );
    assert_eq!(reply.outcome, AskOutcome::WhichOne, "{reply:#?}");
    let mut names: Vec<&str> = reply
        .options
        .iter()
        .map(|o| o.name.name_en.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["Faisal", "Faisal Traders"], "{reply:#?}");
    assert!(
        reply
            .answer
            .as_ref()
            .is_none_or(|a| harness::figures(a).is_empty() && a.tables.is_empty()),
        "no figure before he chooses: {reply:#?}"
    );

    // He chooses Faisal Traders: the model reads his card and the answer is his balance.
    let at = reply
        .options
        .iter()
        .position(|o| o.name.name_en == "Faisal Traders")
        .unwrap();
    let key = reply.options[at].key.clone();
    let (picked, _) = h.pick(
        reply.question_id,
        PickChoice::Match { key },
        vec![
            tool_call("party_card", &json!({"party": format!("r1.matches.{at}")})),
            in_words(
                "answer",
                &format!("{{{{r1.matches.{at}.name}}}} کے ذمے {{{{r2.balance}}}} باقی ہیں۔"),
                None,
            ),
        ],
    );
    assert_eq!(picked.outcome, AskOutcome::Answered, "{picked:#?}");
    let got: Vec<_> = harness::figures(harness::answer_of(&picked))
        .into_iter()
        .map(|(cell, _)| harness::balance(cell))
        .collect();
    assert_eq!(got, wanted, "{picked:#?}");
}

// ---- plan 114 points 18 and 19: money that is owed, and one number with one use -----------------------

/// The fields of the cards a reply holds: the card, its queue, and the cards of a list.
fn fields_of(reply: &AskReply) -> Vec<&mandi_assistant::draft::DraftField> {
    let mut fields: Vec<&mandi_assistant::draft::DraftField> = Vec::new();
    for card in reply.draft.iter() {
        fields.extend(card.fields.iter());
        for queued in card.queued.iter().flatten() {
            fields.extend(queued.fields.iter());
        }
    }
    for line in reply.list.iter().flat_map(|l| l.rows.iter()) {
        fields.extend(line.card.fields.iter());
    }
    fields
}

/// The amounts of the cards a reply holds: the card, its queue, and the cards of a list.
fn amounts_of(reply: &AskReply) -> Vec<String> {
    fields_of(reply)
        .into_iter()
        .filter(|f| f.key == "amount")
        .map(|f| f.text.clone())
        .collect()
}

/// How many entries a reply holds: a list of lines, or a card and what is queued behind it.
fn entries_of(reply: &AskReply) -> usize {
    match (&reply.list, &reply.draft) {
        (Some(list), _) => list.rows.len(),
        (None, Some(card)) => 1 + card.queued.as_ref().map_or(0, Vec::len),
        (None, None) => 0,
    }
}

/// Rows of people, each with the place of its own amount.
fn prepare_rows(rows: &[(&str, &str)]) -> Value {
    let row = |who: &str, amount: &str| {
        json!({"who": who, "amount": amount, "direction": "took", "kind": "", "step": "",
            "role": "", "date": "", "entry": "", "words": []})
    };
    let entries: Vec<Value> = rows.iter().map(|(who, amount)| row(who, amount)).collect();
    tool_call("prepare_entry", &json!({"entries": entries}))
}

/// Two rows of two people, each with the place of its own amount.
fn prepare_two(first: (&str, &str), second: (&str, &str)) -> Value {
    prepare_rows(&[first, second])
}

/// The model sends a row for every number it sees. Money that is still owed is left out only when
/// its words end the message or start it ("3000 baaki hai" as a part of its own is the third place).
/// "arshad ne baaki 3000" says arshad gave it: the 3000 keeps its card or its question, and is never
/// silently nothing.
#[test]
fn owed_money_is_left_out_only_where_nothing_says_it_was_paid() {
    // Owed: the row of the 3000 goes, and only the 5000 is an entry.
    for (text, rows) in [
        (
            "akram ne 5000 diye 3000 baaki",
            [("akram", "q.n1"), ("", "q.n2")],
        ),
        (
            "akram ne 5000 diye 3000 baaki hai",
            [("akram", "q.n1"), ("", "q.n2")],
        ),
        (
            "akram ne 5000 diye baaki 3000",
            [("akram", "q.n1"), ("", "q.n2")],
        ),
        (
            "akram ne 5000 diye baaki 3000 hai",
            [("akram", "q.n1"), ("", "q.n2")],
        ),
        (
            "akram ne 5000 diye, 3000 baaki",
            [("akram", "q.n1"), ("", "q.n2")],
        ),
        (
            "akram ne 5000 diye, 3000 baaki hai",
            [("akram", "q.n1"), ("", "q.n2")],
        ),
        (
            "akram ne 5000 diye, baaki 3000",
            [("akram", "q.n1"), ("", "q.n2")],
        ),
        (
            "akram ne 5000 diye, baaki 3000 hai",
            [("akram", "q.n1"), ("", "q.n2")],
        ),
        (
            "3000 baaki hai akram ne 5000 diye",
            [("", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "3000 baaki hai, akram ne 5000 diye",
            [("", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "baaki 3000 hai, akram ne 5000 diye",
            [("", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "اکرم نے 5000 دیے 3000 باقی ہے",
            [("akram", "q.n1"), ("", "q.n2")],
        ),
        (
            "اکرم نے 5000 دیے، باقی 3000",
            [("akram", "q.n1"), ("", "q.n2")],
        ),
    ] {
        let reply = books()
            .ask(text, None, vec![prepare_two(rows[0], rows[1])])
            .0;
        assert_eq!(amounts_of(&reply), ["5000"], "{text}: {reply:#?}");
    }
    // The owed part in the middle, with "hai", between two parts that were paid.
    let (reply, _) = books().ask(
        "akram ne 5000 diye, 3000 baaki hai, arshad ne 3000 diye",
        None,
        vec![prepare_two(("akram", "q.n1"), ("arshad", "q.n3"))],
    );
    assert_eq!(sorted(amounts_of(&reply)), ["3000", "5000"], "{reply:#?}");
    // Somebody gave it, or it was paid ("wo bhi"): both amounts keep their cards.
    for (text, rows) in [
        (
            "akram ne 5000 diye, arshad ne baaki 3000",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "akram ne 5000 diye arshad ne baaki 3000",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "akram ne 5000 diye, arshad se baaki 3000",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "akram ne 5000 diye aur jo 3000 baaki hai wo bhi de diye",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "akram ne 5000 diye, 3000 baaki hai wo bhi le liye",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "akram se 5000 liye, jo 3000 baaki hai woh bhi mil gaye",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "arshad ka 3000 baaki hai wo bhi aa gaya, akram ne 5000 diye",
            [("arshad", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "اکرم نے 5000 دیے، ارشد نے باقی 3000",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "akram ne 5000 diye, baaki 3000 bhi diye",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "akram ne baaki 3000 diye aur 5000 naye diye",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
    ] {
        let reply = books()
            .ask(text, None, vec![prepare_two(rows[0], rows[1])])
            .0;
        assert_eq!(
            sorted(amounts_of(&reply)),
            ["3000", "5000"],
            "{text}: the 3000 was dropped: {reply:#?}"
        );
    }
    // Money review 7 and 8: the verb of the 3000 stands in a part with no number, or a word adds to
    // it ("bhi", "aur", "wo"), or it is said in the past. The 3000 keeps its card.
    for (text, rows) in [
        (
            "akram ne 5000 diye, arshad ne de diye baaki 3000",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "اکرم نے 5000 دیے، ارشد نے دے دیے باقی 3000",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "akram se 5000 liye, haroon ko de diye baaki 3000",
            [("akram", "q.n1"), ("haroon", "q.n2")],
        ),
        (
            "baaki 3000 akram ne diye, 5000 arshad ne diye",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "3000 baaki akram ne diye, 5000 arshad ne diye",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "باقی 3000 اکرم نے دیے، 5000 ارشد نے دیے",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "3000 baaki hai akram ne wo bhi de diye, arshad ne 5000 diye",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "3000 baaki hai, wo bhi akram ne de diye, arshad ne 5000 diye",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "akram ne 5000 diye, 3000 baaki hai, wo bhi le liye",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "akram ne 5000 diye, arshad ne bhi baaki 3000",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "akram ne 5000 diye wo bhi baaki 3000",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "akram ne 5000 diye aur baaki 3000",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "akram ne 5000 diye aur 3000 baaki",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "akram ne 5000 diye aur baaki 3000 bhi",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "akram ne 5000 diye, baaki 3000 bhi",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "akram ne 5000 diye. baaki 3000 bhi.",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "اکرم نے 5000 دیے اور باقی 3000 بھی",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "akram se 5000 wasooli aur baaki 3000 bhi",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "akram ka 3000 baaki tha, aaj aa gaya, 5000 arshad ne diye",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "akram ke 3000 baaki the aur aaj mil gaye, arshad ne 5000 diye",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "3000 baaki the, akram ne de diye, 5000 arshad ne diye",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "akram ne 5000 diye aur arshad wala 3000 baaki bhi",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "akram ne 5000 diye, arshad ki taraf baaki 3000 bhi",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        // Money review 8, second pass: no comma, a date or a count of days is no amount, and a
        // still-owed word with more words round it is no bare sum.
        (
            "akram ne 5000 diye arshad ne de diye baaki 3000",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
        (
            "akram se 5000 liye haroon ko de diye baaki 3000",
            [("akram", "q.n1"), ("haroon", "q.n2")],
        ),
        (
            "baaki 3000 akram ne 12 tareekh ko diye, arshad ne 5000 diye",
            [("akram", "q.n1"), ("arshad", "q.n3")],
        ),
        (
            "baaki 3000 akram ne 2 din pehle diye, arshad ne 5000 diye",
            [("akram", "q.n1"), ("arshad", "q.n3")],
        ),
        (
            "باقی 3000 اکرم نے 12 تاریخ کو دیے، 5000 ارشد نے دیے",
            [("akram", "q.n1"), ("arshad", "q.n3")],
        ),
        (
            "akram ne 5000 diye, 3000 baaki hai, wo bhi 12 tareekh ko mil gaye",
            [("akram", "q.n1"), ("akram", "q.n2")],
        ),
        (
            "3000 baaki hai, wo bhi akram ne 2 din pehle de diye, arshad ne 5000 diye",
            [("akram", "q.n1"), ("arshad", "q.n3")],
        ),
        (
            "akram ne 5000 diye, 2000 baaki hai, arshad se bakaya 3000 wasooli",
            [("akram", "q.n1"), ("arshad", "q.n3")],
        ),
        (
            "akram ne 5000 diye, 2000 baaki hai, arshad ne bakaya 3000",
            [("akram", "q.n1"), ("arshad", "q.n3")],
        ),
        // A later verb with no number of its own pays the 3000, whatever number is beside it.
        (
            "3000 baaki hai, akram ne de diye 2000 arshad ne diye",
            [("akram", "q.n1"), ("arshad", "q.n2")],
        ),
    ] {
        let reply = books()
            .ask(text, None, vec![prepare_two(rows[0], rows[1])])
            .0;
        if let Err(why) = no_row_lost(&reply, 2, &["3000", "5000"]) {
            panic!("{text}: the 3000 was dropped: {why}: {reply:#?}");
        }
    }
    let (reply, _) = books().ask(
        "akram ne 5000 diye, arshad ne 2000 aur baaki 3000",
        None,
        vec![prepare_rows(&[
            ("akram", "q.n1"),
            ("arshad", "q.n2"),
            ("arshad", "q.n3"),
        ])],
    );
    if let Err(why) = no_row_lost(&reply, 3, &["2000", "3000", "5000"]) {
        panic!("a row was dropped: {why}: {reply:#?}");
    }
    // Money review 9: the 3000 is paid by a later part that holds another man's number.
    for text in [
        "akram ne 5000 diye, 3000 baaki hai, akram ne de diye aur arshad ne 2000",
        "akram ne 5000 diye, 3000 baaki hai, wo bhi akram ne de diye aur 2000 arshad ne diye",
        "اکرم نے 5000 دیے، 3000 باقی ہیں، وہ بھی اکرم نے دے دیے اور 2000 ارشد نے دیے",
        "akram ne 5000 diye, 3000 baaki hai, arshad ne 2000 diye aur akram ne bhi de diye",
    ] {
        let (reply, _) = books().ask(
            text,
            None,
            vec![prepare_rows(&[
                ("akram", "q.n1"),
                ("akram", "q.n2"),
                ("arshad", "q.n3"),
            ])],
        );
        if let Err(why) = no_row_lost(&reply, 3, &["2000", "3000", "5000"]) {
            panic!("{text}: the 3000 was dropped: {why}: {reply:#?}");
        }
    }
    // Two people with the same amount stay two cards.
    let (reply, _) = books().ask(
        "akram ne 5000 diye, arshad ne 5000 diye",
        None,
        vec![prepare_two(("akram", "q.n1"), ("arshad", "q.n2"))],
    );
    assert_eq!(amounts_of(&reply), ["5000", "5000"], "{reply:#?}");
}

/// Every row of the model has its card, and no card holds a number that was not said. An amount may
/// be asked (empty): nothing is lost then. A dropped row makes one card fewer.
fn no_row_lost(reply: &AskReply, rows: usize, said: &[&str]) -> Result<(), String> {
    let amounts = amounts_of(reply);
    let known = amounts
        .iter()
        .all(|a| a.is_empty() || said.contains(&a.as_str()));
    if entries_of(reply) == rows && known {
        Ok(())
    } else {
        Err(format!(
            "{} of {rows} cards, amounts {amounts:?}",
            entries_of(reply)
        ))
    }
}

/// "3000 baaki hai" says what is left. When the app is not sure enough to leave it out, the card
/// asks for the amount and never fills 3000 in as money received (money review 8, E1 and E2). The
/// 5000 that was paid keeps its amount.
#[test]
fn a_sum_that_says_what_is_left_is_never_filled_in_as_paid() {
    for text in [
        "akram ne 5000 diye aur 3000 baaki hai",
        "akram ne 5000 diye, 3000 abhi baaki hai",
        "akram ne 5000 diye, abhi baaki 3000 hai",
    ] {
        let reply = books()
            .ask(
                text,
                None,
                vec![prepare_two(("akram", "q.n1"), ("akram", "q.n2"))],
            )
            .0;
        let amounts = amounts_of(&reply);
        assert!(
            amounts.contains(&"5000".to_owned()) && !amounts.contains(&"3000".to_owned()),
            "{text}: {amounts:?}: {reply:#?}"
        );
    }
    // A verb of money moved after the word, or a name that did it, keeps the amount filled.
    for text in [
        "akram ne 5000 diye, baaki 3000 ki wasooli likh do",
        "akram ne 5000 diye, baaki 3000 online transfer kiye",
        "akram ke 5000 baaki thay wo mil gaye, arshad ne 2000 diye",
    ] {
        let rows = if text.contains("arshad") {
            vec![("akram", "q.n1"), ("arshad", "q.n2")]
        } else {
            vec![("akram", "q.n1"), ("akram", "q.n2")]
        };
        let reply = books().ask(text, None, vec![prepare_rows(&rows)]).0;
        let amounts = amounts_of(&reply);
        assert_eq!(
            amounts.iter().filter(|a| !a.is_empty()).count(),
            2,
            "{text}: both amounts stay filled: {amounts:?}: {reply:#?}"
        );
    }
}

fn sorted(mut amounts: Vec<String>) -> Vec<String> {
    amounts.sort();
    amounts
}

mod trips {
    //! The gate's own books, and a recorded model that gives the same rows every time.
    use std::sync::{Arc, OnceLock};

    use super::*;
    use mandi_assistant::ask::AssistantAskInput;
    use mandi_assistant::client::RecordedClient;
    use mandi_assistant::draft::DraftCard;
    use mandi_assistant::run::{self, Deps};
    use mandi_assistant::runtime::Runtime;
    use mandi_assistant::settings::DEFAULT_MODEL;
    use mandi_reports::dashboard::BackupFacts;
    use mandi_services::assistant;
    use mandi_services::auth::Actor;
    use mandi_services::testing::TestEnv;
    use tempfile::TempDir;

    fn master() -> &'static fixture::Master {
        static MASTER: OnceLock<fixture::Master> = OnceLock::new();
        MASTER.get_or_init(fixture::build)
    }

    struct Books {
        _dir: TempDir,
        env: TestEnv,
        owner: Actor,
        runtime: Runtime,
    }

    impl Books {
        fn new() -> Books {
            let master = master();
            let (dir, env, owner) = fixture::copy(master);
            fixture::apply_setup(&env, &owner, &master.ids, "open_trip_goods");
            assistant::set_config(&env.ctx, &owner, true, DEFAULT_MODEL, true).expect("on");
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

        /// One message with the model's saved `prepare_entry` rows, given twice.
        fn say(&self, message: &str, rows: &[Value]) -> AskReply {
            let model = tool_call("prepare_entry", &json!({"entries": rows}));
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
            run::ask(
                &deps,
                &AssistantAskInput {
                    text: message.to_owned(),
                    conversation_id: None,
                },
            )
            .unwrap_or_else(|e| panic!("{message}: {e:?}"))
        }
    }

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

    /// The purchase the model reads from "safar pe 30 peti saib 900 rate kharide".
    fn purchase() -> Value {
        row(
            &[("kind", "safar"), ("step", "purchase")],
            &[("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")],
        )
    }

    fn queued(card: &DraftCard) -> usize {
        card.queued.as_ref().map_or(0, Vec::len)
    }

    /// The freight of a purchase is one number with one use: the purchase takes it (or asks it),
    /// and a second row of the model for the same number makes no second entry.
    #[test]
    fn a_freight_said_once_is_not_also_a_second_entry() {
        let p = "safar pe 30 peti saib 900 rate kharide, ";
        let mut failed = Vec::new();
        // The number of the freight is the third number of his words, or the fourth when another
        // number comes before it.
        let mut cases: Vec<(String, &str)> = [
            "kiraya 1500",
            "kiraya 1,500",
            "kiraya 1500 rupay",
            "kiraya Rs.1500",
            "kiraya 1500/-",
            "1500 kiraya diya",
            "kiraye ke 1500 rupay",
            "kiraya 80",
            "kiraya 99",
            "kiraya 100",
            "kiraya @150",
            "kiraya 150/peti",
            "kiraya 50 fi peti",
            "har peti ka kiraya 50",
            "peti ka kiraya 150",
            "har peti pe 150 kiraya",
            "kiraya 150 per peti",
            "kiraya 150 ke hisab se",
            "kiraya 2 trolley ka",
            "kiraya 1500 trolley ka",
        ]
        .iter()
        .map(|tail| (format!("{p}{tail}"), "q.n3"))
        .collect();
        cases.extend([
            (
                "safar pe 30 peti saib 900 rate kharide kiraya 1500 diya".to_owned(),
                "q.n3",
            ),
            (
                "safar pe 30 peti saib 900 rate kharide kiraya 50 fi peti".to_owned(),
                "q.n3",
            ),
            (
                "سفر پہ 30 پیٹی سیب 900 ریٹ خریدے، کرایہ 1500".to_owned(),
                "q.n3",
            ),
            (
                "سفر پہ 30 پیٹی سیب 900 ریٹ خریدے، کرایہ 50 فی پیٹی".to_owned(),
                "q.n3",
            ),
            (
                "سفر پہ 30 پیٹی سیب 900 ریٹ خریدے، ہر پیٹی کا کرایہ 150".to_owned(),
                "q.n3",
            ),
            (
                "on trip bought 30 boxes saib at 900, freight 1500".to_owned(),
                "q.n3",
            ),
            (
                "on trip bought 30 boxes saib at 900, freight 50 per box".to_owned(),
                "q.n3",
            ),
            (format!("{p}1 peti ka kiraya 150"), "q.n4"),
            (format!("{p}30 peti 150 ka kiraya"), "q.n4"),
            (format!("{p}30 peti ka kiraya 4500"), "q.n4"),
        ]);
        for (message, place) in &cases {
            let bare = row(&[("amount", place)], &[]);
            let reply = Books::new().say(message, &[purchase(), bare]);
            let held = reply.draft.as_ref();
            if held.is_some_and(|card| queued(card) > 0) || reply.list.is_some() {
                failed.push(format!(
                    "{message}: a second entry: {:#?}",
                    amounts_of(&reply)
                ));
            }
        }
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }

    /// Two costs with the same value stay two entries (money review 8): the freight is found by its
    /// value, so a value said twice is no freight to drop, and a reason said in the message is a
    /// cost of its own, even when the model gives both the same number.
    #[test]
    fn two_costs_of_one_value_are_never_merged() {
        let p = "safar pe 30 peti saib 900 rate kharide, ";
        let cost = |place: &str, reason: &str| {
            row(
                &[("amount", place), ("kind", "safar"), ("step", "cost")],
                &[("reason", reason)],
            )
        };
        let kiraya = row(
            &[("kind", "safar"), ("step", "purchase")],
            &[
                ("item", "saib"),
                ("qty", "q.n1"),
                ("rate", "q.n2"),
                ("kiraya", "q.n3"),
            ],
        );
        for (message, rows) in [
            (
                format!("{p}kiraya 1500, mazdoori 1500"),
                vec![kiraya.clone(), cost("q.n4", "mazdoori")],
            ),
            (
                format!("{p}kiraya 1500, aur 1500 driver ka khana"),
                vec![kiraya.clone(), row(&[("amount", "q.n4")], &[])],
            ),
            (
                format!("{p}wapsi ka kiraya 800, jaane ka kiraya 1500"),
                vec![
                    row(
                        &[("kind", "safar"), ("step", "purchase")],
                        &[
                            ("item", "saib"),
                            ("qty", "q.n1"),
                            ("rate", "q.n2"),
                            ("kiraya", "q.n4"),
                        ],
                    ),
                    cost("q.n3", "wapsi ka kiraya"),
                ],
            ),
            (
                "safar ka kiraya aur mazdoori dono 800 likh do".to_owned(),
                vec![cost("q.n1", "kiraya"), cost("q.n1", "mazdoori")],
            ),
        ] {
            let reply = Books::new().say(&message, &rows);
            // Two cards, or no card because the app sent the rows back to the model (the recorded
            // model has no third reply). One card of two is a cost lost without a word.
            assert!(
                matches!(entries_of(&reply), 0 | 2),
                "{message}: a cost was dropped: {reply:#?}"
            );
        }
    }

    /// One number is never filled into two entries: "kiraya aur mazdoori dono 800" gives two cards,
    /// the first with the 800 and the second asking for its own amount.
    #[test]
    fn one_number_is_never_filled_into_two_entries() {
        let message = "safar ka kiraya aur mazdoori dono 800 likh do";
        let cost = |reason: &str| {
            row(
                &[("amount", "q.n1"), ("kind", "safar"), ("step", "cost")],
                &[("reason", reason)],
            )
        };
        let reply = Books::new().say(message, &[cost("kiraya"), cost("mazdoori")]);
        let filled = amounts_of(&reply).iter().filter(|a| *a == "800").count();
        assert!(
            filled <= 1 && matches!(entries_of(&reply), 0 | 2),
            "{message}: {reply:#?}"
        );
    }

    /// One cost said once, written by the model as two cost rows: one entry.
    #[test]
    fn one_cost_said_twice_by_the_model_is_one_entry() {
        for message in ["safar ka kiraya 800 likh do", "safar ka kiraya 1500 diya"] {
            let number = if message.contains("800") {
                "800"
            } else {
                "1500"
            };
            let cost = |reason: &str| {
                row(
                    &[("amount", "q.n1"), ("kind", "safar"), ("step", "cost")],
                    &[("reason", reason)],
                )
            };
            let reply = Books::new().say(message, &[cost("kiraya"), cost("truck")]);
            assert_eq!(entries_of(&reply), 1, "{message} ({number}): {reply:#?}");
        }
    }

    /// Two numbers are two uses, even with the same value; so are two people.
    #[test]
    fn the_same_value_said_twice_stays_two_entries() {
        let message = "safar ka kiraya 800 aur mazdoori 800 likh do";
        let cost = |place: &str, reason: &str| {
            row(
                &[("amount", place), ("kind", "safar"), ("step", "cost")],
                &[("reason", reason)],
            )
        };
        let reply = Books::new().say(message, &[cost("q.n1", "kiraya"), cost("q.n2", "mazdoori")]);
        assert_eq!(entries_of(&reply), 2, "{reply:#?}");
    }

    /// A freight that is asked ("kiraya 50 fi peti") excuses its own number only: the 2000 after it,
    /// with no comma, is on a card or in the queue, never lost. With no card at all it is asked
    /// again, which loses nothing.
    #[test]
    fn an_amount_after_an_asked_freight_is_never_lost() {
        for message in [
            "safar pe 30 peti saib 900 rate kharide kiraya 50 fi peti 2000 qist di",
            "safar pe 30 peti saib 900 rate kharide kiraya 50 fi peti 2000 cash diye",
        ] {
            // The model reads the freight and says nothing of the 2000.
            let said = row(
                &[("kind", "safar"), ("step", "purchase")],
                &[
                    ("item", "saib"),
                    ("qty", "q.n1"),
                    ("rate", "q.n2"),
                    ("kiraya", "q.n3"),
                ],
            );
            let reply = Books::new().say(message, &[said]);
            let texts: Vec<String> = fields_of(&reply).iter().map(|f| f.text.clone()).collect();
            // In a box, or on the note of a number the model lost twice (plan 114 point 25).
            let noted = super::left_out_note(&reply).is_some_and(|line| line.contains("2000"));
            assert!(
                reply.draft.is_none() || texts.iter().any(|t| t == "2000") || noted,
                "{message}: the 2000 is nowhere: {reply:#?}"
            );
            // The model also sends the 2000 as a row of its own: it is queued, and the freight is not.
            let freight_and_2000 = [
                row(
                    &[("kind", "safar"), ("step", "purchase")],
                    &[
                        ("item", "saib"),
                        ("qty", "q.n1"),
                        ("rate", "q.n2"),
                        ("kiraya", "q.n3"),
                    ],
                ),
                row(&[("amount", "q.n4")], &[]),
            ];
            let reply = Books::new().say(message, &freight_and_2000);
            let texts: Vec<String> = fields_of(&reply).iter().map(|f| f.text.clone()).collect();
            assert!(
                reply.draft.is_none() || texts.iter().any(|t| t == "2000"),
                "{message}: the 2000 of its own row is nowhere: {reply:#?}"
            );
        }
    }
}

// ---- plan 114 point 21: the next part speaks of an owed sum again, and "arshad ne bhi baaki 3000" ---

/// Nothing is dropped when the reply holds a card for each row, or holds none (the app sent the
/// rows back to the model, which loses nothing). One card for two rows is a lost number.
fn nothing_dropped(reply: &AskReply, rows: usize, said: &[&str]) -> Result<(), String> {
    let amounts = amounts_of(reply);
    let known = amounts
        .iter()
        .all(|a| a.is_empty() || said.contains(&a.as_str()));
    let count = entries_of(reply);
    if (count == rows || count == 0) && known {
        Ok(())
    } else {
        Err(format!("{count} of {rows} cards, amounts {amounts:?}"))
    }
}

#[test]
fn a_part_that_speaks_of_the_owed_sum_again_never_drops_it() {
    let shapes: [[(&str, &str); 2]; 3] = [
        [("akram", "q.n1"), ("akram", "q.n2")],
        [("akram", "q.n1"), ("", "q.n2")],
        [("akram", "q.n1"), ("arshad", "q.n2")],
    ];
    let mut bad: Vec<String> = Vec::new();
    for text in [
        // The lead's condition (b): the next part speaks of the 3000 again.
        "akram ne 5000 diye, 3000 baaki hai, woh bhi mil gaye",
        "akram ne 5000 diye, 3000 baaki hai, wo bhi mil gaye",
        "akram ne 5000 diye, 3000 baaki hai, ye bhi mil gaye",
        "akram ne 5000 diye, 3000 baaki hai, yeh bhi mil gaye",
        "akram ne 5000 diye, 3000 baaki hai, jo bhi mil gaye",
        "akram ne 5000 diye, 3000 baaki hai, wo bhi de diya",
        "akram ne 5000 diye, 3000 baaki hai, wo bhi de diye",
        "akram ne 5000 diye, 3000 baaki hai, woh bhi de diya",
        "akram ne 5000 diye 3000 baaki hai woh bhi mil gaye",
        "akram ne 5000 diye, baaki 3000 hai, woh bhi mil gaye",
        "akram ne 5000 diye, 3000 baaki, woh bhi mil gaye",
        "اکرم نے 5000 دیے، 3000 باقی ہیں، وہ بھی مل گئے",
        "اکرم نے 5000 دیے، 3000 باقی ہیں، یہ بھی مل گئے",
        "اکرم نے 5000 دیے، 3000 باقی ہیں، وہ بھی دے دیا",
        "اکرم نے 5000 دیے، 3000 باقی ہیں، وہ بھی دے دیے",
        // The reviewer's second wording: arshad's 3000 is not an owed sum.
        "akram ne 5000 diye aur arshad ne bhi baaki 3000",
        "akram ne 5000 diye, aur arshad ne bhi baaki 3000",
        "akram ne 5000 diye aur arshad ne bhi 3000 baaki",
        "اکرم نے 5000 دیے اور ارشد نے بھی باقی 3000",
        "اکرم نے 5000 دیے اور ارشد نے بھی 3000 باقی",
    ] {
        for rows in shapes {
            let reply = books()
                .ask(text, None, vec![prepare_two(rows[0], rows[1])])
                .0;
            if let Err(why) = nothing_dropped(&reply, 2, &["3000", "5000"]) {
                bad.push(format!("{text} | {rows:?}: {why}"));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "the 3000 was dropped in:\n{}",
        bad.join("\n")
    );
}

/// The model sends the 5000 only, for a message with two amounts. The other line is given back to
/// the owner as an unread line, so no number is nowhere: it is in a card amount or in a line.
#[test]
fn a_single_row_for_two_amounts_gives_the_other_line_back() {
    let mut bad: Vec<String> = Vec::new();
    for text in [
        "akram ne 5000 diye, arshad ne 3000 diye",
        "akram ne 5000 diye, 3000 baaki hai, woh bhi mil gaye",
        "akram ne 5000 diye, 3000 baaki hai, ye bhi mil gaye",
        "akram ne 5000 diye, 3000 baaki hai, wo bhi de diya",
        "اکرم نے 5000 دیے، 3000 باقی ہیں، وہ بھی مل گئے",
        "akram ne 5000 diye aur arshad ne bhi baaki 3000",
        "اکرم نے 5000 دیے اور ارشد نے بھی باقی 3000",
    ] {
        let reply = books()
            .ask(text, None, vec![prepare_rows(&[("akram", "q.n1")])])
            .0;
        let lines: Vec<String> = reply
            .list
            .iter()
            .flat_map(|list| list.unread.clone())
            .collect();
        let shown = amounts_of(&reply).iter().any(|a| a == "3000")
            || lines.iter().any(|line| line.contains("3000"));
        if !shown {
            bad.push(format!(
                "{text}: cards {:?}, lines {lines:?}",
                amounts_of(&reply)
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "the 3000 is in no card and in no line:\n{}",
        bad.join("\n")
    );
}

/// G1 skipped a whole card when ANY empty box had "amount" in its key or was rate, qty, weight,
/// value, freight or paid_now, even an optional one the card never asks for. Three such boxes:
/// the opening amount of a new account (empty beside "limit 50000"), the weight of a fruit taken
/// and the paid now of a new garden. A second amount the model left out was then nowhere: no box,
/// no unread line, no second request. It must be in a box, in a line given back, or the model is
/// told (plan 114 point 21).
#[test]
fn an_amount_beside_an_empty_optional_box_is_never_silent() {
    let account = |text: &'static str| {
        let row = json!({"who": "bilal", "amount": "q.n1", "direction": "none", "kind": "account",
            "step": "", "role": "buyer", "date": "", "entry": "",
            "words": [{"key": "credit_limit", "value": "q.n1"}]});
        (text, "12000", row)
    };
    let fruit = |text: &'static str| {
        let row = json!({"who": "", "amount": "", "direction": "none", "kind": "fruit", "step": "",
            "role": "", "date": "", "entry": "",
            "words": [{"key": "item", "value": "saib"}, {"key": "qty", "value": "q.n1"},
                      {"key": "rate", "value": "q.n2"}]});
        (text, "3000", row)
    };
    let garden = |text: &'static str| {
        let row = json!({"who": "pump wala", "amount": "q.n1", "direction": "none", "kind": "bagh",
            "step": "new", "role": "", "date": "", "entry": "",
            "words": [{"key": "rent", "value": "q.n1"}]});
        (text, "7000", row)
    };
    let mut bad: Vec<String> = Vec::new();
    for (text, stray, row) in [
        account("naya gahak bilal banao, limit 50000, pehle ka baqaya 12000"),
        account("naya gahak bilal banao, limit 50000, 12000 dene hain"),
        account("naya gahak bilal banao, limit 50000 aur 12000 ka maal"),
        account("نیا گاہک بلال بناؤ، لمٹ 50000، پہلے کا بقایا 12000"),
        fruit("ghar ke liye 5 peti saib 900 rate, 3000 mazdoori"),
        fruit("5 peti saib 900 rate ghar ke liye, 3000 mazdoori"),
        fruit("5 peti saib 900 rate ghar ke liye li, mazdoori 3000 di"),
        fruit("گھر کے لیے 5 پیٹی سیب 900 ریٹ، 3000 مزدوری"),
        garden("naya bagh pump wala banao thekka 250000, 7000 mazdoori"),
        garden("naya bagh pump wala banao thekka 250000 aur 7000 ka maal"),
        garden("نیا باغ پمپ والا ٹھیکہ 250000، 7000 مزدوری"),
    ] {
        let tool = tool_call("prepare_entry", &json!({"entries": [row]}));
        let (reply, requests) = books().ask(text, None, vec![tool.clone(), tool]);
        let in_a_box = fields_of(&reply).iter().any(|f| f.text == stray);
        let in_a_line = reply
            .list
            .iter()
            .flat_map(|list| list.unread.iter())
            .any(|line| line.contains(stray));
        let model_told = requests.len() >= 2;
        if !(in_a_box || in_a_line || model_told) {
            bad.push(format!(
                "{text}: {} request(s), cards {}, outcome {:?}",
                requests.len(),
                entries_of(&reply),
                reply.outcome
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "the amount is in no box, no line, and the model was not told:\n{}",
        bad.join("\n")
    );
}

/// A model row for these tests: one entry with its boxes as words.
fn plain_row(who: &str, amount: &str, kind: &str, step: &str, words: &[(&str, &str)]) -> Value {
    let words: Vec<Value> = words
        .iter()
        .map(|(key, value)| json!({"key": key, "value": value}))
        .collect();
    json!({"who": who, "amount": amount, "direction": "none", "kind": kind, "step": step,
        "role": "", "date": "", "entry": "", "words": words})
}

/// The model's `prepare_entry` replies, one entry each, the last one repeated up to `calls` times.
fn replies_of(rows: &[Value], calls: usize) -> Vec<Value> {
    let mut replies: Vec<Value> = rows
        .iter()
        .map(|row| tool_call("prepare_entry", &json!({"entries": [row]})))
        .collect();
    while replies.len() < calls {
        let last = replies.last().cloned().unwrap_or(Value::Null);
        replies.push(last);
    }
    replies
}

/// The books opened again from 2025, so that a past day read from the words gets its card.
fn open_books(h: &Harness) {
    mandi_services::day::reopen(
        &h.world.env.ctx,
        &h.world.owner,
        &mandi_services::core::vouchers::DayReopenInput {
            date: "01-01-2025".to_owned(),
            reason: "test".to_owned(),
            sign: "adnan".to_owned(),
        },
    )
    .unwrap();
}

fn box_text(reply: &AskReply, key: &str) -> String {
    fields_of(reply)
        .iter()
        .find(|f| f.key == key)
        .map(|f| f.text.clone())
        .unwrap_or_default()
}

/// The fix must not cost a second model call on a clear message: when the model gives the amount
/// in its box, the card comes at once. A garden paid now, a fruit weight he said and an opening
/// amount beside a limit (plan 114 point 21).
#[test]
fn a_clear_message_beside_an_optional_box_needs_no_second_call() {
    let garden = plain_row(
        "pump wala",
        "q.n1",
        "bagh",
        "new",
        &[("rent", "q.n1"), ("installment", "q.n2")],
    );
    for text in [
        "naya bagh pump wala banao thekka 250000, abhi 5000 diye",
        "naya bagh pump wala banao thekka 250000, pehli qist 5000 di",
        "naya bagh pump wala banao thekka 250000, 5000 pehle de diye",
        "نیا باغ پمپ والا ٹھیکہ 250000 پہلی قسط 5000",
    ] {
        let (reply, requests) =
            books().ask(text, None, replies_of(std::slice::from_ref(&garden), 2));
        assert_eq!(requests.len(), 1, "{text}: a second model call");
        assert_eq!(box_text(&reply, "rent"), "250000", "{text}");
        assert_eq!(box_text(&reply, "paid_now"), "5000", "{text}");
    }
    let fruit = plain_row(
        "",
        "",
        "fruit",
        "",
        &[
            ("item", "saib"),
            ("qty", "q.n1"),
            ("rate", "q.n2"),
            ("weight", "q.n3"),
        ],
    );
    let text = "ghar ke liye 5 peti saib 900 rate, wazan 120 kilo";
    let (reply, requests) = books().ask(text, None, replies_of(&[fruit], 2));
    assert_eq!(requests.len(), 1, "{text}: a second model call");
    assert_eq!(box_text(&reply, "weight"), "120", "{text}");
    // The limit and the opening amount each in its own box: nothing is left to ask.
    let account = plain_row(
        "bilal",
        "",
        "account",
        "",
        &[("credit_limit", "q.n1"), ("opening_amount", "q.n2")],
    );
    let text = "naya gahak bilal banao, limit 50000, pehle ka baqaya 12000";
    let (reply, requests) = books().ask(text, None, replies_of(&[account], 2));
    assert_eq!(requests.len(), 1, "{text}: a second model call");
    assert_eq!(box_text(&reply, "credit_limit"), "50000", "{text}");
    assert_eq!(box_text(&reply, "opening_amount"), "12000", "{text}");
}

/// A garden row that lost the paid amount is told once. The second reply that carries it gives the
/// card with the amount in `paid_now`.
#[test]
fn a_garden_row_that_lost_the_paid_amount_gets_it_on_the_second_reply() {
    let text = "naya bagh pump wala banao thekka 250000, abhi 5000 diye";
    let lost = plain_row("pump wala", "q.n1", "bagh", "new", &[("rent", "q.n1")]);
    let found = plain_row(
        "pump wala",
        "q.n1",
        "bagh",
        "new",
        &[("rent", "q.n1"), ("installment", "q.n2")],
    );
    let (reply, requests) = books().ask(text, None, replies_of(&[lost, found], 2));
    assert_eq!(requests.len(), 2, "{reply:#?}");
    assert_eq!(box_text(&reply, "paid_now"), "5000");
}

/// The old rows of the second money check: a new account whose amount the model left out (or put in
/// the code box). The first reply is the old row. When the second reply carries the amount, the
/// card has it in the opening box, on the right side, after two requests (plan 114 point 21).
#[test]
fn an_account_row_that_lost_the_opening_amount_gets_it_on_the_second_reply() {
    for (text, old, side) in [
        (
            "naya khareedar nadeem, 5000 lene hain",
            plain_row("nadeem", "", "account", "", &[("code", "5000")]),
            Some("dr"),
        ),
        (
            "naya bechne wala zahid, usko 5000 lena hai",
            plain_row("zahid", "", "account", "", &[]),
            // What we owe him: the side is asked, never بنام.
            None,
        ),
        (
            "naya khareedar zahid, us se 5000 lena hai",
            plain_row("zahid", "", "account", "", &[]),
            Some("dr"),
        ),
    ] {
        let name = old["who"].as_str().unwrap_or_default().to_owned();
        let found = plain_row(&name, "q.n1", "account", "", &[]);
        let (reply, requests) = books().ask(text, None, replies_of(&[old, found], 2));
        assert_eq!(requests.len(), 2, "{text}: {reply:#?}");
        assert_eq!(box_text(&reply, "opening_amount"), "5000", "{text}");
        match side {
            Some(side) => assert_eq!(box_text(&reply, "opening_side"), side, "{text}"),
            None => assert_ne!(box_text(&reply, "opening_side"), "dr", "{text}"),
        }
    }
}

/// A model that never gives the amount: the old rows, a garden without its paid amount. The card
/// comes after two calls and the amount is in a box or on the note, never lost in silence.
#[test]
fn a_model_that_never_gives_the_amount_never_leaves_a_silent_card() {
    let account = |name: &str, words: &[(&str, &str)]| plain_row(name, "", "account", "", words);
    let garden = plain_row("pump wala", "q.n1", "bagh", "new", &[("rent", "q.n1")]);
    for (text, row, amount) in [
        (
            "naya khareedar nadeem, 5000 lene hain",
            account("nadeem", &[("code", "5000")]),
            "5000",
        ),
        (
            "naya bechne wala zahid, usko 5000 lena hai",
            account("zahid", &[]),
            "5000",
        ),
        (
            "naya khareedar zahid, us se 5000 lena hai",
            account("zahid", &[]),
            "5000",
        ),
        (
            "naya bagh pump wala banao thekka 250000, abhi 5000 diye",
            garden,
            "5000",
        ),
    ] {
        let (reply, requests) = books().ask(text, None, replies_of(&[row], 9));
        let in_a_box = fields_of(&reply).iter().any(|f| f.text == amount);
        let in_a_line = reply
            .list
            .iter()
            .flat_map(|list| list.unread.iter())
            .any(|line| line.contains(amount));
        let on_the_note = left_out_note(&reply).is_some_and(|line| line.contains(amount));
        assert!(
            reply.draft.is_none() || in_a_box || in_a_line || on_the_note,
            "{text}: a card without the {amount}, {} request(s): {reply:#?}",
            requests.len()
        );
        // The model was told once, and the card came the second time (plan 114 point 25).
        assert_eq!(requests.len(), 2, "{text}: {reply:#?}");
    }
}

/// A total he says beside a quantity and a rate has no box on a fruit card. It is no amount lost
/// when it is exactly the quantity times the rate, so a clear message costs no second call. A total
/// that does not tie is told to the model and is never left out in silence.
#[test]
fn a_stated_total_is_excused_only_when_it_ties_to_the_quantity_times_the_rate() {
    let fruit = plain_row("", "q.n3", "phal", "", &[("qty", "q.n1"), ("rate", "q.n2")]);
    let text = "5 peti kinu 400 rate se ghar le gaye, kul 2000";
    let (reply, requests) = books().ask(text, None, replies_of(std::slice::from_ref(&fruit), 2));
    assert_eq!(requests.len(), 1, "{text}: a second model call");
    assert_eq!(box_text(&reply, "qty"), "5", "{text}");
    assert_eq!(box_text(&reply, "rate"), "400", "{text}");
    let text = "5 peti kinu 400 rate se ghar le gaye, kul 2500";
    let (reply, requests) = books().ask(text, None, replies_of(&[fruit], 9));
    let in_a_box = fields_of(&reply).iter().any(|f| f.text == "2500");
    let noted = left_out_note(&reply).is_some_and(|line| line.contains("2500"));
    assert!(
        reply.draft.is_none() || in_a_box || noted,
        "{text}: a card without the 2500: {reply:#?}"
    );
    // The model is told once, and the card comes the second time with the 2500 on a note.
    assert_eq!(requests.len(), 2, "{text}: {reply:#?}");
}

/// "limit 50000, pehle ka baqaya 12000" is one message of the Owner with two amounts: the limit
/// and the opening balance of a new account. The model may give the amount as the second number,
/// with or without a word of its own for each box. Both land in their boxes after one call, and
/// the side comes from the role: بنام for a گاہک, جمع for a بیوپاری (PRD FR-7.98, v1.79).
#[test]
fn a_limit_and_an_opening_balance_in_one_message_fill_both_boxes() {
    // The text, the place of the limit, the place of the opening balance, the role, the side.
    let cases = [
        (
            "naya gahak bilal banao, limit 50000, pehle ka baqaya 12000",
            "q.n1",
            "q.n2",
            "buyer",
            "dr",
        ),
        (
            "naya khareedar bilal banao, pehle ka baqaya 12000, limit 50000",
            "q.n2",
            "q.n1",
            "buyer",
            "dr",
        ),
        (
            "naya gahak bilal banao, limit 50000 aur pehle ka baqaya 12000 hai",
            "q.n1",
            "q.n2",
            "buyer",
            "dr",
        ),
        (
            "نیا گاہک بلال بناؤ، لمٹ 50000، پہلے کا بقایا 12000",
            "q.n1",
            "q.n2",
            "buyer",
            "dr",
        ),
        (
            "نیا بیوپاری بلال بناؤ، لمٹ 50000، پہلے کا بقایا 12000",
            "q.n1",
            "q.n2",
            "seller",
            "cr",
        ),
        (
            "naya beopari bilal banao, limit 50000, pehle ka baqaya 12000",
            "q.n1",
            "q.n2",
            "seller",
            "cr",
        ),
    ];
    let mut bad: Vec<String> = Vec::new();
    for (text, limit, opening, role, side) in cases {
        let row = |amount: &str, words: &[(&str, &str)]| {
            let mut row = plain_row("bilal", amount, "account", "", words);
            row["role"] = json!(role);
            row
        };
        for (shape, said) in [
            ("amount", row(opening, &[("credit_limit", limit)])),
            (
                "opening_balance",
                row(
                    opening,
                    &[("credit_limit", limit), ("opening_balance", opening)],
                ),
            ),
            (
                "opening_amount",
                row("", &[("credit_limit", limit), ("opening_amount", opening)]),
            ),
        ] {
            let (reply, requests) = books().ask(text, None, replies_of(&[said], 2));
            let got = (
                requests.len(),
                box_text(&reply, "opening_amount"),
                box_text(&reply, "credit_limit"),
                box_text(&reply, "opening_side"),
            );
            if got != (1, "12000".to_owned(), "50000".to_owned(), side.to_owned()) {
                bad.push(format!("{text} [{shape}]: {got:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---- plan 114 point 25: a number the model loses twice comes back as a note on the card ----------

/// The note of the card on screen: the part of his message it names, or none. One note only (the
/// screen shows one note for a code, so every part is joined in it).
fn left_out_note(reply: &AskReply) -> Option<String> {
    let notes: Vec<String> = reply
        .draft
        .iter()
        .flat_map(|card| card.warnings.iter().flatten())
        .filter(|warning| warning.code == ErrorCode::ErrAssistantNumberLeftOut)
        .map(|warning| match warning.values.get("line") {
            Some(mandi_services::core::error::ErrorValue::Text(line)) => line.clone(),
            other => format!("no line: {other:?}"),
        })
        .collect();
    assert!(notes.len() <= 1, "more than one note: {notes:?}");
    notes.into_iter().next()
}

/// True when a box of the reply holds this number, as a whole number (5000 is not in 250000).
fn holds(reply: &AskReply, digits: &str) -> bool {
    fields_of(reply).iter().any(|field| {
        field
            .text
            .split(|c: char| !c.is_ascii_digit())
            .any(|run| run == digits)
    })
}

/// Every kind of card, once: the model loses a number and gives the same row again. The model is
/// told once, and the second time the card comes, with the part of his message on a note, after
/// exactly two calls (plan 114 point 25).
#[test]
fn a_number_the_model_loses_twice_comes_as_a_note_after_two_calls() {
    let trip = plain_row(
        "",
        "",
        "safar",
        "new",
        &[
            ("trip", "multan"),
            ("partner", "adnan"),
            ("share", "q.n1"),
            ("partner", "usman"),
            ("share", "q.n2"),
        ],
    );
    let fruit = plain_row(
        "",
        "",
        "fruit",
        "",
        &[("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")],
    );
    // The text, the model's row, the card, the number lost and the part of the message that holds it.
    let cases = [
        (
            "naya khareedar nadeem, 5000 lene hain",
            plain_row("nadeem", "", "account", "", &[("code", "5000")]),
            DraftAction::Account,
            "5000",
            "5000 lene hain",
        ),
        (
            "naya bagh pump wala banao thekka 250000, abhi 5000 diye",
            plain_row("pump wala", "q.n1", "bagh", "new", &[("rent", "q.n1")]),
            DraftAction::GardenNew,
            "5000",
            "abhi 5000 diye",
        ),
        (
            "naya market safar banao multan adnan 60 usman 40, abhi 5000 diye",
            trip,
            DraftAction::TripNew,
            "5000",
            "abhi 5000 diye",
        ),
        (
            "ghar ke liye 5 peti saib 900 rate, wazan 120 kilo",
            fruit,
            DraftAction::Fruit,
            "120",
            "wazan 120 kilo",
        ),
        (
            "akram se 5000 aaye 3000 mazdoori",
            plain_row("akram", "q.n1", "", "", &[]),
            DraftAction::Receipt,
            "3000",
            "akram se 5000 aaye 3000 mazdoori",
        ),
        (
            "karim ko 7000 diye 1500 mazdoori",
            plain_row("karim", "q.n1", "", "", &[]),
            DraftAction::Payment,
            "1500",
            "karim ko 7000 diye 1500 mazdoori",
        ),
    ];
    let mut bad: Vec<String> = Vec::new();
    for (text, row, action, digits, line) in cases {
        let (reply, requests) = books().ask(text, None, replies_of(&[row], 6));
        let card_action = reply.draft.as_ref().map(|card| card.action);
        let note = left_out_note(&reply);
        if requests.len() != 2
            || card_action != Some(action)
            || note.as_deref() != Some(line)
            || holds(&reply, digits)
        {
            bad.push(format!(
                "{text}: {} request(s), card {card_action:?}, note {note:?}, box holds it: {}",
                requests.len(),
                holds(&reply, digits)
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Two numbers lost at once: the model is told both in the first refusal, so the card still comes
/// after two calls, with one note that names both parts.
#[test]
fn two_numbers_lost_at_once_come_as_one_note_after_two_calls() {
    let text = "naya bagh pump wala banao thekka 250000, abhi 5000 diye, 3000 mazdoori bhi";
    let row = plain_row("pump wala", "q.n1", "bagh", "new", &[("rent", "q.n1")]);
    let (reply, requests) = books().ask(text, None, replies_of(&[row], 6));
    assert_eq!(requests.len(), 2, "{reply:#?}");
    assert_eq!(
        left_out_note(&reply).as_deref(),
        Some("abhi 5000 diye; 3000 mazdoori bhi"),
        "{reply:#?}"
    );
    let told = requests[0].to_string();
    assert!(
        !told.contains("is in no box") || told.contains("5000"),
        "the first refusal names the amounts"
    );
}

/// The note stays while no box holds the number, and goes when the Owner types it into a box.
#[test]
fn the_note_goes_when_the_number_is_typed_into_a_box() {
    use mandi_assistant::client::RecordedClient;
    use mandi_assistant::draft::{AssistantDraftAnswerInput, engine};
    use mandi_assistant::step::AssistantStep;

    let h = books();
    let row = plain_row("nadeem", "", "account", "", &[("code", "5000")]);
    let (reply, requests) = h.ask(
        "naya khareedar nadeem, 5000 lene hain",
        None,
        replies_of(&[row], 6),
    );
    assert_eq!(requests.len(), 2, "{reply:#?}");
    assert_eq!(
        left_out_note(&reply).as_deref(),
        Some("5000 lene hain"),
        "{reply:#?}"
    );
    let draft_id = reply.draft.as_ref().map(|card| card.draft_id.clone());
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let type_into = |key: &str, text: &str| {
        engine::answer(
            &h.deps(&client, &emit),
            &AssistantDraftAnswerInput {
                conversation_id: reply.conversation_id.clone(),
                draft_id: draft_id.clone().unwrap_or_default(),
                key: key.to_owned(),
                text: Some(text.to_owned()),
                choice: None,
            },
        )
    };
    // Another box does not take the note away.
    let other = type_into("credit_limit", "300").map_err(|e| format!("{e:?}"));
    let other = other.unwrap_or_else(|e| panic!("credit_limit: {e}"));
    assert_eq!(
        left_out_note(&other).as_deref(),
        Some("5000 lene hain"),
        "{other:#?}"
    );
    // The number in a box does.
    let typed = type_into("opening_amount", "5000").map_err(|e| format!("{e:?}"));
    let typed = typed.unwrap_or_else(|e| panic!("opening_amount: {e}"));
    assert_eq!(box_text(&typed, "opening_amount"), "5000", "{typed:#?}");
    assert_eq!(left_out_note(&typed), None, "{typed:#?}");
}

/// A clear message never shows the note: the number is in its box after one call, or after the
/// second reply when the first one lost it.
#[test]
fn a_clear_message_never_shows_the_note() {
    let garden = |words: &[(&str, &str)]| {
        let mut all = vec![("rent", "q.n1")];
        all.extend_from_slice(words);
        plain_row("pump wala", "q.n1", "bagh", "new", &all)
    };
    let account = |words: &[(&str, &str)]| {
        let mut row = plain_row("nadeem", "", "account", "", words);
        row["role"] = json!("buyer");
        row
    };
    let cases = [
        (
            "naya bagh pump wala banao thekka 250000, abhi 5000 diye",
            vec![garden(&[("installment", "q.n2")])],
            1,
        ),
        (
            "naya bagh pump wala banao thekka 250000, abhi 5000 diye",
            vec![garden(&[]), garden(&[("installment", "q.n2")])],
            2,
        ),
        (
            "naya gahak nadeem banao, limit 50000, pehle ka baqaya 12000",
            vec![account(&[
                ("credit_limit", "q.n1"),
                ("opening_amount", "q.n2"),
            ])],
            1,
        ),
        (
            "akram se 5000 aaye",
            vec![plain_row("akram", "q.n1", "", "", &[])],
            1,
        ),
    ];
    let mut bad: Vec<String> = Vec::new();
    for (text, rows, calls) in cases {
        let (reply, requests) = books().ask(text, None, replies_of(&rows, 6));
        let note = left_out_note(&reply);
        if requests.len() != calls || note.is_some() || reply.draft.is_none() {
            bad.push(format!(
                "{text}: {} request(s), note {note:?}, card {}",
                requests.len(),
                reply.draft.is_some()
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// An expense with two numbers is read by the app, with no model call, and its amount box is left
/// empty and asked: no number is lost in silence, so the card needs no note.
#[test]
fn an_expense_with_two_numbers_asks_its_amount_and_needs_no_note() {
    let reply = alone("dukan ka kharcha 1200 bijli ka aur 700 mazdoori ka");
    assert!(reply.draft.is_some() || reply.list.is_some(), "{reply:#?}");
    assert_eq!(left_out_note(&reply), None, "{reply:#?}");
    for card in reply.draft.iter() {
        assert!(
            card.missing.iter().any(|key| key == "amount"),
            "the amount is asked: {card:#?}"
        );
    }
}

// A row of a list has no test of its own here, on purpose. In a list (several vouchers of one
// message) the app first makes the rows agree with the lines of the message (`list::agree`): a
// wrong or doubled amount is blanked and asked, and a line no row holds is given back as `unread`.
// Eight wordings (a doubled place, a swapped place, a literal amount, a third line with a total, a
// line with two numbers) all ended there, so the check that makes the note (`settle_lost` in the
// list path) never ran. The code is the same as for one card and puts the note on the first row.

// ---- the money review of patches 1 to 3 (R1 to R4) -----------------------------------------------

/// R1: a card with a weight is worked from the weight, so quantity times rate is no total there:
/// the 2000 of "kul 2000" is told, then it comes as a note, never excused. R2: a number that ties
/// to quantity times rate by chance, beside no total word, is no total either.
#[test]
fn a_total_is_excused_only_with_a_total_word_and_no_weight() {
    let with_weight = plain_row(
        "",
        "q.n4",
        "phal",
        "",
        &[("qty", "q.n1"), ("weight", "q.n2"), ("rate", "q.n3")],
    );
    let by_chance =
        |amount: &str| plain_row("", amount, "phal", "", &[("qty", "q.n1"), ("rate", "q.n2")]);
    // The text, the row, the number that must not be lost, the part of the message that holds it.
    let cases = [
        (
            "ghar ke liye 5 peti kinu 120 kilo 400 rate, kul 2000",
            with_weight,
            "2000",
            "kul 2000",
        ),
        (
            "ghar ke liye 5 peti saib 400 rate, 2000 mazdoori",
            by_chance("q.n3"),
            "2000",
            "2000 mazdoori",
        ),
        (
            "ghar ke liye 1 peti saib 900 rate, 900 kiraya",
            by_chance("q.n3"),
            "900",
            "900 kiraya",
        ),
    ];
    let mut bad: Vec<String> = Vec::new();
    for (text, row, digits, line) in cases {
        let (reply, requests) = books().ask(text, None, replies_of(&[row], 6));
        let note = left_out_note(&reply);
        let held = fields_of(&reply)
            .iter()
            .filter(|f| {
                f.text
                    .split(|c: char| !c.is_ascii_digit())
                    .any(|run| run == digits)
            })
            .count();
        let said = text
            .split(|c: char| !c.is_ascii_digit())
            .filter(|run| *run == digits)
            .count();
        // Silent is: one call, and fewer boxes than numbers said, with no note.
        if requests.len() < 2 || (held < said && note.as_deref() != Some(line)) {
            bad.push(format!(
                "{text}: {} request(s), {held} of {said} in a box, note {note:?}",
                requests.len()
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// R3: a number of the code box, or a limit on a saved account, is no opening balance. The rule of
/// "limit and opening balance in one message" is for a new account with an opening word.
#[test]
fn a_code_or_a_saved_account_never_gets_an_opening_balance_from_a_limit() {
    let mut said = plain_row(
        "bilal",
        "q.n1",
        "account",
        "",
        &[("code", "q.n1"), ("credit_limit", "q.n2")],
    );
    said["role"] = json!("buyer");
    let text = "naya gahak bilal banao, code 1200, limit 50000";
    let (reply, _) = books().ask(text, None, replies_of(&[said], 6));
    assert_eq!(box_text(&reply, "opening_amount"), "", "{text}: {reply:#?}");

    let mut edit = plain_row(
        "akram",
        "q.n2",
        "account",
        "edit",
        &[("credit_limit", "q.n1")],
    );
    edit["entry"] = json!("akram");
    let text = "akram ki limit 50000 kar do, pehle 30000 thi";
    let (reply, _) = books().ask(text, None, replies_of(&[edit], 6));
    assert_ne!(
        box_text(&reply, "opening_amount"),
        "30000",
        "{text}: {reply:#?}"
    );
}

/// R4 and W1: the model swaps the two places. The limit is the number beside his word "limit", the
/// opening balance is never that number, and the number left over is told and then noted, never
/// saved as the limit.
#[test]
fn a_swapped_limit_and_opening_never_put_the_limit_in_the_opening_balance() {
    let mut said = plain_row("bilal", "q.n1", "account", "", &[("credit_limit", "q.n2")]);
    said["role"] = json!("buyer");
    let text = "naya gahak bilal banao, limit 50000, pehle ka baqaya 12000";
    let (reply, requests) = books().ask(text, None, replies_of(&[said], 6));
    assert_ne!(
        box_text(&reply, "opening_amount"),
        "50000",
        "{text}: {reply:#?}"
    );
    assert_eq!(
        box_text(&reply, "credit_limit"),
        "50000",
        "{text}: {reply:#?}"
    );
    assert_eq!(requests.len(), 2, "{text}: {reply:#?}");
    assert_eq!(
        left_out_note(&reply).as_deref(),
        Some("pehle ka baqaya 12000"),
        "{text}: {reply:#?}"
    );
}

/// W2: the amount of a new account goes to the opening balance only when it stands beside his word
/// of an opening. A code before the limit is no opening: the two numbers he left out are noted.
#[test]
fn a_number_beside_no_opening_word_is_never_an_opening_balance() {
    let mut said = plain_row("bilal", "q.n1", "account", "", &[("credit_limit", "q.n2")]);
    said["role"] = json!("buyer");
    let text = "naya gahak bilal banao, code 1200, limit 50000, pehle ka baqaya 12000";
    let (reply, _) = books().ask(text, None, replies_of(&[said], 6));
    assert_ne!(
        box_text(&reply, "opening_amount"),
        "1200",
        "{text}: {reply:#?}"
    );
    assert_eq!(
        box_text(&reply, "credit_limit"),
        "50000",
        "{text}: {reply:#?}"
    );
}

/// S1: "30 hazar" is 30,000. A box that holds a 30 (a default share), or the 12 of a date, is not
/// that amount: the 30,000 is told and then noted, never counted as in a box.
#[test]
fn a_scaled_amount_is_never_paid_by_a_share_or_a_date() {
    let garden = plain_row("pump wala", "q.n1", "bagh", "new", &[("rent", "q.n1")]);
    let account = plain_row("nadeem", "", "account", "", &[("code", "q.n1")]);
    let fruit = plain_row(
        "",
        "",
        "phal",
        "",
        &[("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")],
    );
    let cases = [
        (
            "naya bagh pump wala banao thekka 250000, abhi 30 hazar diye",
            garden,
            "30 hazar",
        ),
        (
            "ghar ke liye 5 peti saib 900 rate, 5 hazar mazdoori",
            fruit,
            "5 hazar mazdoori",
        ),
        (
            "naya khareedar nadeem, 12 hazar lene hain",
            account,
            "12 hazar lene hain",
        ),
    ];
    let mut bad: Vec<String> = Vec::new();
    for (text, row, line) in cases {
        let (reply, requests) = books().ask(text, None, replies_of(&[row], 6));
        let note = left_out_note(&reply);
        if requests.len() != 2 || !note.as_deref().is_some_and(|n| n.contains(line)) {
            bad.push(format!(
                "{text}: {} request(s), note {note:?}",
                requests.len()
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// S4: a number the model parks in a free-text box (the note of a garden) is not in a money box.
#[test]
fn a_number_in_a_note_box_is_never_counted_as_in_a_box() {
    let garden = plain_row(
        "pump wala",
        "q.n1",
        "bagh",
        "new",
        &[("rent", "q.n1"), ("note", "abhi 5000 diye")],
    );
    let text = "naya bagh pump wala banao thekka 250000, abhi 5000 diye";
    let (reply, requests) = books().ask(text, None, replies_of(&[garden], 6));
    let in_a_money_box = holds(&reply, "5000") && box_text(&reply, "paid_now") == "5000";
    assert!(
        in_a_money_box || left_out_note(&reply).is_some_and(|line| line.contains("abhi 5000 diye")),
        "{text}: {reply:#?}"
    );
    assert!(requests.len() >= 2, "{text}: the model was not told");
}

/// S2: two numbers of one value are two notes: one box typed clears one of them.
#[test]
fn two_lost_numbers_of_one_value_need_two_boxes_to_clear_the_note() {
    use mandi_assistant::client::RecordedClient;
    use mandi_assistant::draft::{AssistantDraftAnswerInput, engine};
    use mandi_assistant::step::AssistantStep;

    let h = books();
    let garden = plain_row("pump wala", "q.n1", "bagh", "new", &[("rent", "q.n1")]);
    let text = "naya bagh pump wala banao thekka 250000 abhi 5000 diye 5000 mazdoori";
    let (reply, requests) = h.ask(text, None, replies_of(&[garden], 6));
    assert_eq!(requests.len(), 2, "{reply:#?}");
    let note = left_out_note(&reply);
    assert!(note.is_some(), "{text}: {reply:#?}");
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let typed = engine::answer(
        &h.deps(&client, &emit),
        &AssistantDraftAnswerInput {
            conversation_id: reply.conversation_id.clone(),
            draft_id: reply
                .draft
                .as_ref()
                .map(|card| card.draft_id.clone())
                .unwrap_or_default(),
            key: "paid_now".to_owned(),
            text: Some("5000".to_owned()),
            choice: None,
        },
    );
    let typed = typed.unwrap_or_else(|e| panic!("paid_now: {e:?}"));
    // One of the two 5000 is in a box now; the other is still on the note.
    assert!(left_out_note(&typed).is_some(), "{typed:#?}");
}

/// The numbers of a date he said (its day, month and year) are no amounts: a clear message with a
/// date costs no second call. They are set aside by their place, never by their value: a "2026" or
/// a "10 hazar" of his own, beside a date or not, is still an amount that must stand in a box
/// (money review, S1).
#[test]
fn the_numbers_of_a_date_he_said_are_set_aside_by_place_only() {
    let row = |amount: &str| plain_row("akram", amount, "", "", &[]);
    // (message, the place of the model's amount, the amount, the calls, the date box, the note)
    for (text, at, amount, calls, date, note) in [
        // A clear message with a date: one call, no note.
        (
            "10 oct 2026 ko akram se 5000 aaye",
            "q.n3",
            "5000",
            1,
            "2026-10-10",
            None,
        ),
        (
            "05-10-2026 ko akram se 5000 aaye",
            "q.n4",
            "5000",
            1,
            "2026-10-05",
            None,
        ),
        (
            "5 oct 2025 ko akram se 5000 aaye",
            "q.n3",
            "5000",
            1,
            "2025-10-05",
            None,
        ),
        (
            "akram se 5000 aaye 5 october 2026 ko",
            "q.n1",
            "5000",
            1,
            "2026-10-05",
            None,
        ),
        // Other ways to write a date: the numbers the reader reads are the date's.
        (
            "2026-10-10 ko akram se 5000 aaye",
            "q.n4",
            "5000",
            1,
            "",
            None,
        ),
        (
            "10.10.2026 ko akram se 5000 aaye",
            "q.n2",
            "5000",
            1,
            "",
            None,
        ),
        // A day the calendar has not is no amount either; the box is left for him.
        (
            "31 november 2026 ko akram se 5000 aaye",
            "q.n3",
            "5000",
            1,
            "",
            None,
        ),
        // An amount of his own that has the digits of the year is in its box.
        (
            "05-10-2026 ko akram se 2026 aaye",
            "q.n4",
            "2026",
            1,
            "2026-10-05",
            None,
        ),
        // An amount of his own that the model lost is told, whatever the date holds.
        (
            "05-10-2026 ko akram se 5000 aaye 2026 mazdoori",
            "q.n4",
            "5000",
            2,
            "2026-10-05",
            Some("2026"),
        ),
        (
            "10-10-2026 ko akram se 5000 aaye 10 hazar bhi",
            "q.n4",
            "5000",
            2,
            "2026-10-10",
            Some("10 hazar"),
        ),
        // A date with no year: the 2026 is his own number, not the date's.
        (
            "5 October ko akram se 5000 aaye 2026 mazdoori",
            "q.n2",
            "5000",
            2,
            "2026-10-05",
            Some("2026"),
        ),
        // No date said: the default date of today pays for nothing.
        (
            "akram se 5000 aaye 2026 mazdoori",
            "q.n1",
            "5000",
            2,
            "",
            Some("2026"),
        ),
    ] {
        let h = books();
        open_books(&h);
        let (reply, requests) = h.ask(text, None, replies_of(&[row(at)], 6));
        assert_eq!(requests.len(), calls, "{text}: {reply:#?}");
        assert_eq!(box_text(&reply, "amount"), amount, "{text}: {reply:#?}");
        if !date.is_empty() {
            assert_eq!(box_text(&reply, "date"), date, "{text}");
        }
        match note {
            None => assert_eq!(left_out_note(&reply), None, "{text}"),
            Some(part) => assert!(
                left_out_note(&reply).is_some_and(|line| line.contains(part)),
                "{text}: {reply:#?}"
            ),
        }
    }
}

/// A general entry has ten lines, and an empty amount of a line he never began asks nothing: a
/// number of his that no line holds is told, and shown on a note after the second call. A third
/// line that was begun and has no amount asks its amount, and that needs no note.
#[test]
fn a_general_entry_never_loses_a_third_amount() {
    let two_lines = &[
        ("l1_account", "akram"),
        ("l1_side", "dr"),
        ("l1_amount", "q.n1"),
        ("l2_account", "arshad"),
        ("l2_side", "cr"),
        ("l2_amount", "q.n2"),
    ];
    let ask = |text: &str, words: &[(&str, &str)]| {
        let row = plain_row("", "", "jornal", "", words);
        Harness::day().ask(text, None, replies_of(&[row], 6))
    };
    // Clear: two lines, two amounts. One call, no note.
    let (reply, requests) = ask("general entry: akram dr 1000, arshad cr 1000", two_lines);
    assert_eq!(requests.len(), 1, "{reply:#?}");
    assert_eq!(left_out_note(&reply), None);
    // A third amount no line holds: told once, then on the note.
    let text = "general entry: akram dr 1000, arshad cr 1000, aur 5000 bhi";
    let (reply, requests) = ask(text, two_lines);
    assert_eq!(requests.len(), 2, "{reply:#?}");
    assert!(
        left_out_note(&reply).is_some_and(|line| line.contains("5000")),
        "{reply:#?}"
    );
    // A third line begun with no amount asks it: the card says so, there is nothing to note.
    let begun = &[
        ("l1_account", "akram"),
        ("l1_side", "dr"),
        ("l1_amount", "q.n1"),
        ("l2_account", "arshad"),
        ("l2_side", "cr"),
        ("l2_amount", "q.n2"),
        ("l3_account", "rahim"),
        ("l3_side", "cr"),
    ];
    let text = "general entry: akram dr 1000, arshad cr 1000, rahim cr 5000";
    let (reply, requests) = ask(text, begun);
    assert_eq!(requests.len(), 1, "{reply:#?}");
    assert_eq!(left_out_note(&reply), None);
    assert!(
        reply
            .draft
            .as_ref()
            .is_some_and(|card| card.missing.iter().any(|key| key == "l3_amount")),
        "{reply:#?}"
    );
}

/// A number under 100 that stands beside a word of weight or of packs is checked like any other
/// amount, when a card has the box for it: "50 kilo" beside a weight box, "5 peti" beside a qty box.
/// A day, a count of people and "2 qistein" are never checked. A clear message costs no second call.
#[test]
fn a_small_number_with_a_word_of_weight_or_packs_is_never_lost() {
    let words = [
        ("item", "saib"),
        ("qty", "q.n1"),
        ("rate", "q.n2"),
        ("weight", "q.n3"),
    ];
    let fruit = |words: &[(&str, &str)]| plain_row("", "", "fruit", "", words);
    // Clear: the weight is in its box, one call, no note.
    for (text, weight) in [
        ("ghar ke liye 5 peti saib 900 rate, wazan 50 kilo", "50"),
        ("ghar ke liye 5 peti saib 900 rate, wazan 50kg", "50"),
        ("ghar ke liye 5 peti saib 900 rate, wazan 20 man", "20"),
        ("ghar ke liye 5 peti saib 900 rate, wazan 50 کلو", "50"),
    ] {
        let (reply, requests) = books().ask(text, None, replies_of(&[fruit(&words)], 6));
        assert_eq!(requests.len(), 1, "{text}: {reply:#?}");
        assert_eq!(box_text(&reply, "weight"), weight, "{text}");
        assert_eq!(left_out_note(&reply), None, "{text}");
    }
    // The model lost the weight: told once, then the card shows it on a note.
    let no_weight = [("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")];
    let text = "ghar ke liye 5 peti saib 900 rate, wazan 50 kilo";
    let (reply, requests) = books().ask(text, None, replies_of(&[fruit(&no_weight)], 6));
    assert_eq!(requests.len(), 2, "{text}: {reply:#?}");
    assert!(
        left_out_note(&reply).is_some_and(|line| line.contains("50 kilo")),
        "{text}: {reply:#?}"
    );
    // A number with no word of weight is no weight: a day, people and "2 qistein" cost nothing.
    for text in [
        "ghar ke liye 5 peti saib 900 rate, 15 tarikh ko",
        "ghar ke liye 5 peti saib 900 rate, 5 admi aaye",
        "ghar ke liye 5 peti saib 900 rate, 10 din baad",
        "ghar ke liye 5 peti saib 900 rate, 2 qistein",
    ] {
        let (reply, requests) = books().ask(text, None, replies_of(&[fruit(&no_weight)], 6));
        assert_eq!(requests.len(), 1, "{text}: {reply:#?}");
        assert_eq!(left_out_note(&reply), None, "{text}");
    }
    // A weight that names a pack ("10 kilo wali peti") is the pack's name, not a weight he gave:
    // nothing is asked, and the weight box is never filled from it.
    let pack = [("item", "aam"), ("qty", "q.n1"), ("rate", "q.n3")];
    for text in [
        "ghar ke liye 2 peti aam 10 kilo wali, 1500 rate",
        "ghar ke liye 2 peti aam 10 kilo ki peti, 1500 rate",
    ] {
        let (reply, requests) = books().ask(text, None, replies_of(&[fruit(&pack)], 6));
        assert_eq!(requests.len(), 1, "{text}: {reply:#?}");
        assert_eq!(box_text(&reply, "weight"), "", "{text}");
        assert_eq!(left_out_note(&reply), None, "{text}");
    }
    // No card with a weight box: "50 kilo" beside a receipt is no amount of the card.
    let receipt = plain_row("akram", "q.n2", "", "", &[]);
    let text = "50 kilo aam wale akram se 5000 aaye";
    let (reply, requests) = books().ask(text, None, replies_of(&[receipt], 6));
    assert_eq!(requests.len(), 1, "{text}: {reply:#?}");
    assert_eq!(left_out_note(&reply), None, "{text}");
}

/// A line the app gives back to the owner holds its numbers for him to see: its "10 hazar" is not a
/// lost number, and no note is asked of him (the list path, money review).
#[test]
fn a_number_in_a_line_given_back_is_not_lost() {
    let h = books();
    open_books(&h);
    let text = "10-10-2026 ko akram se 5000 aaye aur 10 hazar mazdoori";
    let row = plain_row("akram", "q.n4", "", "", &[]);
    let (reply, requests) = h.ask(text, None, replies_of(&[row], 6));
    assert_eq!(requests.len(), 1, "{reply:#?}");
    assert_eq!(left_out_note_of_list(&reply), None, "{reply:#?}");
    let unread = reply.list.as_ref().map(|list| list.unread.clone());
    assert_eq!(
        unread,
        Some(vec!["10 hazar mazdoori".to_owned()]),
        "{reply:#?}"
    );
}

/// The note of the first row of a list.
fn left_out_note_of_list(reply: &AskReply) -> Option<String> {
    reply
        .list
        .iter()
        .flat_map(|list| list.rows.iter())
        .flat_map(|row| row.card.warnings.iter().flatten())
        .find(|warning| warning.code == ErrorCode::ErrAssistantNumberLeftOut)
        .map(|warning| format!("{warning:?}"))
}

/// A year-like amount (2000 to 2100) beside a month word with no day is an amount of his, never the
/// year of a date: the app reads no date there, so nothing sets it aside (money review, 1).
#[test]
fn a_year_like_amount_beside_a_month_word_is_never_set_aside() {
    for text in [
        "akram se 5000 aaye nov 2050 bijli bill",
        "akram se 5000 aaye 2000 dec ka kiraya",
    ] {
        let h = books();
        open_books(&h);
        let row = plain_row("akram", "q.n1", "", "", &[]);
        let (reply, requests) = h.ask(text, None, replies_of(&[row], 6));
        assert_eq!(requests.len(), 2, "{text}: {reply:#?}");
        assert!(
            left_out_note(&reply).is_some_and(|line| line.contains("20")),
            "{text}: {reply:#?}"
        );
    }
}

/// A box that asks takes ONE number of his message, never two: when more numbers are in no box than
/// boxes ask, the check still runs and the extra ones end on the note (money review, open item).
/// Before this, any asking box switched the whole check off.
#[test]
fn an_asking_box_never_hides_a_second_lost_amount() {
    // A general entry: line 3 is begun and asks its amount, and a fourth amount is in no line.
    let begun = &[
        ("l1_account", "akram"),
        ("l1_side", "dr"),
        ("l1_amount", "q.n1"),
        ("l2_account", "arshad"),
        ("l2_side", "cr"),
        ("l2_amount", "q.n2"),
        ("l3_account", "rahim"),
        ("l3_side", "cr"),
    ];
    let row = plain_row("", "", "jornal", "", begun);
    let text = "general entry: akram dr 1000, arshad cr 1000, rahim cr 5000 aur 7000 bhi";
    let (reply, requests) = Harness::day().ask(text, None, replies_of(&[row], 6));
    assert_eq!(requests.len(), 2, "{reply:#?}");
    assert!(
        left_out_note(&reply).is_some_and(|line| line.contains("7000")),
        "{reply:#?}"
    );
    // One lost number and one asking box is still only the question.
    let row = plain_row("", "", "jornal", "", begun);
    let text = "general entry: akram dr 1000, arshad cr 1000, rahim cr 5000";
    let (reply, requests) = Harness::day().ask(text, None, replies_of(&[row], 6));
    assert_eq!(requests.len(), 1, "{reply:#?}");
    assert_eq!(left_out_note(&reply), None);
    // A fruit card whose qty box is empty asks it: two more numbers of his are in no box.
    let words = [("item", "saib"), ("rate", "q.n1")];
    let row = plain_row("", "", "fruit", "", &words);
    let text = "ghar ke liye saib 900 rate aur 5000 aur 7000 bhi";
    let (reply, requests) = books().ask(text, None, replies_of(&[row], 6));
    assert_eq!(requests.len(), 2, "{text}: {reply:#?}");
    assert!(
        left_out_note(&reply).is_some_and(|line| line.contains("5000") && line.contains("7000")),
        "{text}: {reply:#?}"
    );
    // With one more number than asks, the one is the question: he types it in the box.
    let row = plain_row("", "", "fruit", "", &words);
    let text = "ghar ke liye saib 900 rate aur 5000 bhi";
    let (reply, requests) = books().ask(text, None, replies_of(&[row], 6));
    assert_eq!(requests.len(), 1, "{text}: {reply:#?}");
    assert_eq!(left_out_note(&reply), None, "{text}");
}

/// He answers one box of the card with typed text. The app reads it: no model call.
fn answer_box(h: &Harness, reply: &AskReply, key: &str, text: &str) -> AskReply {
    let card = reply.draft.as_ref().expect("the reply holds a card");
    answer_draft(h, &reply.conversation_id, &card.draft_id, key, text)
}

/// The same for any draft of the conversation, a row of a list for example.
fn answer_draft(h: &Harness, conversation: &str, draft: &str, key: &str, text: &str) -> AskReply {
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let answered = engine::answer(
        &h.deps(&client, &emit),
        &AssistantDraftAnswerInput {
            conversation_id: conversation.to_owned(),
            draft_id: draft.to_owned(),
            key: key.to_owned(),
            text: Some(text.to_owned()),
            choice: None,
        },
    )
    .expect("the answer is read");
    assert!(client.requests().is_empty(), "an answer is no model call");
    answered
}

/// One reply of the model that carries several entries, repeated for every call it may get.
fn entries_reply(rows: &[Value], calls: usize) -> Vec<Value> {
    vec![tool_call("prepare_entry", &json!({ "entries": rows })); calls]
}

/// The draft id of a row of the list on screen.
fn row_draft(reply: &AskReply, row: usize) -> String {
    reply
        .list
        .as_ref()
        .and_then(|list| list.rows.get(row))
        .map(|row| row.card.draft_id.clone())
        .expect("the row is on the list")
}

/// The note on one row of a list.
fn row_note(reply: &AskReply, row: usize) -> Option<String> {
    reply
        .list
        .as_ref()
        .and_then(|list| list.rows.get(row))
        .and_then(|row| {
            row.card
                .warnings
                .iter()
                .flatten()
                .find(|w| w.code == ErrorCode::ErrAssistantNumberLeftOut)
                .map(|w| format!("{w:?}"))
        })
}

/// The final check (G1): a box that asks excuses a number of his only while he has not answered it.
/// "rahim cr, aur 7000 bhi" leaves the amount of line 3 asking and the 7000 in no box. If he types
/// 5000 there, the 7000 is lost and goes on the note, with no model call; if he types 7000, nothing
/// is lost. The asked box is never filled from his message.
#[test]
fn a_number_excused_by_an_asking_box_is_checked_again_when_he_answers() {
    let begun = &[
        ("l1_account", "akram"),
        ("l1_side", "dr"),
        ("l1_amount", "q.n1"),
        ("l2_account", "arshad"),
        ("l2_side", "cr"),
        ("l2_amount", "q.n2"),
        ("l3_account", "rahim"),
        ("l3_side", "cr"),
    ];
    let text = "general entry: akram dr 1000, arshad cr 1000, rahim cr aur 7000 bhi";
    for (typed, noted) in [("5000", true), ("7000", false)] {
        let h = Harness::day();
        let row = plain_row("", "", "jornal", "", begun);
        let (reply, requests) = h.ask(text, None, replies_of(&[row], 6));
        // The card asks the amount of line 3 and shows no note yet.
        assert_eq!(requests.len(), 1, "{reply:#?}");
        assert_eq!(box_text(&reply, "l3_amount"), "", "never filled by the app");
        assert_eq!(left_out_note(&reply), None, "{reply:#?}");
        let answered = answer_box(&h, &reply, "l3_amount", typed);
        assert_eq!(box_text(&answered, "l3_amount"), typed);
        let note = left_out_note(&answered);
        if noted {
            assert!(
                note.is_some_and(|line| line.contains("7000")),
                "{typed}: {answered:#?}"
            );
        } else {
            assert_eq!(note, None, "{typed}: {answered:#?}");
        }
    }
}

/// The same on a fruit card: the qty box asks, and a number of his (5000) that no box holds stays
/// a note after he answers the qty with a small count.
#[test]
fn a_number_excused_by_an_empty_qty_is_noted_after_the_answer() {
    let words = [("item", "saib"), ("rate", "q.n1")];
    let text = "ghar ke liye saib 900 rate aur 5000 bhi";
    let h = books();
    let row = plain_row("", "", "fruit", "", &words);
    let (reply, requests) = h.ask(text, None, replies_of(&[row], 6));
    assert_eq!(requests.len(), 1, "{reply:#?}");
    assert_eq!(left_out_note(&reply), None, "{reply:#?}");
    let answered = answer_box(&h, &reply, "qty", "5");
    assert!(
        left_out_note(&answered).is_some_and(|line| line.contains("5000")),
        "{answered:#?}"
    );
}

/// A line given back to him holds only the numbers inside it, found by where it stands: "2000
/// mazdoori" given back is one 2000, never every 2000 he said. The 2000 of the other line is
/// still looked for (money review, R3).
#[test]
fn a_line_given_back_holds_its_own_number_and_no_other_with_the_same_digits() {
    let h = books();
    open_books(&h);
    let text = "akram se 5000 aaye 2000 kiraya kaat ke, arshad ko 3000 diye, 2000 mazdoori";
    let mut payment = plain_row("arshad", "q.n3", "adaigi", "", &[]);
    payment["direction"] = json!("gave");
    let receipt = plain_row("akram", "q.n1", "", "", &[]);
    let (reply, requests) = h.ask(text, None, entries_reply(&[receipt, payment], 6));
    assert_eq!(requests.len(), 2, "{reply:#?}");
    assert!(
        left_out_note_of_list(&reply).is_some_and(|note| note.contains("kiraya")),
        "{reply:#?}"
    );
}

/// His words with double spaces are no reason to match a given back line by its number alone: it is
/// found where it stands (money recheck, risk 4).
#[test]
fn a_line_given_back_is_found_in_words_with_double_spaces() {
    let h = books();
    open_books(&h);
    let spaced = "akram se 5000 aaye 2000 kiraya kaat ke,  arshad ko 3000 diye,   2000  mazdoori";
    let mut payment = plain_row("arshad", "q.n3", "adaigi", "", &[]);
    payment["direction"] = json!("gave");
    let receipt = plain_row("akram", "q.n1", "", "", &[]);
    let (reply, requests) = h.ask(spaced, None, entries_reply(&[receipt, payment], 6));
    assert_eq!(requests.len(), 2, "{reply:#?}");
    assert!(
        left_out_note_of_list(&reply).is_some_and(|note| note.contains("kiraya")),
        "{reply:#?}"
    );
}

/// The list path: a row that asks its amount takes ONE number of his message. The number it may be
/// stands on that row, asleep while the row asks. He types it there: no note. He types another
/// number: the row shows the note, with no model call, and the first row never carries it.
#[test]
fn a_number_excused_by_an_asking_row_clears_on_that_row() {
    let text = "akram se 5000 aaye, arshad ko 3000 diye";
    for (typed, noted) in [("3000", false), ("3500", true)] {
        let h = books();
        open_books(&h);
        let mut payment = plain_row("arshad", "", "adaigi", "", &[]);
        payment["direction"] = json!("gave");
        let receipt = plain_row("akram", "q.n1", "", "", &[]);
        let (reply, requests) = h.ask(text, None, entries_reply(&[receipt, payment], 6));
        assert_eq!(requests.len(), 1, "{reply:#?}");
        assert_eq!(left_out_note_of_list(&reply), None, "{reply:#?}");
        let draft = row_draft(&reply, 1);
        let answered = answer_draft(&h, &reply.conversation_id, &draft, "amount", typed);
        assert_eq!(row_note(&answered, 0), None, "never on the first row");
        let note = row_note(&answered, 1);
        if noted {
            assert!(
                note.is_some_and(|n| n.contains("3000")),
                "{typed}: {answered:#?}"
            );
        } else {
            assert_eq!(note, None, "{typed}: {answered:#?}");
        }
    }
}
