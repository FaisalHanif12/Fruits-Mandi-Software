//! Plan 114 Section 19.1, gardens and market trips (PRD FR-7.94, FR-12.29 to FR-12.51). The model
//! words the same message in many ways from run to run. Each test gives the app every saved wording
//! of one message of the gate and asks for the same card. The books are the gate's own
//! (`robustness_real_user/fixture.rs`), and the app runs its real path with a recorded model.

#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
#[allow(dead_code)]
#[path = "robustness_real_user/fixture.rs"]
mod fixture;

use std::sync::{Arc, OnceLock};

use mandi_assistant::ask::{AskOutcome, AskReply, AssistantAskInput};
use mandi_assistant::client::RecordedClient;
use mandi_assistant::draft::engine;
use mandi_assistant::draft::{AssistantDraftAnswerInput, DraftAction, DraftCard};
use mandi_assistant::run::{self, Deps};
use mandi_assistant::runtime::Runtime;
use mandi_assistant::settings::DEFAULT_MODEL;
use mandi_reports::dashboard::BackupFacts;
use mandi_services::assistant;
use mandi_services::auth::Actor;
use mandi_services::core::arrivals::{ArrivalEntryInput, ArrivalLineInput};
use mandi_services::gardens;
use mandi_services::testing::TestEnv;
use serde_json::{Value, json};
use tempfile::TempDir;

fn master() -> &'static fixture::Master {
    static MASTER: OnceLock<fixture::Master> = OnceLock::new();
    MASTER.get_or_init(fixture::build)
}

struct Books {
    dir: TempDir,
    env: TestEnv,
    owner: Actor,
    /// One runtime for the whole talk: it holds the open card between a message and an answer.
    runtime: Runtime,
}

impl Books {
    fn new(setup: &str) -> Books {
        let master = master();
        let (dir, env, owner) = fixture::copy(master);
        fixture::apply_setup(&env, &owner, &master.ids, setup);
        assistant::set_config(&env.ctx, &owner, true, DEFAULT_MODEL, true).expect("switched on");
        let runtime = Runtime::new(Arc::new(mandi_assistant::keys::MemoryKeyStore::with_key(
            "offline-test-this-is-not-a-key",
        )));
        Books {
            dir,
            env,
            owner,
            runtime,
        }
    }

    /// The box key of the only record of a table with this English name, as a card shows it.
    fn key(&self, letter: char, table: &str, name_en: &str) -> String {
        let conn = common::raw(&self.dir);
        let id: i64 = conn
            .query_row(
                &format!("SELECT id FROM {table} WHERE name_en = ?1"),
                [name_en],
                |row| row.get(0),
            )
            .unwrap_or_else(|e| panic!("{name_en} in {table}: {e}"));
        format!("{letter}{id}")
    }

    /// One message with the model's saved `prepare_entry` rows.
    fn say(&self, message: &str, rows: &[Value]) -> AskReply {
        let model = json!({
            "model": "openai/gpt-6-luna",
            "choices": [{"finish_reason": "tool_calls", "message": {
                "role": "assistant", "content": null,
                "tool_calls": [{"id": "call_0", "type": "function", "function": {
                    "name": "prepare_entry",
                    "arguments": json!({"entries": rows}).to_string()}}]}}],
            "usage": {"prompt_tokens": 5000, "completion_tokens": 60},
        });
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

impl Books {
    /// He types the answer of one box of the card.
    fn type_in(&self, reply: &AskReply, key: &str, text: &str) -> DraftCard {
        let client = RecordedClient::new(Vec::new());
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
        let card = reply.draft.as_ref().expect("a card to answer");
        let answered = engine::answer(
            &deps,
            &AssistantDraftAnswerInput {
                conversation_id: reply.conversation_id.clone(),
                draft_id: card.draft_id.clone(),
                key: key.to_owned(),
                text: Some(text.to_owned()),
                choice: None,
            },
        )
        .unwrap_or_else(|e| panic!("{key} {text}: {e:?}"));
        answered.draft.expect("the card comes back")
    }
}

/// One row of a `prepare_entry` call, as the run saved it: only what it filled.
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

/// A reply in one line: what a failing wording gave instead.
fn brief(reply: &AskReply) -> String {
    let Some(card) = &reply.draft else {
        return format!(
            "no card, outcome {:?}, refusal {:?}",
            reply.outcome,
            reply.edit_refusal.as_ref().map(|r| r.error.code)
        );
    };
    let filled: Vec<String> = card
        .fields
        .iter()
        .filter(|f| !f.text.is_empty() && f.key != "date" && f.key != "sell_date")
        .map(|f| format!("{}={}", f.key, f.text))
        .collect();
    format!(
        "{:?} [{}] missing {:?}",
        card.action,
        filled.join(", "),
        card.missing
    )
}

fn text<'a>(card: &'a DraftCard, key: &str) -> &'a str {
    card.fields
        .iter()
        .find(|f| f.key == key)
        .map_or("", |f| f.text.as_str())
}

/// The card is `action` and holds each box, whatever else it holds.
fn holds(
    failed: &mut Vec<String>,
    reply: &AskReply,
    action: DraftAction,
    boxes: &[(&str, &str)],
    context: &str,
) -> bool {
    let right = reply.outcome == AskOutcome::Draft
        && reply.draft.as_ref().is_some_and(|card| {
            card.action == action && boxes.iter().all(|(key, value)| text(card, key) == *value)
        });
    if !right {
        failed.push(format!(
            "{context}: wanted {action:?} {boxes:?}, got {}",
            brief(reply)
        ));
    }
    right
}

/// "Not found" as the gate reads it: the fixed reply, or a card that says which record is not there.
fn not_found(failed: &mut Vec<String>, reply: &AskReply, context: &str) {
    let marked = reply.draft.as_ref().is_some_and(|card| {
        card.questions.iter().any(|q| {
            [
                "assistant-ask-not-found",
                "assistant-ask-not-found-head",
                "assistant-ask-meant",
            ]
            .contains(&q.ask.as_str())
        })
    });
    if reply.outcome != AskOutcome::NotFound && !marked {
        failed.push(format!("{context}: wanted not found, got {}", brief(reply)));
    }
}

fn check(failed: &[String]) {
    assert!(failed.is_empty(), "\n{}", failed.join("\n"));
}

// ---- gardens -----------------------------------------------------------------------------------

/// RU-G05: the item and the packing in Urdu letters, or left out, give the same مال آیا card.
#[test]
fn a_garden_arrival_is_the_same_card_in_every_wording() {
    let mut failed = Vec::new();
    let message = "pump wala bagh se 20 peti aam aaye";
    let b = Books::new("");
    let garden = b.key('g', "ventures", "Pump Wala Bagh");
    let item = b.key('i', "items", "Mango");
    let packing = b.key('p', "packings", "peti");
    let arrival = |who: &str, kind: &str, words: &[(&str, &str)]| {
        row(&[("who", who), ("kind", kind), ("step", "arrival")], words)
    };
    for (at, said) in [
        arrival(
            "pump wala bagh",
            "bagh",
            &[("item", "aam"), ("qty", "q.n1"), ("packing", "peti")],
        ),
        arrival(
            "پومپ والا باغ",
            "bagh",
            &[("item", "آم"), ("qty", "q.n1"), ("packing", "پٹی")],
        ),
        arrival(
            "pump wala bagh",
            "bagh",
            &[("item", "aam"), ("qty", "q.n1")],
        ),
        arrival(
            "pump wala bagh",
            "phal",
            &[
                ("garden", "pump wala bagh"),
                ("item", "aam"),
                ("qty", "q.n1"),
                ("packing", "peti"),
            ],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let reply = Books::new("").say(message, &[said]);
        holds(
            &mut failed,
            &reply,
            DraftAction::GardenArrival,
            &[
                ("garden", &garden),
                ("l1_item", &item),
                ("l1_qty", "20"),
                ("l1_packing", &packing),
            ],
            &format!("G05 wording {at}"),
        );
    }
    check(&failed);
}

/// RU-G07: kinnow is no item of the books: no card saves it, whatever box the garden is in.
#[test]
fn an_item_the_books_lack_is_said_not_found() {
    let mut failed = Vec::new();
    let message = "pump bagh se 10 peti kinnow aaye";
    let words: &[(&str, &str)] = &[("item", "kinnow"), ("qty", "q.n1"), ("packing", "peti")];
    let with_garden = |garden: &'static str| {
        let mut all = vec![("garden", garden)];
        all.extend_from_slice(words);
        all
    };
    for (at, said) in [
        row(
            &[("who", "pump bagh"), ("kind", "phal"), ("step", "arrival")],
            words,
        ),
        row(
            &[("who", "pump bagh"), ("kind", "bagh"), ("step", "arrival")],
            words,
        ),
        row(&[("kind", "phal")], &with_garden("pump bagh")),
        row(
            &[("who", "pump"), ("kind", "bagh"), ("step", "arrival")],
            &with_garden("pump"),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let reply = Books::new("").say(message, &[said]);
        not_found(&mut failed, &reply, &format!("G07 wording {at}"));
    }
    check(&failed);
}

/// RU-G09 and RU-G22: every place word of a new garden's name stays in it.
#[test]
fn a_new_garden_keeps_every_place_word() {
    let mut failed = Vec::new();
    for (message, who, rent, paid, place) in [
        (
            "نیا باغ چک بارہ والا ٹھیکہ دس لاکھ پہلی قسط دو لاکھ",
            "چک بارہ والا",
            "1000000",
            Some("200000"),
            "چک بارہ",
        ),
        (
            "نئے باغ کا نام رائے ونڈ والا ٹھیکہ ۲۵۰۰۰۰",
            "رائے ونڈ والا",
            "250000",
            None,
            "رائے ونڈ",
        ),
    ] {
        let new = |words: &[(&str, &str)]| {
            row(
                &[
                    ("who", who),
                    ("amount", "q.n1"),
                    ("kind", "bagh"),
                    ("step", "new"),
                ],
                words,
            )
        };
        let mut wordings = vec![
            new(&[("rent", "q.n1")]),
            new(&[("garden", who), ("rent", "q.n1")]),
            new(&[]),
            new(&[("garden", who), ("amount", "q.n1"), ("reason", "ٹھیکہ")]),
            new(&[("name_ur", who), ("rent", "q.n1")]),
        ];
        if paid.is_some() {
            wordings = vec![
                new(&[("rent", "q.n1"), ("installment", "q.n2")]),
                new(&[("garden", who), ("rent", "q.n1"), ("installment", "q.n2")]),
            ];
        }
        for (at, said) in wordings.into_iter().enumerate() {
            let reply = Books::new("").say(message, &[said]);
            let context = format!("{place} wording {at}");
            let paid = [("rent", rent), ("paid_now", paid.unwrap_or(""))];
            if holds(&mut failed, &reply, DraftAction::GardenNew, &paid, &context)
                && !reply
                    .draft
                    .as_ref()
                    .is_some_and(|card| text(card, "name_ur").starts_with(place))
            {
                failed.push(format!("{context}: the place is lost: {}", brief(&reply)));
            }
        }
    }
    check(&failed);
}

/// RU-G15: a garden of no record is said so, and the open one is never taken for it.
#[test]
fn a_qist_of_a_garden_that_is_not_there_is_not_found() {
    let mut failed = Vec::new();
    let message = "shah pur bagh ki qist 50000";
    for (at, kind) in ["phal", "bagh", ""].into_iter().enumerate() {
        let said = row(
            &[
                ("who", "shah pur bagh"),
                ("amount", "q.n1"),
                ("kind", kind),
                ("step", "qist"),
            ],
            &[],
        );
        let reply = Books::new("").say(message, &[said]);
        not_found(&mut failed, &reply, &format!("G15 wording {at}"));
    }
    check(&failed);
}

/// RU-G16: "band kar do" of a garden is its close card, with or without the step in the call.
#[test]
fn a_garden_is_closed_with_or_without_the_step() {
    let mut failed = Vec::new();
    let message = "pump wala bagh band kar do";
    let garden = Books::new("").key('g', "ventures", "Pump Wala Bagh");
    for (at, (kind, step)) in [("", "close"), ("bagh", "close"), ("", ""), ("bagh", "")]
        .into_iter()
        .enumerate()
    {
        let said = row(
            &[("who", "pump wala bagh"), ("kind", kind), ("step", step)],
            &[],
        );
        let reply = Books::new("").say(message, &[said]);
        holds(
            &mut failed,
            &reply,
            DraftAction::GardenClose,
            &[("garden", &garden)],
            &format!("G16 wording {at}"),
        );
    }
    check(&failed);
}

/// The open garden holds goods for another shop: 20 پیٹی of کیلا came in today, so a sale there can
/// name its arrival.
fn books_with_garden_goods() -> Books {
    let b = Books::new("");
    let id = |letter: char, table: &str, name: &str| {
        b.key(letter, table, name)[1..]
            .parse::<i64>()
            .unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    let arrival = ArrivalEntryInput {
        garden_id: Some(id('g', "ventures", "Pump Wala Bagh")),
        date: "11-12-2026".into(),
        sell_date: None,
        lines: vec![ArrivalLineInput {
            key: "1".into(),
            item_id: Some(id('i', "items", "banana")),
            packing_id: Some(id('p', "packings", "peti")),
            qty: "20".into(),
            weight: None,
            note: None,
            other_qty: Some("20".into()),
            shop_name: Some("Lahore wali dukan".into()),
        }],
    };
    gardens::arrivals::entry_save(&b.env.ctx, &b.owner, &arrival)
        .unwrap_or_else(|e| panic!("an arrival: {e:?}"));
    b
}

/// RU-G20: the 6,000 is the whole sale whatever the model calls it, and a sentence in `who` is no
/// name of another garden.
#[test]
fn a_garden_sale_keeps_its_total_in_every_wording() {
    let mut failed = Vec::new();
    let message = "bagh wala maal mandi mein bech diya 5 peti 6000";
    let garden = Books::new("").key('g', "ventures", "Pump Wala Bagh");
    let sale = |who: &str, amount: &str, kind: &str, words: &[(&str, &str)]| {
        row(
            &[
                ("who", who),
                ("amount", amount),
                ("kind", kind),
                ("step", "sale"),
            ],
            words,
        )
    };
    for (at, said) in [
        sale(
            "bagh wala",
            "",
            "bagh",
            &[("qty", "q.n1"), ("rate", "q.n2")],
        ),
        sale("باغ والا", "", "phal", &[("qty", "q.n1"), ("rate", "q.n2")]),
        sale(
            "bagh wala",
            "q.n2",
            "bagh",
            &[("qty", "q.n1"), ("for", "mandi"), ("amount", "q.n2")],
        ),
        sale(
            "bagh wala",
            "",
            "bagh",
            &[("qty", "q.n1"), ("amount", "q.n2")],
        ),
        sale(
            "bagh wala",
            "q.n2",
            "bagh",
            &[("qty", "q.n1"), ("packing", "peti")],
        ),
        sale(
            "bagh wala maal mandi mein bech diya",
            "",
            "bagh",
            &[("qty", "q.n1"), ("rate", "q.n2")],
        ),
        sale(
            "bagh wala maal mandi mein bech diya",
            "",
            "bagh",
            &[("qty", "q.n1"), ("rate", "q.n2"), ("packing", "peti")],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let reply = books_with_garden_goods().say(message, &[said]);
        holds(
            &mut failed,
            &reply,
            DraftAction::GardenOtherSale,
            &[("garden", &garden), ("qty", "5"), ("amount", "6000")],
            &format!("G20 wording {at}"),
        );
    }
    // With no goods in the garden the card could never be saved: it is refused, with the reason.
    let said = sale("bagh wala", "q.n2", "bagh", &[("qty", "q.n1")]);
    let reply = Books::new("").say(message, &[said]);
    let refused = reply.edit_refusal.as_ref().map(|r| r.error.code);
    if format!("{refused:?}") != "Some(ErrNothingToSell)" {
        failed.push(format!("an empty garden: {}", brief(&reply)));
    }
    check(&failed);
}

// ---- market trips ------------------------------------------------------------------------------

/// RU-T02: a new trip for Multan with 60 and 40, wherever the market and the shares are.
#[test]
fn a_new_trip_has_its_market_and_shares_in_every_wording() {
    let mut failed = Vec::new();
    let message = "naya market safar banao multan adnan 60 usman 40";
    let new = |who: &str, words: &[(&str, &str)]| {
        row(&[("who", who), ("kind", "safar"), ("step", "new")], words)
    };
    for (at, said) in [
        new(
            "",
            &[
                ("trip", "multan"),
                ("partner", "adnan"),
                ("partner", "usman"),
                ("share", "q.n1"),
                ("share", "q.n2"),
            ],
        ),
        new(
            "multan",
            &[
                ("trip", "multan"),
                ("name", "adnan"),
                ("qty", "q.n1"),
                ("name", "usman"),
                ("qty", "q.n2"),
            ],
        ),
        new(
            "",
            &[
                ("trip", "naya market safar"),
                ("city", "multan"),
                ("partner", "adnan"),
                ("share", "q.n1"),
                ("partner", "usman"),
                ("share", "q.n2"),
            ],
        ),
        new(
            "",
            &[
                ("trip", "market safar"),
                ("city", "multan"),
                ("partner", "adnan"),
                ("l1_qty", "q.n1"),
                ("partner", "usman"),
                ("l1_qty", "q.n2"),
            ],
        ),
        new(
            "multan",
            &[
                ("trip", "adnan"),
                ("trip", "usman"),
                ("qty", "q.n1"),
                ("rate", "q.n2"),
            ],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let b = Books::new("");
        let adnan = b.key('s', "partners", "Adnan");
        let usman = b.key('s', "partners", "Usman");
        let reply = b.say(message, &[said]);
        let context = format!("T02 wording {at}");
        let market = [("market", "multan")];
        if holds(&mut failed, &reply, DraftAction::TripNew, &market, &context)
            && let Some(card) = &reply.draft
        {
            let share = |key: &str| {
                (1..=10)
                    .find(|n| text(card, &format!("p{n}_partner")) == key)
                    .map(|n| text(card, &format!("p{n}_share")).to_owned())
            };
            if share(&adnan).as_deref() != Some("60") || share(&usman).as_deref() != Some("40") {
                failed.push(format!("{context}: shares: {}", brief(&reply)));
            }
        }
    }
    check(&failed);
}

/// RU-T11 and BK-T01: a purchase with its freight, wherever the freight is.
#[test]
fn a_purchase_keeps_its_freight_in_every_wording() {
    let mut failed = Vec::new();
    struct Case {
        message: &'static str,
        item: &'static str,
        qty: &'static str,
        rate: &'static str,
        freight: &'static str,
        said_item: &'static str,
    }
    for case in [
        Case {
            message: "safar pe 20 peti seb liye 1500 rate kiraya 2000",
            item: "saib",
            qty: "20",
            rate: "1500",
            freight: "2000",
            said_item: "seb",
        },
        Case {
            message: "safar pe 30 peti saib 900 rate kharide, kiraya 1500",
            item: "saib",
            qty: "30",
            rate: "900",
            freight: "1500",
            said_item: "saib",
        },
    ] {
        let item = case.said_item;
        let buy = |amount: &str, more: &[(&str, &str)]| {
            let mut words = vec![("item", item), ("qty", "q.n1"), ("rate", "q.n2")];
            words.extend_from_slice(more);
            row(
                &[("amount", amount), ("kind", "safar"), ("step", "purchase")],
                &words,
            )
        };
        let cost = |words: &[(&str, &str)]| {
            row(
                &[("amount", "q.n3"), ("kind", "safar"), ("step", "cost")],
                words,
            )
        };
        let wordings: Vec<Vec<Value>> = vec![
            vec![buy("", &[("charge", "q.n3")])],
            vec![buy("", &[("for", "kiraya"), ("charge", "q.n3")])],
            vec![buy("", &[("for", "kiraya"), ("amount", "q.n3")])],
            vec![buy("", &[("trip", "safar"), ("charge", "q.n3")])],
            vec![buy("", &[("trip", "safar"), ("cost", "q.n3")])],
            vec![buy("q.n1", &[("paid_to", "kiraya"), ("charge", "q.n3")])],
            vec![buy("", &[("head", "kiraya"), ("amount", "q.n3")])],
            vec![buy("", &[]), cost(&[("reason", "kiraya")])],
            vec![buy("", &[]), cost(&[("head", "kiraya")])],
            vec![buy("q.n3", &[("charge", "kiraya")])],
            vec![buy("", &[("for", "kiraya"), ("reason", "kiraya q.n3")])],
            vec![
                buy("", &[("trip", "safar")]),
                cost(&[("trip", "safar"), ("reason", "kiraya")]),
            ],
        ];
        for (at, said) in wordings.into_iter().enumerate() {
            let b = Books::new("open_trip_goods");
            let item = b.key('i', "items", case.item);
            let packing = b.key('p', "packings", "peti");
            let reply = b.say(case.message, &said);
            let context = format!("{} wording {at}", case.message);
            let boxes = [
                ("l1_item", item.as_str()),
                ("l1_qty", case.qty),
                ("l1_packing", packing.as_str()),
                ("l1_rate", case.rate),
                ("l1_freight", case.freight),
            ];
            if holds(
                &mut failed,
                &reply,
                DraftAction::TripPurchase,
                &boxes,
                &context,
            ) && let Some(card) = &reply.draft
            {
                if card.queued.is_some() {
                    failed.push(format!("{context}: the freight became a second entry"));
                }
                if text(card, "trip").is_empty() {
                    failed.push(format!(
                        "{context}: the open trip is not taken: {}",
                        brief(&reply)
                    ));
                }
                if !matches!(text(card, "paid_now"), "" | "0") {
                    failed.push(format!("{context}: the freight became money paid"));
                }
            }
        }
    }
    check(&failed);
}

/// RU-T12 and BK-T03: the sale of goods with a name. In this round the name of the goods and a
/// buyer's name ("lahore wale ko") are words the app does not know there (PRD FR-7.81), so the
/// quantity is right and the total is asked, whatever box the model puts it in. The next step takes
/// the item names from his books, and the total of RU-T12 then fills.
#[test]
fn a_trip_sale_keeps_its_total_in_every_wording() {
    let mut failed = Vec::new();
    let sale = |amount: &str, words: &[(&str, &str)]| {
        row(
            &[("amount", amount), ("kind", "safar"), ("step", "sale")],
            words,
        )
    };
    for (message, amount, qty) in [
        (
            "safar ka 10 peti malta 18000 mein lahore wali dukan pe becha",
            "",
            "10",
        ),
        (
            "safar ka 20 peti malta 30000 mein lahore wale ko becha",
            "",
            "20",
        ),
    ] {
        for (at, said) in [
            sale(
                "",
                &[
                    ("qty", "q.n1"),
                    ("item", "malta"),
                    ("city", "lahore"),
                    ("rate", "q.n2"),
                ],
            ),
            sale(
                "",
                &[
                    ("qty", "q.n1"),
                    ("l1_item", "malta"),
                    ("rate", "q.n2"),
                    ("city", "lahore"),
                    ("source", "dukan"),
                ],
            ),
            sale(
                "",
                &[
                    ("l1_item", "malta"),
                    ("l1_qty", "q.n1"),
                    ("rate", "q.n2"),
                    ("city", "lahore"),
                    ("agent", "dukan"),
                ],
            ),
            sale(
                "",
                &[
                    ("l1_item", "malta"),
                    ("l1_qty", "q.n1"),
                    ("l1_value", "q.n2"),
                    ("city", "lahore wali dukan"),
                ],
            ),
            sale(
                "q.n2",
                &[
                    ("trip", "safar"),
                    ("l1_item", "malta"),
                    ("l1_qty", "q.n1"),
                    ("paid_to", "lahore wali dukan"),
                ],
            ),
            sale(
                "",
                &[
                    ("trip", "safar"),
                    ("item", "malta"),
                    ("qty", "q.n1"),
                    ("value", "q.n2"),
                    ("agent", "lahore wali dukan"),
                ],
            ),
            sale(
                "q.n2",
                &[
                    ("trip", "safar"),
                    ("item", "malta"),
                    ("qty", "q.n1"),
                    ("source", "lahore wali dukan"),
                ],
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let b = Books::new("open_trip_goods");
            let reply = b.say(message, &[said]);
            holds(
                &mut failed,
                &reply,
                DraftAction::TripOtherSale,
                &[("amount", amount), ("qty", qty)],
                &format!("{message} wording {at}"),
            );
        }
    }
    check(&failed);
}

/// The lead's ruling on "rate": with no rate word the number is the total; with one it is the
/// price of one, never put in the amount box and never multiplied: the total is asked.
#[test]
fn a_rate_is_never_the_total_of_a_sale() {
    let mut failed = Vec::new();
    for (message, total) in [
        ("safar ka 10 peti malta 18000 mein becha", ""),
        ("safar ka 10 peti malta 1800 rate pe becha", ""),
        ("safar ka 10 peti malta 1800 ke hisab se becha", ""),
    ] {
        for (at, key) in ["rate", "l1_rate"].into_iter().enumerate() {
            let said = row(
                &[("kind", "safar"), ("step", "sale")],
                &[("item", "malta"), ("qty", "q.n1"), (key, "q.n2")],
            );
            let reply = Books::new("open_trip_goods").say(message, &[said]);
            let boxes = [("qty", "10"), ("amount", total)];
            holds(
                &mut failed,
                &reply,
                DraftAction::TripOtherSale,
                &boxes,
                &format!("{message} wording {at}"),
            );
        }
        // The model sends the price as the amount itself.
        let said = row(
            &[("amount", "q.n2"), ("kind", "safar"), ("step", "sale")],
            &[("item", "malta"), ("qty", "q.n1")],
        );
        let reply = Books::new("open_trip_goods").say(message, &[said]);
        let boxes = [("qty", "10"), ("amount", total)];
        holds(
            &mut failed,
            &reply,
            DraftAction::TripOtherSale,
            &boxes,
            &format!("{message} as amount"),
        );
    }
    check(&failed);
}

/// The money review: one freight is never counted twice, and a number that is not the freight
/// never fills the freight box.
#[test]
fn freight_is_one_number_in_one_box() {
    let mut failed = Vec::new();
    for (message, key) in [
        (
            "safar pe 20 peti seb liye 1500 rate kiraya 2000",
            "l1_other_cost",
        ),
        (
            "safar pe 20 peti seb liye 30000 ke, kiraya baad mein dunga",
            "amount",
        ),
    ] {
        let value = if key == "amount" { "q.n2" } else { "q.n3" };
        let said = row(
            &[("kind", "safar"), ("step", "purchase")],
            &[("item", "seb"), ("qty", "q.n1"), (key, value)],
        );
        let reply = Books::new("open_trip_goods").say(message, &[said]);
        let freight = reply
            .draft
            .as_ref()
            .map_or("", |card| text(card, "l1_freight"));
        if !freight.is_empty() {
            failed.push(format!("{message}: freight {freight}: {}", brief(&reply)));
        }
    }
    check(&failed);
}

/// RU-T19: a Multan trip is not the open Lahore one: not found, whatever box holds "truck".
#[test]
fn a_cost_of_a_trip_that_is_not_there_is_not_found() {
    let mut failed = Vec::new();
    let message = "multan wale safar ka kharcha 2000 truck";
    for (at, (who, kind, words)) in [
        ("multan", "safar", &[("reason", "truck")][..]),
        ("Multan", "safar", &[("truck", "truck")][..]),
        (
            "multan",
            "safar",
            &[("cost", "q.n1"), ("truck", "truck")][..],
        ),
        ("Multan", "", &[("reason", "truck")][..]),
    ]
    .into_iter()
    .enumerate()
    {
        let said = row(
            &[
                ("who", who),
                ("amount", "q.n1"),
                ("kind", kind),
                ("step", "cost"),
            ],
            words,
        );
        let reply = Books::new("open_trip_goods").say(message, &[said]);
        not_found(&mut failed, &reply, &format!("T19 wording {at}"));
    }
    check(&failed);
}

// ---- two entries and the separate book ---------------------------------------------------------

/// BK-G04: two costs of the garden are two cards, the second waiting behind the first.
#[test]
fn two_garden_costs_are_two_cards_in_every_wording() {
    let mut failed = Vec::new();
    let message = "bagh pe spray ka 4500 aur mazdoori ka 2500 kharcha";
    let cost = |who: &str, amount: &str, words: &[(&str, &str)]| {
        row(
            &[
                ("who", who),
                ("amount", amount),
                ("kind", "bagh"),
                ("step", "cost"),
            ],
            words,
        )
    };
    for (at, said) in [
        [
            cost("", "q.n1", &[("reason", "spray")]),
            cost("", "q.n2", &[("reason", "mazdoori")]),
        ],
        [
            cost("باغ", "q.n1", &[("reason", "spray"), ("amount", "q.n1")]),
            cost("باغ", "q.n2", &[("reason", "mazdoori"), ("amount", "q.n2")]),
        ],
        [
            cost("", "q.n1", &[("garden", "bagh"), ("reason", "spray")]),
            cost("", "q.n2", &[("garden", "bagh"), ("reason", "mazdoori")]),
        ],
        [
            cost(
                "پومپ والا باغ",
                "q.n1",
                &[
                    ("reason", "spray"),
                    ("head", "mazdoori"),
                    ("amount", "q.n2"),
                ],
            ),
            cost("پومپ والا باغ", "q.n2", &[("reason", "mazdoori")]),
        ],
    ]
    .into_iter()
    .enumerate()
    {
        let reply = Books::new("").say(message, &said);
        let context = format!("BK-G04 wording {at}");
        let first = [("amount", "4500")];
        if holds(
            &mut failed,
            &reply,
            DraftAction::GardenCost,
            &first,
            &context,
        ) {
            let queued = reply.draft.as_ref().and_then(|card| card.queued.as_deref());
            let second = matches!(queued, Some([one]) if one.action == DraftAction::GardenCost
                && one.fields.iter().any(|f| f.text == "2500"));
            if !second {
                failed.push(format!("{context}: no second card of 2500: {queued:?}"));
            }
        }
    }
    check(&failed);
}

/// BK-A01: money taken out of the separate book is money out of it, whatever side the model said.
#[test]
fn money_taken_out_of_the_alag_khata_is_khata_out_in_every_wording() {
    let mut failed = Vec::new();
    let message = "ans ke alag khate se 3000 nikale";
    let said = |direction: &str, kind: &str, role: &str, words: &[(&str, &str)]| {
        row(
            &[
                ("who", "ans"),
                ("amount", "q.n1"),
                ("direction", direction),
                ("kind", kind),
                ("role", role),
            ],
            words,
        )
    };
    for (at, one) in [
        said("none", "alag_khata", "", &[]),
        said("none", "alag_khata", "khata", &[("amount", "q.n1")]),
        said("none", "", "khata", &[]),
        said("gave", "alag_khata", "khata", &[]),
        said("took", "alag_khata", "khata", &[]),
        said("none", "", "", &[("side", "alag khate se nikale")]),
    ]
    .into_iter()
    .enumerate()
    {
        let reply = Books::new("").say(message, &[one]);
        holds(
            &mut failed,
            &reply,
            DraftAction::KhataOut,
            &[("amount", "3000")],
            &format!("BK-A01 wording {at}"),
        );
    }
    check(&failed);
}

// ---- the money reviews of 17-12-2026 --------------------------------------------------------------

/// Every way the model has put the freight of a purchase: the key, the frame's amount, or a second
/// entry. `q.n3` is the freight's number.
fn freight_wordings() -> Vec<(&'static str, Vec<Value>)> {
    let buy = |amount: &str, more: &[(&str, &str)]| {
        let mut words = vec![("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")];
        words.extend_from_slice(more);
        row(
            &[("amount", amount), ("kind", "safar"), ("step", "purchase")],
            &words,
        )
    };
    let cost = |words: &[(&str, &str)]| {
        row(
            &[("amount", "q.n3"), ("kind", "safar"), ("step", "cost")],
            words,
        )
    };
    let bare = || row(&[("amount", "q.n3")], &[]);
    let kiraya: &[(&str, &str)] = &[("reason", "kiraya")];
    vec![
        ("nothing", vec![buy("", &[])]),
        ("charge", vec![buy("", &[("charge", "q.n3")])]),
        ("freight", vec![buy("", &[("freight", "q.n3")])]),
        ("l1_freight", vec![buy("", &[("l1_freight", "q.n3")])]),
        ("kiraya", vec![buy("", &[("kiraya", "q.n3")])]),
        ("amount word", vec![buy("", &[("amount", "q.n3")])]),
        ("cost word", vec![buy("", &[("cost", "q.n3")])]),
        ("reason", vec![buy("", &[("reason", "kiraya q.n3")])]),
        (
            "head",
            vec![buy("", &[("head", "kiraya"), ("amount", "q.n3")])],
        ),
        ("frame amount", vec![buy("q.n3", &[])]),
        (
            "frame amount and charge",
            vec![buy("q.n3", &[("charge", "kiraya")])],
        ),
        ("a product", vec![buy("", &[("charge", "1500")])]),
        ("cost row", vec![buy("", &[]), cost(kiraya)]),
        (
            "cost row head",
            vec![buy("", &[]), cost(&[("head", "kiraya")])],
        ),
        ("cost row bare words", vec![buy("", &[]), cost(&[])]),
        (
            "cost row truck",
            vec![buy("", &[]), cost(&[("reason", "truck")])],
        ),
        ("both", vec![buy("", &[("kiraya", "q.n3")]), cost(kiraya)]),
        ("cost first", vec![cost(kiraya), buy("", &[])]),
        ("three rows", vec![buy("", &[]), cost(kiraya), bare()]),
    ]
}

/// Whatever box the model uses, the freight is the sure number or it is asked: never the price of
/// one packing, never counted twice and never saved as nothing.
#[test]
fn freight_is_sure_or_asked_in_every_box_the_model_uses() {
    let mut failed = Vec::new();
    let start = "safar pe 30 peti saib 900 rate kharide, ";
    for (end, sure) in [
        ("kiraya 1500", "1500"),
        ("1500 kiraya diya", "1500"),
        ("kiraye ke 1500 rupay", "1500"),
        ("kiraya 50 fi peti", ""),
        ("kiraya 150 per peti", ""),
        ("har peti ka kiraya 50", ""),
        ("har peti pe 150 kiraya", ""),
        ("peti ka kiraya 150", ""),
        ("kiraya 150 ek peti ka", ""),
        ("kiraya 150 ke hisab se", ""),
        ("kiraya 2 trolley ka", ""),
    ] {
        let message = format!("{start}{end}");
        for (name, said) in freight_wordings() {
            // "a product" is 30 x 50 worked out by the model: the sure messages name 1500 themselves.
            let b = Books::new("open_trip_goods");
            let reply = b.say(&message, &said);
            let context = format!("{end} [{name}]");
            if !holds(
                &mut failed,
                &reply,
                DraftAction::TripPurchase,
                &[("l1_qty", "30"), ("l1_rate", "900"), ("l1_freight", sure)],
                &context,
            ) {
                continue;
            }
            let Some(card) = &reply.draft else { continue };
            if card.queued.is_some() {
                failed.push(format!("{context}: a second entry"));
            }
            if sure.is_empty() && !card.missing.iter().any(|k| k == "l1_freight") {
                failed.push(format!("{context}: the freight is not asked"));
            }
            for key in ["l1_labour", "l1_other_cost"] {
                if !text(card, key).is_empty() {
                    failed.push(format!("{context}: {key} holds {}", text(card, key)));
                }
            }
        }
    }
    check(&failed);
}

/// A trip cost that is a freight: the sure number, or the amount is asked.
#[test]
fn a_cost_of_freight_is_sure_or_asked() {
    let mut failed = Vec::new();
    for (message, sure) in [
        ("safar ka kiraya 800 diya", "800"),
        ("safar pe kiraya 50 fi peti", ""),
        ("safar ka kiraya har peti 100", ""),
    ] {
        for words in [&[("reason", "kiraya")][..], &[("head", "kiraya")][..]] {
            let said = row(
                &[("amount", "q.n1"), ("kind", "safar"), ("step", "cost")],
                words,
            );
            let reply = Books::new("open_trip_goods").say(message, &[said]);
            holds(
                &mut failed,
                &reply,
                DraftAction::TripCost,
                &[("amount", sure)],
                message,
            );
        }
    }
    check(&failed);
}

/// The total of a sale is filled from a sure form only, whatever box the model uses.
#[test]
fn a_sale_total_is_sure_or_asked_in_every_box_the_model_uses() {
    let mut failed = Vec::new();
    // A name before the shop is a word the app does not know (the name switches are off, 17-12-2026,
    // the next step takes the names from his books): with it the total is always asked.
    for (start, named) in [
        ("safar ka maal becha ", false),
        ("safar ka maal lahore wali dukan pe becha ", true),
    ] {
        for (end, sure) in [
            ("5 peti 6000", "6000"),
            ("5 peti 6000 mein", "6000"),
            ("5 peti total 6000", "6000"),
            ("5 peti kul 6000", "6000"),
            ("5 peti, peti ka 1200", ""),
            ("5 peti, ek peti 1200", ""),
            ("5 peti 1200 rupay kilo", ""),
            ("5 peti 1200 ke hisaab", ""),
            ("5 peti 1200 me ek peti", ""),
            ("5 peti 1200 rs peti", ""),
            ("5 peti 1200 rupe peti", ""),
            ("5 پیٹی 1200 روپے پیٹی", ""),
            ("5 peti 1200 rate", ""),
            ("5 peti har peti 1200", ""),
            // An expense beside the sale: its number is never the total (the fifth review).
            ("5 peti, kharcha 1200", ""),
            ("5 peti kharcha 1200 mein", ""),
            ("5 peti 1200 kharcha", ""),
            ("5 peti, 1200 kharcha laga", ""),
            ("5 peti, 1200 laga", ""),
            ("5 peti kharcha 1200 laga", ""),
            ("5 peti, kharch 1200 hua", ""),
            ("5 peti, خرچہ 1200", ""),
            ("5 peti 1200 hua", ""),
            ("5 peti 1200 hui", ""),
            ("5 peti, 1200 لگا", ""),
        ] {
            let sure = if named { "" } else { sure };
            let message = format!("{start}{end}");
            let price = if sure.is_empty() { "1200" } else { sure };
            for (key, value) in [
                ("rate", "q.n2"),
                ("l1_rate", "q.n2"),
                ("frame", "q.n2"),
                ("amount", "q.n2"),
                ("value", "q.n2"),
                ("total", "q.n2"),
                ("price", "q.n2"),
                ("l1_value", "q.n2"),
                ("amount", price),
                ("amount", "6000"),
            ] {
                let mut words = vec![("item", "malta"), ("qty", "q.n1")];
                let amount = if key == "frame" { value } else { "" };
                if key != "frame" {
                    words.push((key, value));
                }
                let said = row(
                    &[("amount", amount), ("kind", "safar"), ("step", "sale")],
                    &words,
                );
                let reply = Books::new("open_trip_goods").say(&message, &[said]);
                let context = format!("{end} [{key} {value}]");
                let Some(card) = reply.draft.as_ref() else {
                    // No card at all is safe: nothing can be saved.
                    continue;
                };
                let got = text(card, "amount");
                let main = matches!((key, value), ("rate" | "frame" | "amount", "q.n2"));
                if got != sure && (!got.is_empty() || main) {
                    failed.push(format!("{context}: wanted {sure:?}, got {}", brief(&reply)));
                }
                if got.is_empty() && !card.missing.iter().any(|k| k == "amount") {
                    failed.push(format!("{context}: the total is not asked"));
                }
            }
        }
    }
    check(&failed);
}

/// The same rule for the sale of a garden's goods: the total is a sure form, or it is asked.
#[test]
fn a_garden_sale_total_is_sure_or_asked_in_every_box_the_model_uses() {
    let mut failed = Vec::new();
    // A garden name before "bagh" is a word the app does not know (the name switches are off,
    // 17-12-2026): the total is asked. Without a name it is read.
    for (start, named) in [
        ("bagh wala maal mandi mein bech diya ", false),
        ("pump bagh ka maal mandi mein bech diya ", true),
    ] {
        for (end, sure) in [
            ("5 peti 6000", "6000"),
            ("5 peti total 6000", "6000"),
            ("5 peti, peti ka 1200", ""),
            ("5 peti 1200 rupay kilo", ""),
            ("5 peti 1200 ke hisaab", ""),
            ("5 peti 1200 rupe peti", ""),
            ("5 پیٹی 1200 روپے پیٹی", ""),
            ("5 peti har peti 1200", ""),
        ] {
            let sure = if named { "" } else { sure };
            let message = format!("{start}{end}");
            for (key, value) in [
                ("rate", "q.n2"),
                ("frame", "q.n2"),
                ("amount", "q.n2"),
                ("value", "q.n2"),
                ("l1_rate", "q.n2"),
                ("amount", "6000"),
            ] {
                let mut words = vec![("qty", "q.n1")];
                let amount = if key == "frame" { value } else { "" };
                if key != "frame" {
                    words.push((key, value));
                }
                let said = row(
                    &[
                        ("who", "bagh wala"),
                        ("amount", amount),
                        ("kind", "bagh"),
                        ("step", "sale"),
                    ],
                    &words,
                );
                let reply = books_with_garden_goods().say(&message, &[said]);
                let context = format!("{end} [{key} {value}]");
                // No card at all is safe: nothing can be saved.
                let Some(card) = reply.draft.as_ref() else {
                    continue;
                };
                let got = text(card, "amount");
                // A number the model typed out itself is not taken: the total is asked, which is safe.
                let typed = value == "6000";
                if got != sure && (!got.is_empty() || !typed) {
                    failed.push(format!("{context}: wanted {sure:?}, got {}", brief(&reply)));
                }
                if got.is_empty() && !card.missing.iter().any(|k| k == "amount") {
                    failed.push(format!("{context}: the total is not asked"));
                }
            }
        }
    }
    check(&failed);
}

/// A freight the app could not read is asked. When he answers (4500, or 0 for none) the mark goes
/// and the card can be saved: it is not asked again and the box holds what he typed.
#[test]
fn the_asked_freight_is_answered_and_the_mark_goes() {
    let mut failed = Vec::new();
    let message = "safar pe 30 peti saib 900 rate kharide, kiraya 50 fi peti";
    for (typed, kept) in [("4500", "4500"), ("0", "0")] {
        let buy = row(
            &[("kind", "safar"), ("step", "purchase")],
            &[
                ("item", "saib"),
                ("qty", "q.n1"),
                ("rate", "q.n2"),
                ("charge", "q.n3"),
            ],
        );
        let b = Books::new("open_trip_goods");
        let reply = b.say(message, &[buy]);
        let Some(card) = reply.draft.as_ref() else {
            failed.push(format!("{typed}: no card: {}", brief(&reply)));
            continue;
        };
        if !card.missing.iter().any(|k| k == "l1_freight") || !text(card, "l1_freight").is_empty() {
            failed.push(format!(
                "{typed}: the freight is not asked: {}",
                brief(&reply)
            ));
            continue;
        }
        let answered = b.type_in(&reply, "l1_freight", typed);
        if text(&answered, "l1_freight") != kept {
            failed.push(format!(
                "{typed}: the box holds {}",
                text(&answered, "l1_freight")
            ));
        }
        if answered.missing.iter().any(|k| k == "l1_freight") {
            failed.push(format!("{typed}: still asked: {:?}", answered.missing));
        }
        if answered.action != DraftAction::TripPurchase {
            failed.push(format!("{typed}: the card is {:?}", answered.action));
        }
    }
    check(&failed);
}

/// The third money review (17-12-2026): wordings that fooled the first closed set. The app asks the
/// freight, never fills it, and the number said as freight is in no other box.
#[test]
fn the_wordings_of_the_third_review_are_asked_never_filled() {
    let mut failed = Vec::new();
    let buy = |words: &[(&str, &str)]| {
        let mut all = vec![("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")];
        all.extend_from_slice(words);
        row(&[("kind", "safar"), ("step", "purchase")], &all)
    };
    let start = "safar pe 30 peti saib 900 rate kharide, ";
    // The words, and the numbers said as freight: no other box may hold one of them.
    for (end, said_as_freight) in [
        ("kiraya 150/peti", &["150"][..]),
        ("kiraya @150", &["150"][..]),
        ("kiraya 1500/trolley", &["1500"][..]),
        ("freight 150/box", &["150"][..]),
        ("کرایہ 150/پیٹی", &["150"][..]),
        ("kiraya 150 wala rate", &["150"][..]),
        ("kiraya 150, yaar, har peti ka", &["150"][..]),
        ("kiraya 2 trolley 1500", &["2", "1500"][..]),
        ("kiraya 150 rupay peti", &["150"][..]),
        ("kiraya 150 ka", &["150"][..]),
        ("30 peti 150 ka kiraya", &["150"][..]),
    ] {
        let message = format!("{start}{end}");
        // The freight is q.n3 or q.n4 ("2 trolley 1500"), whichever the model points at.
        for number in ["q.n3", "q.n4"] {
            for (name, said) in [
                ("nothing", buy(&[])),
                ("charge", buy(&[("charge", number)])),
                ("l1_freight", buy(&[("l1_freight", number)])),
                ("kiraya", buy(&[("kiraya", number)])),
                ("cost", buy(&[("cost", number)])),
                ("labour", buy(&[("labour", number)])),
                ("other cost", buy(&[("other_cost", number)])),
                ("weight", buy(&[("l1_weight", number)])),
                (
                    "qty",
                    row(
                        &[("kind", "safar"), ("step", "purchase")],
                        &[("item", "saib"), ("qty", number), ("rate", "q.n2")],
                    ),
                ),
            ] {
                let reply = Books::new("open_trip_goods").say(&message, &[said]);
                let context = format!("{end} [{number} {name}]");
                // No card, or a refusal, is safe.
                let Some(card) = reply.draft.as_ref() else {
                    continue;
                };
                if card.action != DraftAction::TripPurchase {
                    continue;
                }
                if !text(card, "l1_freight").is_empty() {
                    failed.push(format!("{context}: freight filled: {}", brief(&reply)));
                } else if !card.missing.iter().any(|k| k == "l1_freight") {
                    failed.push(format!("{context}: freight not asked: {}", brief(&reply)));
                }
                for key in [
                    "l1_labour",
                    "l1_other_cost",
                    "l1_weight",
                    "l1_qty",
                    "l1_rate",
                ] {
                    if said_as_freight.contains(&text(card, key)) {
                        failed.push(format!(
                            "{context}: {key} holds the freight: {}",
                            brief(&reply)
                        ));
                    }
                }
                if card.queued.is_some() {
                    failed.push(format!("{context}: a second entry: {}", brief(&reply)));
                }
            }
        }
    }
    // Words the app does not know beside a purchase's freight: asked, whatever box the model uses.
    for message in [
        "safar pe 30 peti single kiraya 150",
        "safar pe 30 peti saib 900 kiraya",
    ] {
        for (name, said) in [
            ("charge", buy(&[("charge", "q.n3")])),
            ("kiraya", buy(&[("kiraya", "q.n2")])),
            ("rate", buy(&[("kiraya", "q.n3")])),
        ] {
            let reply = Books::new("open_trip_goods").say(message, &[said]);
            let Some(card) = reply.draft.as_ref() else {
                continue;
            };
            if !text(card, "l1_freight").is_empty() {
                failed.push(format!(
                    "{message} [{name}]: freight filled: {}",
                    brief(&reply)
                ));
            }
        }
    }
    // The sale: a name, a rate said another way or a price word: the total is asked and no other box
    // holds its number.
    let sale = |words: &[(&str, &str)], amount: &str| {
        row(
            &[("amount", amount), ("kind", "safar"), ("step", "sale")],
            words,
        )
    };
    let start = "safar ka maal becha ";
    for end in [
        "5 peti 1200 wala rate",
        "5 peti 1200 wale rate",
        "5 پیٹی 1200 والے ریٹ",
        "5 peti malta price 1200",
        "5 peti malta qeemat 1200",
        "5 peti malta daam 1200",
        "5 peti malta unit 1200",
        "5 peti malta apiece 1200",
        "5 peti malta single 1200",
        "5 peti malta sava 1200",
        "5 پیٹی قیمت 1200",
        "5 peti kul 1200, yaar, har peti ka",
    ] {
        let message = format!("{start}{end}");
        for (name, said) in [
            ("amount", sale(&[("qty", "q.n1")], "q.n2")),
            ("rate", sale(&[("qty", "q.n1"), ("rate", "q.n2")], "")),
            ("value", sale(&[("qty", "q.n1"), ("value", "q.n2")], "")),
            ("qty", sale(&[("qty", "q.n2")], "")),
            ("both", sale(&[("qty", "q.n2")], "q.n2")),
        ] {
            let reply = Books::new("open_trip_goods").say(&message, &[said]);
            let context = format!("{end} [{name}]");
            let Some(card) = reply.draft.as_ref() else {
                continue;
            };
            if card.action != DraftAction::TripOtherSale {
                continue;
            }
            if !text(card, "amount").is_empty() {
                failed.push(format!("{context}: total filled: {}", brief(&reply)));
            } else if !card.missing.iter().any(|k| k == "amount") {
                failed.push(format!("{context}: total not asked: {}", brief(&reply)));
            }
            if !matches!(text(card, "qty"), "" | "5") {
                failed.push(format!("{context}: qty is not 5: {}", brief(&reply)));
            }
        }
    }
    check(&failed);
}

/// The same freight said once is one entry: a second cost row, a third and a bare row that repeat
/// it are all that freight, never a second cost.
#[test]
fn the_freight_said_once_is_one_entry_however_many_rows_repeat_it() {
    let mut failed = Vec::new();
    let message = "safar pe 30 peti saib 900 rate kharide, kiraya 1500";
    let buy = row(
        &[("kind", "safar"), ("step", "purchase")],
        &[
            ("item", "saib"),
            ("qty", "q.n1"),
            ("rate", "q.n2"),
            ("kiraya", "q.n3"),
        ],
    );
    let cost = |reason: &str| {
        row(
            &[("amount", "q.n3"), ("kind", "safar"), ("step", "cost")],
            &[("reason", reason)],
        )
    };
    let bare = row(&[("amount", "q.n3")], &[]);
    for (name, rows) in [
        (
            "two cost rows",
            vec![buy.clone(), cost("kiraya"), cost("truck")],
        ),
        (
            "cost and bare",
            vec![buy.clone(), cost("kiraya"), bare.clone()],
        ),
        (
            "three cost rows",
            vec![buy.clone(), cost("kiraya"), cost("truck"), cost("gari")],
        ),
        ("bare twice", vec![buy.clone(), bare.clone(), bare.clone()]),
    ] {
        let reply = Books::new("open_trip_goods").say(message, &rows);
        let context = name.to_string();
        holds(
            &mut failed,
            &reply,
            DraftAction::TripPurchase,
            &[("l1_freight", "1500")],
            &context,
        );
        if reply.draft.as_ref().is_some_and(|c| c.queued.is_some()) {
            failed.push(format!("{context}: the freight is counted twice"));
        }
    }
    // A sale said twice with the same number is one sale.
    let sale = row(
        &[("amount", "q.n2"), ("kind", "safar"), ("step", "sale")],
        &[("qty", "q.n1")],
    );
    let reply =
        Books::new("open_trip_goods").say("safar ka maal becha 5 peti 6000", &[sale.clone(), sale]);
    if reply.draft.as_ref().is_some_and(|c| c.queued.is_some()) {
        failed.push("two identical sale rows: the sale is counted twice".to_owned());
    }
    check(&failed);
}

/// The fourth money review (17-12-2026): the qty of a sale is a count, never the price, and one total
/// for two counts is asked.
#[test]
fn the_qty_of_a_sale_is_a_count_and_one_total_for_two_counts_is_asked() {
    let mut failed = Vec::new();
    let start = "safar ka maal dusri dukan pe becha ";
    let sale = |words: &[(&str, &str)], amount: &str| {
        row(
            &[("amount", amount), ("kind", "safar"), ("step", "sale")],
            words,
        )
    };
    // The price (or the total) said in a way that the model may put in the qty box.
    for end in [
        "5 peti 1200 rate",
        "5 peti 1200 bhao",
        "5 peti @1200",
        "5 peti 1200 peti",
        "5 peti malta 1200 nag",
        "5 peti 1200 kilo",
        "5 peti malta rate 1200",
        "5 پیٹی 1200 ریٹ",
    ] {
        let message = format!("{start}{end}");
        for (name, said) in [
            ("qty", sale(&[("qty", "q.n2")], "")),
            ("qty and amount", sale(&[("qty", "q.n2")], "q.n2")),
            (
                "qty and rate",
                sale(&[("qty", "q.n2"), ("rate", "q.n2")], ""),
            ),
            ("qty total", sale(&[("qty", "q.n2"), ("total", "q.n2")], "")),
        ] {
            let reply = Books::new("open_trip_goods").say(&message, &[said]);
            let context = format!("{end} [{name}]");
            let Some(card) = reply.draft.as_ref() else {
                continue;
            };
            if card.action != DraftAction::TripOtherSale {
                continue;
            }
            if !matches!(text(card, "qty"), "" | "5") {
                failed.push(format!("{context}: qty is not a count: {}", brief(&reply)));
            }
            if text(card, "amount") == "1200" && !end.contains("5 peti 1200 peti") {
                failed.push(format!(
                    "{context}: the price is the total: {}",
                    brief(&reply)
                ));
            }
        }
    }
    // One total for a part of the boxes: asked, whatever box the model uses.
    for end in [
        "5 peti 1200 mein 2 peti",
        "5 peti total 1200 mein 2 peti",
        "5 peti 6000 mein 3 peti",
        "5 peti malta 1200 mein 2 peti",
    ] {
        let message = format!("{start}{end}");
        let price = if end.contains("6000") { "6000" } else { "1200" };
        for (name, said) in [
            ("amount q.n2", sale(&[("qty", "q.n1")], "q.n2")),
            ("rate q.n2", sale(&[("qty", "q.n1"), ("rate", "q.n2")], "")),
            (
                "total q.n2",
                sale(&[("qty", "q.n1"), ("total", "q.n2")], ""),
            ),
            ("typed", sale(&[("qty", "q.n1"), ("amount", price)], "")),
        ] {
            let reply = Books::new("open_trip_goods").say(&message, &[said]);
            let context = format!("{end} [{name}]");
            let Some(card) = reply.draft.as_ref() else {
                continue;
            };
            if card.action != DraftAction::TripOtherSale {
                continue;
            }
            if !text(card, "amount").is_empty() {
                failed.push(format!("{context}: total filled: {}", brief(&reply)));
            } else if !card.missing.iter().any(|k| k == "amount") {
                failed.push(format!("{context}: total not asked: {}", brief(&reply)));
            }
        }
    }
    check(&failed);
}

/// A pack, a weight or a price unit right after the freight number: it is for that unit, never the
/// whole. Asked, and the number is in no other box.
#[test]
fn a_unit_right_after_the_freight_number_is_asked() {
    let mut failed = Vec::new();
    // A trip cost: the model's amount is the freight, so it must be asked.
    for message in [
        "safar ka kiraya 150 peti",
        "safar ka kiraya 150 peti pe",
        "safar ka kiraya 150 nag dukan tak",
        "safar ka kiraya 150 nag wale safar ka",
    ] {
        let said = row(
            &[("amount", "q.n1"), ("kind", "safar"), ("step", "cost")],
            &[("reason", "kiraya")],
        );
        let reply = Books::new("open_trip_goods").say(message, &[said]);
        let Some(card) = reply.draft.as_ref() else {
            continue;
        };
        if card.action == DraftAction::TripCost && text(card, "amount") == "150" {
            failed.push(format!(
                "{message}: the freight is filled: {}",
                brief(&reply)
            ));
        }
    }
    // A purchase: the freight is asked and 150 is in no other box.
    let start = "safar pe 30 peti saib 900 rate kharide, ";
    for end in [
        "kiraya 150 peti",
        "kiraya 150 peti pe",
        "kiraya 150 peti ka",
        "kiraye ke 150 peti",
        "kiraya 150 nag dukan tak",
    ] {
        let message = format!("{start}{end}");
        for (name, extra) in [
            ("labour", ("labour", "q.n3")),
            ("other cost", ("other_cost", "q.n3")),
            ("weight", ("l1_weight", "q.n3")),
            ("freight", ("l1_freight", "q.n3")),
            ("charge", ("charge", "q.n3")),
        ] {
            let said = row(
                &[("kind", "safar"), ("step", "purchase")],
                &[("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2"), extra],
            );
            let reply = Books::new("open_trip_goods").say(&message, &[said]);
            let context = format!("{end} [{name}]");
            let Some(card) = reply.draft.as_ref() else {
                continue;
            };
            if card.action != DraftAction::TripPurchase {
                continue;
            }
            for key in ["l1_freight", "l1_labour", "l1_other_cost", "l1_weight"] {
                if text(card, key) == "150" {
                    failed.push(format!("{context}: {key} holds 150: {}", brief(&reply)));
                }
            }
            if text(card, "l1_qty") != "30" {
                failed.push(format!("{context}: qty is not 30: {}", brief(&reply)));
            }
        }
    }
    check(&failed);
}

/// A freight said with "fi peti" and, with no comma, another amount after it: the other amount is
/// never lost. The card refuses (the model must give it an entry), holds it, or names it on the note
/// of a number the model lost twice (plan 114 point 25).
#[test]
fn an_amount_after_an_asked_freight_is_never_lost() {
    let mut failed = Vec::new();
    for message in [
        "safar pe 30 peti saib 900 rate kharide kiraya 50 fi peti 2000 qist di",
        "safar pe 30 peti saib 900 rate kharide kiraya 50 fi peti 2000 cash diye",
    ] {
        let said = row(
            &[("kind", "safar"), ("step", "purchase")],
            &[
                ("item", "saib"),
                ("qty", "q.n1"),
                ("rate", "q.n2"),
                ("kiraya", "q.n3"),
            ],
        );
        let reply = Books::new("open_trip_goods").say(message, &[said]);
        let Some(card) = reply.draft.as_ref() else {
            continue;
        };
        let holds = |c: &DraftCard| c.fields.iter().any(|f| f.text == "2000");
        let queued = card
            .queued
            .as_ref()
            .is_some_and(|q| q.iter().any(|e| e.fields.iter().any(|f| f.text == "2000")));
        let noted = card.warnings.iter().flatten().any(|w| {
            w.code == mandi_services::core::error::ErrorCode::ErrAssistantNumberLeftOut
                && matches!(
                    w.values.get("line"),
                    Some(mandi_services::core::error::ErrorValue::Text(line)) if line.contains("2000")
                )
        });
        if !holds(card) && !queued && !noted {
            failed.push(format!("{message}: the 2000 is nowhere: {}", brief(&reply)));
        }
    }
    check(&failed);
}

/// "kiraya 2 trolley 1500": the freight is asked, and the 1500 is not kept beside it as another entry
/// (the money review, W9). "1500 qist di" after it stays an entry of its own.
#[test]
fn a_number_after_a_vehicle_is_the_freight_and_not_a_second_entry() {
    let mut failed = Vec::new();
    for (end, is_own_entry) in [
        ("kiraya 2 trolley 1500", false),
        ("kiraya 2 trolley 1500 diya", false),
        ("kiraya 2 trolley 1500 qist di", true),
    ] {
        let message = format!("safar pe 30 peti saib 900 rate kharide, {end}");
        let buy = row(
            &[("kind", "safar"), ("step", "purchase")],
            &[("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")],
        );
        // The bare second row: only the amount, the 1500 (the fourth number).
        let bare = row(&[("amount", "q.n4")], &[]);
        let reply = Books::new("open_trip_goods").say(&message, &[buy, bare]);
        let Some(card) = reply.draft.as_ref() else {
            failed.push(format!("{end}: no card: {}", brief(&reply)));
            continue;
        };
        let queued = card.queued.as_ref().map_or(0, |q| {
            q.iter()
                .filter(|e| e.fields.iter().any(|f| f.text == "1500"))
                .count()
        });
        if card.action != DraftAction::TripPurchase {
            failed.push(format!("{end}: not a purchase: {}", brief(&reply)));
        } else if is_own_entry {
            // His own payment: it is on a card or queued, never dropped.
            let on_card = card.fields.iter().any(|f| f.text == "1500");
            if !on_card && queued == 0 {
                failed.push(format!("{end}: the 1500 is nowhere: {}", brief(&reply)));
            }
        } else if queued > 0 || !card.missing.iter().any(|k| k == "l1_freight") {
            failed.push(format!(
                "{end}: freight not asked or 1500 queued: {}",
                brief(&reply)
            ));
        }
    }
    check(&failed);
}

/// An expense said beside a sale ("5 peti kharcha 1200") is never the total, the qty or the rate of
/// the sale. With a second number ("5 peti 6000 mein becha, kharcha 1200") the 6000 may be the total,
/// and the 1200 is on a card, queued, or the app asks: it is never lost without a word.
#[test]
fn an_expense_beside_a_sale_is_never_its_total_qty_or_rate() {
    let mut failed = Vec::new();
    for start in [
        "safar ka maal dusri dukan pe becha ",
        "bagh wala maal mandi mein bech diya ",
    ] {
        let kind = if start.starts_with("safar") {
            "safar"
        } else {
            "bagh"
        };
        for (end, total) in [
            ("5 peti 6000 mein becha, kharcha 1200", "6000"),
            ("5 peti 6000 mein becha, 1200 kharcha laga", "6000"),
            ("5 peti 6000 mein becha, خرچہ 1200", "6000"),
            ("5 peti 6000 kharcha 1200", ""),
            ("5 peti 6000 mein farokht hua", "6000"),
            ("5 peti 6000 mein farokht hui", "6000"),
        ] {
            let message = format!("{start}{end}");
            let expense = if end.contains("1200") { "1200" } else { "" };
            for (key, value) in [
                ("qty", "q.n3"),
                ("rate", "q.n3"),
                ("total", "q.n3"),
                ("value", "q.n3"),
                ("amount", "q.n3"),
                ("frame", "q.n3"),
                ("amount", "1200"),
                ("qty", "q.n2"),
                ("total", "q.n2"),
                ("frame", "q.n2"),
            ] {
                let mut words = vec![("item", "malta"), ("qty", "q.n1")];
                let amount = if key == "frame" { value } else { "" };
                if key != "frame" && key != "qty" {
                    words.push((key, value));
                }
                if key == "qty" {
                    words.retain(|(k, _)| *k != "qty");
                    words.push(("qty", value));
                }
                let said = row(
                    &[("amount", amount), ("kind", kind), ("step", "sale")],
                    &words,
                );
                let reply = Books::new("open_trip_goods").say(&message, &[said]);
                let context = format!("{end} [{key} {value}]");
                let Some(card) = reply.draft.as_ref() else {
                    continue;
                };
                if !matches!(
                    card.action,
                    DraftAction::TripOtherSale | DraftAction::GardenOtherSale
                ) {
                    continue;
                }
                for box_key in ["amount", "qty", "rate"] {
                    if !expense.is_empty() && text(card, box_key) == expense {
                        failed.push(format!(
                            "{context}: the expense is in {box_key}: {}",
                            brief(&reply)
                        ));
                    }
                }
                let got = text(card, "amount");
                if !got.is_empty() && got != total {
                    failed.push(format!("{context}: total {got:?}: {}", brief(&reply)));
                }
                if got.is_empty() && !card.missing.iter().any(|k| k == "amount") {
                    failed.push(format!("{context}: the total is not asked"));
                }
            }
        }
    }
    check(&failed);
}

/// The sixth review: a counting word between the freight word and its number never hides it, and a
/// second amount after it is never taken for it. One number, one use, whatever box the model uses.
#[test]
fn a_counting_word_never_hides_the_freight_and_a_second_amount_is_never_lost() {
    let mut failed = Vec::new();
    let start = "safar pe 30 peti saib 900 rate kharide, ";
    // (ending, the freight number, the other amount that must never be lost)
    for (end, freight, other) in [
        ("kiraya fi peti 150", "150", ""),
        ("kiraya aadha 1500 ka", "1500", ""),
        ("kiraya 30 peti ka 1500", "1500", ""),
        ("kiraya 2 trolley ka 1500", "1500", ""),
        ("kiraya do 150", "150", ""),
        ("kiraya 50 fi peti 2000 cash diye", "50", "2000"),
        ("kiraya 50 fi peti 2000 diye", "50", "2000"),
        ("kiraya fi peti 150, 2000 qist di", "150", "2000"),
        ("kiraya aadha 1500 ka, mazdoori 300", "1500", "300"),
    ] {
        let message = format!("{start}{end}");
        let numbers = [30, 900];
        let place_of = |value: &str| {
            let mut all: Vec<String> = numbers.iter().map(ToString::to_string).collect();
            for word in end.split(|c: char| !c.is_ascii_digit()) {
                if !word.is_empty() {
                    all.push(word.to_owned());
                }
            }
            all.iter()
                .rposition(|n| n == value)
                .map_or(String::new(), |at| format!("q.n{}", at + 1))
        };
        let freight_at = place_of(freight);
        let other_at = place_of(other);
        for (name, model_words, bare) in [
            ("no freight box, bare row", vec![], Some(freight_at.clone())),
            (
                "kiraya box, bare row",
                vec![("kiraya", freight_at.clone())],
                Some(freight_at.clone()),
            ),
            (
                "l1_freight box",
                vec![("l1_freight", freight_at.clone())],
                None,
            ),
            (
                "freight box, bare row",
                vec![("freight", freight_at.clone())],
                Some(freight_at.clone()),
            ),
            ("labour box", vec![("l1_labour", freight_at.clone())], None),
            (
                "other_cost box",
                vec![("l1_other_cost", freight_at.clone())],
                None,
            ),
            ("nothing at all", vec![], None),
        ] {
            let mut words = vec![("item", "saib"), ("qty", "q.n1"), ("rate", "q.n2")];
            for (key, value) in &model_words {
                words.push((key, value.as_str()));
            }
            let mut rows = vec![row(&[("kind", "safar"), ("step", "purchase")], &words)];
            if let Some(at) = &bare {
                rows.push(row(&[("amount", at.as_str())], &[]));
            }
            if !other.is_empty() {
                rows.push(row(&[("amount", other_at.as_str())], &[]));
            }
            let reply = Books::new("open_trip_goods").say(&message, &rows);
            let context = format!("{end} [{name}]");
            let Some(card) = reply.draft.as_ref() else {
                // No card: the app asks, nothing is saved.
                continue;
            };
            let on = |c: &DraftCard, v: &str| c.fields.iter().any(|f| f.text == v);
            let queued_with = |v: &str| {
                card.queued.as_ref().map_or(0, |q| {
                    q.iter()
                        .filter(|e| e.fields.iter().any(|f| f.text == v))
                        .count()
                })
            };
            // The freight number is never beside the card as an entry of its own.
            if !freight.is_empty() && queued_with(freight) > 0 && bare.is_some() {
                failed.push(format!(
                    "{context}: {freight} is queued again: {}",
                    brief(&reply)
                ));
            }
            // The other amount is on the card or queued, never dropped.
            if !other.is_empty() && !on(card, other) && queued_with(other) == 0 {
                failed.push(format!("{context}: {other} is nowhere: {}", brief(&reply)));
            }
        }
    }
    check(&failed);
}
