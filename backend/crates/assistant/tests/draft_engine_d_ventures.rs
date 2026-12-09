//! Plan 113 T6, D3 (PRD FR-7.95, FR-7.70, FR-12.41, FR-12.51): edits of garden and market trip records
//! through the panel. Every request is read by the app itself, so a recorded model with NO replies is
//! enough. A test then sends the card's boxes to the screen's own edit command with origin assistant,
//! a reason and the sign, as the panel does, and checks the books.
//!
//! The world is the opening position: cash 50,000, partners الف 40%, ب 30%, ج 30%. A garden's shares
//! here are الف 60 from the shop and ب 40 from his pocket.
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
use mandi_assistant::draft::{AssistantDraftAnswerInput, DraftAction, DraftCard, DraftMode};
use mandi_assistant::step::AssistantStep;
use mandi_services::core::arrivals::{ArrivalEntryInput, ArrivalInput, ArrivalLineInput};
use mandi_services::core::edit::{
    GardenArrivalEditInput, GardenEntryEditInput, GardenHeaderEditInput, PurchaseEditInput,
    TripCostEditInput,
};
use mandi_services::core::error::{ErrorCode, ErrorValue};
use mandi_services::core::gardens::{
    GardenEntryInput, GardenGetInput, GardenInput, GardenPaymentInput,
};
use mandi_services::core::origin::Origin;
use mandi_services::core::purchases::{
    PurchaseEntryInput, PurchaseGetInput, PurchaseInput, PurchaseLineInput,
};
use mandi_services::core::trips::{OtherSaleInput, TripCostInput, TripInput};
use mandi_services::core::ventures::{EntryPartInput, MoneySource, VenturePartnerInput};
use mandi_services::{ServiceError, cash, edit, gardens, origin, purchases, trips};

// ---- the panel -------------------------------------------------------------------------------

fn ready() -> Harness {
    let h = Harness::over(world::world());
    h.runtime.set_local(true);
    h
}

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

fn has(card: &DraftCard, key: &str) -> bool {
    card.fields.iter().any(|f| f.key == key)
}

fn text<'a>(card: &'a DraftCard, key: &str) -> &'a str {
    card.fields
        .iter()
        .find(|f| f.key == key)
        .map_or("", |f| f.text.as_str())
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

fn id_in(card: &DraftCard, key: &str) -> i64 {
    text(card, key)
        .get(1..)
        .and_then(|id| id.parse().ok())
        .unwrap_or_else(|| panic!("no record in {key}: {card:#?}"))
}

/// A date box (`YYYY-MM-DD`) as the screen types it (`DD-MM-YYYY`).
fn date(card: &DraftCard, key: &str) -> String {
    let mut parts = text(card, key).split('-');
    let (year, month, day) = (parts.next(), parts.next(), parts.next());
    format!("{}-{}-{}", day.unwrap(), month.unwrap(), year.unwrap())
}

fn optional(card: &DraftCard, key: &str) -> Option<String> {
    let value = text(card, key);
    (!value.is_empty()).then(|| value.to_owned())
}

fn parts(card: &DraftCard) -> Vec<EntryPartInput> {
    (1..=10)
        .filter(|n| has(card, &format!("p{n}_partner")))
        .map(|n| EntryPartInput {
            partner_id: id_in(card, &format!("p{n}_partner")),
            source: if text(card, &format!("p{n}_source")) == "pocket" {
                MoneySource::Pocket
            } else {
                MoneySource::Shop
            },
        })
        .collect()
}

/// Runs the screen's edit command as the panel does: marked with the draft, the reason and the sign.
fn saved<T>(h: &Harness, card: &DraftCard, save: impl FnOnce() -> Result<T, ServiceError>) -> T {
    let result = {
        let _scope = origin::enter(
            &h.world.env.ctx,
            Some(Origin::Assistant {
                draft_id: card.draft_id.clone(),
                reason: Some("رقم غلط تھی".to_owned()),
                sign: Some("adnan".to_owned()),
                code: None,
            }),
        )
        .unwrap();
        save()
    };
    result.unwrap_or_else(|e| panic!("{e:?}"))
}

fn cash_rupees(h: &Harness) -> i64 {
    let conn = common::raw(&h.world.dir);
    world::r(cash::cash_in_hand(&conn).unwrap())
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

// ---- the tests -------------------------------------------------------------------------------

#[test]
fn a_qist_is_edited_with_the_reason_and_the_sign() {
    let h = ready();
    let garden = make_garden(&h);
    qist(&h, garden, "5000", "پہلی قسط");
    // الف 60% of 5,000 from the shop.
    assert_eq!(cash_rupees(&h), 47_000);

    let reply = say(&h, "شاہ پور باغ کی قسط 5000 کی جگہ 6000 کر دو");
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::GardenInstallment, DraftMode::Edit)
    );
    assert_eq!(pair(card, "amount"), ("6000", "5000"));
    assert_eq!(pair(card, "reason"), ("پہلی قسط", "پہلی قسط"));
    assert_eq!(text(card, "garden"), format!("g{garden}"));
    assert_eq!(
        (text(card, "p1_source"), text(card, "p2_source")),
        ("shop", "pocket")
    );
    assert!(!has(card, "p3_partner"));
    // The entry never warns against itself.
    assert_eq!(card.warnings, None);
    assert_eq!(cash_rupees(&h), 47_000, "nothing is saved before the press");

    let edit = card.edit.as_ref().expect("the entry");
    let input = GardenEntryEditInput {
        id: card.entity_id.expect("the entry's id"),
        version: edit.version,
        entry: GardenEntryInput::Installment(GardenPaymentInput {
            garden_id: Some(id_in(card, "garden")),
            date: date(card, "date"),
            amount: text(card, "amount").to_owned(),
            reason: text(card, "reason").to_owned(),
            parts: parts(card),
            confirm_cash_below_zero: false,
        }),
        reason: "رقم غلط تھی".to_owned(),
        confirm_cash_below_zero: false,
    };
    saved(&h, card, || {
        edit::garden_entry_save(&h.world.env.ctx, &h.world.owner, &input)
    });
    // 60% of 6,000.
    assert_eq!(cash_rupees(&h), 46_400);
}

#[test]
fn the_rent_relief_is_a_header_edit_that_posts_nothing() {
    let h = ready();
    let garden = make_garden(&h);
    let reply = say(&h, "شاہ پور باغ کا ٹھیکہ 90 ہزار کر دو");
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::GardenNew, DraftMode::Edit)
    );
    assert_eq!(pair(card, "rent"), ("90000", "100000"));
    assert_eq!(pair(card, "name_ur"), ("شاہ پور باغ", "شاہ پور باغ"));
    for gone in ["shares", "paid_now", "p1_partner", "p1_share"] {
        assert!(!has(card, gone), "{gone}");
    }

    let input = GardenHeaderEditInput {
        id: card.entity_id.expect("the garden"),
        version: card.edit.as_ref().expect("the garden").version,
        garden: GardenInput {
            name_ur: text(card, "name_ur").to_owned(),
            name_en: text(card, "name_en").to_owned(),
            confirmed_rules_words: vec!["شاہ".into(), "پور".into(), "باغ".into()],
            date: date(card, "date"),
            item_id: None,
            item_ids: Vec::new(),
            rent: text(card, "rent").to_owned(),
            season_end: None,
            note: optional(card, "note"),
            partners: garden_partners(&h),
            paid_now: None,
            paid_now_reason: None,
            parts: Vec::new(),
            confirm_cash_below_zero: false,
        },
        reason: "مالک سے رعایت ملی".to_owned(),
        sign: Some("adnan".to_owned()),
    };
    saved(&h, card, || {
        edit::garden_header_save(&h.world.env.ctx, &h.world.owner, &input)
    });
    let row = gardens::get(
        &h.world.env.ctx,
        &GardenGetInput {
            id: garden,
            history_offset: 0,
            history_limit: 10,
        },
    )
    .unwrap()
    .row;
    assert_eq!(row.rent_paisa, world::rupees(90_000));
    assert_eq!(cash_rupees(&h), 50_000);
}

#[test]
fn a_purchase_is_edited_until_its_goods_move_then_only_its_day_to_sell() {
    let h = ready();
    let w = &h.world;
    let trip = make_trip(&h);
    let purchase = buy(&h, trip);
    // Half of 20,000 from each of الف and ب, all from the shop.
    assert_eq!(cash_rupees(&h), 30_000);

    let reply = say(&h, "سفر خریداری کا ریٹ 1100 کر دو");
    let card = card_of(&reply);
    assert_eq!(
        (card.action, card.mode, card.entity_id),
        (DraftAction::TripPurchase, DraftMode::Edit, Some(purchase))
    );
    assert_eq!(pair(card, "l1_rate"), ("1100", "1000"));
    assert_eq!(pair(card, "l1_qty"), ("20", "20"));
    assert_eq!(pair(card, "l1_other_qty"), ("10", "10"));
    assert!(!has(card, "l2_item"));
    assert!(card.missing.is_empty(), "{:?}", card.missing);
    let input = PurchaseEditInput {
        id: purchase,
        version: card.edit.as_ref().expect("the purchase").version,
        purchase: PurchaseInput {
            trip_id: Some(id_in(card, "trip")),
            date: date(card, "date"),
            supplier: None,
            item_id: Some(id_in(card, "l1_item")),
            packing_id: Some(id_in(card, "l1_packing")),
            qty: text(card, "l1_qty").to_owned(),
            weight: None,
            sell_date: Some(date(card, "sell_date")),
            rate: text(card, "l1_rate").to_owned(),
            freight: None,
            labour: None,
            other_cost: None,
            note: None,
            parts: parts(card),
            confirm_cash_below_zero: false,
            other_qty: optional(card, "l1_other_qty"),
            shop_name: optional(card, "l1_shop_name"),
        },
        reason: "ریٹ غلط تھا".to_owned(),
    };
    saved(&h, card, || {
        edit::purchase_save(&w.env.ctx, &w.owner, &input)
    });
    // 20 at 1,100 is 22,000.
    assert_eq!(cash_rupees(&h), 28_000);

    // Five of the other shop's pieces are sold: the purchase is locked, its day to sell is not.
    trips::other_sale_save(
        &w.env.ctx,
        &w.owner,
        &OtherSaleInput {
            trip_id: Some(trip),
            date: "10-10-2026".to_owned(),
            shop: Some("بشیر".to_owned()),
            purchase_id: Some(purchase),
            qty: "5".to_owned(),
            amount: "7000".to_owned(),
            note: None,
        },
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let locked = say(&h, "سفر خریداری کا ریٹ 1200 کر دو");
    assert_eq!(locked.outcome, AskOutcome::ChangeRefused, "{locked:#?}");
    assert!(locked.draft.is_none());

    let day = say(&h, "سفر خریداری کی بیچنے کی تاریخ 12-10 کر دو");
    let card = card_of(&day);
    assert_eq!(pair(card, "sell_date"), ("2026-10-12", "2026-10-10"));
    for gone in ["l1_rate", "l1_qty", "l1_item", "date", "p1_partner"] {
        assert!(!has(card, gone), "{gone}");
    }
    let row = purchases::get(&w.env.ctx, &PurchaseGetInput { id: purchase }).unwrap();
    assert_eq!(
        row.sell_date, "2026-10-10",
        "nothing is saved before the press"
    );
}

#[test]
fn two_entries_are_asked_which_one_and_a_new_entry_is_no_edit() {
    let h = ready();
    let garden = make_garden(&h);
    qist(&h, garden, "5000", "پہلی");
    qist(&h, garden, "7000", "دوسری");

    let which = say(&h, "باغ کی قسط تبدیل کرو");
    let card = card_of(&which);
    assert_eq!(card.mode, DraftMode::Edit);
    assert_eq!(card.missing, ["entry"]);
    let choices = &card.question.as_ref().expect("which one").choices;
    assert_eq!(choices.len(), 2, "{choices:#?}");

    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let picked = engine::answer(
        &h.deps(&client, &emit),
        &AssistantDraftAnswerInput {
            conversation_id: which.conversation_id.clone(),
            draft_id: card.draft_id.clone(),
            key: "entry".to_owned(),
            text: None,
            choice: Some(choices[0].value.clone()),
        },
    )
    .unwrap();
    // The newest comes first.
    assert_eq!(pair(card_of(&picked), "amount"), ("7000", "7000"));

    // By the amount it has now, only one is meant.
    let one = say(&h, "5000 والی قسط تبدیل کرو");
    assert_eq!(pair(card_of(&one), "amount"), ("5000", "5000"));
    // A قسط said without any of an edit's words is a new one.
    let new = say(&h, "باغ کی قسط 5000");
    assert_eq!(card_of(&new).mode, DraftMode::New);
    // A name that is no garden finds nothing, never the only one.
    let none = say(&h, "قصور باغ کی قسط 5000 کی جگہ 6000 کر دو");
    assert_eq!(none.outcome, AskOutcome::NotFound, "{none:#?}");
}

#[test]
fn an_arrival_a_trip_cost_a_sale_and_a_trip_header_open_with_their_saved_boxes() {
    let h = ready();
    let w = &h.world;
    let garden = make_garden(&h);
    gardens::arrivals::entry_save(
        &w.env.ctx,
        &w.owner,
        &ArrivalEntryInput {
            garden_id: Some(garden),
            date: "10-10-2026".to_owned(),
            sell_date: Some("10-10-2026".to_owned()),
            lines: vec![ArrivalLineInput {
                key: "1".to_owned(),
                item_id: Some(w.banana),
                packing_id: Some(w.box_),
                qty: "50".to_owned(),
                weight: None,
                note: None,
                other_qty: None,
                shop_name: None,
            }],
        },
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let came = say(&h, "bagh ke maal wali entry mein 60 peti kar do");
    let card = card_of(&came);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::GardenArrival, DraftMode::Edit)
    );
    assert_eq!(pair(card, "l1_qty"), ("60", "50"));
    assert_eq!(text(card, "garden"), format!("g{garden}"));
    assert!(!has(card, "l2_item"));
    assert!(card.missing.is_empty(), "{:?}", card.missing);
    let input = GardenArrivalEditInput {
        id: card.entity_id.expect("the arrival"),
        version: card.edit.as_ref().expect("the arrival").version,
        arrival: ArrivalInput {
            garden_id: Some(id_in(card, "garden")),
            date: date(card, "date"),
            sell_date: Some(date(card, "sell_date")),
            item_id: Some(id_in(card, "l1_item")),
            packing_id: Some(id_in(card, "l1_packing")),
            qty: text(card, "l1_qty").to_owned(),
            weight: None,
            note: None,
        },
        reason: "گنتی غلط تھی".to_owned(),
    };
    saved(&h, card, || {
        edit::garden_arrival_save(&w.env.ctx, &w.owner, &input)
    });

    // A trip: its goods, then a truck of 4,000 on them.
    let trip = make_trip(&h);
    let purchase = buy(&h, trip);
    trips::cost_save(
        &w.env.ctx,
        &w.owner,
        &TripCostInput {
            trip_id: Some(trip),
            date: "10-10-2026".to_owned(),
            amount: "4000".to_owned(),
            reason: "ٹرک".to_owned(),
            parts: Vec::new(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let before = cash_rupees(&h);
    let cost = say(&h, "سفر کا خرچہ 4000 کی جگہ 4400 کر دو");
    let card = card_of(&cost);
    assert_eq!(
        (card.action, card.mode),
        (DraftAction::TripCost, DraftMode::Edit)
    );
    assert_eq!(pair(card, "amount"), ("4400", "4000"));
    assert_eq!(pair(card, "reason"), ("ٹرک", "ٹرک"));
    assert_eq!(card.warnings, None);
    let input = TripCostEditInput {
        id: card.entity_id.expect("the cost"),
        version: card.edit.as_ref().expect("the cost").version,
        cost: TripCostInput {
            trip_id: Some(id_in(card, "trip")),
            date: date(card, "date"),
            amount: text(card, "amount").to_owned(),
            reason: text(card, "reason").to_owned(),
            parts: parts(card),
            confirm_cash_below_zero: false,
        },
        reason: "کرایہ زیادہ تھا".to_owned(),
    };
    saved(&h, card, || {
        edit::trip_cost_save(&w.env.ctx, &w.owner, &input)
    });
    // Both partners' halves come from the shop.
    assert_eq!(cash_rupees(&h), before - 400);

    let header = say(&h, "سفر کی منڈی ملتان کر دو");
    let card = card_of(&header);
    assert_eq!(
        (card.action, card.mode, card.entity_id),
        (DraftAction::TripNew, DraftMode::Edit, Some(trip))
    );
    assert_eq!(pair(card, "market"), ("ملتان", "لاہور"));
    assert!(!has(card, "shares") && !has(card, "p1_partner"));

    trips::other_sale_save(
        &w.env.ctx,
        &w.owner,
        &OtherSaleInput {
            trip_id: Some(trip),
            date: "10-10-2026".to_owned(),
            shop: Some("بشیر".to_owned()),
            purchase_id: Some(purchase),
            qty: "5".to_owned(),
            amount: "7000".to_owned(),
            note: None,
        },
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let sale = say(&h, "سفر کی فروخت 7000 کی جگہ 7500 کر دو");
    let card = card_of(&sale);
    assert_eq!(card.action, DraftAction::TripOtherSale);
    assert_eq!(pair(card, "amount"), ("7500", "7000"));
    assert_eq!(pair(card, "qty"), ("5", "5"));
    assert_eq!(text(card, "purchase"), format!("u{purchase}"));
    assert!(!has(card, "note"));
}

/// Entry numbers run across all trips: "safar 2" is the trip, so trip 1's second cost never opens.
#[test]
fn a_number_after_safar_is_the_trip_never_the_entry() {
    let h = ready();
    let w = &h.world;
    let first = make_trip(&h);
    let second = make_trip(&h);
    let cost = |trip: i64, amount: &str| {
        trips::cost_save(
            &w.env.ctx,
            &w.owner,
            &TripCostInput {
                trip_id: Some(trip),
                date: "10-10-2026".to_owned(),
                amount: amount.to_owned(),
                reason: "ٹرک".to_owned(),
                parts: Vec::new(),
                confirm_cash_below_zero: false,
            },
        )
        .unwrap_or_else(|e| panic!("{e:?}"));
    };
    buy(&h, first);
    buy(&h, second);
    // Costs number 1 and 2 are the first trip's, number 3 the second's.
    cost(first, "500");
    cost(first, "500");
    cost(second, "500");
    let reply = say(&h, "safar 2 ka kharcha 500 ki jagah 600 kar do");
    let card = card_of(&reply);
    assert_eq!(text(card, "trip"), format!("r{second}"));
    assert_eq!(pair(card, "amount"), ("600", "500"));
}
