//! Plan 113 T5, Phase C (PRD FR-7.94, FR-12.29 to FR-12.41; plan Sections 13.4 and 13.5, E2E-81):
//! the engine of the cards of باغات and مارکیٹ سفر. Every request is read by the app itself, so a
//! recorded model with NO replies is enough; each test checks that no request went to the model and
//! that nothing was counted. A test then sends the card's boxes to the screen's own preview and save
//! (origin assistant), as the panel does, and checks the books.
//!
//! The world is the opening position: cash 50,000, partners الف 40%, ب 30%, ج 30%.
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
use mandi_services::core::arrivals::{ArrivalEntryInput, ArrivalLineInput};
use mandi_services::core::error::{ErrorCode, ErrorValue};
use mandi_services::core::gardens::{
    GardenCloseInput, GardenEntryInput, GardenGetInput, GardenInput, GardenOtherSaleInput,
    GardenPaymentInput,
};
use mandi_services::core::origin::Origin;
use mandi_services::core::purchases::{
    PurchaseEntryInput, PurchaseLineInput, PurchaseWriteOffInput,
};
use mandi_services::core::statement::PartnersStatementInput;
use mandi_services::core::trips::{OtherSaleInput, TripCostInput, TripInput};
use mandi_services::core::ventures::{EntryPartInput, MoneySource, VenturePartnerInput};
use mandi_services::{ServiceError, cash, gardens, origin, partners, purchases, trips};
use serde_json::json;
use told::told;

// ---- the panel -------------------------------------------------------------------------------

fn ready() -> Harness {
    let h = Harness::over(world::world());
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

fn has(card: &DraftCard, key: &str) -> bool {
    card.fields.iter().any(|f| f.key == key)
}

/// The choices of the card's question, as their values.
fn buttons(card: &DraftCard) -> Vec<String> {
    card.question
        .as_ref()
        .map(|q| q.choices.iter().map(|c| c.value.clone()).collect())
        .unwrap_or_default()
}

fn answer(
    h: &Harness,
    reply: &AskReply,
    key: &str,
    typed: Option<&str>,
    choice: Option<&str>,
) -> AskReply {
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
    result.unwrap_or_else(|e| panic!("{key}: {e:?}"))
}

fn start(h: &Harness, action: DraftAction) -> AskReply {
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let deps = h.deps(&client, &emit);
    engine::start(
        &deps,
        &AssistantDraftStartInput {
            action,
            conversation_id: None,
        },
    )
    .unwrap()
}

// ---- the books -------------------------------------------------------------------------------

fn cash_rupees(h: &Harness) -> i64 {
    let conn = common::raw(&h.world.dir);
    world::r(cash::cash_in_hand(&conn).unwrap())
}

/// A partner's کل رقم, from his statement.
fn total(h: &Harness, partner: usize) -> i64 {
    let statement = partners::statement(
        &h.world.env.ctx,
        &PartnersStatementInput {
            partner_id: h.world.partners[partner],
            from: None,
            to: None,
            offset: 0,
            limit: 50,
            sort: None,
            group_by_month: false,
        },
    )
    .unwrap();
    world::r(statement.closing_total_paisa)
}

fn outcome(h: &Harness, draft_id: &str) -> String {
    let conn = common::raw(&h.world.dir);
    conn.query_row(
        "SELECT outcome FROM assistant_drafts WHERE draft_id = ?1",
        [draft_id],
        |r| r.get(0),
    )
    .unwrap()
}

/// Runs a save as the panel's command does: marked as coming from this draft.
fn saved<T>(h: &Harness, card: &DraftCard, save: impl FnOnce() -> Result<T, ServiceError>) -> T {
    let result = {
        let _scope = origin::enter(
            &h.world.env.ctx,
            Some(Origin::Assistant {
                draft_id: card.draft_id.clone(),
                reason: None,
                sign: None,
                code: None,
            }),
        )
        .unwrap();
        save()
    };
    let value = result.unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(outcome(h, &card.draft_id), "saved");
    value
}

// ---- the boxes as the screen's inputs --------------------------------------------------------

fn id_in(card: &DraftCard, key: &str) -> i64 {
    text(card, key)
        .get(1..)
        .and_then(|id| id.parse().ok())
        .unwrap_or_else(|| panic!("no record in {key}: {card:#?}"))
}

/// A date box (`YYYY-MM-DD`) as the screen types it (`DD-MM-YYYY`), as the panel sends it.
fn date(card: &DraftCard, key: &str) -> String {
    let mut parts = text(card, key).split('-');
    let (year, month, day) = (parts.next(), parts.next(), parts.next());
    format!("{}-{}-{}", day.unwrap(), month.unwrap(), year.unwrap())
}

fn optional(card: &DraftCard, key: &str) -> Option<String> {
    let value = text(card, key);
    (!value.is_empty()).then(|| value.to_owned())
}

fn source_of(word: &str) -> MoneySource {
    if word == "pocket" {
        MoneySource::Pocket
    } else {
        MoneySource::Shop
    }
}

fn partner_inputs(card: &DraftCard) -> Vec<VenturePartnerInput> {
    (1..=10)
        .filter(|n| has(card, &format!("p{n}_partner")))
        .map(|n| VenturePartnerInput {
            partner_id: id_in(card, &format!("p{n}_partner")),
            share: text(card, &format!("p{n}_share")).to_owned(),
            source: source_of(text(card, &format!("p{n}_source"))),
        })
        .collect()
}

fn parts(card: &DraftCard) -> Vec<EntryPartInput> {
    (1..=10)
        .filter(|n| has(card, &format!("p{n}_partner")))
        .map(|n| EntryPartInput {
            partner_id: id_in(card, &format!("p{n}_partner")),
            source: source_of(text(card, &format!("p{n}_source"))),
        })
        .collect()
}

fn garden_input(card: &DraftCard) -> GardenInput {
    GardenInput {
        name_ur: text(card, "name_ur").to_owned(),
        name_en: text(card, "name_en").to_owned(),
        confirmed_rules_words: Vec::new(),
        date: date(card, "date"),
        item_id: None,
        item_ids: Vec::new(),
        rent: text(card, "rent").to_owned(),
        season_end: None,
        note: optional(card, "note"),
        partners: partner_inputs(card),
        paid_now: optional(card, "paid_now"),
        paid_now_reason: None,
        parts: Vec::new(),
        confirm_cash_below_zero: false,
    }
}

fn payment_input(card: &DraftCard) -> GardenPaymentInput {
    GardenPaymentInput {
        garden_id: Some(id_in(card, "garden")),
        date: date(card, "date"),
        amount: text(card, "amount").to_owned(),
        reason: text(card, "reason").to_owned(),
        parts: parts(card),
        confirm_cash_below_zero: false,
    }
}

/// Creates a garden for a test, confirming a spelling the app made by rules.
fn make_garden(h: &Harness, ur: &str, en: &str) -> i64 {
    let w = &h.world;
    let mut input = GardenInput {
        name_ur: ur.to_owned(),
        name_en: en.to_owned(),
        confirmed_rules_words: Vec::new(),
        date: "10-10-2026".to_owned(),
        item_id: None,
        item_ids: Vec::new(),
        rent: "100000".to_owned(),
        season_end: None,
        note: None,
        partners: [
            ("60", MoneySource::Shop),
            ("40", MoneySource::Pocket),
            ("0", MoneySource::Shop),
        ]
        .into_iter()
        .zip(w.partners)
        .map(|((share, source), partner_id)| VenturePartnerInput {
            partner_id,
            share: share.to_owned(),
            source,
        })
        .collect(),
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

// ---- باغات -----------------------------------------------------------------------------------

#[test]
fn e2e_81_a_new_garden_with_a_first_installment() {
    let h = ready();
    assert_eq!(cash_rupees(&h), 50_000);
    let before = (total(&h, 0), total(&h, 1), total(&h, 2));

    // E11: the name and the rent are said; the shares are the default ones.
    let first = told(
        &h,
        "نیا باغ شاہ پور 50000 کا",
        None,
        "garden_new",
        &[("name_ur", "شاہ پور"), ("rent", "q.n1")],
    );
    let card = card_of(&first);
    assert_eq!(card.action, DraftAction::GardenNew);
    assert_eq!(text(card, "name_ur"), "شاہ پور باغ");
    assert!(!text(card, "name_en").is_empty());
    assert_eq!(text(card, "rent"), "50000");
    // No shares said: the default shares are filled and shown, and nothing is asked (FR-12.29).
    assert!(card.missing.is_empty(), "{:?}", card.missing);
    assert_eq!(text(card, "shares"), "default");
    assert_eq!(
        (
            text(card, "p1_share"),
            text(card, "p2_share"),
            text(card, "p3_share")
        ),
        ("40", "30", "30")
    );
    // One row for each active partner, from the shop until the Owner says else.
    assert_eq!(text(card, "p3_source"), "shop");
    assert!(!has(card, "p4_partner"));

    // "اپنے حصے": the shares are his to give.
    let custom = answer(&h, &first, "shares", None, Some("custom"));
    assert_eq!(
        card_of(&custom).missing,
        vec!["p1_share", "p2_share", "p3_share"]
    );

    let shares = say(
        &h,
        "الف 60 دکان سے، ب 40 اپنی جیب سے",
        Some(&custom.conversation_id),
    );
    let card = card_of(&shares);
    assert_eq!(
        (text(card, "p1_share"), text(card, "p1_source")),
        ("60", "shop")
    );
    assert_eq!(
        (text(card, "p2_share"), text(card, "p2_source")),
        ("40", "pocket")
    );
    assert_eq!(text(card, "p3_share"), "0");
    assert!(card.missing.is_empty(), "{:?}", card.missing);

    let paid = answer(&h, &shares, "paid_now", Some("30000"), None);
    let card = card_of(&paid);
    assert_eq!(text(card, "paid_now"), "30000");
    // Nothing is saved before the press.
    assert_eq!(cash_rupees(&h), 50_000);

    let input = garden_input(card);
    let preview = gardens::create_preview(&h.world.env.ctx, &input).unwrap();
    assert!(preview.errors.is_empty(), "{:?}", preview.errors);
    let created = saved(&h, card, || {
        gardens::create(&h.world.env.ctx, &h.world.owner, &input)
    });
    assert_eq!(created.row.rent_due_paisa, world::rupees(20_000));

    // الف pays his 18,000 from the shop; ب pays his 12,000 from his own pocket.
    assert_eq!(total(&h, 0) - before.0, -18_000);
    assert_eq!(total(&h, 1), before.1);
    assert_eq!(total(&h, 2), before.2);
    assert_eq!(cash_rupees(&h), 32_000);
}

#[test]
fn one_open_garden_is_chosen_and_an_installment_takes_its_sources() {
    let h = ready();
    let garden = make_garden(&h, "شاہ پور باغ", "Shahpur Bagh");

    let first = say(&h, "قسط 5000", None);
    let card = card_of(&first);
    assert_eq!(card.action, DraftAction::GardenInstallment);
    assert_eq!(text(card, "garden"), format!("g{garden}"));
    assert_eq!(text(card, "amount"), "5000");
    // The rows of the garden's partners, with their own sources; ج is not in it.
    assert_eq!(
        (text(card, "p1_source"), text(card, "p2_source")),
        ("shop", "pocket")
    );
    assert!(!has(card, "p3_partner"));
    assert_eq!(card.missing, vec!["reason"]);

    let with_reason = answer(&h, &first, "reason", Some("دوسری قسط"), None);
    let card = card_of(&with_reason);
    assert!(card.missing.is_empty());
    let input = GardenEntryInput::Installment(payment_input(card));
    let preview = gardens::entry_preview(&h.world.env.ctx, &input).unwrap();
    assert!(preview.errors.is_empty(), "{:?}", preview.errors);
    saved(&h, card, || {
        gardens::entry_save(&h.world.env.ctx, &h.world.owner, &input)
    });
    // الف 60% of 5,000 from the shop.
    assert_eq!(cash_rupees(&h), 47_000);

    // X6: the same installment again today asks.
    let again = say(&h, "قسط 5000", None);
    let warnings = card_of(&again).warnings.clone().unwrap_or_default();
    assert!(
        warnings
            .iter()
            .any(|w| w.code == ErrorCode::ErrSameEntryToday),
        "{warnings:?}"
    );
}

#[test]
fn two_open_gardens_are_asked_and_a_name_picks_one() {
    let h = ready();
    let shahpur = make_garden(&h, "شاہ پور باغ", "Shahpur Bagh");
    let multan = make_garden(&h, "ملتان باغ", "Multan Bagh");

    let first = say(&h, "باغ خرچہ 3000 سپرے", None);
    let card = card_of(&first);
    assert_eq!(card.action, DraftAction::GardenCost);
    assert_eq!(text(card, "reason"), "سپرے");
    assert_eq!(card.missing, vec!["garden"]);
    let mut offered = buttons(card);
    offered.sort();
    assert_eq!(offered, vec![format!("g{shahpur}"), format!("g{multan}")]);

    let picked = answer(&h, &first, "garden", None, Some(&format!("g{multan}")));
    let card = card_of(&picked);
    assert!(card.missing.is_empty(), "{:?}", card.missing);
    let input = GardenEntryInput::Cost(payment_input(card));
    saved(&h, card, || {
        gardens::entry_save(&h.world.env.ctx, &h.world.owner, &input)
    });
    assert_eq!(cash_rupees(&h), 48_200);

    let named = say(&h, "شاہ پور باغ کی قسط 1000", None);
    assert_eq!(text(card_of(&named), "garden"), format!("g{shahpur}"));
}

#[test]
fn a_name_that_matches_no_garden_never_takes_the_only_one() {
    let h = ready();
    let garden = make_garden(&h, "شاہ پور باغ", "Shahpur Bagh");
    let replies = [
        (
            "قصور باغ کی قسط 5000",
            "garden_installment",
            &[("garden", "قصور"), ("amount", "q.n1")][..],
        ),
        (
            "قصور باغ سے مال آیا 5 پیٹی کیلا",
            "garden_arrival",
            &[("garden", "قصور"), ("l1_item", "کیلا"), ("l1_qty", "q.n1")][..],
        ),
    ];
    for (words, action, fields) in replies {
        let reply = told(&h, words, None, action, fields);
        let card = card_of(&reply);
        assert_eq!(text(card, "garden"), "", "{words}");
        assert_eq!(buttons(card), vec![format!("g{garden}")], "{words}");
    }
}

#[test]
fn an_installment_ten_times_the_usual_asks() {
    let h = ready();
    let garden = make_garden(&h, "شاہ پور باغ", "Shahpur Bagh");
    // Three installments of 1,000 (E2E-80 style, here for a garden).
    for reason in ["ایک", "دو", "تین"] {
        gardens::entry_save(
            &h.world.env.ctx,
            &h.world.owner,
            &GardenEntryInput::Installment(GardenPaymentInput {
                garden_id: Some(garden),
                date: "10-10-2026".to_owned(),
                amount: "1000".to_owned(),
                reason: reason.to_owned(),
                parts: Vec::new(),
                confirm_cash_below_zero: false,
            }),
        )
        .unwrap();
    }
    let big = say(&h, "قسط 10000", None);
    let warnings = card_of(&big).warnings.clone().unwrap_or_default();
    assert!(
        warnings
            .iter()
            .any(|w| w.code == ErrorCode::ErrAmountFarAboveUsual),
        "{warnings:?}"
    );
    let usual = say(&h, "قسط 2000", None);
    assert_eq!(card_of(&usual).warnings, None);
}

#[test]
fn goods_arrived_are_sold_in_another_shop_and_the_garden_is_closed() {
    let h = ready();
    let w = &h.world;
    let garden = make_garden(&h, "شاہ پور باغ", "Shahpur Bagh");

    // مال آیا: the item, the packing and the pieces from the words.
    let first = say(&h, "باغ سے مال آیا 50 پیٹی کیلا", None);
    let card = card_of(&first);
    assert_eq!(card.action, DraftAction::GardenArrival);
    assert_eq!(text(card, "garden"), format!("g{garden}"));
    assert_eq!(text(card, "l1_item"), format!("i{}", w.banana));
    assert_eq!(text(card, "l1_packing"), format!("p{}", w.box_));
    assert_eq!(text(card, "l1_qty"), "50");
    assert!(card.missing.is_empty(), "{:?}", card.missing);

    let split = answer(&h, &first, "l1_other_qty", Some("50"), None);
    let split = answer(&h, &split, "l1_shop_name", Some("بشیر"), None);
    let card = card_of(&split);
    let input = ArrivalEntryInput {
        garden_id: Some(id_in(card, "garden")),
        date: date(card, "date"),
        sell_date: Some(date(card, "sell_date")),
        lines: vec![ArrivalLineInput {
            key: "1".to_owned(),
            item_id: Some(id_in(card, "l1_item")),
            packing_id: Some(id_in(card, "l1_packing")),
            qty: text(card, "l1_qty").to_owned(),
            weight: None,
            note: None,
            other_qty: optional(card, "l1_other_qty"),
            shop_name: optional(card, "l1_shop_name"),
        }],
    };
    saved(&h, card, || {
        gardens::arrivals::entry_save(&w.env.ctx, &w.owner, &input)
    });

    // دوسری دکان میں فروخت: the only line with goods for another shop, and its shop.
    let sale = say(&h, "باغ کا مال دوسری دکان میں 50 پیٹی 8000 میں بیچا", None);
    let card = card_of(&sale);
    assert_eq!(card.action, DraftAction::GardenOtherSale);
    assert_eq!(text(card, "qty"), "50");
    assert_eq!(text(card, "amount"), "8000");
    assert_eq!(text(card, "shop"), "بشیر");
    assert!(card.missing.is_empty(), "{:?}", card.missing);
    let input = GardenEntryInput::OtherSale(GardenOtherSaleInput {
        garden_id: Some(id_in(card, "garden")),
        date: date(card, "date"),
        shop: optional(card, "shop"),
        arrival_id: Some(id_in(card, "arrival")),
        qty: text(card, "qty").to_owned(),
        amount: text(card, "amount").to_owned(),
        note: None,
    });
    saved(&h, card, || {
        gardens::entry_save(&w.env.ctx, &w.owner, &input)
    });
    assert_eq!(cash_rupees(&h), 58_000);

    // Close: the garden is chosen; the screen's preview gives the split.
    let close = say(&h, "باغ بند کرو", None);
    let card = card_of(&close);
    assert_eq!(card.action, DraftAction::GardenClose);
    assert!(card.missing.is_empty(), "{:?}", card.missing);
    let input = GardenGetInput {
        id: garden,
        history_offset: 0,
        history_limit: 50,
    };
    let row = gardens::get(&w.env.ctx, &input).unwrap().row;
    let input = GardenCloseInput {
        id: id_in(card, "garden"),
        version: row.version,
        date: date(card, "date"),
    };
    let preview = gardens::close_preview(&w.env.ctx, &input).unwrap();
    assert!(preview.errors.is_empty(), "{:?}", preview.errors);
    saved(&h, card, || gardens::close(&w.env.ctx, &w.owner, &input));
}

#[test]
fn an_item_sold_by_weight_asks_the_weight() {
    let h = ready();
    make_garden(&h, "شاہ پور باغ", "Shahpur Bagh");
    let reply = say(&h, "باغ سے مال آیا 10 پیٹی انگور", None);
    let card = card_of(&reply);
    assert_eq!(card.missing, vec!["l1_weight"]);
}

// ---- مارکیٹ سفر ------------------------------------------------------------------------------

#[test]
fn a_new_trip_with_the_default_shares() {
    let h = ready();
    let first = told(&h, "نیا سفر لاہور", None, "trip_new", &[("market", "لاہور")]);
    let card = card_of(&first);
    assert_eq!(card.action, DraftAction::TripNew);
    assert_eq!(text(card, "market"), "لاہور");
    // The default shares are filled and shown on the card, with no question (FR-12.29).
    assert!(card.missing.is_empty(), "{:?}", card.missing);
    assert_eq!(text(card, "shares"), "default");

    let chosen = answer(&h, &first, "shares", Some("عام"), None);
    let card = card_of(&chosen);
    assert_eq!(
        (
            text(card, "p1_share"),
            text(card, "p2_share"),
            text(card, "p3_share")
        ),
        ("40", "30", "30")
    );
    assert!(card.missing.is_empty(), "{:?}", card.missing);
    let input = TripInput {
        date: date(card, "date"),
        market: optional(card, "market"),
        sent_person: None,
        note: optional(card, "note"),
        partners: partner_inputs(card),
    };
    saved(&h, card, || {
        trips::create(&h.world.env.ctx, &h.world.owner, &input)
    });
}

#[test]
fn a_trip_buys_pays_a_cost_sells_in_another_shop_and_writes_off() {
    let h = ready();
    let w = &h.world;
    let trip = make_trip(&h);

    // سفر خرچ before any goods: the screen's own ERR_TRIP_NO_STOCK.
    let early = say(&h, "سفر خرچہ 4000 ٹرک", None);
    let card = card_of(&early);
    assert_eq!(card.action, DraftAction::TripCost);
    assert_eq!(text(card, "trip"), format!("r{trip}"));
    assert_eq!(text(card, "reason"), "ٹرک");
    let cost_input = |card: &DraftCard| TripCostInput {
        trip_id: Some(id_in(card, "trip")),
        date: date(card, "date"),
        amount: text(card, "amount").to_owned(),
        reason: text(card, "reason").to_owned(),
        parts: parts(card),
        confirm_cash_below_zero: false,
    };
    let preview = trips::cost_preview(&w.env.ctx, &cost_input(card)).unwrap();
    assert!(
        preview
            .errors
            .iter()
            .any(|e| e.code == ErrorCode::ErrTripNoStock),
        "{:?}",
        preview.errors
    );

    // خریداری: 80 پیٹی کیلا at 1,200 is 96,000; more than the cash, so the screen asks.
    let buy = say(&h, "سفر خریداری 30 پیٹی کیلا 1000 ریٹ", None);
    let card = card_of(&buy);
    assert_eq!(card.action, DraftAction::TripPurchase);
    assert_eq!(text(card, "l1_item"), format!("i{}", w.banana));
    assert_eq!(text(card, "l1_qty"), "30");
    assert_eq!(text(card, "l1_rate"), "1000");
    assert!(card.missing.is_empty(), "{:?}", card.missing);
    let split = answer(&h, &buy, "l1_other_qty", Some("10"), None);
    let card = card_of(&split);
    let input = PurchaseEntryInput {
        trip_id: Some(id_in(card, "trip")),
        date: date(card, "date"),
        supplier: None,
        sell_date: Some(date(card, "sell_date")),
        parts: parts(card),
        confirm_cash_below_zero: false,
        lines: vec![PurchaseLineInput {
            key: "1".to_owned(),
            item_id: Some(id_in(card, "l1_item")),
            packing_id: Some(id_in(card, "l1_packing")),
            qty: text(card, "l1_qty").to_owned(),
            weight: None,
            rate: text(card, "l1_rate").to_owned(),
            freight: None,
            labour: None,
            other_cost: None,
            note: None,
            other_qty: optional(card, "l1_other_qty"),
            shop_name: None,
        }],
    };
    saved(&h, card, || {
        purchases::entry_save(&w.env.ctx, &w.owner, &input)
    });
    assert_eq!(cash_rupees(&h), 20_000);

    let cost = say(&h, "سفر خرچہ 4000 ٹرک", None);
    let card = card_of(&cost);
    saved(&h, card, || {
        trips::cost_save(&w.env.ctx, &w.owner, &cost_input(card))
    });
    assert_eq!(cash_rupees(&h), 16_000);

    // دوسری دکان میں فروخت: only the goods for another shop.
    let sale = say(&h, "سفر کا 4 پیٹی دوسری دکان میں 6000 میں بیچا", None);
    let card = card_of(&sale);
    assert_eq!(card.action, DraftAction::TripOtherSale);
    assert_eq!(text(card, "qty"), "4");
    assert_eq!(text(card, "amount"), "6000");
    assert!(card.missing.is_empty(), "{:?}", card.missing);
    let input = OtherSaleInput {
        trip_id: Some(id_in(card, "trip")),
        date: date(card, "date"),
        shop: optional(card, "shop"),
        purchase_id: Some(id_in(card, "purchase")),
        qty: text(card, "qty").to_owned(),
        amount: text(card, "amount").to_owned(),
        note: None,
    };
    saved(&h, card, || {
        trips::other_sale_save(&w.env.ctx, &w.owner, &input)
    });
    assert_eq!(cash_rupees(&h), 22_000);

    // Write-off: the only purchase with goods left; the reason is asked.
    let spoil = say(&h, "سفر کے 5 نگ خراب لکھ دو", None);
    let card = card_of(&spoil);
    assert_eq!(card.action, DraftAction::TripWriteOff);
    assert_eq!(text(card, "qty"), "5");
    assert_eq!(card.missing, vec!["reason"]);
    let ready_card = answer(&h, &spoil, "reason", Some("گل گئے"), None);
    let card = card_of(&ready_card);
    let input = PurchaseWriteOffInput {
        purchase_id: id_in(card, "purchase"),
        qty: text(card, "qty").to_owned(),
        reason: text(card, "reason").to_owned(),
    };
    saved(&h, card, || {
        purchases::write_off(&w.env.ctx, &w.owner, &input)
    });
    assert_eq!(cash_rupees(&h), 22_000);
}

#[test]
fn the_write_chips_open_empty_cards_of_gardens_and_trips() {
    let h = ready();
    let garden = make_garden(&h, "شاہ پور باغ", "Shahpur Bagh");
    let qist = start(&h, DraftAction::GardenInstallment);
    let card = card_of(&qist);
    assert_eq!(text(card, "garden"), format!("g{garden}"));
    assert_eq!(card.missing, vec!["amount", "reason"]);

    // No open trip: no card, the reason and the button that makes one (plan 114 17.6).
    let none = start(&h, DraftAction::TripPurchase);
    assert!(none.draft.is_none(), "{none:#?}");
    assert_eq!(
        none.edit_refusal.map(|r| r.error.code),
        Some(ErrorCode::ErrAssistantNoOpenTrip)
    );
    assert_eq!(
        none.entry_route.and_then(|r| r.start),
        Some(DraftAction::TripNew)
    );

    let new_trip = start(&h, DraftAction::TripNew);
    let card = card_of(&new_trip);
    assert_eq!(card.missing, vec!["shares"]);
    assert!(has(card, "p3_partner"));
}

/// The money review of Phase C: a source the Owner names goes on that partner's row, also when the
/// garden is chosen after it, and a later chat message changes it.
#[test]
fn a_source_said_for_a_partner_stays_on_his_row_when_the_garden_is_chosen_later() {
    let h = ready();
    let shahpur = make_garden(&h, "شاہ پور باغ", "Shahpur Bagh");
    make_garden(&h, "ملتان باغ", "Multan Bagh");
    let reply = say(&h, "باغ کی قسط 5000 لکھو الف جیب سے", None);
    assert_eq!(card_of(&reply).missing[0], "garden");
    let chosen = answer(&h, &reply, "garden", None, Some(&format!("g{shahpur}")));
    let card = card_of(&chosen);
    assert_eq!(text(card, "amount"), "5000");
    let alif = format!("s{}", h.world.partners[0]);
    let row = (1..=3)
        .find(|n| text(card, &format!("p{n}_partner")) == alif)
        .expect("a row for الف");
    let source = format!("p{row}_source");
    assert_eq!(text(card, &source), "pocket");
    let back = say(&h, "الف دکان سے", Some(&chosen.conversation_id));
    assert_eq!(text(card_of(&back), &source), "shop");
}

/// "akram ne qist 5000 di" is money from a person: it never opens a garden's قسط, which pays money.
#[test]
fn qist_said_of_a_person_is_no_garden_card() {
    let h = ready();
    make_garden(&h, "شاہ پور باغ", "Shah Pur Bagh");
    // Also a man whose name is the first word of the garden's.
    for said in [
        "akram ne qist 5000 di",
        "shah ne qist 5000 di",
        "shah ji ne qist 5000 di",
        "shah sahab ne qist 5000 di",
        "شاہ صاحب نے قسط 5000 دی",
        "shah pur wale ne qist 5000 di",
        "shah ji ki qist 5000 mili",
        "shah ki qist 5000 aayi",
        "شاہ جی کی قسط 5000 ملی",
        "shah pur bagh ki qist 5000 mili",
        "shah qist 5000",
        "sha qist 5000",
    ] {
        let (reply, _) = h.ask(said, None, Vec::new());
        assert_ne!(reply.outcome, AskOutcome::Draft, "{said}: {reply:#?}");
    }
    let conn = common::raw(&h.world.dir);
    let drafts: i64 = conn
        .query_row("SELECT COUNT(*) FROM assistant_drafts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(drafts, 0);
    // The garden's own name, with or without the word باغ, is still its قسط.
    for (n, text_of) in ["shahpur qist 5000", "shah pur bagh ki qist 5000"]
        .into_iter()
        .enumerate()
    {
        let card = say(&h, text_of, None);
        assert_eq!(card_of(&card).action, DraftAction::GardenInstallment, "{n}");
    }
}

/// Live gate RU-G05: the item, the pieces and the packing the model heard (as plain `item`, `qty`
/// and `packing`) reach the first line of the card.
#[test]
fn the_item_quantity_and_packing_of_a_frame_reach_the_first_line() {
    let h = ready();
    let w = &h.world;
    let garden = make_garden(&h, "شاہ پور باغ", "Shahpur Bagh");
    let reply = told(
        &h,
        "shahpur bagh se 50 box banana aaye",
        None,
        "garden_arrival",
        &[("item", "banana"), ("qty", "q.n1"), ("packing", "box")],
    );
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::GardenArrival, "{card:#?}");
    assert_eq!(text(card, "garden"), format!("g{garden}"));
    assert_eq!(text(card, "l1_item"), format!("i{}", w.banana));
    assert_eq!(text(card, "l1_packing"), format!("p{}", w.box_));
    assert_eq!(text(card, "l1_qty"), "50");
}

/// RU-T21: goods of a trip with no word for what happened to them ask ONE question, the type, with
/// a button for each: the purchase, the sale or the loss. The boxes he gave are kept on the card
/// of the type he picks.
#[test]
fn trip_goods_with_no_word_for_the_type_ask_it_and_keep_the_boxes() {
    let asked = || {
        let h = Harness::over(world::world());
        h.runtime.set_local(false);
        make_trip(&h);
        let model = json!({
            "model": "openai/gpt-6-luna",
            "choices": [{"finish_reason": "tool_calls", "message": {
                "role": "assistant", "content": null,
                "tool_calls": [{"id": "call_0", "type": "function", "function": {
                    "name": "prepare_entry",
                    "arguments": json!({"entries": [{"who": "", "amount": "", "direction": "none",
                        "kind": "", "step": "", "role": "", "date": "", "entry": "",
                        "words": [{"key": "qty", "value": "q.n1"},
                            {"key": "item", "value": "kela"}]}]}).to_string()}}]}}],
            "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
        });
        let (reply, requests) = h.ask("30 peti kela safar wale", None, vec![model]);
        assert_eq!(requests.len(), 1);
        (h, reply)
    };
    let (h, reply) = asked();
    let card = card_of(&reply);
    assert_eq!(card.missing, vec!["type"], "{card:#?}");
    let question = card.question.as_ref().expect("the type question");
    assert_eq!(question.key, "type");
    let values: Vec<&str> = question.choices.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(values, ["trip_purchase", "trip_sale", "trip_write_off"]);

    // The purchase keeps the item and the quantity he gave.
    let bought = answer(&h, &reply, "type", None, Some("trip_purchase"));
    let card = card_of(&bought);
    assert_eq!(card.action, DraftAction::TripPurchase, "{card:#?}");
    assert_eq!(text(card, "l1_item"), format!("i{}", h.world.banana));
    assert_eq!(text(card, "l1_qty"), "30");
    assert!(!card.missing.contains(&"type".to_owned()), "{card:#?}");

    // The sale and the loss are the same draft with the card of that type.
    let (h, reply) = asked();
    let sold = answer(&h, &reply, "type", None, Some("trip_sale"));
    assert_eq!(card_of(&sold).action, DraftAction::TripOtherSale);
    assert_eq!(card_of(&sold).draft_id, card_of(&reply).draft_id);
    let (h, reply) = asked();
    let lost = answer(&h, &reply, "type", None, Some("trip_write_off"));
    assert_eq!(card_of(&lost).action, DraftAction::TripWriteOff);
}

/// RU-G01 and BK-G04: a message with two entries that are no list rows drops nothing. The first
/// card is on screen and carries the action of the next in `then`; when the first is saved the
/// panel starts that action in the same conversation, and the card of the second comes back with
/// its own boxes.
#[test]
fn two_garden_entries_in_one_message_come_one_after_the_other() {
    let h = Harness::over(world::world());
    h.runtime.set_local(false);
    let garden = make_garden(&h, "شاہ پور باغ", "Shahpur Bagh");
    let entry = |amount: &str, direction: &str, step: &str, words: serde_json::Value| {
        json!({"who": "shahpur bagh", "amount": amount, "direction": direction, "kind": "bagh",
            "step": step, "role": "", "date": "", "entry": "", "words": words})
    };
    let model = json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function", "function": {
                "name": "prepare_entry",
                "arguments": json!({"entries": [
                    entry("", "none", "arrival",
                        json!([{"key": "qty", "value": "q.n1"}, {"key": "item", "value": "kela"}])),
                    entry("q.n2", "gave", "qist", json!([])),
                ]}).to_string()}}]}}],
        "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
    });
    let (reply, requests) = h.ask(
        "shahpur bagh se 30 peti kela aaye, aur 5 hazar qist bhi di",
        None,
        vec![model],
    );
    assert_eq!(requests.len(), 1, "{reply:#?}");
    let first = card_of(&reply);
    assert_eq!(first.action, DraftAction::GardenArrival, "{first:#?}");
    assert_eq!(
        first.then,
        Some(DraftAction::GardenInstallment),
        "{first:#?}"
    );
    assert_eq!(text(first, "l1_qty"), "30");
    // The entry that waits is in the reply with its boxes: no number he said is out of sight.
    let waiting = first.queued.as_ref().expect("the entry that waits");
    assert_eq!(waiting.len(), 1, "{waiting:#?}");
    assert_eq!(waiting[0].action, DraftAction::GardenInstallment);
    assert!(
        waiting[0].fields.iter().any(|f| f.text == "5000"),
        "{waiting:#?}"
    );

    // The first is saved: the panel starts the action of `then` in the same conversation.
    let client = RecordedClient::new(Vec::new());
    let emit = |_: AssistantStep| {};
    let deps = h.deps(&client, &emit);
    let next = engine::start(
        &deps,
        &AssistantDraftStartInput {
            action: DraftAction::GardenInstallment,
            conversation_id: Some(reply.conversation_id.clone()),
        },
    )
    .unwrap();
    let second = card_of(&next);
    assert_eq!(second.action, DraftAction::GardenInstallment, "{second:#?}");
    assert_eq!(text(second, "amount"), "5000", "{second:#?}");
    assert_eq!(text(second, "garden"), format!("g{garden}"), "{second:#?}");
    assert_eq!(second.then, None);
    assert_ne!(second.draft_id, first.draft_id);
}

/// "pump wale bagh" is the garden "Pump Wala Bagh": wala, wale and wali are one word (RU-G01).
#[test]
fn wale_is_wala_in_the_name_of_a_garden() {
    let h = Harness::over(world::world());
    h.runtime.set_local(false);
    let garden = make_garden(&h, "پمپ والا باغ", "Pump Wala Bagh");
    let model = json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function", "function": {
                "name": "prepare_entry",
                "arguments": json!({"entries": [{"who": "pump wale bagh", "amount": "q.n1",
                    "direction": "gave", "kind": "bagh", "step": "qist", "role": "", "date": "",
                    "entry": "", "words": []}]}).to_string()}}]}}],
        "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
    });
    let (reply, _) = h.ask("pump wale bagh ki 5000 qist di", None, vec![model]);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::GardenInstallment, "{card:#?}");
    assert_eq!(text(card, "garden"), format!("g{garden}"), "{card:#?}");
}

/// A model reply with one `prepare_entry` call of one entry (the words as the live model sent them).
fn one_entry_reply(entry: serde_json::Value) -> serde_json::Value {
    json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function", "function": {
                "name": "prepare_entry",
                "arguments": json!({"entries": [entry]}).to_string()}}]}}],
        "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
    })
}

/// RU-T21 live: the model guessed the step "purchase" for goods of a trip. His words have no word
/// that says they were bought or came in, so the app drops the guess and asks the type.
#[test]
fn a_step_the_model_guessed_for_trip_goods_is_dropped_and_the_type_asked() {
    let h = Harness::over(world::world());
    h.runtime.set_local(false);
    make_trip(&h);
    let model = one_entry_reply(json!({"who": "", "amount": "", "direction": "none",
        "kind": "safar", "step": "purchase", "role": "", "date": "", "entry": "",
        "words": [{"key": "item", "value": "kela"}, {"key": "qty", "value": "q.n1"},
            {"key": "packing", "value": "peti"}]}));
    let (reply, requests) = h.ask("30 peti kela safar wale", None, vec![model]);
    assert_eq!(requests.len(), 1);
    let card = card_of(&reply);
    assert_eq!(card.missing, vec!["type"], "{card:#?}");
    assert_eq!(text(card, "l1_qty"), "30");
}

/// BK-T01 live: the model left the freight of a bought trip line in a box called "amount".
#[test]
fn a_freight_the_model_called_an_amount_goes_to_the_freight_box() {
    let h = Harness::over(world::world());
    h.runtime.set_local(false);
    make_trip(&h);
    let model = one_entry_reply(json!({"who": "", "amount": "", "direction": "none",
        "kind": "safar", "step": "purchase", "role": "", "date": "", "entry": "",
        "words": [{"key": "item", "value": "saib"}, {"key": "qty", "value": "q.n1"},
            {"key": "rate", "value": "q.n2"}, {"key": "for", "value": "kiraya"},
            {"key": "amount", "value": "q.n3"}]}));
    let (reply, requests) = h.ask(
        "safar pe 30 peti saib 900 rate kharide, kiraya 1500",
        None,
        vec![model],
    );
    assert_eq!(requests.len(), 1, "{reply:#?}");
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::TripPurchase, "{card:#?}");
    assert_eq!(text(card, "l1_qty"), "30");
    assert_eq!(text(card, "l1_rate"), "900");
    assert_eq!(text(card, "l1_freight"), "1500");
}

/// RU-S07 live: the model wrote the pack word in Urdu letters ("پیتی") though he said "peti". The
/// app reads the pack from his own words, so the card does not ask it again.
#[test]
fn a_pack_word_the_model_spelt_in_another_script_is_read_from_his_words() {
    let h = Harness::over(world::world());
    h.runtime.set_local(false);
    let model = one_entry_reply(json!({"who": "", "amount": "", "direction": "none",
        "kind": "phal", "step": "", "role": "", "date": "", "entry": "",
        "words": [{"key": "for", "value": "مہمانوں"}, {"key": "item", "value": "kela"},
            {"key": "packing", "value": "پیتی"}, {"key": "qty", "value": "q.n1"}]}));
    let (reply, _) = h.ask("mehmanon ke liye 1 peti kela", None, vec![model]);
    let card = card_of(&reply);
    assert!(!card.missing.contains(&"packing".to_owned()), "{card:#?}");
    assert!(!text(card, "packing").is_empty(), "{card:#?}");
}

/// BK-G04: he names the garden once for two costs. The cost that waits takes the garden of the
/// first card, though the model gave it only the word "bagh".
#[test]
fn a_cost_that_waits_takes_the_garden_named_once() {
    let h = Harness::over(world::world());
    h.runtime.set_local(false);
    let garden = make_garden(&h, "شاہ پور باغ", "Shahpur Bagh");
    make_garden(&h, "نور باغ", "Noor Bagh");
    let cost = |who: &str, amount: &str, reason: &str| {
        json!({"who": who, "amount": amount, "direction": "none", "kind": "bagh", "step": "cost",
            "role": "", "date": "", "entry": "",
            "words": [{"key": "reason", "value": reason}, {"key": "amount", "value": amount}]})
    };
    let model = json!({
        "model": "openai/gpt-6-luna",
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null,
            "tool_calls": [{"id": "call_0", "type": "function", "function": {
                "name": "prepare_entry",
                "arguments": json!({"entries": [
                    cost("shahpur bagh", "q.n1", "spray"),
                    cost("bagh", "q.n2", "mazdoori"),
                ]}).to_string()}}]}}],
        "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
    });
    let (reply, _) = h.ask(
        "shahpur bagh pe spray ka 4500 aur mazdoori ka 2500 kharcha",
        None,
        vec![model],
    );
    let first = card_of(&reply);
    assert_eq!(first.action, DraftAction::GardenCost, "{first:#?}");
    assert_eq!(text(first, "garden"), format!("g{garden}"), "{first:#?}");
    let waiting = first.queued.as_ref().expect("the cost that waits");
    let garden_box = waiting[0].fields.iter().find(|f| f.key == "garden");
    assert_eq!(
        garden_box.map(|f| f.text.clone()),
        Some(format!("g{garden}")),
        "{waiting:#?}"
    );
    assert!(waiting[0].fields.iter().any(|f| f.text == "2500"));
}

/// RU-P32: "beopari ko 20k diye" names no one, only a side. The card is an ادائیگی that asks the
/// party: "beopari" is no name to look for, and no card that asks the type.
#[test]
fn a_side_word_with_a_way_is_a_payment_that_asks_the_party() {
    let h = Harness::over(world::world());
    h.runtime.set_local(false);
    let model = one_entry_reply(json!({"who": "", "amount": "q.n1", "direction": "gave",
        "kind": "adaigi", "step": "", "role": "", "date": "", "entry": "",
        "words": [{"key": "party", "value": "beopari"}]}));
    let (reply, _) = h.ask("beopari ko 20k diye", None, vec![model]);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::Payment, "{card:#?}");
    assert_eq!(text(card, "amount"), "20000");
    assert_eq!(card.missing, vec!["party"], "{card:#?}");
    let question = card.question.as_ref().expect("the party question");
    assert!(question.choices.is_empty(), "{question:#?}");
}

/// RU-G15: a garden he names that is in no record is "not found" with no button of an unrelated
/// open garden, and the only open one is not taken for it.
#[test]
fn an_unknown_garden_is_not_found_and_offers_no_unrelated_garden() {
    let h = Harness::over(world::world());
    h.runtime.set_local(false);
    make_garden(&h, "پمپ والا باغ", "Pump Wala Bagh");
    let model = one_entry_reply(json!({"who": "shah pur bagh", "amount": "q.n1",
        "direction": "none", "kind": "bagh", "step": "qist", "role": "", "date": "", "entry": "",
        "words": []}));
    let (reply, _) = h.ask("shah pur bagh ki qist 50000", None, vec![model]);
    let card = card_of(&reply);
    assert_eq!(card.action, DraftAction::GardenInstallment, "{card:#?}");
    assert!(text(card, "garden").is_empty(), "{card:#?}");
    assert_eq!(card.missing.first().map(String::as_str), Some("garden"));
    let question = card.question.as_ref().expect("the garden question");
    assert!(question.choices.is_empty(), "{question:#?}");
}
