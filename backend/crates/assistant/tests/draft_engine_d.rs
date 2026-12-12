//! Plan 113 T6, Phase D (PRD FR-7.95 to FR-7.100, E2E-76): edits through the panel. Every request
//! here is read by the app itself, so a recorded model with NO replies is enough; each test checks
//! that no request went to the model and that nothing was counted.
//!
//! The books are the worked day after Events 1 to 5: وصولی 1 is 10,000 from اکرم, who owes 2,880
//! بنام; cash is 58,484.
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
use mandi_assistant::draft::engine;
use mandi_assistant::draft::{
    AssistantDraftAnswerInput, DraftAction, DraftCard, DraftMode, FieldSource,
};
use mandi_assistant::results::{Node, Val, Words};
use mandi_assistant::step::AssistantStep;
use mandi_assistant::tools::{Env, State, Stop, call};
use mandi_reports::dashboard::BackupFacts;
use mandi_services::core::auth::Language;
use mandi_services::core::bikri::{BikriDraft, BikriSaveInput};
use mandi_services::core::capital::CapitalInput;
use mandi_services::core::error::{ErrorCode, ErrorValue};
use mandi_services::core::origin::Origin;
use mandi_services::core::partner_code::{PartnerCodeSetInput, PartnerCodeUnlockInput};
use mandi_services::core::rules::{ChargeMethod, ChargeSide, ChargeType, RuleInput};
use mandi_services::core::vouchers::{
    ReceiptInput, RemovedPaymentFields, VoucherCancelInput, VoucherEditInput, VoucherEntry,
    VoucherGetInput,
};
use mandi_services::domain::figures;
use mandi_services::{ServiceError, bikri, cash, origin, partner_code, rules, vouchers};
use serde_json::json;

fn ready() -> Harness {
    let h = Harness::day();
    h.runtime.set_local(true);
    h
}

fn say(h: &Harness, text: &str, conversation: Option<&str>) -> AskReply {
    let (reply, requests) = h.ask(text, conversation, Vec::new());
    assert!(requests.is_empty(), "the model was called for {text:?}");
    assert_eq!(reply.count_today, 0, "{text:?} must not count");
    reply
}

fn card_of(reply: &AskReply) -> &DraftCard {
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
    reply.draft.as_ref().expect("a card")
}

/// The text of a box and the saved text beside it.
fn pair<'a>(card: &'a DraftCard, key: &str) -> (&'a str, Option<&'a str>) {
    let field = card
        .fields
        .iter()
        .find(|f| f.key == key)
        .unwrap_or_else(|| panic!("no box {key} in {card:#?}"));
    (field.text.as_str(), field.old.as_deref())
}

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
    engine::answer(
        &deps,
        &AssistantDraftAnswerInput {
            conversation_id: reply.conversation_id.clone(),
            draft_id: card.draft_id.clone(),
            key: key.to_owned(),
            text: typed.map(str::to_owned),
            choice: choice.map(str::to_owned),
        },
    )
}

/// The balance of an account in paisa, debit positive.
fn balance(h: &Harness, account: i64) -> i64 {
    let conn = common::raw(&h.world.dir);
    conn.query_row(
        "SELECT COALESCE(SUM(l.dr_paisa), 0) - COALESCE(SUM(l.cr_paisa), 0)
         FROM journal_lines l JOIN journal_entries e ON e.id = l.entry_id
         WHERE e.status = 'posted' AND l.account_id = ?1",
        [account],
        |r| r.get(0),
    )
    .unwrap()
}

fn cash_rupees(h: &Harness) -> i64 {
    let conn = common::raw(&h.world.dir);
    world::r(cash::cash_in_hand(&conn).unwrap())
}

fn drafts(h: &Harness, draft_id: &str) -> (String, String, Option<String>, Option<i64>) {
    let conn = common::raw(&h.world.dir);
    conn.query_row(
        "SELECT mode, outcome, entity, entity_id FROM assistant_drafts WHERE draft_id = ?1",
        [draft_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )
    .unwrap()
}

fn first_receipt(h: &Harness) -> i64 {
    let conn = common::raw(&h.world.dir);
    conn.query_row(
        "SELECT id FROM vouchers WHERE type = 'receipt' AND number = 1",
        [],
        |r| r.get(0),
    )
    .unwrap()
}

fn receipt(account_id: i64, amount: &str) -> ReceiptInput {
    ReceiptInput {
        date: "10-10-2026".into(),
        account_id,
        amount: amount.into(),
        removed: RemovedPaymentFields::default(),
        collector_staff_id: None,
        narration: String::new(),
    }
}

fn warnings(card: &DraftCard) -> Vec<ErrorCode> {
    card.warnings
        .as_deref()
        .unwrap_or_default()
        .iter()
        .map(|w| w.code)
        .collect()
}

#[test]
fn a_clear_edit_opens_the_card_with_the_old_text_beside_the_new() {
    let h = ready();
    let id = first_receipt(&h);
    let reply = say(&h, "wasooli 1 ki raqam 9000", None);
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode, card.entity_id),
        (DraftAction::Receipt, DraftMode::Edit, Some(id))
    );
    assert_eq!(pair(card, "amount"), ("9000", Some("10000")));
    let party = format!("a{}", h.world.akram);
    assert_eq!(pair(card, "party"), (party.as_str(), Some(party.as_str())));
    assert_eq!(pair(card, "date"), ("2026-10-10", Some("2026-10-10")));
    let date = card.fields.iter().find(|f| f.key == "date").unwrap();
    assert_eq!(date.source, FieldSource::Saved);
    // Reason and sign are not boxes of the draft.
    assert!(
        card.fields
            .iter()
            .all(|f| f.key != "sign" && f.key != "kind")
    );
    assert!(card.missing.is_empty());
    // 9,000 is under what he owed before this وصولی (12,880): no warning.
    assert_eq!(warnings(card), []);
    let edit = card.edit.as_ref().expect("the entry");
    let entry = edit.entry.as_ref().unwrap();
    assert_eq!(
        (entry.number, entry.amount.as_deref(), entry.date.as_deref()),
        (Some(1), Some("10000"), Some("2026-10-10"))
    );
    let version = vouchers::get(&h.world.env.ctx, id).unwrap().version;
    assert_eq!(edit.version, version);
    assert_eq!(
        drafts(&h, &card.draft_id),
        (
            "edit".into(),
            "open".into(),
            Some("voucher".into()),
            Some(id)
        )
    );
    // Nothing is saved by a card.
    assert_eq!(balance(&h, h.world.akram), 288_000);
    assert_eq!(cash_rupees(&h), 58_484);
}

#[test]
fn the_words_of_the_day_and_of_the_old_amount_find_it_too() {
    let h = ready();
    let id = first_receipt(&h);
    for words in [
        "akram ki aaj wali wasooli 9000 kar do",
        "akram ki 10000 wali wasooli 9000 kar do",
        "10-10-2026 wali wasooli 9000",
    ] {
        let reply = say(&h, words, None);
        let card = card_of(&reply);
        assert_eq!(card.entity_id, Some(id), "{words}");
        assert_eq!(pair(card, "amount"), ("9000", Some("10000")), "{words}");
    }
}

#[test]
fn a_warning_of_an_edit_leaves_the_old_entry_out_of_the_balance() {
    let h = ready();
    let reply = say(&h, "wasooli 1 ki raqam 13000", None);
    let card = card_of(&reply);
    let above = card
        .warnings
        .as_deref()
        .unwrap_or_default()
        .iter()
        .find(|w| w.code == ErrorCode::ErrReceiptAboveDues)
        .unwrap_or_else(|| panic!("{card:#?}"));
    assert_eq!(above.values["dues_paisa"], ErrorValue::Number(1_288_000));
    assert_eq!(above.values["extra_paisa"], ErrorValue::Number(12_000));
    // The same amount again is neither a copy of itself nor above the dues.
    let reply = say(&h, "wasooli 1 ko theek karo", None);
    assert_eq!(warnings(card_of(&reply)), []);
}

#[test]
fn a_wrong_sign_changes_nothing_and_the_right_one_saves() {
    let h = ready();
    let w = &h.world;
    let reply = say(&h, "wasooli 1 ki raqam 9000", None);
    let card = card_of(&reply);
    let edit = card.edit.as_ref().unwrap();
    let proven = |sign: &str| {
        Some(Origin::Assistant {
            draft_id: card.draft_id.clone(),
            reason: Some("رقم غلط تھی".into()),
            sign: Some(sign.into()),
            code: None,
        })
    };
    let error = origin::enter(&w.env.ctx, proven("munshi")).unwrap_err();
    assert!(format!("{error:?}").contains("ErrSignWrong"), "{error:?}");
    let audited: i64 = common::raw(&w.dir)
        .query_row(
            "SELECT COUNT(*) FROM audit_log WHERE action = 'assistant_edit_sign_wrong'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(audited, 1);
    assert_eq!(balance(&h, w.akram), 288_000);
    assert_eq!(cash_rupees(&h), 58_484);

    // The panel: the screen's own read, the card's changed box on it, the screen's own edit.
    let id = card.entity_id.unwrap();
    let editable = vouchers::open_for_edit(&w.env.ctx, &VoucherGetInput { id }).unwrap();
    let VoucherEntry::Receipt(mut entry) = editable.entry else {
        panic!("not a receipt");
    };
    entry.amount = pair(card, "amount").0.to_owned();
    {
        let _scope = origin::enter(&w.env.ctx, proven("adnan")).unwrap();
        vouchers::edit(
            &w.env.ctx,
            &w.owner,
            &VoucherEditInput {
                id,
                version: edit.version,
                entry: VoucherEntry::Receipt(entry),
                reason: "رقم غلط تھی".into(),
                sign: "adnan".into(),
                confirm_cash_below_zero: false,
            },
        )
        .unwrap();
    }
    assert_eq!(balance(&h, w.akram), 388_000);
    assert_eq!(cash_rupees(&h), 57_484);
    assert_eq!(drafts(&h, &card.draft_id).1, "saved");
}

#[test]
fn dates_never_change() {
    let h = ready();
    let reply = say(&h, "wasooli 1 ki tarikh 9-10-2026 kar do", None);
    assert_eq!(reply.outcome, AskOutcome::ChangeRefused, "{reply:#?}");
    assert!(reply.draft.is_none());
    let refusal = reply.edit_refusal.as_ref().unwrap();
    assert_eq!(refusal.error.code, ErrorCode::ErrEditDateFixed);
    assert_eq!(refusal.entry.as_ref().unwrap().number, Some(1));

    // Nor from an open card.
    let reply = say(&h, "wasooli 1 ki raqam 9000", None);
    let error = answer(&h, &reply, "date", Some("2026-10-09"), None).unwrap_err();
    assert!(
        format!("{error:?}").contains("ErrEditDateFixed"),
        "{error:?}"
    );
    let reply = say(&h, "tarikh 9-10-2026 kar do", Some(&reply.conversation_id));
    assert_eq!(
        reply.edit_refusal.map(|r| r.error.code),
        Some(ErrorCode::ErrEditDateFixed)
    );
}

#[test]
fn two_matches_ask_which_one_and_none_says_so() {
    let h = ready();
    let w = &h.world;
    let second = vouchers::save_receipt(&w.env.ctx, &w.owner, &receipt(w.akram, "500")).unwrap();
    let reply = say(&h, "akram ki aaj wali wasooli 9000 kar do", None);
    let card = card_of(&reply);
    assert_eq!(card.mode, DraftMode::Edit);
    assert_eq!(card.entity_id, None);
    assert_eq!(card.missing, ["entry"]);
    let question = card.question.as_ref().unwrap();
    assert_eq!(question.key, "entry");
    let amounts: Vec<&str> = question
        .choices
        .iter()
        .map(|c| c.entry.as_ref().unwrap().amount.as_deref().unwrap())
        .collect();
    assert_eq!(amounts, ["500", "10000"]);
    let asking = card.draft_id.clone();
    let first = question.choices[1].value.clone();
    let chosen = answer(&h, &reply, "entry", None, Some(&first)).unwrap();
    let card = card_of(&chosen);
    assert_ne!(card.draft_id, asking);
    assert_eq!(pair(card, "amount"), ("9000", Some("10000")));
    assert_eq!(drafts(&h, &asking).1, "left");
    assert_ne!(card.entity_id, Some(second.voucher_id));

    // A name that is in no book is the model's to read; the app opens nothing for it.
    let (unknown, requests) = h.ask("zzqx wali wasooli 9000", None, Vec::new());
    assert_eq!(requests.len(), 1, "{unknown:#?}");
    assert!(unknown.draft.is_none());
    let reply = say(&h, "wasooli 99 ki raqam 9000", None);
    assert_eq!(reply.outcome, AskOutcome::NotFound, "{reply:#?}");
    assert!(reply.draft.is_none());
    assert_eq!(
        reply.edit_refusal.map(|r| r.error.code),
        Some(ErrorCode::ErrNotFound)
    );
}

#[test]
fn a_cancelled_entry_is_never_found() {
    let h = ready();
    let w = &h.world;
    let id = first_receipt(&h);
    vouchers::cancel(
        &w.env.ctx,
        &w.owner,
        &VoucherCancelInput {
            id,
            version: vouchers::get(&w.env.ctx, id).unwrap().version,
            reason: "غلط".into(),
            confirm_cash_below_zero: true,
        },
    )
    .unwrap();
    let reply = say(&h, "wasooli 1 ki raqam 9000", None);
    assert_eq!(reply.outcome, AskOutcome::NotFound, "{reply:#?}");
}

#[test]
fn the_expense_by_its_head() {
    // Event 5 paid بجلی 3,000.
    let h = ready();
    let head: i64 = common::raw(&h.world.dir)
        .query_row(
            "SELECT id FROM expense_heads WHERE name_en = 'Electricity'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let reply = say(&h, "bijli wala kharcha 3500", None);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::ShopExpense);
    assert_eq!(pair(card, "amount"), ("3500", Some("3000")));
    let key = format!("h{head}");
    assert_eq!(pair(card, "head"), (key.as_str(), Some(key.as_str())));
}

#[test]
fn a_rule_that_saved_lines_used_is_refused() {
    let h = ready();
    let w = &h.world;
    rules::save(
        &w.env.ctx,
        &w.owner,
        &RuleInput {
            id: None,
            version: None,
            side: ChargeSide::Seller,
            charge_type: ChargeType::Commission,
            account_id: Some(w.rahim),
            item_id: None,
            item_group: None,
            method: ChargeMethod::Percent,
            value: "5".into(),
            from_date: "10-10-2026".into(),
            to_date: String::new(),
            is_active: true,
            note: String::new(),
        },
    )
    .unwrap();
    // Not used yet: the card opens with the new value beside the old.
    let reply = say(&h, "rahim ka commission rule badlo 4% kar do", None);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::CommissionRule);
    assert_eq!(pair(card, "value"), ("4", Some("5")));

    let mut lot = world::bare_lot(w, "lot-1", w.rahim, w.banana, "10");
    lot.sales = vec![world::sale("s", w.akram, "10", "500")];
    bikri::save(
        &w.env.ctx,
        &w.owner,
        &BikriSaveInput {
            draft: BikriDraft {
                header: world::header(),
                lots: vec![lot],
            },
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    let reply = say(&h, "rahim ka commission rule badlo 4% kar do", None);
    assert_eq!(reply.outcome, AskOutcome::ChangeRefused, "{reply:#?}");
    let refusal = reply.edit_refusal.unwrap();
    assert_eq!(refusal.error.code, ErrorCode::ErrRuleUsed);
    assert_eq!(refusal.error.values["saved_lines"], ErrorValue::Number(1));
}

#[test]
fn an_account_edit_fills_the_named_box_only() {
    let h = ready();
    let reply = say(&h, "akram ka phone 0300-1234567 kar do", None);
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.entity_id),
        (DraftAction::Account, Some(h.world.akram))
    );
    assert_eq!(pair(card, "phone1").0, "0300-1234567");
    for field in &card.fields {
        if field.key != "phone1" {
            assert_eq!(
                Some(field.text.as_str()),
                field.old.as_deref(),
                "{}",
                field.key
            );
        }
    }
    assert!(
        card.fields
            .iter()
            .all(|f| f.key != "code" && f.key != "kind")
    );
}

#[test]
fn find_entry_takes_only_the_owners_own_numbers() {
    let h = Harness::day();
    let w = &h.world;
    let words = Words::new().unwrap();
    let question = "akram ki 10000 wali wasooli";
    let numbers = figures::question_numbers(question);
    let env = Env {
        ctx: &w.env.ctx,
        actor: &w.owner,
        words: &words,
        language: Language::Ur,
        today: mandi_services::core::dates::BusinessDate::parse_iso("2026-10-10").unwrap(),
        partner_locked: true,
        numbers: &numbers,
        question,
        backup: BackupFacts {
            cloud_on: false,
            cloud_age_hours: None,
        },
    };
    let run =
        |args: serde_json::Value| call(&env, &State::default(), "find_entry", &args.to_string());

    let found = run(json!({"type": "receipt", "amount_ref": "q.n1"})).unwrap();
    let Some(Node::Val(Val::Count(count))) = found.node.get(&["found"]) else {
        panic!("{:?}", found.node);
    };
    assert_eq!(*count, 1);

    // A number the Owner did not write, as a number or as a made-up reference.
    for args in [
        json!({"type": "receipt", "amount_ref": "9000"}),
        json!({"type": "receipt", "amount_ref": "q.n2"}),
        json!({"type": "receipt", "number": 14}),
        json!({"type": "receipt", "amount": 9000}),
    ] {
        let Err(Stop::Error(_)) = run(args.clone()) else {
            panic!("{args} was taken");
        };
    }
    // The digits of a date are no amount, even when a reference points at them.
    let dated = "10-10-2026 wali wasooli 9000";
    let numbers = figures::question_numbers(dated);
    let env = Env {
        numbers: &numbers,
        question: dated,
        ..env
    };
    for (i, number) in numbers.iter().enumerate() {
        let args = json!({"type": "receipt", "amount_ref": format!("q.n{}", i + 1)});
        let taken = call(&env, &State::default(), "find_entry", &args.to_string());
        assert_eq!(taken.is_ok(), number.number == 9000, "{number:?}");
    }
    // سرمایہ while the partner section is locked.
    assert!(matches!(
        call(
            &env,
            &State::default(),
            "find_entry",
            &json!({"type": "capital_in"}).to_string()
        ),
        Err(Stop::Locked)
    ));
}

#[test]
fn a_capital_edit_asks_the_code_first() {
    let h = ready();
    let w = &h.world;
    partner_code::set(
        &w.env.ctx,
        &w.owner,
        &PartnerCodeSetInput {
            password: common::OWNER_PASSWORD.into(),
            code: "4826".into(),
            code_again: "4826".into(),
        },
    )
    .unwrap();
    partner_code::lock(&w.env.ctx).unwrap();
    let reply = say(&h, "sarmaya 1 ki raqam 5000", None);
    assert_eq!(reply.outcome, AskOutcome::Locked, "{reply:#?}");
    assert!(reply.draft.is_none());
}

#[test]
fn a_percent_said_for_a_per_unit_rule_changes_the_method_too() {
    // 6% must never be saved as 6 rupees on each نگ.
    let h = ready();
    let w = &h.world;
    rules::save(
        &w.env.ctx,
        &w.owner,
        &RuleInput {
            id: None,
            version: None,
            side: ChargeSide::Seller,
            charge_type: ChargeType::Labour,
            account_id: Some(w.rahim),
            item_id: None,
            item_group: None,
            method: ChargeMethod::PerUnit,
            value: "5".into(),
            from_date: "10-10-2026".into(),
            to_date: String::new(),
            is_active: true,
            note: String::new(),
        },
    )
    .unwrap();
    let reply = say(&h, "rahim ka mazdoori rule badlo 6% kar do", None);
    let card = card_of(&reply);
    assert_eq!(pair(card, "value"), ("6", Some("5")));
    assert_eq!(pair(card, "method"), ("percent", Some("per_unit")));

    // The same when the percent is typed into the card.
    let reply = say(&h, "rahim ka mazdoori rule badlo 7 kar do", None);
    assert_eq!(pair(card_of(&reply), "method").0, "per_unit");
    let reply = answer(&h, &reply, "value", Some("6%"), None).unwrap();
    assert_eq!(pair(card_of(&reply), "value").0, "6");
    assert_eq!(pair(card_of(&reply), "method").0, "percent");
    // Also over a method chosen by its button just before.
    let reply = answer(&h, &reply, "method", None, Some("per_unit")).unwrap();
    let reply = answer(&h, &reply, "value", Some("6%"), None).unwrap();
    assert_eq!(pair(card_of(&reply), "method").0, "percent");
}

#[test]
fn a_capital_edit_asks_the_code_even_when_the_section_is_open() {
    // PRD FR-7.95: like the reason and the sign, the code is asked on every سرمایہ edit.
    // 58,484 in cash, 50,000 capital in: 108,484. Edited to 5,000: 63,484.
    let h = ready();
    let w = &h.world;
    let ctx = &w.env.ctx;
    vouchers::save_capital_in(
        ctx,
        &w.owner,
        &CapitalInput {
            date: "10-10-2026".into(),
            partner_id: Some(w.partners[1]),
            amount: "50,000".into(),
            narration: None,
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    assert_eq!(cash_rupees(&h), 108_484);
    partner_code::set(
        ctx,
        &w.owner,
        &PartnerCodeSetInput {
            password: common::OWNER_PASSWORD.into(),
            code: "4826".into(),
            code_again: "4826".into(),
        },
    )
    .unwrap();
    partner_code::unlock(
        ctx,
        &w.owner,
        &PartnerCodeUnlockInput {
            code: "4826".into(),
        },
    )
    .unwrap();

    let reply = say(&h, "sarmaya 1 ki raqam 5000", None);
    let card = card_of(&reply);
    let edit = card.edit.as_ref().unwrap();
    assert!(edit.needs_partner_code);
    assert_eq!(pair(card, "amount"), ("5000", Some("50000")));
    let proven = |sign: &str, code: Option<&str>| {
        Some(Origin::Assistant {
            draft_id: card.draft_id.clone(),
            reason: Some("رقم غلط تھی".into()),
            sign: Some(sign.into()),
            code: code.map(str::to_owned),
        })
    };
    let refused = |from: Option<Origin>| match origin::enter(ctx, from) {
        Err(ServiceError::Rejected(items)) => {
            let first = items.first().expect("one refusal");
            (first.code, format!("{:?}", first.field))
        }
        other => panic!("{other:?}"),
    };
    let at = |code: ErrorCode, field: &str| (code, format!("{:?}", Some(field)));
    assert_eq!(
        refused(proven("adnan", None)),
        at(ErrorCode::ErrRequired, "code")
    );
    assert_eq!(
        refused(proven("adnan", Some("1111"))),
        at(ErrorCode::ErrPartnerCodeWrong, "code")
    );
    assert_eq!(
        refused(proven("munshi", Some("4826"))),
        at(ErrorCode::ErrSignWrong, "sign")
    );
    assert_eq!(cash_rupees(&h), 108_484);

    let id = card.entity_id.unwrap();
    let editable = vouchers::open_for_edit(ctx, &VoucherGetInput { id }).unwrap();
    let VoucherEntry::CapitalIn(mut entry) = editable.entry else {
        panic!("not capital in");
    };
    entry.amount = pair(card, "amount").0.to_owned();
    {
        let _scope = origin::enter(ctx, proven("adnan", Some("4826"))).unwrap();
        vouchers::edit(
            ctx,
            &w.owner,
            &VoucherEditInput {
                id,
                version: edit.version,
                entry: VoucherEntry::CapitalIn(entry),
                reason: "رقم غلط تھی".into(),
                sign: "adnan".into(),
                confirm_cash_below_zero: false,
            },
        )
        .unwrap();
    }
    assert_eq!(cash_rupees(&h), 63_484);
    assert_eq!(drafts(&h, &card.draft_id).1, "saved");

    // The draft of a وصولی never proved a code, so it cannot carry a سرمایہ edit.
    let other = say(&h, "wasooli 1 ki raqam 9000", None);
    let other = card_of(&other);
    let editable = vouchers::open_for_edit(ctx, &VoucherGetInput { id }).unwrap();
    let VoucherEntry::CapitalIn(mut entry) = editable.entry else {
        panic!("not capital in");
    };
    entry.amount = "7000".into();
    let error = {
        let _scope = origin::enter(
            ctx,
            Some(Origin::Assistant {
                draft_id: other.draft_id.clone(),
                reason: Some("رقم غلط تھی".into()),
                sign: Some("adnan".into()),
                code: None,
            }),
        )
        .unwrap();
        vouchers::edit(
            ctx,
            &w.owner,
            &VoucherEditInput {
                id,
                version: editable.row.version,
                entry: VoucherEntry::CapitalIn(entry),
                reason: "رقم غلط تھی".into(),
                sign: "adnan".into(),
                confirm_cash_below_zero: false,
            },
        )
        .unwrap_err()
    };
    assert!(format!("{error:?}").contains("ErrRequired"), "{error:?}");
    assert_eq!(cash_rupees(&h), 63_484);
}
