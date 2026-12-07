//! Plan 113 T2, Phase A (PRD FR-7.94, FR-7.98, FR-7.100, FR-7.102; plan Section 16): the engine of the
//! entry cards. Every request here is read by the app itself, so a recorded model with NO replies is
//! enough, and each test checks that no request went to the model and that nothing was counted.
//!
//! | Test | Plan |
//! |---|---|
//! | `e2e_71_*` | a وصولی card, its warning, then the screen's own save with the card's draft |
//! | `e2e_72_*` | "kharcha add karo": the kind, the head and the amount are asked one at a time |
//! | `e2e_73_*` | سرمایہ: the code box first, then the partner and the amount |
//! | `e2e_74_*` | a new buyer: names in both scripts and the next free code, nothing posted |
//! | `e2e_75_*` | a voucher on a name that is in no account: no card, no draft row |
//! | `e2e_78_*` | the sign or the partner code in the question: refused, nothing logged or sent |
//! | `e2e_83_*` | corrections change the card in place |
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
use mandi_assistant::ask::{AskOutcome, AskReply, AssistantAskInput, PickChoice};
use mandi_assistant::client::RecordedClient;
use mandi_assistant::draft::engine;
use mandi_assistant::draft::{
    AssistantDraftAnswerInput, AssistantDraftCloseInput, AssistantDraftStartInput, DraftAction,
    DraftCard, DraftCloseOutcome,
};
use mandi_assistant::run::ask;
use mandi_assistant::step::AssistantStep;
use mandi_services::core::accounts::BalanceSide;
use mandi_services::core::capital::CapitalInput;
use mandi_services::core::error::ErrorCode;
use mandi_services::core::expenses::{ExpenseEntry, ExpensePreviewInput, ShopExpenseInput};
use mandi_services::core::origin::Origin;
use mandi_services::core::partner_code::{PartnerCodeSetInput, PartnerCodeUnlockInput};
use mandi_services::core::vouchers::{VoucherEntry, VoucherPreviewInput};
use mandi_services::{ServiceError, cash, origin, partner_code, vouchers};

fn ready() -> Harness {
    let h = Harness::day();
    // The app's own understanding is on, as in the app.
    h.runtime.set_local(true);
    h
}

/// A text sent as a question. No model reply is recorded: a request that reached the model would fail
/// the test.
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

fn text<'a>(card: &'a DraftCard, key: &str) -> &'a str {
    card.fields
        .iter()
        .find(|f| f.key == key)
        .map_or("", |f| f.text.as_str())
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

fn count(h: &Harness, table: &str) -> i64 {
    let conn = common::raw(&h.world.dir);
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

fn draft_outcome(h: &Harness, draft_id: &str) -> String {
    let conn = common::raw(&h.world.dir);
    conn.query_row(
        "SELECT outcome FROM assistant_drafts WHERE draft_id = ?1",
        [draft_id],
        |r| r.get(0),
    )
    .unwrap()
}

fn cash_rupees(h: &Harness) -> i64 {
    let conn = common::raw(&h.world.dir);
    world::r(cash::cash_in_hand(&conn).unwrap())
}

fn assistant_origin(draft_id: &str) -> Option<Origin> {
    Some(Origin::Assistant {
        draft_id: draft_id.to_owned(),
        reason: None,
        sign: None,
    })
}

// ---- E2E-71 ---------------------------------------------------------------------------------

#[test]
fn e2e_71_a_receipt_card_is_ready_warns_and_saves_once_through_the_screens_own_save() {
    let h = ready();
    let w = &h.world;
    let reply = say(&h, "akram se 5000 wasooli", None);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt);
    assert_eq!(text(card, "party"), format!("a{}", w.akram));
    assert_eq!(text(card, "amount"), "5000");
    assert_eq!(text(card, "date"), "2026-10-10");
    assert!(card.missing.is_empty(), "{card:#?}");
    assert!(card.question.is_none());
    // X3: 5,000 is above the 2,880 he owes. It asks; it never blocks.
    let warnings = card.warnings.as_ref().expect("a warning");
    assert!(
        warnings
            .iter()
            .any(|e| e.code == ErrorCode::ErrReceiptAboveDues),
        "{warnings:#?}"
    );
    assert_eq!(draft_outcome(&h, &card.draft_id), "open");

    // The effect is the screen's own preview of the card's boxes: 2,880 بنام becomes 2,120 جمع.
    let preview = vouchers::preview(
        &w.env.ctx,
        &VoucherPreviewInput {
            entry: VoucherEntry::Receipt(worked::receipt(w.akram, text(card, "amount"))),
            replacing_voucher_id: None,
        },
    )
    .unwrap();
    assert_eq!(world::r(preview.current_balance.amount_paisa), 2_880);
    assert_eq!(preview.current_balance.side, BalanceSide::Dr);
    assert_eq!(world::r(preview.new_balance.amount_paisa), 2_120);
    assert_eq!(preview.new_balance.side, BalanceSide::Cr);
    assert_eq!(cash_rupees(&h), 58_484);

    // The Owner presses the save: the screen's own command, with the card's draft in its origin.
    {
        let _scope = origin::enter(&w.env.ctx, assistant_origin(&card.draft_id)).unwrap();
        vouchers::save_receipt(
            &w.env.ctx,
            &w.owner,
            &worked::receipt(w.akram, text(card, "amount")),
        )
        .unwrap();
    }
    assert_eq!(cash_rupees(&h), 63_484);
    assert_eq!(draft_outcome(&h, &card.draft_id), "saved");
    // The same draft cannot save again (rule W13).
    let again = origin::enter(&w.env.ctx, assistant_origin(&card.draft_id)).unwrap_err();
    assert_eq!(rejection_code(&again), ErrorCode::ErrDraftAlreadySaved);
    // Nobody was asked and no model was called: the log has the one question, not counted.
    assert_eq!(reply.count_today, 0);
    h.scan_requests();
}

fn rejection_code(error: &ServiceError) -> ErrorCode {
    match error {
        ServiceError::Rejected(items) => items.first().expect("an error").code,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_name_two_records_have_is_asked_with_a_button_for_each() {
    let w = worked::worked_day();
    worked::events_1_to_5(&w);
    // A second buyer اکرم with the tag K, no entries (E2E-52).
    let k = world::add_account_tagged(
        &w.env,
        &w.owner,
        mandi_services::core::accounts::AccountType::Buyer,
        ("اکرم", "Akram"),
        (true, ""),
        "K",
    );
    let akram = w.akram;
    let h = Harness::over(w);
    h.runtime.set_local(true);
    let reply = say(&h, "akram se 5000 wasooli", None);
    let card = card_of(&reply);
    // The amount is read, the party waits for the Owner: the box is empty and the question has both.
    assert_eq!(text(card, "amount"), "5000");
    assert_eq!(card.missing, vec!["party"]);
    let question = card.question.as_ref().expect("a question");
    assert_eq!(question.key, "party");
    let offered: Vec<&str> = question.choices.iter().map(|c| c.value.as_str()).collect();
    assert!(
        offered.contains(&format!("a{akram}").as_str())
            && offered.contains(&format!("a{k}").as_str())
    );
    assert!(question.choices.iter().all(|c| c.option.is_some()));
    // The button is the answer: the card is ready and nothing is guessed.
    let after = answer(&h, &reply, "party", None, Some(&format!("a{akram}"))).unwrap();
    let card = card_of(&after);
    assert_eq!(text(card, "party"), format!("a{akram}"));
    assert!(card.missing.is_empty());
    // A record that was not offered is not taken.
    let wrong = answer(&h, &after, "party", None, Some("a999999")).unwrap_err();
    assert_eq!(rejection_code(&wrong), ErrorCode::ErrOutOfRange);
}

// ---- E2E-72 ---------------------------------------------------------------------------------

#[test]
fn e2e_72_a_shop_expense_is_asked_one_box_at_a_time_and_splits_by_the_shares() {
    let h = ready();
    let w = &h.world;
    let head: i64 = common::raw(&w.dir)
        .query_row(
            "SELECT id FROM expense_heads WHERE name_en = 'Electricity'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let first = say(&h, "kharcha add karo", None);
    let card = card_of(&first);
    // The type of the خرچہ is asked first, with fixed words (PRD FR-7.67).
    assert_eq!(card.action, DraftAction::ShopExpense);
    assert_eq!(card.missing, vec!["kind", "head", "amount"]);
    let question = card.question.as_ref().unwrap();
    assert_eq!(question.key, "kind");
    let words: Vec<&str> = question.choices.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(words, vec!["shop", "partner", "partner_return"]);
    // دکان کا خرچہ: the head and the amount are next.
    let second = answer(&h, &first, "kind", None, Some("shop")).unwrap();
    let card = card_of(&second);
    assert_eq!(
        card.draft_id,
        card_of(&first).draft_id,
        "the draft id stays"
    );
    assert_eq!(card.missing, vec!["head", "amount"]);
    assert_eq!(card.question.as_ref().unwrap().key, "head");
    // "bijli 3000": the word is the head, the number is the amount (rule W7).
    let third = answer(&h, &second, "head", Some("bijli 3000"), None).unwrap();
    let card = card_of(&third);
    assert_eq!(text(card, "head"), format!("h{head}"));
    assert_eq!(text(card, "amount"), "3000");
    assert!(card.missing.is_empty(), "{card:#?}");
    assert!(card.question.is_none());
    // The screen's own preview gives the split 1,200 / 900 / 900.
    let preview = vouchers::preview_expense(
        &w.env.ctx,
        &ExpensePreviewInput {
            entry: ExpenseEntry::ShopExpense(ShopExpenseInput {
                date: "10-10-2026".into(),
                expense_head_id: Some(head),
                amount: text(card, "amount").into(),
                paid_to: None,
                narration: None,
                confirm_cash_below_zero: false,
            }),
            replacing_voucher_id: None,
        },
    )
    .unwrap();
    let parts: Vec<i64> = preview
        .shares
        .iter()
        .map(|s| world::r(s.amount_paisa))
        .collect();
    assert_eq!(parts, vec![1_200, 900, 900]);
    // The row of the draft follows the card's type.
    assert_eq!(count(&h, "assistant_drafts"), 1);
    h.scan_requests();
}

#[test]
fn a_personal_expense_asks_the_partner_the_amount_and_the_reason_and_the_row_follows_the_kind() {
    let h = ready();
    let w = &h.world;
    let first = say(&h, "kharcha add karo", None);
    let draft_id = card_of(&first).draft_id.clone();
    assert_eq!(draft_action(&h, &draft_id), "shop_expense");
    // The Owner says it is a partner's own spending: the card becomes the other type, the id stays.
    let second = answer(&h, &first, "kind", None, Some("partner")).unwrap();
    let card = card_of(&second);
    assert_eq!(card.draft_id, draft_id);
    assert_eq!(card.action, DraftAction::PersonalExpense);
    assert_eq!(card.missing, vec!["partner", "amount", "reason"]);
    assert_eq!(draft_action(&h, &draft_id), "personal_expense");
    assert_eq!(card.question.as_ref().unwrap().choices.len(), 3);
    let a = format!("s{}", w.partners[0]);
    let third = answer(&h, &second, "partner", None, Some(&a)).unwrap();
    // The amount in the chat box, then the reason as the Owner wrote it (never the model's words).
    let fourth = say(&h, "2000", Some(&first.conversation_id));
    assert_eq!(card_of(&fourth).missing, vec!["reason"]);
    let _ = third;
    let fifth = say(&h, "ghar ka kharch", Some(&first.conversation_id));
    let card = card_of(&fifth);
    assert!(card.missing.is_empty(), "{card:#?}");
    assert_eq!(text(card, "reason"), "ghar ka kharch");
    assert_eq!(text(card, "amount"), "2000");
    assert_eq!(text(card, "partner"), a);
}

fn draft_action(h: &Harness, draft_id: &str) -> String {
    common::raw(&h.world.dir)
        .query_row(
            "SELECT action FROM assistant_drafts WHERE draft_id = ?1",
            [draft_id],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn a_chip_opens_an_empty_card_with_no_model_and_no_count() {
    let h = ready();
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let deps = h.deps(&client, &emit);
    let reply = engine::start(
        &deps,
        &AssistantDraftStartInput {
            action: DraftAction::Receipt,
            conversation_id: None,
        },
    )
    .unwrap();
    assert!(client.requests().is_empty());
    assert_eq!(reply.count_today, 0);
    let card = card_of(&reply);
    assert_eq!(card.missing, vec!["party", "amount"]);
    assert_eq!(text(card, "date"), "2026-10-10");
    // An action of a later phase is not built yet.
    let later = engine::start(
        &deps,
        &AssistantDraftStartInput {
            action: DraftAction::GardenNew,
            conversation_id: None,
        },
    )
    .unwrap_err();
    assert_eq!(rejection_code(&later), ErrorCode::ErrNotImplemented);
    // "رہنے دیں": the draft ends as left, and only once.
    let closed = engine::close(
        &h.world.env.ctx,
        &h.runtime,
        &AssistantDraftCloseInput {
            draft_id: card.draft_id.clone(),
            outcome: DraftCloseOutcome::Left,
        },
    )
    .unwrap();
    assert_eq!(closed.draft_id, card.draft_id);
    assert_eq!(draft_outcome(&h, &card.draft_id), "left");
    let twice = engine::close(
        &h.world.env.ctx,
        &h.runtime,
        &AssistantDraftCloseInput {
            draft_id: card.draft_id.clone(),
            outcome: DraftCloseOutcome::Expired,
        },
    )
    .unwrap_err();
    assert_eq!(rejection_code(&twice), ErrorCode::ErrDraftNotOpen);
    // An answer to an ended card is refused.
    let stale = answer(&h, &reply, "amount", Some("100"), None).unwrap_err();
    assert_eq!(rejection_code(&stale), ErrorCode::ErrDraftNotOpen);
}

// ---- E2E-73 ---------------------------------------------------------------------------------

fn lock_with_code(h: &Harness) {
    let ctx = &h.world.env.ctx;
    partner_code::set(
        ctx,
        &h.world.owner,
        &PartnerCodeSetInput {
            password: common::OWNER_PASSWORD.to_owned(),
            code: "4826".to_owned(),
            code_again: "4826".to_owned(),
        },
    )
    .unwrap();
    partner_code::lock(ctx).unwrap();
}

#[test]
fn e2e_73_capital_asks_the_partner_code_first_then_the_partner_and_the_amount() {
    let h = ready();
    let w = &h.world;
    lock_with_code(&h);
    let waiting = say(&h, "capital add karo", None);
    // The code box comes before any question; there is no card yet.
    assert_eq!(waiting.outcome, AskOutcome::Locked, "{waiting:#?}");
    assert!(waiting.locked && waiting.draft.is_none());
    assert_eq!(count(&h, "assistant_drafts"), 0);
    partner_code::unlock(
        &w.env.ctx,
        &w.owner,
        &PartnerCodeUnlockInput {
            code: "4826".to_owned(),
        },
    )
    .unwrap();
    let (opened, requests) = h.pick(waiting.question_id, PickChoice::PartnerCode, Vec::new());
    assert!(requests.is_empty());
    let card = card_of(&opened);
    assert_eq!(card.action, DraftAction::CapitalIn);
    assert_eq!(card.missing, vec!["partner", "amount"]);
    // "کس شراکت دار کا؟": one button for each partner.
    let question = card.question.as_ref().unwrap();
    assert_eq!(question.key, "partner");
    assert_eq!(question.choices.len(), 3);
    let b = format!("s{}", w.partners[1]);
    let with_partner = answer(&h, &opened, "partner", None, Some(&b)).unwrap();
    assert_eq!(card_of(&with_partner).missing, vec!["amount"]);
    // "2 lakh" is read by the number reader: 200,000.
    let ready = answer(&h, &with_partner, "amount", Some("2 lakh"), None).unwrap();
    let card = card_of(&ready);
    assert_eq!(text(card, "amount"), "200000");
    assert!(card.missing.is_empty());
    {
        let _scope = origin::enter(&w.env.ctx, assistant_origin(&card.draft_id)).unwrap();
        vouchers::save_capital_in(
            &w.env.ctx,
            &w.owner,
            &CapitalInput {
                date: "10-10-2026".into(),
                partner_id: Some(w.partners[1]),
                amount: text(card, "amount").into(),
                narration: None,
                confirm_cash_below_zero: false,
            },
        )
        .unwrap();
    }
    assert_eq!(cash_rupees(&h), 258_484);
    assert_eq!(draft_outcome(&h, &card.draft_id), "saved");
}

#[test]
fn a_capital_chip_with_the_section_locked_opens_the_code_box_first() {
    let h = ready();
    lock_with_code(&h);
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let deps = h.deps(&client, &emit);
    let reply = engine::start(
        &deps,
        &AssistantDraftStartInput {
            action: DraftAction::CapitalOut,
            conversation_id: None,
        },
    )
    .unwrap();
    assert_eq!(reply.outcome, AskOutcome::Locked);
    assert!(reply.draft.is_none());
    // The code is still not given: the pick refuses and the box stays.
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let deps = h.deps(&client, &emit);
    let refused = mandi_assistant::run::pick(
        &deps,
        &mandi_assistant::ask::AssistantPickInput {
            question_id: reply.question_id,
            choice: PickChoice::PartnerCode,
        },
    )
    .unwrap_err();
    assert_eq!(rejection_code(&refused), ErrorCode::ErrPartnerLocked);
}

// ---- E2E-74 ---------------------------------------------------------------------------------

#[test]
fn e2e_74_a_new_buyer_gets_both_names_and_the_next_code_and_posts_nothing() {
    let h = ready();
    let entries_before = count(&h, "journal_entries");
    let accounts_before = count(&h, "accounts");
    let first = say(&h, "add the ledger", None);
    let card = card_of(&first);
    assert_eq!(card.action, DraftAction::Account);
    assert_eq!(card.missing[0], "kind");
    let question = card.question.as_ref().unwrap();
    assert_eq!(question.key, "kind");
    let second = answer(&h, &first, "kind", None, Some("buyer")).unwrap();
    // The next free buyer code is filled by the app (PRD FR-10.3).
    assert_eq!(text(card_of(&second), "code"), "0022");
    assert_eq!(card_of(&second).question.as_ref().unwrap().key, "name_ur");
    // One name is typed; the other script is filled by the app (PRD FR-7.24).
    let third = answer(&h, &second, "name_ur", Some("tariq mehmood"), None).unwrap();
    let card = card_of(&third);
    assert_eq!(text(card, "name_en"), "Tariq Mehmood");
    assert_eq!(text(card, "name_ur"), "طارق محمود");
    // The opening balance is asked; "none" is an answer.
    assert_eq!(card.missing, vec!["opening_side"]);
    assert_eq!(
        card.question
            .as_ref()
            .unwrap()
            .choices
            .iter()
            .map(|c| c.value.as_str())
            .collect::<Vec<_>>(),
        vec!["none", "dr", "cr"]
    );
    let done = answer(&h, &third, "opening_side", None, Some("none")).unwrap();
    let card = card_of(&done);
    assert!(card.missing.is_empty(), "{card:#?}");
    assert_eq!(text(card, "code"), "0022");
    // Nothing was posted and no account was made: only the Owner's press does that.
    assert_eq!(count(&h, "journal_entries"), entries_before);
    assert_eq!(count(&h, "accounts"), accounts_before);
}

#[test]
fn a_new_buyer_with_everything_in_one_message_opens_ready_with_nothing_asked() {
    let h = ready();
    let reply = say(
        &h,
        "naya gahak tariq mehmood 0300-1234567 opening 5000 banam",
        None,
    );
    let card = card_of(&reply);
    assert_eq!(text(card, "kind"), "buyer");
    assert_eq!(text(card, "name_en"), "Tariq Mehmood");
    assert_eq!(text(card, "phone1"), "0300-1234567");
    assert_eq!(text(card, "opening_side"), "dr");
    assert_eq!(text(card, "opening_amount"), "5000");
    assert!(card.missing.is_empty(), "{card:#?}");
    assert!(card.question.is_none());
}

// ---- E2E-75 ---------------------------------------------------------------------------------

#[test]
fn e2e_75_a_receipt_on_a_name_that_is_in_no_account_drafts_nothing() {
    let h = ready();
    let vouchers_before = count(&h, "vouchers");
    let entries_before = count(&h, "journal_entries");
    let drafts_before = count(&h, "assistant_drafts");
    let questions_before = count(&h, "assistant_questions");
    let reply = say(&h, "faraz se 5000 wasooli", None);
    assert_eq!(reply.outcome, AskOutcome::NotFound, "{reply:#?}");
    assert!(reply.draft.is_none(), "no card on a name that is not there");
    // The panel offers the new account (a write chip), not the voucher.
    let route = reply
        .entry_route
        .as_ref()
        .expect("a way to make the account");
    assert_eq!(route.screen, mandi_assistant::answer::EntryScreen::Account);
    assert_eq!(count(&h, "vouchers"), vouchers_before);
    assert_eq!(count(&h, "journal_entries"), entries_before);
    assert_eq!(count(&h, "assistant_drafts"), drafts_before);
    // Only the question log grew.
    assert_eq!(count(&h, "assistant_questions"), questions_before + 1);
}

#[test]
fn e2e_75_then_the_account_is_made_and_the_voucher_comes_back_with_the_amount_kept() {
    let h = ready();
    let w = &h.world;
    // "faraz se 5000 wasooli": no card, but the amount is kept for later.
    let first = say(&h, "faraz se 5000 wasooli", None);
    assert_eq!(first.outcome, AskOutcome::NotFound);
    let conversation = first.conversation_id.clone();
    // The panel offers "نیا کھاتہ بنائیں": the account chip, in the same conversation.
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let deps = h.deps(&client, &emit);
    let started = engine::start(
        &deps,
        &AssistantDraftStartInput {
            action: DraftAction::Account,
            conversation_id: Some(conversation.clone()),
        },
    )
    .unwrap();
    let card = card_of(&started);
    assert_eq!(card.action, DraftAction::Account);
    // The name he gave starts the new account's name; the card says which voucher comes back.
    assert_eq!(text(card, "name_en"), "Faraz");
    assert!(!text(card, "name_ur").is_empty());
    assert_eq!(card.then, Some(DraftAction::Receipt));
    let account_draft = card.draft_id.clone();
    let kind = answer(&h, &started, "kind", None, Some("buyer")).unwrap();
    let ready_card = answer(&h, &kind, "opening_side", None, Some("none")).unwrap();
    let account = card_of(&ready_card);
    assert!(account.missing.is_empty(), "{account:#?}");
    // The Owner presses save: the screen's own account save, with the card's draft in its origin.
    let mut input = mandi_services::core::accounts::AccountInput {
        id: None,
        version: None,
        account_type: mandi_services::core::accounts::AccountType::Buyer,
        control_id: None,
        code: text(account, "code").to_owned(),
        name_ur: text(account, "name_ur").to_owned(),
        name_en: text(account, "name_en").to_owned(),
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
    let saved = loop {
        let _scope = origin::enter(&w.env.ctx, assistant_origin(&account_draft)).unwrap();
        match mandi_services::accounts::save(&w.env.ctx, &w.owner, &input) {
            Ok(row) => break row,
            Err(ServiceError::Rejected(items))
                if items
                    .iter()
                    .all(|i| i.code == ErrorCode::ErrSpellingUnconfirmed) =>
            {
                for item in items {
                    if let Some(mandi_services::core::error::ErrorValue::Text(words)) =
                        item.values.get("words")
                    {
                        input
                            .confirmed_rules_words
                            .extend(words.split(' ').map(str::to_owned));
                    }
                }
            }
            Err(other) => panic!("{other:?}"),
        }
    };
    assert_eq!(draft_outcome(&h, &account_draft), "saved");
    // The saved line asks for the voucher the card named: it comes back with the account and 5,000.
    let client = RecordedClient::new(Vec::new());
    let deps = h.deps(&client, &emit);
    let back = engine::start(
        &deps,
        &AssistantDraftStartInput {
            action: DraftAction::Receipt,
            conversation_id: Some(conversation.clone()),
        },
    )
    .unwrap();
    assert_eq!(back.count_today, 0);
    let voucher = card_of(&back);
    assert_eq!(voucher.action, DraftAction::Receipt);
    assert_eq!(text(voucher, "party"), format!("a{}", saved.id));
    assert_eq!(text(voucher, "amount"), "5000");
    assert!(voucher.missing.is_empty(), "{voucher:#?}");
    assert_ne!(voucher.draft_id, account_draft);
    // It is the only time it comes back: a second chip is an empty card.
    let client = RecordedClient::new(Vec::new());
    let deps = h.deps(&client, &emit);
    let again = engine::start(
        &deps,
        &AssistantDraftStartInput {
            action: DraftAction::Receipt,
            conversation_id: Some(conversation),
        },
    )
    .unwrap();
    assert_eq!(text(card_of(&again), "amount"), "");
}

// ---- the end of a draft (PRD FR-7.73, plan 113 state S14) -------------------------------------

#[test]
fn open_drafts_end_with_the_lock_the_logout_and_the_start_of_the_app() {
    let h = ready();
    let ctx = &h.world.env.ctx;
    // The idle lock: the open card ends, and a typed message is no answer to it any more.
    let first = say(&h, "wasooli add karo", None);
    let locked_id = card_of(&first).draft_id.clone();
    mandi_services::auth::lock(ctx).unwrap();
    assert_eq!(draft_outcome(&h, &locked_id), "expired");
    let (after, _) = h.ask("akram", Some(&first.conversation_id), Vec::new());
    assert_ne!(after.outcome, AskOutcome::Draft, "the card was gone");
    let refused = answer(&h, &first, "party", Some("akram"), None).unwrap_err();
    assert_eq!(rejection_code(&refused), ErrorCode::ErrDraftNotOpen);
    mandi_services::auth::unlock(
        ctx,
        &mandi_services::Secret::new(common::OWNER_PASSWORD.to_owned()),
    )
    .unwrap();
    // The logout ends every open card too, in every conversation.
    let second = say(&h, "wasooli add karo", None);
    let third = say(&h, "kharcha add karo", None);
    let (second_id, third_id) = (
        card_of(&second).draft_id.clone(),
        card_of(&third).draft_id.clone(),
    );
    mandi_services::auth::logout(ctx).unwrap();
    assert_eq!(draft_outcome(&h, &second_id), "expired");
    assert_eq!(draft_outcome(&h, &third_id), "expired");
    // The start of the app ends a draft that was still open, and never touches one that ended.
    common::login_owner(&h.world.env);
    let fourth = say(&h, "wasooli add karo", None);
    let fourth_id = card_of(&fourth).draft_id.clone();
    let closed = engine::close(
        ctx,
        &h.runtime,
        &AssistantDraftCloseInput {
            draft_id: second_id.clone(),
            outcome: DraftCloseOutcome::Left,
        },
    )
    .unwrap_err();
    assert_eq!(rejection_code(&closed), ErrorCode::ErrDraftNotOpen);
    let ended = mandi_services::assistant_drafts::expire_all_open(ctx).unwrap();
    assert_eq!(ended, 1);
    assert_eq!(draft_outcome(&h, &fourth_id), "expired");
    assert_eq!(draft_outcome(&h, &second_id), "expired");
}

// ---- E2E-78 ---------------------------------------------------------------------------------

fn ask_result(h: &Harness, text: &str) -> (Result<AskReply, ServiceError>, usize) {
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let deps = h.deps(&client, &emit);
    let result = ask(
        &deps,
        &AssistantAskInput {
            text: text.to_owned(),
            conversation_id: None,
        },
    );
    (result, client.requests().len())
}

#[test]
fn e2e_78_the_sign_or_the_code_in_a_question_is_refused_and_never_logged_or_sent() {
    let h = ready();
    lock_with_code(&h);
    let questions_before = count(&h, "assistant_questions");
    for typed in [
        "edit karo sign adnan",
        "mera dastakhat عدنان hai",
        "karo 4826",
        "4826",
    ] {
        let (result, sent) = ask_result(&h, typed);
        let error = result.unwrap_err();
        assert_eq!(
            rejection_code(&error),
            ErrorCode::ErrSecretInQuestion,
            "{typed}"
        );
        assert_eq!(sent, 0, "{typed}: nothing is sent");
    }
    // No log row, and no secret in any table the assistant writes.
    assert_eq!(count(&h, "assistant_questions"), questions_before);
    let conn = common::raw(&h.world.dir);
    let in_log: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM assistant_questions WHERE question LIKE '%adnan%' OR question LIKE '%4826%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(in_log, 0);
    // The sign word beside a sign word is refused; as a plain word it is a normal question (PRD v1.70).
    let (plain, _) = ask_result(&h, "adnan ka bakaya");
    assert!(
        !matches!(&plain, Err(e) if rejection_code(e) == ErrorCode::ErrSecretInQuestion),
        "a name that is the sign is a normal word"
    );
    // A number that is not the code goes through; so does a word that is not the sign.
    let (ok, sent) = ask_result(&h, "akram se 5000 wasooli");
    assert_eq!(ok.unwrap().outcome, AskOutcome::Draft);
    assert_eq!(sent, 0);
    // The answer box of a card is checked like the question box.
    let reply = say(&h, "wasooli add karo", None);
    for typed in ["dastakhat adnan", "4826"] {
        let refused = answer(&h, &reply, "party", Some(typed), None).unwrap_err();
        assert_eq!(rejection_code(&refused), ErrorCode::ErrSecretInQuestion);
    }
}

// ---- E2E-83 ---------------------------------------------------------------------------------

#[test]
fn e2e_83_a_correction_changes_the_card_in_place_and_saves_nothing() {
    let h = ready();
    let w = &h.world;
    let vouchers_before = count(&h, "vouchers");
    let first = say(&h, "akram se 5000 wasooli", None);
    let draft_id = card_of(&first).draft_id.clone();
    assert!(
        card_of(&first)
            .warnings
            .as_ref()
            .is_some_and(|w| w.iter().any(|e| e.code == ErrorCode::ErrReceiptAboveDues))
    );
    // "nahi arshad se": the party changes, the amount stays, the draft is the same one.
    let second = say(&h, "nahi arshad se", Some(&first.conversation_id));
    let card = card_of(&second);
    assert_eq!(card.draft_id, draft_id);
    assert_eq!(text(card, "party"), format!("a{}", w.arshad));
    assert_eq!(text(card, "amount"), "5000");
    // ارشد owes 18,684: 5,000 is below it, so the card has no warning now.
    assert!(card.warnings.is_none(), "{:?}", card.warnings);
    let preview = vouchers::preview(
        &w.env.ctx,
        &VoucherPreviewInput {
            entry: VoucherEntry::Receipt(worked::receipt(w.arshad, text(card, "amount"))),
            replacing_voucher_id: None,
        },
    )
    .unwrap();
    assert_eq!(world::r(preview.current_balance.amount_paisa), 18_684);
    assert_eq!(world::r(preview.new_balance.amount_paisa), 13_684);
    assert_eq!(preview.new_balance.side, BalanceSide::Dr);
    // "raqam 6000 karo": only the amount changes.
    let third = say(&h, "raqam 6000 karo", Some(&first.conversation_id));
    let card = card_of(&third);
    assert_eq!(card.draft_id, draft_id);
    assert_eq!(text(card, "amount"), "6000");
    assert_eq!(text(card, "party"), format!("a{}", w.arshad));
    // Nothing was saved, and there is still one open draft.
    assert_eq!(count(&h, "vouchers"), vouchers_before);
    assert_eq!(draft_outcome(&h, &draft_id), "open");
    assert_eq!(count(&h, "assistant_drafts"), 1);
    h.scan_requests();
}

#[test]
fn a_typed_message_answers_the_question_of_the_open_card() {
    let h = ready();
    let w = &h.world;
    let first = say(&h, "wasooli add karo", None);
    assert_eq!(card_of(&first).missing, vec!["party", "amount"]);
    // The party is typed in the chat box, not in the card.
    let second = say(&h, "akram", Some(&first.conversation_id));
    let card = card_of(&second);
    assert_eq!(text(card, "party"), format!("a{}", w.akram));
    assert_eq!(card.missing, vec!["amount"]);
    let third = say(&h, "2500", Some(&first.conversation_id));
    let card = card_of(&third);
    assert_eq!(text(card, "amount"), "2500");
    assert!(card.missing.is_empty());
    // A question is never taken as an answer.
    let (question, _) = h.ask(
        "akram ka bakaya kitna hai",
        Some(&first.conversation_id),
        Vec::new(),
    );
    assert_ne!(question.outcome, AskOutcome::Draft);
    // The unknown party asked for the card in the chat box is "not found" with the card kept.
    let other = say(&h, "wasooli add karo", None);
    let missing = say(&h, "faraz", Some(&other.conversation_id));
    assert_eq!(missing.outcome, AskOutcome::NotFound);
    assert!(
        missing.draft.is_some(),
        "the card stays while the name is not found"
    );
}

#[test]
fn a_cancel_an_edit_and_a_question_are_not_write_requests() {
    let h = ready();
    for typed in [
        "akram ki wasooli cancel kar do",
        "akram ki aaj wali wasooli 9000 kar do",
        "aaj ki wasooli kitni hui",
    ] {
        let (reply, _) = h.ask(typed, None, Vec::new());
        assert_ne!(reply.outcome, AskOutcome::Draft, "{typed}");
    }
    assert_eq!(count(&h, "assistant_drafts"), 0);
}
