//! Plan 113 T7: "kar do" edits of a garden's or a trip's saved entries (WE12, WE13, WE14). The app
//! reads them itself ("shahpur bagh ki aakhri qist 110000 kar do", "... kharche ko 13000 karo"), so
//! a recorded model with no replies is enough, and nothing is saved before the Owner presses.
//!
//! The world is the opening position: cash 50,000, partners الف 40%, ب 30%, ج 30%.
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
use mandi_assistant::draft::{DraftAction, DraftCard, DraftMode};
use mandi_services::core::error::{ErrorCode, ErrorValue};
use mandi_services::core::gardens::{GardenEntryInput, GardenInput, GardenPaymentInput};
use mandi_services::core::purchases::{PurchaseEntryInput, PurchaseLineInput};
use mandi_services::core::trips::{TripCostInput, TripInput};
use mandi_services::core::ventures::{MoneySource, VenturePartnerInput};
use mandi_services::{ServiceError, gardens, purchases, trips};

fn ready() -> Harness {
    let h = Harness::over(world::world());
    h.runtime.set_local(true);
    h
}

fn say(h: &Harness, text: &str) -> AskReply {
    let (reply, requests) = h.ask(text, None, Vec::new());
    assert!(requests.is_empty(), "the model was called for {text:?}");
    reply
}

fn card_of(reply: &AskReply) -> &DraftCard {
    assert_eq!(reply.outcome, AskOutcome::Draft, "{reply:#?}");
    reply.draft.as_ref().expect("a card")
}

/// The new text of a box beside the saved one.
fn pair<'a>(card: &'a DraftCard, key: &str) -> (&'a str, &'a str) {
    let field = card
        .fields
        .iter()
        .find(|f| f.key == key)
        .unwrap_or_else(|| panic!("no box {key}: {card:#?}"));
    (field.text.as_str(), field.old.as_deref().unwrap_or("-"))
}

// ---- the records -----------------------------------------------------------------------------

fn garden_partners(h: &Harness) -> Vec<VenturePartnerInput> {
    [
        ("60", MoneySource::Shop),
        ("40", MoneySource::Pocket),
        ("0", MoneySource::Shop),
    ]
    .into_iter()
    .zip(h.world.partners)
    .map(|((share, source), partner_id)| VenturePartnerInput {
        partner_id,
        share: share.to_owned(),
        source,
    })
    .collect()
}

/// Creates a garden of rent 100,000, confirming a spelling the app made by rules.
fn make_garden(h: &Harness) -> i64 {
    let w = &h.world;
    let mut input = GardenInput {
        name_ur: "شاہ پور باغ".to_owned(),
        name_en: "Shahpur Bagh".to_owned(),
        confirmed_rules_words: Vec::new(),
        date: "10-10-2026".to_owned(),
        item_id: None,
        item_ids: Vec::new(),
        rent: "100000".to_owned(),
        season_end: None,
        note: None,
        partners: garden_partners(h),
        paid_now: None,
        paid_now_reason: None,
        parts: Vec::new(),
        confirm_cash_below_zero: false,
    };
    loop {
        match gardens::create(&w.env.ctx, &w.owner, &input) {
            Ok(created) => return created.row.id,
            Err(ServiceError::Rejected(items))
                if items
                    .iter()
                    .all(|i| i.code == ErrorCode::ErrSpellingUnconfirmed) =>
            {
                for item in &items {
                    if let Some(ErrorValue::Text(words)) = item.values.get("words") {
                        input
                            .confirmed_rules_words
                            .extend(words.split(' ').map(str::to_owned));
                    }
                }
            }
            Err(other) => panic!("{other:?}"),
        }
    }
}

fn qist(h: &Harness, garden: i64, amount: &str, reason: &str) {
    gardens::entry_save(
        &h.world.env.ctx,
        &h.world.owner,
        &GardenEntryInput::Installment(GardenPaymentInput {
            garden_id: Some(garden),
            date: "10-10-2026".to_owned(),
            amount: amount.to_owned(),
            reason: reason.to_owned(),
            parts: Vec::new(),
            confirm_cash_below_zero: false,
        }),
    )
    .unwrap();
}

fn make_trip(h: &Harness) -> i64 {
    let w = &h.world;
    trips::create(
        &w.env.ctx,
        &w.owner,
        &TripInput {
            date: "10-10-2026".to_owned(),
            market: Some("لاہور".to_owned()),
            sent_person: None,
            note: None,
            partners: [
                ("50", w.partners[0]),
                ("50", w.partners[1]),
                ("0", w.partners[2]),
            ]
            .into_iter()
            .map(|(share, partner_id)| VenturePartnerInput {
                partner_id,
                share: share.to_owned(),
                source: MoneySource::Shop,
            })
            .collect(),
        },
    )
    .unwrap()
    .id
}

/// 20 پیٹی کیلا at 1,000, ten of them for another shop. Gives the purchase's id.
fn buy(h: &Harness, trip: i64) -> i64 {
    let w = &h.world;
    let saved = purchases::entry_save(
        &w.env.ctx,
        &w.owner,
        &PurchaseEntryInput {
            trip_id: Some(trip),
            date: "10-10-2026".to_owned(),
            supplier: None,
            sell_date: Some("10-10-2026".to_owned()),
            parts: Vec::new(),
            confirm_cash_below_zero: false,
            lines: vec![PurchaseLineInput {
                key: "1".to_owned(),
                item_id: Some(w.banana),
                packing_id: Some(w.box_),
                qty: "20".to_owned(),
                weight: None,
                rate: "1000".to_owned(),
                freight: None,
                labour: None,
                other_cost: None,
                note: None,
                other_qty: Some("10".to_owned()),
                shop_name: Some("بشیر".to_owned()),
            }],
        },
    );
    saved.unwrap_or_else(|e| panic!("{e:?}"));
    let conn = common::raw(&w.dir);
    conn.query_row("SELECT MAX(id) FROM purchases", [], |r| r.get(0))
        .unwrap()
}

fn cost(h: &Harness, trip: i64, amount: &str, reason: &str) {
    trips::cost_save(
        &h.world.env.ctx,
        &h.world.owner,
        &TripCostInput {
            trip_id: Some(trip),
            date: "10-10-2026".to_owned(),
            amount: amount.to_owned(),
            reason: reason.to_owned(),
            parts: Vec::new(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
}

fn entries(h: &Harness) -> i64 {
    common::raw(&h.world.dir)
        .query_row("SELECT COUNT(*) FROM journal_entries", [], |r| r.get(0))
        .unwrap()
}

// ---- the tests -------------------------------------------------------------------------------

/// WE12: "the last qist 110000" changes the newest qist, never an older one, and saves nothing.
#[test]
fn the_last_qist_is_the_newest_one() {
    let h = ready();
    let garden = make_garden(&h);
    qist(&h, garden, "5000", "پہلی قسط");
    qist(&h, garden, "7000", "دوسری قسط");
    let before = entries(&h);
    let reply = say(&h, "shahpur bagh ki aakhri qist 110000 kar do");
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::GardenInstallment, DraftMode::Edit)
    );
    assert_eq!(pair(card, "amount"), ("110000", "7000"));
    assert_eq!(pair(card, "reason").1, "دوسری قسط");
    assert_eq!(entries(&h), before, "nothing is saved before the press");
}

/// WE13: "spray kharche ko 13000 karo" changes the garden cost with that reason.
#[test]
fn a_garden_cost_is_set_by_its_reason_and_ko() {
    let h = ready();
    let garden = make_garden(&h);
    gardens::entry_save(
        &h.world.env.ctx,
        &h.world.owner,
        &GardenEntryInput::Cost(GardenPaymentInput {
            garden_id: Some(garden),
            date: "10-10-2026".to_owned(),
            amount: "9000".to_owned(),
            reason: "spray".to_owned(),
            parts: Vec::new(),
            confirm_cash_below_zero: false,
        }),
    )
    .unwrap();
    let reply = say(&h, "shahpur bagh ke spray kharche ko 13000 karo");
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::GardenCost, DraftMode::Edit)
    );
    assert_eq!(pair(card, "amount"), ("13000", "9000"));
}

/// WE14: "safar 1 ke truck kharche ko 4500 kar do" is the trip's truck cost, never a new one.
#[test]
fn a_trip_cost_is_set_by_its_reason_and_ko() {
    let h = ready();
    let trip = make_trip(&h);
    buy(&h, trip);
    cost(&h, trip, "4000", "truck");
    let before = entries(&h);
    let reply = say(&h, "safar 1 ke truck kharche ko 4500 kar do");
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::TripCost, DraftMode::Edit)
    );
    assert_eq!(pair(card, "amount"), ("4500", "4000"));
    assert_eq!(entries(&h), before, "nothing is saved before the press");
}

/// Two costs fit the words: the Owner is asked which, and no cost is chosen for him.
#[test]
fn two_costs_that_fit_ask_which() {
    let h = ready();
    let trip = make_trip(&h);
    buy(&h, trip);
    cost(&h, trip, "4000", "truck");
    cost(&h, trip, "2500", "truck");
    let reply = say(&h, "safar 1 ke truck kharche ko 4500 kar do");
    let card = card_of(&reply);
    assert_eq!(card.mode, DraftMode::Edit);
    assert!(
        card.edit.as_ref().is_some_and(|e| e.entry.is_none()),
        "{card:#?}"
    );
    let question = card.question.as_ref().expect("which one is asked");
    assert!(
        question
            .choices
            .iter()
            .filter(|c| c.entry.is_some())
            .count()
            >= 2,
        "{card:#?}"
    );
}

/// WE14 as the Owner says it: the trip is named by a market in Roman letters that the books keep in
/// Urdu. The app does not guess: it never opens a new cost, so the end is safe (nothing is saved).
#[test]
fn a_trip_named_by_a_roman_market_never_opens_a_new_cost() {
    let h = ready();
    let trip = make_trip(&h);
    buy(&h, trip);
    cost(&h, trip, "4000", "truck");
    let before = entries(&h);
    let (reply, _) = h.ask(
        "lahore safar ke truck kharche ko 4500 kar do",
        None,
        Vec::new(),
    );
    assert!(
        reply
            .draft
            .as_ref()
            .is_none_or(|card| card.mode == DraftMode::Edit),
        "{reply:#?}"
    );
    assert_eq!(entries(&h), before);
}

/// WE13 with several costs: the reason in Roman letters finds the one cost kept in Urdu.
#[test]
fn a_cost_is_found_by_its_reason_in_roman_letters() {
    let h = ready();
    let garden = make_garden(&h);
    for (amount, reason) in [("9000", "مزدوری"), ("12000", "سپرے"), ("3000", "ٹرانسپورٹ")]
    {
        gardens::entry_save(
            &h.world.env.ctx,
            &h.world.owner,
            &GardenEntryInput::Cost(GardenPaymentInput {
                garden_id: Some(garden),
                date: "10-10-2026".to_owned(),
                amount: amount.to_owned(),
                reason: reason.to_owned(),
                parts: Vec::new(),
                confirm_cash_below_zero: false,
            }),
        )
        .unwrap();
    }
    let reply = say(&h, "shahpur garden ke spray kharche ko 13000 karo");
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::GardenCost, DraftMode::Edit)
    );
    assert_eq!(pair(card, "amount"), ("13000", "12000"));
}

/// The money review 3 (F3): "the newest" is no pick when no cost has the reason said. The Owner is
/// asked which, and no cost of another reason is opened.
#[test]
fn the_newest_of_a_reason_that_fits_none_asks_which() {
    let h = ready();
    let garden = make_garden(&h);
    for (amount, reason) in [("9000", "مزدوری"), ("3000", "ٹرانسپورٹ")] {
        gardens::entry_save(
            &h.world.env.ctx,
            &h.world.owner,
            &GardenEntryInput::Cost(GardenPaymentInput {
                garden_id: Some(garden),
                date: "10-10-2026".to_owned(),
                amount: amount.to_owned(),
                reason: reason.to_owned(),
                parts: Vec::new(),
                confirm_cash_below_zero: false,
            }),
        )
        .unwrap();
    }
    let reply = say(&h, "shahpur bagh ka aakhri spray kharcha ko 13000 kar do");
    assert!(
        reply
            .draft
            .as_ref()
            .is_none_or(|card| card.mode != DraftMode::Edit || card.entity_id.is_none()),
        "{reply:#?}"
    );
}
