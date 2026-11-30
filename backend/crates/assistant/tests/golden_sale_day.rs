//! The 7 golden questions of plan 106 (Umar, 30-11-2026; PRD FR-7.77, FR-7.78, FR-7.87):
//! a part of a question that leaves out the period, party or item takes it from the earlier part.
//! First the 4 wordings of "the last بکری ... who the most" (the day of that بکری, never the year),
//! then the party carried, the item carried and a follow-up. Recorded model replies, no network;
//! the app runs as it ships (reads ahead, local and instant answers on).
//!
//! The books: the PRD worked day (Events 1 to 5, 10-10-26), then on 11-10-26 two more بکری:
//! بکری 3, کریم's 10 سیب to اکرم at 500 (5,000), and بکری 4, رحیم's 2 کیلا to ارشد at 600 (1,200).
//! So the day's leaders (کریم, اکرم, سیب) differ from the year's (رحیم, ارشد, کیلا), and the
//! latest بکری (4) is not the whole day (6,200).
#![cfg(test)]

#[path = "../../services/tests/common/mod.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/plain_text.rs"]
mod plain;
#[path = "support/worked.rs"]
mod worked;
#[allow(dead_code)]
#[path = "../../services/tests/bikri_preview/support.rs"]
mod world;

use harness::{Harness, answer_of, balance, count, figures, money};
use mandi_assistant::answer::AnswerSource;
use mandi_assistant::ask::{AskOutcome, AskReply};
use mandi_assistant::results::Words;
use mandi_assistant::understand::{RankAsk, RankBy, RankDays, RankedSide, Reader, understand};
use mandi_services::assistant;
use mandi_services::bikri;
use mandi_services::core::accounts::BalanceSide;
use mandi_services::core::auth::Language;
use mandi_services::core::bikri::{BikriDraft, BikriSaveInput, HeaderInput};
use mandi_services::core::dates::BusinessDate;
use serde_json::{Value, json};

/// رحیم, کریم, اکرم, ارشد as the row keys of the views.
struct Keys {
    rahim: String,
    karim: String,
    akram: String,
    arshad: String,
}

fn save_one(w: &world::World, seller: i64, item: i64, buyer: i64, qty: &str, rate: &str) {
    let mut lot = world::bare_lot(w, "lot-1", seller, item, qty);
    lot.sales = vec![world::sale("s-1", buyer, qty, rate)];
    let draft = BikriDraft {
        header: HeaderInput {
            entry_date: "11-10-2026".into(),
            ..world::header()
        },
        lots: vec![lot],
    };
    bikri::save(
        &w.env.ctx,
        &w.owner,
        &BikriSaveInput {
            draft,
            confirm_cash_below_zero: false,
        },
    )
    .expect("the بکری");
}

/// The books above, today 11-10-26, as the app runs.
fn shop() -> (Harness, Keys) {
    let w = worked::worked_day();
    worked::events_1_to_5(&w);
    common::set_today(&w.env, 2026, 10, 11);
    save_one(&w, w.karim, w.apple, w.akram, "10", "500");
    save_one(&w, w.rahim, w.banana, w.arshad, "2", "600");
    let keys = Keys {
        rahim: format!("a{}", w.rahim),
        karim: format!("a{}", w.karim),
        akram: format!("a{}", w.akram),
        arshad: format!("a{}", w.arshad),
    };
    let h = Harness::over(w);
    // As the app ships (Runtime::new): the reads ahead, the app's own answers and the instant ones.
    h.runtime.set_read_first(true);
    h.runtime.set_local(true);
    h.runtime.set_instant(true);
    (h, keys)
}

fn usage() -> Value {
    json!({"completion_tokens": 90, "completion_tokens_details": {"reasoning_tokens": 20},
           "prompt_tokens": 7000, "prompt_tokens_details": {"cached_tokens": 6000}})
}

/// A recorded reply with the final answer.
fn says(text: &str) -> Value {
    let content = json!({"kind": "answer", "text": text, "show": [], "next": [], "choose": null,
                         "entry": null, "nearest": null})
    .to_string();
    json!({"model": "openai/gpt-6-luna", "usage": usage(), "choices": [{"finish_reason": "stop",
           "message": {"role": "assistant", "content": content}}]})
}

/// A recorded reply with tool calls.
fn calls(list: &[(&str, Value)]) -> Value {
    let calls: Vec<Value> = list
        .iter()
        .enumerate()
        .map(|(i, (name, args))| {
            json!({"id": format!("call_{i}"), "type": "function",
                   "function": {"name": name, "arguments": args.to_string()}})
        })
        .collect();
    json!({"model": "openai/gpt-6-luna", "usage": usage(), "choices": [
           {"finish_reason": "tool_calls",
            "message": {"role": "assistant", "content": null, "tool_calls": calls}}]})
}

fn text_of(reply: &AskReply) -> String {
    let words = Words::new().unwrap();
    plain::plain_text(answer_of(reply), Language::Ur, &words)
}

/// The tool messages of a request, as the model reads them.
fn tool_results(request: &Value) -> Vec<Value> {
    request["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "tool")
        .map(|m| serde_json::from_str(m["content"].as_str().unwrap()).unwrap())
        .collect()
}

fn result_of(request: &Value, id: &str) -> Value {
    tool_results(request)
        .into_iter()
        .find(|r| r["id"] == id)
        .unwrap_or_else(|| panic!("no result {id} in the request"))
}

fn model_calls(h: &Harness, reply: &AskReply) -> Option<i64> {
    assistant::get_question(&h.world.env.ctx, reply.question_id)
        .unwrap()
        .unwrap()
        .model_calls
}

/// The analytics sources of an answer, as (view, from, to).
fn views_of(reply: &AskReply) -> Vec<(String, String, String)> {
    answer_of(reply)
        .sources
        .iter()
        .filter_map(|s| match s {
            AnswerSource::Analytics { view, filters, .. } => Some((
                view.code().to_owned(),
                filters.from.clone(),
                filters.to.clone(),
            )),
            _ => None,
        })
        .collect()
}

fn day_view(view: &str) -> (String, String, String) {
    (view.into(), "2026-10-11".into(), "2026-10-11".into())
}

/// The analytics reads of the log, as (view, input).
fn logged_tools(h: &Harness, reply: &AskReply) -> Vec<Value> {
    let row = assistant::get_question(&h.world.env.ctx, reply.question_id)
        .unwrap()
        .unwrap();
    serde_json::from_str(&row.tool_calls_json).unwrap()
}

// ---- 1: Umar's question ------------------------------------------------------------------------

const UMAR: &str = "last bikri kab thi or kitni thi or kis beopari ne sab se ziyada bikri krwaye ?";

fn umar_answer(keys: &Keys) -> String {
    let k = &keys.karim;
    format!(
        "آخری بکری {{{{r1.latest_bikri.bikri}}}}، {{{{r1.latest_bikri.date}}}} کو ہوئی؛ خام بکری \
         {{{{r1.totals.gross}}}} تھی۔\n• {{{{r3.sale_day}}}} کو سب سے زیادہ بکری \
         {{{{r3.rows.{k}.name}}}} نے کروائی: {{{{r3.rows.{k}.gross}}}}۔"
    )
}

#[test]
fn g1_the_top_seller_is_of_the_last_bikris_day_in_one_call() {
    let (h, keys) = shop();
    let (reply, requests) = h.ask(UMAR, None, vec![says(&umar_answer(&keys))]);
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    // No call is spent on choosing a read: the app read R1, R5 and the day's view B (NFR-AI-3).
    assert_eq!(requests.len(), 1, "one model call");
    assert_eq!(model_calls(&h, &reply), Some(1));
    // The latest بکری is بکری 4 (1,200); the day's top seller is کریم (5,000), not the year's
    // رحیم (30,600). The day's seller figures (6,200) are the day's خام بکری.
    let figs = figures(answer_of(&reply));
    assert_eq!(money(figs[0].0), 1_200, "{figs:?}");
    assert_eq!(money(figs[1].0), 5_000, "{figs:?}");
    let text = text_of(&reply);
    assert!(text.contains("11-10-26 کو سب سے زیادہ بکری کریم"), "{text}");
    assert_eq!(views_of(&reply), [day_view("B")]);
    let view = result_of(&requests[0], "r3");
    assert_eq!(view["filters"]["from"], "2026-10-11", "{view}");
    assert_eq!(view["filters"]["to"], "2026-10-11");
    assert_eq!(view["sale_day"]["date"], "2026-10-11");
    assert!(
        view["note"]
            .as_str()
            .unwrap()
            .contains("never answer it for"),
        "{view}"
    );
    assert_eq!(
        view["rows"].as_array().unwrap()[0]["key"],
        keys.karim.as_str(),
        "{view}"
    );
    assert_eq!(view["totals"]["gross"]["rs"], 6_200, "{view}");
    h.scan_requests();

    // What happened live on 30-11-2026: the model read view B of this year (or of all the books)
    // and answered the second part with it. Refused, the day's read is named, and only the day is
    // shown; a second such answer shows no model words at all.
    for bad in [
        json!({"view": "B", "period": "this_year"}),
        json!({"view": "B"}),
    ] {
        let (h, keys) = shop();
        let r = &keys.rahim;
        let wrong = format!("• {{{{r4.rows.{r}.name}}}}: {{{{r4.rows.{r}.gross}}}}۔");
        let (reply, requests) = h.ask(
            UMAR,
            None,
            vec![
                calls(&[("analytics", bad.clone())]),
                says(&wrong),
                says(&umar_answer(&keys)),
            ],
        );
        assert_eq!(reply.outcome, AskOutcome::Answered, "{bad}: {reply:#?}");
        let failed = requests[2]["messages"].as_array().unwrap().last().unwrap()["content"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(
            serde_json::from_str::<Value>(&failed).unwrap()["check_failed"],
            json!([{"rule": "scope", "at": "r4", "cite_instead": ["r3"]}]),
            "{bad}"
        );
        // The day's figure is shown, never the year's (30,600).
        let figs = figures(answer_of(&reply));
        assert_eq!(money(figs[1].0), 5_000, "{bad}: {figs:?}");
        assert!(views_of(&reply).contains(&day_view("B")), "{bad}");
        let (h, keys) = shop();
        let r = &keys.rahim;
        let wrong = format!("• {{{{r4.rows.{r}.name}}}}: {{{{r4.rows.{r}.gross}}}}۔");
        let (reply, _) = h.ask(
            UMAR,
            None,
            vec![
                calls(&[("analytics", bad.clone())]),
                says(&wrong),
                says(&wrong),
            ],
        );
        assert_eq!(reply.outcome, AskOutcome::ChecksFailed, "{bad}: {reply:#?}");
    }
    the_day_is_carried_only_to_a_later_ranking_with_no_period_of_its_own(&h);
}

/// Which wordings carry the day (his own two other tries from the log among them), and which keep
/// their usual reading.
fn the_day_is_carried_only_to_a_later_ranking_with_no_period_of_its_own(h: &Harness) {
    use RankedSide::{Buyers, Items, Sellers};
    let ask_of = |question: &str| -> Option<RankAsk> {
        let reader = Reader {
            ctx: &h.world.env.ctx,
            actor: &h.world.owner,
            language: Language::Ur,
            today: BusinessDate::parse_iso("2026-10-11").unwrap(),
            partner_locked: false,
        };
        understand(&reader, question).sale_day
    };
    let latest = RankDays::Latest;
    for (question, of, side) in [
        (
            "last bikri kab thi or kitni thi or sab se ziyada kis beopari ne bikri krwaye ?",
            latest.clone(),
            Sellers,
        ),
        (
            "last bikri  kab ki thi or kitni thi or sab se ziyada bikri  kis beopari ne krwai ?",
            latest.clone(),
            Sellers,
        ),
        (
            "آخری بکری کب تھی اور کتنی تھی اور سب سے زیادہ بکری کس بیوپاری نے کروائی؟",
            latest.clone(),
            Sellers,
        ),
        (
            "when was the last sale and which seller sold the most?",
            latest.clone(),
            Sellers,
        ),
        (
            "last bikri kab thi sab se zyada kis beopari ne bikri karwai",
            latest.clone(),
            Sellers,
        ),
        (
            "is mahine ki aakhri bikri kab thi aur sab se zyada kis ne bikri krwai",
            latest.clone(),
            Sellers,
        ),
        (
            "aakhri bikri kab thi, sab se zyada kaun sa maal bika",
            latest.clone(),
            Items,
        ),
        (
            "last bikri kab thi aur sab se kam kis gahak ne liya",
            latest.clone(),
            Buyers,
        ),
        (
            "bikri number 1 kab thi aur sab se zyada kis beopari ne",
            RankDays::Number(1),
            Sellers,
        ),
    ] {
        let ask = ask_of(question).unwrap_or_else(|| panic!("{question}"));
        assert_eq!(
            (ask.of, ask.sides.as_slice()),
            (of, [side].as_slice()),
            "{question}"
        );
        assert_eq!(ask.by, RankBy::Sale, "{question}");
    }
    for question in [
        // The ranking comes first, or no بکری is asked first.
        "sab se zyada kis beopari ne bikri karwai aur last bikri kab thi",
        "sab se zyada kis beopari ne bikri karwai",
        // A balance is of now, a ranking over days is of no one day.
        "pichli bikri kab thi aur sab se zyada bakaya kis ka hai",
        "pichli bikri kab thi aur sab se zyada bikri kis din hui",
        "pichli bikri kab thi aur sab se zyada bikri kab hui",
        // A rate, and a number that is a count.
        "pichli bikri mein kele ka sab se zyada rate kya tha",
        "sab se zyada bikri 3 beopariyon ki batao",
    ] {
        assert_eq!(ask_of(question), None, "{question}");
    }
}

// ---- 2: the top buyer of that day ----------------------------------------------------------------

#[test]
fn g2_the_top_buyer_is_of_the_last_bikris_day() {
    let (h, keys) = shop();
    let k = &keys.akram;
    let answer = format!(
        "آخری بکری کی خام بکری {{{{r1.totals.gross}}}} تھی۔\n• {{{{r3.sale_day}}}} کو سب سے زیادہ \
         {{{{r3.rows.{k}.name}}}} نے خریدا: {{{{r3.rows.{k}.purchase_value}}}}۔"
    );
    let (reply, requests) = h.ask(
        "pichli bikri kitni thi aur sab se zyada kis gahak ne khareeda",
        None,
        vec![says(&answer)],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 1);
    let figs = figures(answer_of(&reply));
    // اکرم bought 5,000 on 11-10-26 (the year's top buyer is ارشد, 18,600).
    assert_eq!(money(figs[1].0), 5_000, "{figs:?}");
    assert_eq!(views_of(&reply), [day_view("C")]);
    let rows = result_of(&requests[0], "r3")["rows"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(rows[0]["key"], keys.akram.as_str(), "{rows:?}");
    assert!(
        rows.iter().any(|row| row["key"] == keys.arshad.as_str()),
        "{rows:?}"
    );
    h.scan_requests();
}

// ---- 3: today, its own period --------------------------------------------------------------------

/// "aaj" is the period of the whole question: the top item is today's. The scope guard of the
/// asked days (plan 80) holds every view to today.
#[test]
fn g3_todays_top_item_stays_today() {
    let (h, _) = shop();
    let apple = format!("i{}", h.world.apple);
    let answer = format!(
        "آج خام بکری {{{{r1.totals.gross}}}} ہوئی۔\n• سب سے زیادہ {{{{r1.rows.{apple}.name}}}} \
         بکا: {{{{r1.rows.{apple}.gross}}}}۔"
    );
    let (reply, requests) = h.ask(
        "aaj ki bikri kitni hui aur sab se zyada kaun sa maal bika",
        None,
        vec![
            calls(&[(
                "analytics",
                json!({"view": "A", "period": "today",
                       "sort": [{"column": "gross", "order": "desc"}]}),
            )]),
            says(&answer),
        ],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 2, "one round of tools, as before");
    let figs = figures(answer_of(&reply));
    assert_eq!(money(figs[0].0), 6_200, "{figs:?}");
    assert_eq!(money(figs[1].0), 5_000, "{figs:?}");
    assert_eq!(views_of(&reply), [day_view("A")]);
    h.scan_requests();
}

// ---- 4: the later part names its own period ------------------------------------------------------

#[test]
fn g4_a_later_part_with_its_own_period_keeps_it() {
    let (h, keys) = shop();
    let r = &keys.rahim;
    let answer = format!(
        "آخری بکری {{{{r1.latest_bikri.date}}}} کو ہوئی۔\n• اس سال سب سے زیادہ بکری \
         {{{{r3.rows.{r}.name}}}} نے کروائی: {{{{r3.rows.{r}.gross}}}}۔"
    );
    let (reply, requests) = h.ask(
        "last bikri kab thi aur is saal sab se zyada kis beopari ne",
        None,
        vec![
            calls(&[(
                "analytics",
                json!({"view": "B", "period": "this_year",
                       "sort": [{"column": "gross", "order": "desc"}]}),
            )]),
            says(&answer),
        ],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 2);
    // رحیم's year: 29,400 + 1,200 = 30,600.
    let figs = figures(answer_of(&reply));
    assert_eq!(money(figs[0].0), 30_600, "{figs:?}");
    assert_eq!(
        views_of(&reply),
        [("B".into(), "2026-01-01".into(), "2026-10-11".into())]
    );
    // The latest بکری is read with no period ("is saal" is the second part's), and no day view.
    let results = tool_results(&requests[0]);
    assert_eq!(results.len(), 2, "R1 and R5 only: {results:?}");
    assert!(
        results.iter().all(|r| r.get("sale_day").is_none()),
        "{results:?}"
    );
    let tools = logged_tools(&h, &reply);
    assert!(tools[0]["input"]["from"].is_null(), "{tools:?}");
    assert_eq!(tools[0]["input"]["bikri"], 4, "{tools:?}");
    h.scan_requests();
}

// ---- 5: the party carried ------------------------------------------------------------------------

/// "akram ka bakaya kitna hai aur pichle mahine kitna khareeda": the buying is اکرم's, last month.
/// Today 01-11-26, so last month is October.
#[test]
fn g5_the_second_part_carries_the_party() {
    let (h, keys) = shop();
    common::set_today(&h.world.env, 2026, 11, 1);
    let k = &keys.akram;
    let answer = format!(
        "{{{{r1.matches.0.name}}}} کے ذمے {{{{r2.balance}}}} باقی ہیں۔\n• \
         {{{{r3.period.label}}}} میں ان کی خریداری {{{{r3.rows.{k}.purchase_value}}}} تھی۔"
    );
    let (reply, requests) = h.ask(
        "akram ka bakaya kitna hai aur pichle mahine kitna khareeda",
        None,
        vec![
            calls(&[
                ("party_card", json!({"party": "r1.matches.0"})),
                (
                    "analytics",
                    json!({"view": "C", "period": "last_month", "buyer": "r1.matches.0"}),
                ),
            ]),
            says(&answer),
        ],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 2, "both parts in one round");
    let figs = figures(answer_of(&reply));
    // He owes 2,880 + 5,380 (بکری 3: 5,000 + 300 + 80) = 8,260; he bought 12,000 + 5,000.
    assert_eq!(balance(figs[0].0), (8_260, BalanceSide::Dr), "{figs:?}");
    assert!(figs[0].1, "checked");
    assert_eq!(money(figs[1].0), 17_000, "{figs:?}");
    assert_eq!(
        views_of(&reply),
        [("C".into(), "2026-10-01".into(), "2026-10-31".into())]
    );
    h.scan_requests();
}

// ---- 6: the item carried -------------------------------------------------------------------------

/// "kele ki bikri is mahine kitni aur commission?": the commission is کیلا's, this month. The app
/// reads view A of the item and the month itself, so one call answers both parts.
#[test]
fn g6_the_second_part_carries_the_item_and_the_month() {
    let (h, _) = shop();
    let banana = format!("i{}", h.world.banana);
    let answer = format!(
        "{{{{r1.label}}}} میں {{{{r3.rows.{banana}.name}}}} کی خام بکری \
         {{{{r3.rows.{banana}.gross}}}} رہی۔\n• اسی مہینے اس پر کمیشن \
         {{{{r3.rows.{banana}.total_comm}}}} بنا۔"
    );
    let (reply, requests) = h.ask(
        "kele ki bikri is mahine kitni aur commission?",
        None,
        vec![says(&answer)],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 1);
    let figs = figures(answer_of(&reply));
    // کیلا this month: 29,400 + 1,200; commission 3,928 + 160.
    assert_eq!(money(figs[0].0), 30_600, "{figs:?}");
    assert_eq!(money(figs[1].0), 4_088, "{figs:?}");
    assert_eq!(
        views_of(&reply),
        [("A".into(), "2026-10-01".into(), "2026-10-11".into())]
    );
    h.scan_requests();
}

// ---- 7: a follow-up keeps the party and the item -----------------------------------------------

/// "akram ne is mahine kitne kele khareede?" then "aur pichle mahine?": اکرم and کیلا, September.
#[test]
fn g7_a_follow_up_keeps_the_party_and_the_item() {
    let (h, _) = shop();
    let first = "{{r2.matches.0.name}} نے {{r1.label}} میں {{r4.totals.qty}} نگ لیے۔";
    let (one, requests) = h.ask(
        "akram ne is mahine kitne kele khareede?",
        None,
        vec![says(first)],
    );
    assert_eq!(one.outcome, AskOutcome::Answered, "{one:#?}");
    assert_eq!(requests.len(), 1);
    assert_eq!(count(figures(answer_of(&one))[0].0), 20);
    let akram = format!("a{}", h.world.akram);
    let banana = format!("i{}", h.world.banana);
    let second = "{{r6.period.label}} میں {{r6.party.name}} کے {{r6.count}} اندراج ہیں۔";
    let (two, requests) = h.ask(
        "aur pichle mahine?",
        Some(&one.conversation_id),
        vec![
            calls(&[(
                "report",
                json!({"id": "R2", "party": akram, "item": banana, "period": "last_month"}),
            )]),
            says(second),
        ],
    );
    assert_eq!(two.outcome, AskOutcome::Answered, "{two:#?}");
    assert_eq!(requests.len(), 2);
    // The earlier question and its answer travel with the follow-up (FR-7.78).
    let sent = requests[0]["messages"].to_string();
    assert!(
        sent.contains("akram ne is mahine kitne kele khareede"),
        "{sent}"
    );
    assert_eq!(count(figures(answer_of(&two))[0].0), 0);
    assert!(
        answer_of(&two).sources.iter().any(|s| matches!(s,
            AnswerSource::Report { id, filters, .. }
                if id.code() == "R2" && filters.from == "2026-09-01" && filters.to == "2026-09-30"
                    && filters.party.as_ref().is_some_and(|p| p.record.id == h.world.akram))),
        "{:#?}",
        answer_of(&two).sources
    );
    h.scan_requests();
}
