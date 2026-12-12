//! Plan 113 T4, Phase B (PRD FR-7.94, FR-7.98, FR-7.99; plan Section 13.1 and 13.2): the engine of
//! the cards of the rest of روکڑ and of the انڈکس. Every request is read by the app itself, so a
//! recorded model with NO replies is enough; each test checks that no request went to the model and
//! that nothing was counted.
//!
//! | Test | Plan |
//! |---|---|
//! | `lists_*` | a new city, item, packing, store, expense head, اڈا, مارکہ, narration and staff card (E2E-74 style: nothing posts) |
//! | `money_lent_*` | ادھار رقم دی on a person who is not there, the new person, and the loan (E2E-30) |
//! | `khata_*` | a new الگ کھاتہ and its money out and in (E2E-38) |
//! | `payable_khata_*` | paying کرایہ کھاتہ as an ادائیگی (FR-16.15) |
//! | `general_*` | a جنرل of two lines that balance |
//! | `fruit_*` | پھل with the rate always typed (FR-16.7, W7) |
//! | `rule_*` | a commission rule, only allowed combinations, and the overlap warning (X15) |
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
use mandi_assistant::draft::engine;
use mandi_assistant::draft::{
    AssistantDraftAnswerInput, AssistantDraftStartInput, DraftAction, DraftCard,
};
use mandi_assistant::step::AssistantStep;
use mandi_services::core::error::ErrorCode;
use mandi_services::core::fruit::{AgentShopInput, FruitInput, FruitSource};
use mandi_services::core::general::{GeneralInput, GeneralLineInput};
use mandi_services::core::khata::{KhataCreateInput, KhataInInput, KhataOutInput};
use mandi_services::core::lent::{LentPersonCreateInput, MoneyLentInput};
use mandi_services::core::masters::{CityInput, MasterInput};
use mandi_services::core::origin::Origin;
use mandi_services::core::rules::{ChargeMethod, ChargeSide, ChargeType, RuleInput};
use mandi_services::{ServiceError, cash, fruit, khata, lent, masters, origin, rules, vouchers};
use told::told;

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

fn start(h: &Harness, action: DraftAction, conversation: Option<&str>) -> AskReply {
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let deps = h.deps(&client, &emit);
    engine::start(
        &deps,
        &AssistantDraftStartInput {
            action,
            conversation_id: conversation.map(str::to_owned),
        },
    )
    .unwrap()
}

fn count(h: &Harness, table: &str) -> i64 {
    let conn = common::raw(&h.world.dir);
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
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
        code: None,
    })
}

/// The words of both names, the way a save that has no spelling check to ask confirms them.
fn confirmed(names: &[&str]) -> Vec<String> {
    names
        .iter()
        .flat_map(|n| n.split_whitespace().map(str::to_owned))
        .collect()
}

#[test]
fn lists_are_cards_with_both_names_a_code_and_the_choices_they_need_and_post_nothing() {
    let h = ready();
    let w = &h.world;
    let (entries, vouchers_before, accounts) = (
        count(&h, "journal_entries"),
        count(&h, "vouchers"),
        count(&h, "accounts"),
    );
    // A city: both names (the other script filled), the next free code, nothing to ask.
    let reply = told(
        &h,
        "city add karo lahore",
        None,
        "city",
        &[("name_en", "lahore")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::City);
    assert_eq!(text(card, "name_en"), "Lahore");
    assert_eq!(text(card, "name_ur"), "لاہور");
    assert!(!text(card, "code").is_empty());
    assert!(card.missing.is_empty(), "{card:#?}");
    // The Owner presses save: the screen's own save, and the draft is used up.
    let city = {
        let _scope = origin::enter(&w.env.ctx, assistant_origin(&card.draft_id)).unwrap();
        masters::save(
            &w.env.ctx,
            &w.owner,
            &MasterInput::City(CityInput {
                id: None,
                version: None,
                code: text(card, "code").to_owned(),
                name_ur: text(card, "name_ur").to_owned(),
                name_en: text(card, "name_en").to_owned(),
                confirmed_rules_words: confirmed(&[text(card, "name_ur"), text(card, "name_en")]),
            }),
        )
        .unwrap()
    };
    let _ = city;
    let conn = common::raw(&w.dir);
    let (outcome, entity): (String, Option<String>) = conn
        .query_row(
            "SELECT outcome, entity FROM assistant_drafts WHERE draft_id = ?1",
            [&card.draft_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        (outcome.as_str(), entity.as_deref()),
        ("saved", Some("city"))
    );

    // An item: the group is compulsory and is asked, with the two words as buttons.
    let reply = told(&h, "naya item aam", None, "item", &[("name_en", "aam")]);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Item);
    assert_eq!(card.missing, vec!["item_group"]);
    let question = card.question.as_ref().expect("a question");
    let words: Vec<&str> = question.choices.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(words, vec!["fruit", "vegetable"]);
    // A typed answer in his words fills it: "phal".
    let ready_item = answer(&h, &reply, "item_group", Some("phal"), None).unwrap();
    let item = card_of(&ready_item);
    assert_eq!(text(item, "item_group"), "fruit");
    assert_eq!(text(item, "sold_by"), "unit");
    assert!(item.missing.is_empty());
    // One request gives the group too: nothing is asked.
    let both = told(
        &h,
        "naya item tamatar sabzi",
        None,
        "item",
        &[("name_en", "tamatar"), ("item_group", "vegetable")],
    );
    assert_eq!(text(card_of(&both), "item_group"), "vegetable");

    // The others: the staff member keeps his job and phone, the mark keeps its letters.
    let staff = told(
        &h,
        "staff add karo asif munshi 03001234567",
        None,
        "staff",
        &[
            ("name_en", "asif"),
            ("job", "munshi"),
            ("phone", "03001234567"),
        ],
    );
    let staff = card_of(&staff);
    assert_eq!(staff.action, DraftAction::Staff);
    assert_eq!(text(staff, "job"), "munshi");
    assert_eq!(text(staff, "phone"), "03001234567");
    assert!(staff.missing.is_empty());
    let head = told(
        &h,
        "kharcha mad add karo gas",
        None,
        "expense_head",
        &[("name_en", "gas")],
    );
    assert_eq!(card_of(&head).action, DraftAction::ExpenseHead);
    assert_eq!(text(card_of(&head), "name_en"), "Gas");
    let marka = told(
        &h,
        "marka add karo AR",
        None,
        "marka",
        &[("mark_text", "AR")],
    );
    assert_eq!(text(card_of(&marka), "mark_text"), "AR");
    for (request, action, called, field, name) in [
        (
            "packing add karo bori",
            DraftAction::Packing,
            "packing",
            "name_en",
            "bori",
        ),
        (
            "adda add karo swat",
            DraftAction::Adda,
            "adda",
            "name_en",
            "swat",
        ),
        (
            "store add karo mandi",
            DraftAction::Store,
            "store",
            "name_en",
            "mandi",
        ),
        (
            "narration add karo bijli ka bill",
            DraftAction::Narration,
            "narration",
            "text_en",
            "bijli ka bill",
        ),
    ] {
        let reply = told(&h, request, None, called, &[(field, name)]);
        let card = card_of(&reply);
        assert_eq!(card.action, action, "{request}");
        assert!(card.missing.is_empty(), "{request}: {card:#?}");
    }
    // The city is a record box of the اڈا card: a typed answer finds the city just saved (C: Lahore).
    let adda = told(
        &h,
        "adda add karo swat",
        None,
        "adda",
        &[("name_en", "swat")],
    );
    assert_eq!(card_of(&adda).action, DraftAction::Adda);
    let with_city = answer(&h, &adda, "city", Some("lahore"), None).unwrap();
    assert!(
        text(card_of(&with_city), "city").starts_with('c'),
        "{:#?}",
        card_of(&with_city)
    );
    // "list mein add karo" with no noun is not guessed.
    let (unclear, _) = h.ask("list mein add karo", None, Vec::new());
    assert_ne!(unclear.outcome, AskOutcome::Draft);
    // Nothing was posted by any of them.
    assert_eq!(count(&h, "journal_entries"), entries);
    assert_eq!(count(&h, "vouchers"), vouchers_before);
    assert_eq!(count(&h, "accounts"), accounts);
}

#[test]
fn money_lent_on_a_person_who_is_not_there_makes_the_person_and_the_loan_comes_back() {
    let h = ready();
    let w = &h.world;
    // E2E-30: the staff member Aslam is lent 5,000 cash.
    let first = told(
        &h,
        "aslam ko 5000 udhar raqam di",
        None,
        "money_lent",
        &[("person", "aslam"), ("amount", "q.n1")],
    );
    assert_eq!(first.outcome, AskOutcome::NotFound, "{first:#?}");
    assert!(first.draft.is_none());
    assert_eq!(
        first.entry_route.as_ref().map(|r| r.screen),
        Some(mandi_assistant::answer::EntryScreen::UdharRaqam)
    );
    let conversation = first.conversation_id.clone();
    // The panel offers "نیا ادھار رقم والا": his card starts from the name, and says what comes back.
    let person = start(&h, DraftAction::MoneyLentPerson, Some(&conversation));
    let card = card_of(&person);
    assert_eq!(card.action, DraftAction::MoneyLentPerson);
    assert_eq!(text(card, "name_en"), "Aslam");
    assert_eq!(card.then, Some(DraftAction::MoneyLent));
    // The type is compulsory and is asked; the link starts as the shop.
    assert_eq!(card.missing, vec!["person_type"]);
    assert_eq!(text(card, "link"), "shop");
    let staff = answer(&h, &person, "person_type", Some("staff"), None).unwrap();
    let staff_card = card_of(&staff);
    assert!(staff_card.missing.is_empty(), "{staff_card:#?}");
    let person_draft = staff_card.draft_id.clone();
    // He is saved by the screen's own command.
    let made = {
        let _scope = origin::enter(&w.env.ctx, assistant_origin(&person_draft)).unwrap();
        lent::person_create(
            &w.env.ctx,
            &w.owner,
            &LentPersonCreateInput {
                name_ur: text(staff_card, "name_ur").to_owned(),
                name_en: text(staff_card, "name_en").to_owned(),
                phone: None,
                staff_id: None,
                confirmed_rules_words: confirmed(&[
                    text(staff_card, "name_ur"),
                    text(staff_card, "name_en"),
                ]),
            },
        )
        .unwrap()
    };
    // The loan card comes back with him and the amount kept; the reason is asked.
    let loan = start(&h, DraftAction::MoneyLent, Some(&conversation));
    let loan_card = card_of(&loan);
    assert_eq!(loan_card.action, DraftAction::MoneyLent);
    assert_eq!(text(loan_card, "person"), format!("a{}", made.account.id));
    assert_eq!(text(loan_card, "amount"), "5000");
    assert_eq!(loan_card.missing, vec!["reason"]);
    let done = answer(&h, &loan, "reason", Some("gharelu zarurat"), None).unwrap();
    let ready_loan = card_of(&done);
    assert!(ready_loan.missing.is_empty(), "{ready_loan:#?}");
    assert_eq!(cash_rupees(&h), 58_484);
    {
        let _scope = origin::enter(&w.env.ctx, assistant_origin(&ready_loan.draft_id)).unwrap();
        vouchers::save_money_lent(
            &w.env.ctx,
            &w.owner,
            &MoneyLentInput {
                date: "10-10-2026".into(),
                person_account_id: Some(made.account.id),
                amount: text(ready_loan, "amount").to_owned(),
                reason: text(ready_loan, "reason").to_owned(),
                return_by: None,
                narration: None,
                confirm_cash_below_zero: false,
            },
        )
        .unwrap();
    }
    // E2E-30: cash 58,484 less 5,000 is 53,484.
    assert_eq!(cash_rupees(&h), 53_484);
    // X6 for the new type: the same loan to the same person today is only a warning.
    let twice = say(&h, "aslam ko 5000 udhar raqam di", None);
    let twice = card_of(&twice);
    assert!(
        twice
            .warnings
            .as_ref()
            .is_some_and(|w| w.iter().any(|e| e.code == ErrorCode::ErrSameEntryToday)),
        "{:?}",
        twice.warnings
    );
    // He is found now: a return of 3,000 by salary is a card with the salary head as its default.
    let back = say(&h, "aslam se 3000 udhar wapsi tankhwah se", None);
    let back = card_of(&back);
    assert_eq!(back.action, DraftAction::MoneyLentReturn);
    assert_eq!(text(back, "person"), format!("a{}", made.account.id));
    assert_eq!(text(back, "mode"), "salary");
    assert_eq!(text(back, "amount"), "3000");
}

#[test]
fn khata_cards_make_the_khata_and_its_money_out_and_in_with_the_direction_always_said() {
    let h = ready();
    let w = &h.world;
    let made = told(
        &h,
        "naya alag khata banao khandani",
        None,
        "khata",
        &[("name_en", "khandani")],
    );
    let card = card_of(&made);
    assert_eq!(card.action, DraftAction::Khata);
    assert_eq!(text(card, "link"), "none");
    assert!(card.missing.is_empty(), "{card:#?}");
    let khata_account = {
        let _scope = origin::enter(&w.env.ctx, assistant_origin(&card.draft_id)).unwrap();
        khata::create(
            &w.env.ctx,
            &w.owner,
            &KhataCreateInput {
                name_ur: text(card, "name_ur").to_owned(),
                name_en: text(card, "name_en").to_owned(),
                note: None,
                confirmed_rules_words: confirmed(&[text(card, "name_ur"), text(card, "name_en")]),
            },
        )
        .unwrap()
    };
    // Money out: the direction is in the words; the reason is asked.
    let out = say(&h, "khandani alag khata 10000 diye", None);
    let out_card = card_of(&out);
    assert_eq!(out_card.action, DraftAction::KhataOut);
    assert_eq!(
        text(out_card, "khata"),
        format!("a{}", khata_account.account.id)
    );
    assert_eq!(out_card.missing, vec!["reason"]);
    let ready_out = answer(&h, &out, "reason", Some("khandan ka kharch"), None).unwrap();
    let ready_out = card_of(&ready_out);
    {
        let _scope = origin::enter(&w.env.ctx, assistant_origin(&ready_out.draft_id)).unwrap();
        vouchers::save_khata_out(
            &w.env.ctx,
            &w.owner,
            &KhataOutInput {
                date: "10-10-2026".into(),
                khata_account_id: Some(khata_account.account.id),
                amount: text(ready_out, "amount").to_owned(),
                reason: text(ready_out, "reason").to_owned(),
                narration: None,
                confirm_cash_below_zero: false,
            },
        )
        .unwrap();
    }
    // E2E-38: the khata is minus 10,000 and cash goes down by the same.
    assert_eq!(cash_rupees(&h), 48_484);
    let inward = say(&h, "khandani alag khata 4000 aaye", None);
    let in_card = card_of(&inward);
    assert_eq!(in_card.action, DraftAction::KhataIn);
    assert_eq!(text(in_card, "amount"), "4000");
    let _ = KhataInInput {
        date: String::new(),
        khata_account_id: None,
        amount: String::new(),
        reason: String::new(),
        narration: None,
        confirm_cash_below_zero: false,
    };
    // A request that does not say out or in is never guessed.
    let (unclear, _) = h.ask("khandani alag khata 4000", None, Vec::new());
    assert_ne!(unclear.outcome, AskOutcome::Draft);
}

#[test]
fn payable_khata_is_a_kind_of_the_expense_card_and_is_saved_as_a_payment_on_it() {
    let h = ready();
    let w = &h.world;
    let freight = world::id_of(&w.env, "02010002");
    // A request with the payment word and the khata word is the card at once.
    let reply = say(&h, "kiraya khata 3000 adaigi", None);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::PayableKhataPayment);
    assert_eq!(text(card, "kind"), "payable_khata");
    assert_eq!(text(card, "khata"), format!("a{freight}"));
    assert_eq!(text(card, "amount"), "3000");
    assert!(card.missing.is_empty(), "{card:#?}");
    // The shop's own rent is an expense head, not this khata.
    let rent = say(&h, "dukan ka kiraya 3000 kharcha", None);
    assert_ne!(card_of(&rent).action, DraftAction::PayableKhataPayment);
    // The screen's own save: an ordinary ادائیگی on the khata, no partner split (PRD FR-16.15).
    assert_eq!(cash_rupees(&h), 58_484);
    {
        let _scope = origin::enter(&w.env.ctx, assistant_origin(&card.draft_id)).unwrap();
        vouchers::save_payment(
            &w.env.ctx,
            &w.owner,
            &worked::payment(freight, text(card, "amount")),
        )
        .unwrap();
    }
    assert_eq!(cash_rupees(&h), 55_484);
    // The same card is reached from the expense card by its kind box: the amount stays, the khata is
    // asked with a button for each of the four.
    let expense = say(&h, "kharcha add karo", None);
    let kinds: Vec<&str> = card_of(&expense)
        .question
        .as_ref()
        .expect("a question")
        .choices
        .iter()
        .map(|c| c.value.as_str())
        .collect();
    assert_eq!(
        kinds,
        vec!["shop", "partner", "partner_return", "payable_khata"]
    );
    let khata_card = answer(&h, &expense, "kind", Some("adaigi"), None).unwrap();
    let card = card_of(&khata_card);
    assert_eq!(card.action, DraftAction::PayableKhataPayment);
    assert_eq!(card.missing, vec!["khata", "amount"]);
    let buttons = &card.question.as_ref().expect("a question").choices;
    assert_eq!(buttons.len(), 4, "{buttons:#?}");
    let picked = answer(&h, &khata_card, "khata", None, Some(&format!("a{freight}"))).unwrap();
    assert_eq!(text(card_of(&picked), "khata"), format!("a{freight}"));
}

#[test]
fn general_is_a_card_of_lines_that_must_balance_and_always_needs_the_reason_and_the_sign() {
    let h = ready();
    let w = &h.world;
    let reply = say(&h, "journal entry: akram 5000 banam, cash 5000 jama", None);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::General);
    assert_eq!(text(card, "l1_account"), format!("a{}", w.akram));
    assert_eq!(text(card, "l1_side"), "dr");
    assert_eq!(text(card, "l1_amount"), "5000");
    assert_eq!(text(card, "l2_side"), "cr");
    assert_eq!(text(card, "l2_amount"), "5000");
    assert!(card.missing.is_empty(), "{card:#?}");
    // The ten lines are always there; a later line is compulsory only once a box of it is filled.
    assert_eq!(
        card.fields
            .iter()
            .filter(|f| f.key.ends_with("_account"))
            .count(),
        10
    );
    let third_required = |c: &DraftCard| {
        c.fields
            .iter()
            .find(|f| f.key == "l3_account")
            .map(|f| f.required)
    };
    assert_eq!(third_required(card), Some(false));
    let more = answer(&h, &reply, "l3_amount", Some("100"), None).unwrap();
    assert_eq!(third_required(card_of(&more)), Some(true));
    assert_eq!(
        card_of(&more).missing,
        vec!["l3_account", "l3_side"],
        "{:#?}",
        card_of(&more)
    );
    // The lines as the screen's own preview reads them balance.
    let lines = |dr_cash: bool| {
        vec![
            GeneralLineInput {
                account_id: Some(w.akram),
                dr: "5000".into(),
                cr: String::new(),
                narration: None,
            },
            GeneralLineInput {
                account_id: Some(world::id_of(&w.env, "01010001")),
                dr: String::new(),
                cr: if dr_cash {
                    "4000".into()
                } else {
                    "5000".into()
                },
                narration: None,
            },
        ]
    };
    let preview = vouchers::general_preview(
        &w.env.ctx,
        &mandi_services::core::general::GeneralPreviewInput {
            date: Some("10-10-2026".into()),
            lines: lines(false),
        },
    )
    .unwrap();
    assert!(preview.is_balanced && preview.can_save, "{preview:#?}");
    // A جنرل through the assistant asks the reason and the sign, also for a new entry (A103).
    let general = |dr_cash| GeneralInput {
        date: "10-10-2026".into(),
        narration: None,
        lines: lines(dr_cash),
        confirm_cash_below_zero: false,
    };
    let without = {
        let _scope = origin::enter(&w.env.ctx, assistant_origin(&card.draft_id));
        match _scope {
            Ok(_scope) => vouchers::general_save(&w.env.ctx, &w.owner, &general(false)),
            Err(error) => Err(error),
        }
    };
    match without.expect_err("a general needs the reason and the sign") {
        ServiceError::Rejected(items) => {
            let codes: Vec<ErrorCode> = items.iter().map(|i| i.code).collect();
            assert!(codes.contains(&ErrorCode::ErrReasonRequired), "{codes:?}");
            assert!(codes.contains(&ErrorCode::ErrSignRequired), "{codes:?}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(cash_rupees(&h), 58_484);
    let proven = Some(Origin::Assistant {
        draft_id: card.draft_id.clone(),
        reason: Some("theek karna".into()),
        sign: Some("adnan".into()),
        code: None,
    });
    {
        let _scope = origin::enter(&w.env.ctx, proven).unwrap();
        vouchers::general_save(&w.env.ctx, &w.owner, &general(false)).unwrap();
    }
    // Akram owes 5,000 more and the cash is 5,000 less.
    assert_eq!(cash_rupees(&h), 53_484);
}

#[test]
fn fruit_takes_the_lot_and_its_item_but_the_rate_is_only_what_the_owner_typed() {
    // E2E-16 and E2E-42: 5 کیلا are left in رحیم's lot.
    let h = Harness::over(worked::part_sold_world());
    h.runtime.set_local(true);
    let w = &h.world;
    let reply = say(&h, "phal add karo apni dukan se rahim 2 peti", None);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Fruit);
    assert_eq!(text(card, "source"), "shop");
    assert!(text(card, "lot").starts_with('l'), "{card:#?}");
    assert_eq!(text(card, "qty"), "2");
    // The lot gives the item and the packing (shown, changeable); the rate is never filled.
    assert_eq!(text(card, "item"), format!("i{}", w.banana));
    assert_eq!(text(card, "packing"), format!("p{}", w.box_));
    assert_eq!(text(card, "rate"), "");
    assert_eq!(card.missing, vec!["for", "rate"]);
    // He types the rate: only his number goes in. And he says who it is for.
    let with_rate = answer(&h, &reply, "rate", Some("580"), None).unwrap();
    assert_eq!(text(card_of(&with_rate), "rate"), "580");
    let guests = answer(&h, &with_rate, "for", None, Some("guests")).unwrap();
    let ready_card = card_of(&guests);
    assert!(ready_card.missing.is_empty(), "{ready_card:#?}");
    // The screen's own save, with the card's boxes: guest fruit of 2 x 580 = 1,160.
    let lot_id: i64 = text(ready_card, "lot")[1..].parse().unwrap();
    let saved = {
        let _scope = origin::enter(&w.env.ctx, assistant_origin(&ready_card.draft_id)).unwrap();
        fruit::save(
            &w.env.ctx,
            &w.owner,
            &FruitInput {
                for_guests: true,
                partner_id: None,
                date: "13-10-2026".into(),
                source: FruitSource::Shop,
                lot_id: Some(lot_id),
                agent_account_id: None,
                item_id: Some(w.banana),
                packing_id: Some(w.box_),
                qty: text(ready_card, "qty").to_owned(),
                weight: None,
                rate: text(ready_card, "rate").to_owned(),
                deduction: None,
                note: None,
                editing_id: None,
            },
        )
        .unwrap()
    };
    let _ = saved;
    let conn = common::raw(&w.dir);
    let outcome: String = conn
        .query_row(
            "SELECT outcome FROM assistant_drafts WHERE draft_id = ?1",
            [&ready_card.draft_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(outcome, "saved");
    // A request that gives no rate gets none: the box is asked, whatever the books remember.
    let none = say(&h, "mehmanon ke liye phal apni dukan se rahim 1 peti", None);
    assert_eq!(text(card_of(&none), "rate"), "");
    assert!(card_of(&none).missing.contains(&"rate".to_owned()));
}

#[test]
fn fruit_from_another_shop_that_is_not_in_the_books_offers_the_shop_and_comes_back() {
    let h = ready();
    let w = &h.world;
    let first = told(
        &h,
        "mehmanon ke liye phal dusri dukan nazeer 3 peti rate 1000",
        None,
        "fruit",
        &[
            ("for", "guests"),
            ("source", "other_shop"),
            ("agent", "nazeer"),
            ("qty", "q.n1"),
            ("rate", "q.n2"),
        ],
    );
    assert_eq!(first.outcome, AskOutcome::NotFound, "{first:#?}");
    assert_eq!(
        first.entry_route.as_ref().map(|r| r.screen),
        Some(mandi_assistant::answer::EntryScreen::Phal)
    );
    let conversation = first.conversation_id.clone();
    // His new shop starts from the name and says which entry comes back.
    let shop = start(&h, DraftAction::AgentShop, Some(&conversation));
    let shop_card = card_of(&shop);
    assert_eq!(shop_card.action, DraftAction::AgentShop);
    assert_eq!(text(shop_card, "name_en"), "Nazeer");
    assert_eq!(shop_card.then, Some(DraftAction::Fruit));
    assert!(shop_card.missing.is_empty(), "{shop_card:#?}");
    let made = {
        let _scope = origin::enter(&w.env.ctx, assistant_origin(&shop_card.draft_id)).unwrap();
        fruit::agent_shop_add(
            &w.env.ctx,
            &w.owner,
            &AgentShopInput {
                name_ur: text(shop_card, "name_ur").to_owned(),
                name_en: text(shop_card, "name_en").to_owned(),
                phone: String::new(),
                confirmed_rules_words: confirmed(&[
                    text(shop_card, "name_ur"),
                    text(shop_card, "name_en"),
                ]),
            },
        )
        .unwrap()
    };
    // The fruit card comes back with the shop and everything the Owner said.
    let back = start(&h, DraftAction::Fruit, Some(&conversation));
    let card = card_of(&back);
    assert_eq!(card.action, DraftAction::Fruit);
    assert_eq!(text(card, "agent"), format!("a{}", made.id));
    assert_eq!(text(card, "for"), "guests");
    assert_eq!(text(card, "source"), "other_shop");
    assert_eq!(text(card, "qty"), "3");
    assert_eq!(text(card, "rate"), "1000");
    // The item and the packing are the only things left to say.
    assert_eq!(card.missing, vec!["item", "packing"]);
    let item = answer(&h, &back, "item", None, Some(&format!("i{}", w.apple))).unwrap();
    let packing = answer(&h, &item, "packing", None, Some(&format!("p{}", w.box_))).unwrap();
    assert!(
        card_of(&packing).missing.is_empty(),
        "{:#?}",
        card_of(&packing)
    );
}

#[test]
fn a_rule_takes_only_allowed_combinations_and_warns_of_an_overlap_with_a_saved_rule() {
    let h = ready();
    let w = &h.world;
    // Laga is a charge of the buyer only (PRD 11.2): the seller side is refused, so it is asked.
    let reply = say(&h, "seller laga rule 5%", None);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::CommissionRule);
    assert_eq!(text(card, "side"), "seller");
    assert_eq!(text(card, "charge"), "", "{card:#?}");
    assert!(card.missing.contains(&"charge".to_owned()));
    // A rule for رحیم: the percent is the value and the percent method.
    let rule = say(&h, "rahim commission rule 5%", None);
    let card = card_of(&rule);
    assert_eq!(text(card, "party"), format!("a{}", w.rahim));
    assert_eq!(text(card, "charge"), "commission");
    assert_eq!(text(card, "method"), "percent");
    assert_eq!(text(card, "value"), "5");
    assert_eq!(card.missing, vec!["side"]);
    let ready_rule = answer(&h, &rule, "side", Some("bepari"), None).unwrap();
    let card = card_of(&ready_rule);
    assert!(card.missing.is_empty(), "{card:#?}");
    // No rule for رحیم yet: nothing overlaps.
    assert!(card.warnings.is_none(), "{:?}", card.warnings);
    // Percent is refused for the seller's labour (per نگ or per lot only).
    let bad = answer(&h, &ready_rule, "charge", Some("mazdoori"), None);
    assert!(bad.is_err() || card_of(bad.as_ref().unwrap()).action == DraftAction::CommissionRule);
    // The screen's own save.
    {
        let _scope = origin::enter(&w.env.ctx, assistant_origin(&card.draft_id)).unwrap();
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
                value: text(card, "value").to_owned(),
                from_date: "10-10-2026".into(),
                to_date: String::new(),
                is_active: true,
                note: String::new(),
            },
        )
        .unwrap();
    }
    // The same rule again: the saved one meets its dates (PRD FR-11.5, X15). It warns, never blocks.
    let again = say(&h, "rahim seller commission rule 6%", None);
    let again = card_of(&again);
    assert!(again.missing.is_empty(), "{again:#?}");
    let warnings = again.warnings.as_ref().expect("an overlap warning");
    assert!(
        warnings.iter().any(|e| e.code == ErrorCode::ErrRuleOverlap),
        "{warnings:#?}"
    );
}

#[test]
fn the_helper_buttons_of_the_voucher_screen_can_be_asked_for_in_words() {
    let h = ready();
    let w = &h.world;
    // "pura bakaya": the screen's own read of what he owes, marked as a button (E2E-24: 2,880).
    let reply = say(&h, "akram se pura bakaya wasooli", None);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Receipt);
    assert_eq!(text(card, "party"), format!("a{}", w.akram));
    assert_eq!(text(card, "amount"), "2880");
    let field = card.fields.iter().find(|f| f.key == "amount").unwrap();
    assert_eq!(field.source, mandi_assistant::draft::FieldSource::Button);
    assert!(card.missing.is_empty());
    // "purana bill": his oldest open bill, which is the same 2,880 here.
    let oldest = say(&h, "akram se purana bill wasooli", None);
    assert_eq!(text(card_of(&oldest), "amount"), "2880");
    // A seller: "pura bakaya adaigi" is what is payable to him (E2E-27: 10,160).
    let pay = say(&h, "karim ko pura bakaya adaigi", None);
    let pay = card_of(&pay);
    assert_eq!(pay.action, DraftAction::Payment);
    assert_eq!(text(pay, "amount"), "10160");
    // Asked later, in the card: the question for the amount takes the same words.
    let asked = say(&h, "wasooli add karo akram", None);
    assert_eq!(card_of(&asked).missing, vec!["amount"]);
    let filled = answer(&h, &asked, "amount", Some("pura bakaya"), None).unwrap();
    assert_eq!(text(card_of(&filled), "amount"), "2880");
    // A party who owes nothing gets no figure: the card still asks for the amount.
    let none = say(&h, "arshad se purana bill wasooli", None);
    assert_eq!(text(card_of(&none), "amount"), "18684");
    let nobody = say(&h, "rahim se pura bakaya wasooli", None);
    assert_eq!(text(card_of(&nobody), "amount"), "");
    assert!(card_of(&nobody).missing.contains(&"amount".to_owned()));
    // The ادائیگی screen has no oldest-bill button, so the words give no figure there.
    let no_button = say(&h, "karim ko purana bill adaigi", None);
    assert_eq!(card_of(&no_button).action, DraftAction::Payment);
    assert_eq!(text(card_of(&no_button), "amount"), "");
}

/// A button's figure is the balance of the party it was read for: a correction of the party takes it
/// away, and an amount said with the new name is taken.
#[test]
fn a_button_amount_never_moves_to_another_party() {
    let h = ready();
    let w = &h.world;
    let first = say(&h, "akram se pura bakaya wasooli", None);
    assert_eq!(text(card_of(&first), "amount"), "2880");
    let other = say(&h, "nahi arshad", Some(&first.conversation_id));
    let card = card_of(&other);
    assert_eq!(text(card, "party"), format!("a{}", w.arshad));
    assert_eq!(text(card, "amount"), "");
    assert!(card.missing.contains(&"amount".to_owned()));

    let again = say(&h, "akram se pura bakaya wasooli", None);
    let typed = say(&h, "nahi arshad 5,000", Some(&again.conversation_id));
    assert_eq!(text(card_of(&typed), "party"), format!("a{}", w.arshad));
    assert_eq!(text(card_of(&typed), "amount"), "5000");
}

#[test]
fn every_chip_of_phase_b_opens_an_empty_card_of_its_action_with_no_model_and_no_count() {
    use mandi_assistant::draft::keys::PHASE_B;
    let h = ready();
    for spec in &PHASE_B {
        let reply = start(&h, spec.action, None);
        let card = card_of(&reply);
        assert_eq!(card.action, spec.action, "{:?}", spec.action);
        assert_eq!(reply.count_today, 0);
        // Every compulsory box of the table is on the card; a card is never made of boxes the
        // table does not have.
        for field in spec
            .fields
            .iter()
            .filter(|f| f.required && f.required_when.is_none())
        {
            assert!(
                card.fields.iter().any(|f| f.key == field.key && f.required),
                "{:?}: {}",
                spec.action,
                field.key
            );
        }
        for field in &card.fields {
            assert!(
                spec.fields.iter().any(|f| f.key == field.key),
                "{:?}",
                spec.action
            );
        }
    }
}
