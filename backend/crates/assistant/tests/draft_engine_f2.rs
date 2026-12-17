//! Flow F2 (plan 114 17.6): an amount that is negative, zero, has paisa or is above the Owner's
//! limit gives no card and the exact reason. One far above the party's largest entry asks once.
//!
//! The books are the worked day after Events 1 to 5, today 10-10-2026. The app's own reader is on
//! and no model reply is recorded: nothing here may call the model.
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
use mandi_assistant::draft::{AssistantDraftAnswerInput, DraftCard, engine};
use mandi_services::core::error::{ErrorCode, ErrorValue};
use mandi_services::core::origin::Origin;
use mandi_services::{ServiceError, assistant, origin, vouchers as voucher_saves};

fn ready() -> Harness {
    let h = Harness::day();
    h.runtime.set_local(true);
    h
}

fn say(h: &Harness, text: &str) -> AskReply {
    let client = RecordedClient::new(Vec::new());
    h.ask_with(text, None, &client)
}

/// For a message the app may hand to the model: a model that only says it cannot.
fn say_with_model(h: &Harness, text: &str) -> AskReply {
    let words = serde_json::json!({
        "kind": "outside", "text": "", "show": [], "next": [], "choose": null, "entry": null,
        "nearest": null
    });
    let reply = serde_json::json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "stop", "message": {"role": "assistant",
            "content": words.to_string()}}],
        "usage": {"prompt_tokens": 1, "completion_tokens": 1}
    });
    h.ask(text, None, vec![reply.clone(), reply]).0
}

/// The code of a stop: no card, and nothing sent to the model.
fn stopped(reply: &AskReply) -> ErrorCode {
    assert_eq!(reply.outcome, AskOutcome::ChangeRefused, "{reply:?}");
    assert!(reply.draft.is_none(), "{reply:?}");
    reply.edit_refusal.as_ref().expect("a reason").error.code
}

fn card(reply: &AskReply) -> &DraftCard {
    reply.draft.as_ref().expect("a card")
}

fn answer(h: &Harness, reply: &AskReply, choice: &str) -> AskReply {
    let client = RecordedClient::new(Vec::new());
    let emit = |_| {};
    engine::answer(
        &h.deps(&client, &emit),
        &AssistantDraftAnswerInput {
            conversation_id: reply.conversation_id.clone(),
            draft_id: card(reply).draft_id.clone(),
            key: "amount_check".to_owned(),
            text: None,
            choice: Some(choice.to_owned()),
        },
    )
    .unwrap()
}

#[test]
fn an_amount_the_books_never_take_stops_with_its_reason() {
    let h = ready();
    for (said, code) in [
        ("akram se -500 wasooli", ErrorCode::ErrNegativeNotAllowed),
        ("akram se 500.50 wasooli", ErrorCode::ErrDecimalsNotAllowed),
        ("akram se 0 wasooli", ErrorCode::ErrMustBeMoreThanZero),
        ("karim ko 0 ada kiye", ErrorCode::ErrMustBeMoreThanZero),
        ("karim ko 1,500.75 adaigi", ErrorCode::ErrDecimalsNotAllowed),
    ] {
        assert_eq!(stopped(&say(&h, said)), code, "{said}");
    }
}

#[test]
fn above_one_crore_is_no_card_until_the_owner_raises_the_limit() {
    let h = ready();
    let reply = say(&h, "akram se 2 crore wasooli");
    assert_eq!(stopped(&reply), ErrorCode::ErrAssistantAmountAboveLimit);
    let refusal = reply.edit_refusal.as_ref().unwrap();
    assert_eq!(
        refusal.error.values.get("limit_paisa"),
        Some(&ErrorValue::Number(1_000_000_000))
    );
    assert_eq!(
        refusal.error.values.get("amount_paisa"),
        Some(&ErrorValue::Number(2_000_000_000))
    );
    assert_eq!(
        refusal.error.values.get("reason"),
        Some(&ErrorValue::Text("named".to_owned()))
    );
    assert!(reply.entry_route.is_some());
    // 1 crore itself is taken; one rupee more is not.
    assert!(say(&h, "akram se 10000000 wasooli").draft.is_some());
    assert_eq!(
        stopped(&say(&h, "akram se 10000001 wasooli")),
        ErrorCode::ErrAssistantAmountAboveLimit
    );
    assistant::set_entry_limit(&h.world.env.ctx, &h.world.owner, "30000000").unwrap();
    assert!(say(&h, "akram se 2 crore wasooli").draft.is_some());
    let wrong = assistant::set_entry_limit(&h.world.env.ctx, &h.world.owner, "0");
    assert!(wrong.is_err());
}

#[test]
fn an_amount_ten_times_the_largest_entry_asks_once() {
    let h = ready();
    // Akram's largest entry is a وصولی of 9,00,000: ten times it, 90,00,000, or more asks.
    voucher_saves::save_receipt(
        &h.world.env.ctx,
        &h.world.owner,
        &worked::receipt(h.world.akram, "900,000"),
    )
    .unwrap();
    let at = 8_999_999_i64;
    let reply = say(&h, &format!("akram se {at} wasooli"));
    assert!(
        card(&reply).missing.is_empty(),
        "{:?}",
        card(&reply).missing
    );

    let reply = say(&h, &format!("akram se {} wasooli", at + 1));
    let asked = card(&reply);
    assert_eq!(asked.missing, ["amount_check"]);
    assert_eq!(
        asked.question.as_ref().unwrap().ask,
        "assistant-ask-amount-check"
    );

    // No: the amount is emptied and asked again.
    let no = answer(&h, &reply, "no");
    assert_eq!(card(&no).missing, ["amount"]);

    // Yes: the amount stays and the card is ready.
    let reply = say(&h, &format!("akram se {} wasooli", at + 2));
    let yes = answer(&h, &reply, "yes");
    assert!(card(&yes).missing.is_empty(), "{:?}", card(&yes).missing);
}

#[test]
fn a_bigger_amount_typed_into_an_open_card_is_not_saved() {
    let h = ready();
    let w = &h.world;
    let reply = say(&h, "akram se 50000 wasooli");
    let draft_id = card(&reply).draft_id.clone();
    let save = |amount: &str| {
        let _scope = origin::enter(
            &w.env.ctx,
            Some(Origin::Assistant {
                draft_id: draft_id.clone(),
                reason: None,
                sign: None,
                code: None,
            }),
        )
        .unwrap();
        voucher_saves::save_receipt(&w.env.ctx, &w.owner, &worked::receipt(w.akram, amount))
    };
    let Err(ServiceError::Db(error)) = save("20,000,000") else {
        panic!("2 crore through the assistant must not save");
    };
    assert_eq!(error.code(), ErrorCode::ErrAssistantAmountAboveLimit);
    // Nothing was written, so the same card still saves what is allowed.
    save("50,000").unwrap();
}

#[test]
fn a_range_a_date_or_a_weight_is_not_a_wrong_amount() {
    let h = ready();
    for said in [
        "akram se 10 -15 tareekh wala 5000 wasooli",
        "akram se 10.10 ko 5000 wasooli",
        "akram se rs.500 wasooli",
        "akram se 1.5 lakh wasooli",
    ] {
        let reply = say_with_model(&h, said);
        let code = reply.edit_refusal.map(|r| r.error.code);
        assert!(
            !matches!(
                code,
                Some(
                    ErrorCode::ErrNegativeNotAllowed
                        | ErrorCode::ErrDecimalsNotAllowed
                        | ErrorCode::ErrMustBeMoreThanZero
                )
            ),
            "{said}: {code:?}"
        );
    }
    for said in ["akram se 50.50 wasooli", "akram se 500.50"] {
        assert_eq!(
            stopped(&say(&h, said)),
            ErrorCode::ErrDecimalsNotAllowed,
            "{said}"
        );
    }
    // A form that is no amount never reaches the box as another number.
    let reply = say_with_model(&h, "akram se 500.505 wasooli");
    if let Some(card) = &reply.draft {
        assert!(
            card.fields
                .iter()
                .all(|f| f.key != "amount" || f.text.is_empty())
        );
    }
}

#[test]
fn a_day_after_today_or_closed_is_no_card() {
    let h = ready();
    assert_eq!(
        stopped(&say(&h, "akram se 5000 wasooli 20-10-2026 ko")),
        ErrorCode::ErrDateInFuture
    );
    assert_eq!(
        stopped(&say(&h, "akram se 5000 wasooli 05-10-2026 ko")),
        ErrorCode::ErrDateClosed
    );
}

/// PRD E109 (v1.78): an amount typed into a box over the limit is refused under that box, on a
/// card and on the row of a list alike. His text is not kept, the row stays in its place with the
/// box still asked, and the other rows are not touched.
#[test]
fn a_line_of_a_list_above_the_limit_is_refused_under_its_box() {
    let h = ready();
    let reply = say(&h, "akram se wasooli, arshad se 2000 wasooli");
    let list = reply.list.as_ref().expect("a list");
    assert_eq!(list.rows.len(), 2);
    let first = &list.rows[0].card;
    let amount_of = |card: &mandi_assistant::draft::DraftCard| {
        card.fields
            .iter()
            .find(|f| f.key == "amount")
            .map(|f| f.text.clone())
            .unwrap_or_default()
    };
    assert!(first.missing.contains(&"amount".to_owned()));
    let second_amount = amount_of(&list.rows[1].card);
    assert!(list.rows[1].card.missing.is_empty());
    let client = RecordedClient::new(Vec::new());
    let emit = |_| {};
    let answer = |text: &str| {
        engine::answer(
            &h.deps(&client, &emit),
            &AssistantDraftAnswerInput {
                conversation_id: reply.conversation_id.clone(),
                draft_id: first.draft_id.clone(),
                key: "amount".to_owned(),
                text: Some(text.to_owned()),
                choice: None,
            },
        )
    };
    // Over the limit now and after the limit moves to 5 crore.
    let refused = answer("6 crore").expect_err("refused under the box");
    let ServiceError::Rejected(rejections) = &refused else {
        panic!("not a refusal of the box: {refused:?}");
    };
    assert_eq!(rejections.len(), 1, "{rejections:?}");
    assert_eq!(rejections[0].code, ErrorCode::ErrAssistantAmountAboveLimit);
    assert_eq!(rejections[0].field.as_deref(), Some("text"));
    // The row stayed where it was: a good amount for the same box is taken, the list holds both
    // rows, and the second row is as it was.
    let answered = answer("3000").expect("answered");
    let list = answered.list.as_ref().expect("the list");
    assert_eq!(list.rows.len(), 2);
    assert_eq!(list.rows[0].card.draft_id, first.draft_id);
    assert_eq!(amount_of(&list.rows[0].card), "3000");
    assert_eq!(amount_of(&list.rows[1].card), second_amount);
    assert!(!list.rows[0].card.missing.contains(&"amount".to_owned()));
    assert!(list.rows[1].card.missing.is_empty());
}

/// PRD FR-7.99 v1.76: one electricity bill (3,000, Event 5) is enough to know what is far above.
#[test]
fn an_expense_head_with_one_bill_asks_for_ten_times_it() {
    let h = ready();
    for (said, asked) in [
        ("bijli ka dukan kharcha 29900", false),
        ("bijli ka dukan kharcha 30000", true),
        ("bijli ka dukan kharcha 5 lakh", true),
    ] {
        let reply = say(&h, said);
        let asks = card(&reply).missing.iter().any(|k| k == "amount_check");
        assert_eq!(asks, asked, "{said}: {reply:#?}");
    }
}
