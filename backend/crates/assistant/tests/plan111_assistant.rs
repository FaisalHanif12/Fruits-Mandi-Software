//! Plan 111 I4 (Umar's two failures of 04-12-2026), through the real loop with no model replies:
//! any call to the model would end the question as an error, so an answer proves that none was made.
//!
//! - "total gurahi kitni hai" and every other spelling is the tile کل اگراہی (PRD 9.1, FR-7.76):
//!   buyers' dues + sellers' dues + dead amount + open money lent, never the buyers' dues alone.
//!   اگراہی with nobody named means the same; the buyers' own words stay the buyers' dues.
//! - "tum kon ho" is the app's fixed identity answer, in the app language, not counted.
//!
//! The worked day after Events 1 to 5 (today 10-10-26) with 5,000 lent to اسلم, so the total
//! (26,564) differs from the buyers' dues (21,564).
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

use harness::{Harness, answer_of, balance, figures, money};
use mandi_assistant::answer::{AnswerPart, AnswerSource};
use mandi_assistant::ask::{AskOutcome, AskReply};
use mandi_assistant::client::RecordedClient;
use mandi_assistant::understand::{Reader, asks_total_dues, plan_reads, understand};
use mandi_services::core::accounts::BalanceSide;
use mandi_services::core::auth::{Language, PrefKey};
use mandi_services::core::dates::BusinessDate;
use mandi_services::core::lent::{LentPersonCreateInput, MoneyLentInput};
use mandi_services::{lent, vouchers};

/// The identity words of plan 111, as the Fluent files hold them.
const IDENTITY_UR: &str = "میں عدنان اسسٹنٹ ہوں۔ میں اس دکان کے تمام کھاتوں اور حسابات سے متعلق آپ کے ہر سوال کا جواب دے سکتا ہوں۔";
const IDENTITY_EN: &str =
    "I am Adnan Assistant. I can answer any question about this shop's ledgers and accounts.";

fn instant(h: Harness) -> Harness {
    h.runtime.set_local(true);
    h.runtime.set_read_first(true);
    h.runtime.set_instant(true);
    h
}

/// The worked day and 5,000 lent to Aslam: buyers owe 21,564, everyone owes the shop 26,564.
fn lent_day() -> Harness {
    let h = Harness::day();
    let w = &h.world;
    let person = lent::person_create(
        &w.env.ctx,
        &w.owner,
        &LentPersonCreateInput {
            name_ur: "اسلم".into(),
            name_en: "Aslam".into(),
            phone: None,
            staff_id: None,
            confirmed_rules_words: vec!["اسلم".into(), "Aslam".into()],
        },
    )
    .unwrap();
    vouchers::save_money_lent(
        &w.env.ctx,
        &w.owner,
        &MoneyLentInput {
            date: "10-10-2026".into(),
            person_account_id: Some(person.account.id),
            amount: "5,000".into(),
            reason: "ghar".into(),
            return_by: None,
            narration: None,
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    instant(h)
}

fn no_model(h: &Harness, question: &str, conversation: Option<&str>) -> AskReply {
    let client = RecordedClient::new(Vec::new());
    let reply = h.ask_with(question, conversation, &client);
    assert!(
        client.requests().is_empty(),
        "{question}: the model was called"
    );
    reply
}

/// The one figure of an instant answer, in whole rupees, with its tick.
fn one_figure(h: &Harness, question: &str) -> (i64, bool, AskReply) {
    let reply = no_model(h, question, None);
    assert_eq!(
        reply.outcome,
        AskOutcome::Answered,
        "{question}: {reply:#?}"
    );
    assert_eq!(reply.count_today, 0, "{question}: not counted");
    let shown = figures(answer_of(&reply));
    assert_eq!(shown.len(), 1, "{question}: {reply:#?}");
    (money(shown[0].0), shown[0].1, reply.clone())
}

#[test]
fn total_gurahi_in_every_spelling_is_the_total_dues_tile_with_its_four_parts() {
    let h = lent_day();
    let tiles = mandi_reports::dashboard::tiles_now(h.world.env.ctx.db())
        .unwrap()
        .tiles;
    // The tile and its four parts: buyers 21,564, sellers 0, dead 0, money lent 5,000.
    assert_eq!(tiles.total_dues_paisa.rupees(), 26_564);
    assert_eq!(tiles.buyers_dues_paisa.rupees(), 21_564);
    assert_eq!(tiles.sellers_dues_paisa.rupees(), 0);
    assert_eq!(tiles.dead_amount_paisa.rupees(), 0);
    for question in [
        "total gurahi kitni hai?",
        "total gurahi kitni hai",
        "Total Gurahi kitni he",
        "kul gurahi kitni hai",
        "total gurahee kitni hai",
        "total garahi kitni hai",
        "total grahi kitni hai",
        "total ugrahi kitni hai",
        "total agrahi kitni hai",
        "gurahi total kitni hai",
        "kul ugrahi kitni hai",
        "ٹوٹل اگراہی کتنی ہے",
        "ٹوٹل گراہی کتنی ہے",
        "کل اگراہی کتنی ہے",
        // اگراہی with nobody named means the shop's total too (lead decision, plan 111).
        "ugrahi kitni hai",
        "gurahi kitni hai",
        "dukan ki ugrahi kitni hai",
        "اگراہی کتنی ہے",
    ] {
        let (rupees, checked, reply) = one_figure(&h, question);
        assert_eq!(rupees, 26_564, "{question}");
        assert!(checked, "{question}: checked against its four parts");
        assert!(
            answer_of(&reply)
                .sources
                .iter()
                .any(|s| matches!(s, AnswerSource::Tiles { .. })),
            "{question}: the tiles button"
        );
        assert!(
            answer_of(&reply)
                .sources
                .iter()
                .any(|s| matches!(s, AnswerSource::Report { .. })),
            "{question}: the report button"
        );
    }
}

#[test]
fn the_buyers_own_words_stay_the_buyers_dues() {
    let h = lent_day();
    for question in [
        "buyers ke dues kitne hain",
        "gahakon ke kul bakaya",
        "dues kitne hain",
    ] {
        let (rupees, _, _) = one_figure(&h, question);
        assert_eq!(rupees, 21_564, "{question}");
    }
}

#[test]
fn only_the_total_words_ask_the_total_dues() {
    for yes in [
        "total gurahi kitni hai?",
        "kul gurahi",
        "total ugrahi",
        "ٹوٹل اگراہی",
        "ugrahi kitni hai",
        "gurahi kitni hai",
        "اگراہی کتنی ہے",
    ] {
        assert!(asks_total_dues(yes), "{yes}");
    }
    for no in [
        "buyers dues",
        "gahakon ke zimme kitna hai",
        "akram ki ugrahi",
        "aaj ki ugrahi",
        "kis se ugrahi karni hai",
        "collector wise gurahi",
    ] {
        assert!(!asks_total_dues(no), "{no}");
    }
}

/// The buyers' own words are read as the buyers' dues (the tile and R20), never the total, whether
/// the app answers them itself or the model does with what the app read ahead for it.
#[test]
fn buyers_dues_gahakon_ke_zimme_and_the_urdu_words_stay_r20() {
    let h = lent_day();
    let reader = Reader {
        ctx: &h.world.env.ctx,
        actor: &h.world.owner,
        language: Language::Ur,
        today: BusinessDate::from_ymd(2026, 10, 10).unwrap(),
        partner_locked: false,
    };
    for question in ["buyers dues", "gahakon ke zimme", "گاہکوں کے ذمے"] {
        let u = understand(&reader, question);
        assert!(!u.total_dues, "{question}: {u:#?}");
        assert!(!asks_total_dues(question), "{question}");
        let reads = plan_reads(&u).map(|reads| {
            reads
                .iter()
                .map(|r| format!("{} {}", r.tool, r.input))
                .collect::<Vec<_>>()
                .join(" | ")
        });
        println!(
            "{question}: sure={} figures={:?} reads={reads:?}",
            u.sure, u.figures.value
        );
        assert!(
            reads.as_deref().is_some_and(|r| r.contains("R20")),
            "{question}: {reads:?}"
        );
    }
}

#[test]
fn one_persons_ugrahi_is_still_his_own_balance() {
    let h = lent_day();
    for question in ["akram ki ugrahi kitni hai", "akram se gurahi kitni hai"] {
        let reply = no_model(&h, question, None);
        let shown = figures(answer_of(&reply));
        assert_eq!(balance(shown[0].0), (2_880, BalanceSide::Dr), "{question}");
    }
}

/// The identity answer of a reply: its one text part.
fn identity_text(reply: &AskReply) -> String {
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    let answer = answer_of(reply);
    assert!(answer.sources.is_empty(), "no button");
    assert!(answer.tables.is_empty() && answer.charts.is_empty());
    assert!(answer.print.is_none(), "nothing to print");
    assert!(!answer.advice);
    match answer.parts.as_slice() {
        [AnswerPart::Text { text }] => text.clone(),
        other => panic!("not one text: {other:?}"),
    }
}

#[test]
fn who_are_you_is_the_fixed_answer_in_the_app_language_and_is_not_counted() {
    let h = instant(Harness::day());
    for question in [
        "tum kon ho?",
        "tum kaun ho",
        "ap kon ho",
        "aap kaun hain",
        "who are you?",
        "what are you",
        "apna taaruf",
        "tumhara naam kya hai",
        "تم کون ہو",
        "آپ کون ہیں",
    ] {
        let reply = no_model(&h, question, None);
        assert_eq!(identity_text(&reply), IDENTITY_UR, "{question}");
        assert_eq!(reply.count_today, 0, "{question}: not counted");
    }
    let (rows, _, _) = mandi_services::assistant::list_questions(&h.world.env.ctx, 0, 1).unwrap();
    let row = rows.first().expect("a row");
    assert_eq!(row.finish_reason.as_deref(), Some("local"));
    assert_eq!(row.model_calls, Some(0));
    assert!(!row.counted);
    assert_eq!(row.tool_calls_json, "[]", "no read of the books");

    mandi_services::settings::set_pref(&h.world.env.ctx, &h.world.owner, PrefKey::Language, "en")
        .unwrap();
    let reply = no_model(&h, "who are you", None);
    assert_eq!(identity_text(&reply), IDENTITY_EN);
}

#[test]
fn a_follow_up_after_who_are_you_still_leans_on_the_question_before() {
    let h = instant(Harness::day());
    let first = no_model(&h, "akram ka bakaya", None);
    let id = first.conversation_id.clone();
    let who = no_model(&h, "tum kon ho", Some(&id));
    assert_eq!(who.conversation_id, id);
    assert_eq!(identity_text(&who), IDENTITY_UR);
    let next = no_model(&h, "aur arshad ka?", Some(&id));
    assert_eq!(next.outcome, AskOutcome::Answered, "{next:#?}");
    let shown = figures(answer_of(&next));
    assert_eq!(balance(shown[0].0), (18_684, BalanceSide::Dr), "{next:#?}");
}
