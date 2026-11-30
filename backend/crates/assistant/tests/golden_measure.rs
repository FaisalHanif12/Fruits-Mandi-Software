//! The golden questions of plan 107 (Umar, 30-11-2026): every figure says exactly what it is, and
//! it is the measure the words of the question ask; where the words do not decide, the app asks
//! back and shows no figure (section 2b); the answer shows what the app understood (section 2c). Recorded model replies, no network; the app
//! runs as it ships. The books are the lines of Umar's بکری of 30-11-2026:
//!
//! | Lot | Seller | خام بکری | Seller comm 6% | Buyer comm 6% | لاگا 8 per نگ |
//! |---|---|---|---|---|---|
//! | پنڈی (vegetable) | احسان | 38,000 | 2,280 | انس 1,080 + دون 1,200 | 0 |
//! | سیب | احسان | 25,000 | 1,500 | انس 1,500 | انس 160 |
//! | آم (here کیلا) | پومپ والا باغ | 30,000 | 1,800 | مانی 1,800 | مانی 80 |
//!
//! احسان: commission taken from him 3,780; all commission on his goods 7,720. انس: commission and
//! Laga 2,740; bill 45,740.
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

use harness::{Harness, answer_of, figures, money};
use mandi_assistant::ask::{AskOutcome, AskReply, PickChoice};
use mandi_assistant::results::Words;
use mandi_services::assistant;
use mandi_services::bikri;
use mandi_services::core::accounts::{AccountType, BalanceSide};
use mandi_services::core::auth::Language;
use mandi_services::core::bikri::{BikriDraft, BikriSaveInput};
use mandi_services::core::capital::CapitalInput;
use mandi_services::core::khata::KhataCreateInput;
use mandi_services::core::partner_code::PartnerCodeSetInput;
use mandi_services::core::vouchers::{AdvanceInput, RemovedPaymentFields};
use mandi_services::{khata, partner_code};
use serde_json::{Value, json};

struct Shop {
    h: Harness,
    ehsan: String,
    anas: String,
}

fn shop() -> Shop {
    let w = worked::worked_day();
    let add =
        |kind, ur: &str, en: &str| world::add_account(&w.env, &w.owner, kind, ur, en, true, "");
    let ehsan = add(AccountType::Seller, "احسان", "Ehsan");
    let bagh = add(AccountType::Seller, "پومپ والا", "Pump Wala");
    let anas = add(AccountType::Buyer, "انس", "Anas");
    let doon = add(AccountType::Buyer, "دون", "Doon");
    let mani = add(AccountType::Buyer, "مانی", "Mani");
    let mut pindi = world::bare_lot(&w, "lot-1", ehsan, w.mooli, "38");
    pindi.sales = vec![
        world::sale("s-1", anas, "18", "1000"),
        world::sale("s-2", doon, "20", "1000"),
    ];
    let mut seb = world::bare_lot(&w, "lot-2", ehsan, w.apple, "20");
    seb.sales = vec![world::sale("s-3", anas, "20", "1250")];
    let mut aam = world::bare_lot(&w, "lot-3", bagh, w.banana, "10");
    aam.sales = vec![world::sale("s-4", mani, "10", "3000")];
    bikri::save(
        &w.env.ctx,
        &w.owner,
        &BikriSaveInput {
            draft: BikriDraft {
                header: world::header(),
                lots: vec![pindi, seb, aam],
            },
            confirm_cash_below_zero: false,
        },
    )
    .expect("the بکری");
    let h = Harness::over(w);
    h.runtime.set_read_first(true);
    h.runtime.set_local(true);
    h.runtime.set_instant(true);
    Shop {
        h,
        ehsan: format!("a{ehsan}"),
        anas: format!("a{anas}"),
    }
}

fn reply_of(message: Value, finish: &str) -> Value {
    json!({"model": "openai/gpt-6-luna",
           "usage": {"completion_tokens": 90, "prompt_tokens": 7000,
                     "prompt_tokens_details": {"cached_tokens": 6000}},
           "choices": [{"finish_reason": finish, "message": message}]})
}

fn says(text: &str) -> Value {
    let content = json!({"kind": "answer", "text": text, "show": [], "next": [], "choose": null,
                         "entry": null, "nearest": null});
    reply_of(
        json!({"role": "assistant", "content": content.to_string()}),
        "stop",
    )
}

fn text_of(reply: &AskReply) -> String {
    plain::plain_text(answer_of(reply), Language::Ur, &Words::new().unwrap())
}

/// The result `id` of a request, as the model reads it.
fn result_of(request: &Value, id: &str) -> Value {
    request["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "tool")
        .map(|m| serde_json::from_str::<Value>(m["content"].as_str().unwrap()).unwrap())
        .find(|r| r["id"] == id)
        .unwrap_or_else(|| panic!("no result {id} in the request"))
}

/// The input of the logged read `id`.
fn read_input(s: &Shop, reply: &AskReply, id: &str) -> Value {
    let row = assistant::get_question(&s.h.world.env.ctx, reply.question_id)
        .unwrap()
        .unwrap();
    let tools: Vec<Value> = serde_json::from_str(&row.tool_calls_json).unwrap();
    tools
        .iter()
        .find(|t| t["id"] == id)
        .unwrap_or_else(|| panic!("no read {id}: {tools:?}"))["input"]
        .clone()
}

/// Asks with the model's one reply and checks one model call, the ranking read (its first row is
/// `top`), and the figure of the answer with its name.
fn one_call(s: &Shop, question: &str, answer: &str, id: &str, top: &str, shown: &str) -> AskReply {
    let (reply, requests) = s.h.ask(question, None, vec![says(answer)]);
    assert_eq!(
        reply.outcome,
        AskOutcome::Answered,
        "{question}: {reply:#?}"
    );
    assert_eq!(requests.len(), 1, "no extra model call: {question}");
    let ranking = result_of(&requests[0], id);
    assert_eq!(
        ranking["rows"].as_array().unwrap()[0]["key"],
        top,
        "{ranking}"
    );
    let text = text_of(&reply);
    assert!(text.contains(shown), "{question}: {text}");
    s.h.scan_requests();
    reply
}

// ---- 1: Umar's question ------------------------------------------------------------------------

const UMAR: &str =
    "last bikri kab thi or kitni thi or sab se ziyada kis beopari se hum ne commission hasil ki?";

fn umar_answer(key: &str) -> String {
    format!(
        "آخری بکری {{{{r1.latest_bikri.bikri}}}}، {{{{r1.latest_bikri.date}}}} کو ہوئی؛ خام بکری \
         {{{{r1.totals.gross}}}} تھی۔\n• {{{{r3.sale_day}}}} کو سب سے زیادہ کمیشن \
         {{{{r3.rows.{key}.name}}}} سے حاصل ہوا: {{{{r3.rows.{key}.seller_comm}}}}"
    )
}

#[test]
fn m1_commission_taken_from_the_seller_is_his_own_with_his_goods_as_a_second_line() {
    let s = shop();
    let key = s.ehsan.clone();
    let reply = one_call(
        &s,
        UMAR,
        &umar_answer(&key),
        "r3",
        &key,
        "سے حاصل ہوا: 3,780 (کمیشن بیوپاری)\n• اس کے مال پر کمیشن: 7,720",
    );
    let figs = figures(answer_of(&reply));
    assert_eq!(money(figs[0].0), 93_000, "خام بکری: {figs:?}");
    assert_eq!(money(figs[1].0), 3_780, "{figs:?}");
    assert_eq!(money(figs[2].0), 7_720, "{figs:?}");
    // View B of the sale day, ranked by the commission taken from each seller.
    let input = read_input(&s, &reply, "r3");
    assert_eq!(input["view"], "B");
    assert_eq!(input["from"], "2026-10-10");
    assert_eq!(input["sort"][0]["column"], "seller_comm", "{input}");
    // The line of what the app understood (section 2c): the ranking, the figure and the day.
    assert_eq!(
        line_of(&reply),
        "سب سے زیادہ بیوپاری، کمیشن بیوپاری، 10-10-26"
    );

    // What happened live on 30-11-2026: the total on his goods given as the commission taken from
    // him. Refused with the cell to cite; the rewrite shows 3,780 first, named.
    let s = shop();
    let wrong = format!(
        "• سب سے زیادہ کمیشن {{{{r3.rows.{key}.name}}}} سے: {{{{r3.rows.{key}.total_comm}}}}۔"
    );
    let (reply, requests) =
        s.h.ask(UMAR, None, vec![says(&wrong), says(&umar_answer(&key))]);
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    let failed = requests[1]["messages"].as_array().unwrap().last().unwrap()["content"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        serde_json::from_str::<Value>(&failed).unwrap()["check_failed"],
        json!([{"rule": "measure", "at": format!("r3.rows.{key}.total_comm"),
                "figure": format!("r3.rows.{key}.seller_comm")}]),
    );
    assert!(
        text_of(&reply).contains("3,780 (کمیشن بیوپاری)"),
        "{}",
        text_of(&reply)
    );
}

// ---- 2: all the commission on a seller's goods -------------------------------------------------

#[test]
fn m2_commission_on_the_sellers_goods_is_the_total_named_as_such() {
    let s = shop();
    let key = s.ehsan.clone();
    let reply = one_call(
        &s,
        "kis beopari ke maal par sab se zyada kul commission",
        &format!(
            "اس سال سب سے زیادہ کمیشن {{{{r1.rows.{key}.name}}}} کے مال پر بنا: \
             {{{{r1.rows.{key}.total_comm}}}}۔"
        ),
        "r1",
        &key,
        "7,720 (اس کے مال پر کمیشن)",
    );
    assert_eq!(money(figures(answer_of(&reply))[0].0), 7_720);
    let input = read_input(&s, &reply, "r1");
    assert_eq!(input["sort"][0]["column"], "total_comm", "{input}");
    assert_eq!(input["from"], "2026-01-01", "no period named: this year");

    // A later part with its own period after "last bikri": that بکری and the year's ranking are
    // both read ahead, so it is still one call.
    let s = shop();
    let answer = format!(
        "آخری بکری {{{{r1.latest_bikri.date}}}} کو ہوئی۔\n• اس سال {{{{r3.rows.{key}.name}}}} سے \
         کمیشن: {{{{r3.rows.{key}.seller_comm}}}}"
    );
    let reply = one_call(
        &s,
        "last bikri kab thi aur is saal sab se zyada kis beopari se commission",
        &answer,
        "r3",
        &key,
        "3,780 (کمیشن بیوپاری)",
    );
    assert_eq!(read_input(&s, &reply, "r3")["from"], "2026-01-01");
    assert!(read_input(&s, &reply, "r1")["from"].is_null());
}

// ---- 3: the commission taken from a buyer ------------------------------------------------------

#[test]
fn m3_commission_from_a_buyer_is_his_commission_and_laga() {
    let s = shop();
    let key = s.anas.clone();
    let reply = one_call(
        &s,
        "kis gahak se sab se zyada commission",
        &format!(
            "اس سال سب سے زیادہ کمیشن {{{{r1.rows.{key}.name}}}} سے ملا: \
             {{{{r1.rows.{key}.total_comm}}}}۔"
        ),
        "r1",
        &key,
        "2,740 (کمیشن گاہک + لاگا)",
    );
    assert_eq!(money(figures(answer_of(&reply))[0].0), 2_740);
    let input = read_input(&s, &reply, "r1");
    assert_eq!(
        (input["view"].as_str(), input["side"].as_str()),
        (Some("H"), Some("buyer")),
        "{input}"
    );
}

// ---- 4: a buyer's bill -------------------------------------------------------------------------

#[test]
fn m4_the_biggest_bill_is_the_buyer_total() {
    let s = shop();
    let key = s.anas.clone();
    let reply = one_call(
        &s,
        "sab se zyada kis gahak ka bill",
        &format!(
            "اس سال سب سے بڑا بل {{{{r1.rows.{key}.name}}}} کا ہے: \
             {{{{r1.rows.{key}.buyer_total}}}}۔"
        ),
        "r1",
        &key,
        "45,740 (رقم گاہک)",
    );
    assert_eq!(money(figures(answer_of(&reply))[0].0), 45_740);
}

// ---- 5: the words do not decide, so the app asks back (section 2b) -----------------------------

const EITHER: &str = "ehsan se kitna commission bana";

/// Asks the question the words of which could mean either figure: the app's question with no
/// figure, ہاں and نہیں, and no model call.
fn asked_back(s: &Shop, question: &str) -> AskReply {
    let (reply, requests) = s.h.ask(question, None, Vec::new());
    assert_eq!(reply.outcome, AskOutcome::Confirm, "{question}: {reply:#?}");
    assert!(requests.is_empty(), "no model call: {question}");
    let keys: Vec<(&str, &str)> = reply
        .confirm
        .as_ref()
        .expect("the buttons")
        .iter()
        .map(|o| (o.key.as_str(), o.label_id.as_str()))
        .collect();
    assert_eq!(
        keys,
        [
            ("seller_comm", "report-col-seller-comm"),
            ("total_comm", "commission-col-goods")
        ]
    );
    let answer = answer_of(&reply);
    assert!(figures(answer).is_empty(), "no figure yet: {answer:#?}");
    assert!(answer.understood.is_none(), "nothing chosen yet");
    let text = text_of(&reply);
    assert!(text.contains("احسان") && text.contains("اب تک"), "{text}");
    for figure in ["3,780", "7,720", "3780", "7720"] {
        assert!(!text.contains(figure), "no figure yet: {text}");
    }
    assert_eq!(reply.count_today, 0, "not counted");
    reply
}

fn click(s: &Shop, asked: &AskReply, key: &str) -> AskReply {
    let (reply, requests) = s.h.pick(
        asked.question_id,
        PickChoice::Match {
            key: key.to_owned(),
        },
        Vec::new(),
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{key}: {reply:#?}");
    assert!(requests.is_empty(), "no model call: {key}");
    assert_eq!(reply.count_today, 0, "not counted");
    reply
}

fn line_of(reply: &AskReply) -> String {
    let mut line = answer_of(reply).clone();
    line.parts = line.understood.clone().expect("the understood line");
    plain::plain_text(&line, Language::Ur, &Words::new().unwrap())
}

#[test]
fn m5_commission_bana_asks_back_and_yes_is_the_commission_taken_from_him() {
    let s = shop();
    let asked = asked_back(&s, EITHER);
    let reply = click(&s, &asked, "seller_comm");
    let shown = figures(answer_of(&reply));
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(money(shown[0].0), 3_780);
    assert!(text_of(&reply).contains("لیا گیا"), "{}", text_of(&reply));
    let line = line_of(&reply);
    assert!(
        line.contains("احسان") && line.contains("(بیوپاری)، کمیشن بیوپاری، اب تک"),
        "{line}"
    );
    s.h.scan_requests();
}

#[test]
fn m6_no_is_all_the_commission_on_his_goods() {
    let s = shop();
    let asked = asked_back(&s, "احسان سے کتنا کمیشن بنا");
    let reply = click(&s, &asked, "total_comm");
    let shown = figures(answer_of(&reply));
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(money(shown[0].0), 7_720);
    assert!(text_of(&reply).contains("کے مال پر"), "{}", text_of(&reply));
    assert!(
        line_of(&reply).contains("اس کے مال پر کمیشن"),
        "{}",
        line_of(&reply)
    );
}

#[test]
fn m7_words_that_decide_are_never_asked_back() {
    // Umar's own question, and wordings that say which: no confirm.
    for question in [
        UMAR,
        "ehsan se kitna commission liya",
        "ehsan ka commission kitna hua",
        "ehsan ke maal par kitna commission bana",
    ] {
        let s = shop();
        let (reply, _) = s.h.ask(question, None, Vec::new());
        assert_ne!(reply.outcome, AskOutcome::Confirm, "{question}");
        assert!(reply.confirm.is_none(), "{question}");
    }
}

// ---- 8: one seller, words that decide: the model is held to them (section 2c) ------------------

/// The model's reads of the seller: `find` (r1) and view B of him for every day (r2).
fn reads_of_ehsan() -> Value {
    let call = |id: &str, name: &str, input: Value| {
        json!({"id": id, "type": "function",
               "function": {"name": name, "arguments": input.to_string()}})
    };
    reply_of(
        json!({"role": "assistant", "content": null, "tool_calls": [
            call("c1", "find", json!({"text": "ehsan", "role": "seller"})),
            call("c2", "analytics", json!({
                "view": "B", "from": null, "to": null, "period": null, "group_by": null,
                "item": null, "item_group": null, "seller": "r1.matches.0", "buyer": null,
                "city": null, "adda": null, "garden": null, "trip": null, "goods": null,
                "partner": null, "side": null, "compare": null, "sort": null, "rows": null
            }))
        ]}),
        "tool_calls",
    )
}

#[test]
fn m8_commission_taken_from_one_seller_is_held_to_his_own_column() {
    let s = shop();
    let key = s.ehsan.clone();
    let reads = reads_of_ehsan();
    let wrong = says(&format!(
        "احسان سے لیا گیا کمیشن: {{{{r2.rows.{key}.total_comm}}}}۔"
    ));
    let right = says(&format!(
        "{{{{r1.matches.0.name}}}} سے لیا گیا کمیشن: {{{{r2.rows.{key}.seller_comm}}}}۔"
    ));
    let (reply, requests) = s.h.ask(
        "ehsan se kitna commission liya",
        None,
        vec![reads, wrong, right],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 3, "one rewrite only");
    let failed = requests[2]["messages"].as_array().unwrap().last().unwrap()["content"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        failed.contains(&format!(
            r#""at":"r2.rows.{key}.total_comm","figure":"r2.rows.{key}.seller_comm""#
        )) || failed.contains(r#""rule":"measure""#),
        "{failed}"
    );
    let shown = figures(answer_of(&reply));
    assert_eq!(
        shown.iter().map(|f| money(f.0)).collect::<Vec<_>>(),
        [3_780]
    );
    let line = line_of(&reply);
    assert!(line.ends_with("(بیوپاری)، کمیشن بیوپاری، اب تک"), "{line}");
    s.h.scan_requests();
}

// ---- 9: the model asks back too, only with the two readings and only when the words are open ----

fn asks(key: &str) -> Value {
    let content = json!({"kind": "confirm",
        "text": format!("{{{{r2.rows.{key}.seller_comm}}}} {{{{r2.rows.{key}.total_comm}}}}"),
        "show": [], "next": [], "choose": null, "entry": null, "nearest": null});
    reply_of(
        json!({"role": "assistant", "content": content.to_string()}),
        "stop",
    )
}

#[test]
fn m9_the_models_ask_back_is_the_apps_question_and_only_for_open_words() {
    let s = shop();
    let key = s.ehsan.clone();
    // A word the app does not know: the model reads and asks back.
    let (reply, requests) = s.h.ask(
        "ehsan se kitna commission bana xyzzy",
        None,
        vec![reads_of_ehsan(), asks(&key)],
    );
    assert_eq!(reply.outcome, AskOutcome::Confirm, "{reply:#?}");
    assert_eq!(requests.len(), 2);
    assert!(figures(answer_of(&reply)).is_empty(), "no figure yet");
    assert!(text_of(&reply).contains("احسان"), "{}", text_of(&reply));
    let (chosen, requests) = s.h.pick(
        reply.question_id,
        PickChoice::Match {
            key: "total_comm".to_owned(),
        },
        Vec::new(),
    );
    assert!(requests.is_empty(), "no model call");
    assert_eq!(money(figures(answer_of(&chosen))[0].0), 7_720);

    // Words that decide ("liya"): an ask back is refused, and the rewrite answers.
    let s = shop();
    let answer = says(&format!(
        "{{{{r1.matches.0.name}}}} سے لیا گیا کمیشن: {{{{r2.rows.{key}.seller_comm}}}}۔"
    ));
    let (reply, requests) = s.h.ask(
        "ehsan se kitna commission liya",
        None,
        vec![reads_of_ehsan(), asks(&key), answer],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 3, "one rewrite");
    let failed = requests[2]["messages"].as_array().unwrap().last().unwrap()["content"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(failed.contains(r#""rule":"confirm""#), "{failed}");
}

// ---- 10 to 13: the faults the live run on the Owner's books found (30-11-2026) -------------------

/// One tool call of the model.
fn tool_call(id: &str, name: &str, input: &Value) -> Value {
    json!({"id": id, "type": "function",
           "function": {"name": name, "arguments": input.to_string()}})
}

fn calls(list: Vec<Value>) -> Value {
    reply_of(
        json!({"role": "assistant", "content": null, "tool_calls": list}),
        "tool_calls",
    )
}

fn view(view: &str, sort: Value) -> Value {
    json!({
        "view": view, "from": "2026-10-10", "to": "2026-10-10", "period": null, "group_by": null,
        "item": null, "item_group": null, "seller": null, "buyer": null, "city": null,
        "adda": null, "garden": null, "trip": null, "goods": null, "partner": null,
        "side": null, "compare": null, "sort": sort, "rows": null
    })
}

#[test]
fn m10_two_rankings_in_one_question_are_held_to_no_one_column() {
    let s = shop();
    let (probe, requests) = s.h.ask(
        "aaj sab se bara bill kis gahak ka aur sab se kam kharidari kis ki hai",
        None,
        vec![
            calls(vec![tool_call(
                "c1",
                "analytics",
                &view("C", json!([{"column": "purchase_value", "order": "asc"}])),
            )]),
            says("ٹھیک ہے۔"),
        ],
    );
    let _ = probe;
    // The id the app gave the model's own read.
    let sent = requests[1]["messages"].as_array().unwrap();
    let read: Value = serde_json::from_str(
        sent.iter().rev().find(|m| m["role"] == "tool").unwrap()["content"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    let id = read["id"].as_str().unwrap().to_owned();
    let lowest = read["rows"].as_array().unwrap()[0]["key"]
        .as_str()
        .unwrap()
        .to_owned();

    let s = shop();
    let (reply, requests) = s.h.ask(
        "aaj sab se bara bill kis gahak ka aur sab se kam kharidari kis ki hai",
        None,
        vec![
            calls(vec![tool_call(
                "c1",
                "analytics",
                &view("C", json!([{"column": "purchase_value", "order": "asc"}])),
            )]),
            says(&format!(
                "سب سے کم خریداری {{{{{id}.rows.{lowest}.name}}}} کی: \
                 {{{{{id}.rows.{lowest}.purchase_value}}}}۔"
            )),
        ],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 2, "the right cell is never refused");
    assert_eq!(money(figures(answer_of(&reply))[0].0), 20_000, "دون");
    assert!(
        answer_of(&reply).understood.is_none(),
        "half a question is no line"
    );
}

#[test]
fn m11_a_later_part_about_his_goods_keeps_the_first_parts_own_commission() {
    let s = shop();
    let key = s.ehsan.clone();
    let reply = one_call(
        &s,
        "is saal sab se zyada commission kis beopari se mili aur us ke maal par kul kitni bani?",
        &format!(
            "اس سال سب سے زیادہ کمیشن {{{{r1.rows.{key}.name}}}} سے ملی: \
             {{{{r1.rows.{key}.seller_comm}}}}"
        ),
        "r1",
        &key,
        "3,780 (کمیشن بیوپاری)\n• اس کے مال پر کمیشن: 7,720",
    );
    assert_eq!(
        read_input(&s, &reply, "r1")["sort"][0]["column"],
        "seller_comm"
    );
}

#[test]
fn m12_the_sale_books_commission_total_says_it_is_the_sellers() {
    let s = shop();
    let (reply, requests) = s.h.ask(
        "pichli bikri kitni thi",
        None,
        vec![says(
            "خام بکری {{r1.totals.gross}}، کمیشن {{r1.totals.commission}}۔",
        )],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 1);
    let text = text_of(&reply);
    assert!(text.contains("5,580 (کمیشن بیوپاری)"), "{text}");
}

/// احسان takes 1,000 as an advance with the tick off: an open advance, and what the shop owes him
/// is unchanged (plan 110).
fn ehsan_takes_an_advance(s: &Shop) {
    let seller: i64 = s.ehsan[1..].parse().unwrap();
    mandi_services::vouchers::save_advance(
        &s.h.world.env.ctx,
        &s.h.world.owner,
        &AdvanceInput {
            date: "10-10-2026".into(),
            seller_account_id: seller,
            amount: "1000".into(),
            removed: RemovedPaymentFields::default(),
            expected_goods: String::new(),
            narration: String::new(),
            confirm_cash_below_zero: false,
            reason: None,
            take_off_balance: false,
        },
    )
    .expect("the advance");
}

/// A read of a balance report with no filter.
fn whole_report(id: &str) -> Value {
    json!({
        "id": id, "from": null, "to": null, "period": null, "as_of": null, "party": null,
        "item": null, "item_group": null, "city": null, "adda": null, "collector": null,
        "partner": null, "trip": null, "garden": null, "bikri": null, "seller": null,
        "zamindar": null, "status": null, "voucher_type": null, "layout": null,
        "group_by": null, "where": null, "sort": null, "rows": null
    })
}

#[test]
fn m13_an_unticked_advance_stays_open_beside_what_the_shop_owes() {
    // Plan 110 (Umar, 01-12-2026: show both): an advance is open in full even when the shop owes
    // the seller more, so it is shown as پیشگی باقی.
    let s = shop();
    ehsan_takes_an_advance(&s);
    let (reply, requests) = s.h.ask(
        "tamam beopariyon ki peshgi baqi kitni hai xyzzy",
        None,
        vec![
            calls(vec![tool_call("c1", "report", &whole_report("R26"))]),
            says("پیشگی باقی: {{r1.totals.open}}۔"),
        ],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 2, "the open figure is accepted at once");
    let read = result_of(&requests[1], "r1").to_string();
    assert!(read.contains("kept apart"), "the note: {read}");
    // رحیم's 15,000 of the opening books and احسان's 1,000.
    assert_eq!(money(figures(answer_of(&reply))[0].0), 16_000);
}

// ---- 14 to 16: the lead's rule decisions of 30-11-2026 ------------------------------------------

#[test]
fn m14_a_name_two_kinds_share_asks_which_one_when_the_words_name_no_role() {
    let s = shop();
    // احسان has a buyer's khata too (a linked pair, PRD E10).
    world::add_account(
        &s.h.world.env,
        &s.h.world.owner,
        AccountType::Buyer,
        "احسان",
        "Ehsan",
        true,
        "",
    );
    let (reply, requests) = s.h.ask(
        "ehsan ka hisab dikhao aur batao kitna lena hai",
        None,
        Vec::new(),
    );
    assert_eq!(reply.outcome, AskOutcome::WhichOne, "{reply:#?}");
    assert!(requests.is_empty(), "asked by the app, no model call");
    assert_eq!(reply.options.len(), 2, "{:#?}", reply.options);
}

/// The worked day with the partner section locked behind its code, after `more` entries.
fn locked_day_after(more: impl FnOnce(&world::World)) -> Harness {
    let w = worked::worked_day();
    worked::events_1_to_5(&w);
    more(&w);
    partner_code::set(
        &w.env.ctx,
        &w.owner,
        &PartnerCodeSetInput {
            password: common::OWNER_PASSWORD.to_owned(),
            code: "4826".to_owned(),
            code_again: "4826".to_owned(),
        },
    )
    .unwrap();
    partner_code::lock(&w.env.ctx).unwrap();
    let h = Harness::over(w);
    h.runtime.set_read_first(true);
    h.runtime.set_local(true);
    h.runtime.set_instant(true);
    h
}

#[test]
fn m15_a_partners_own_kharch_is_answered_while_the_section_is_locked() {
    let h = locked_day_after(|_| {});
    let (reply, requests) = h.ask(
        "الف partner ne apne liye is mahine kitna kharcha liya",
        None,
        vec![says("اس مہینے ذاتی خرچہ: {{r1.totals.own}}۔")],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 1, "no pause for the code");
    assert_eq!(money(figures(answer_of(&reply))[0].0), 2_000);
    let read = result_of(&requests[0], "r1").to_string();
    assert!(read.contains("never that none was written"), "{read}");
}

#[test]
fn m16_the_locked_cash_book_answers_with_its_capital_rows() {
    // Umar, 30-11-2026: "keep include in the rokar the capital rows". ب puts in 50,000.
    let h = locked_day_after(|w| {
        mandi_services::vouchers::save_capital_in(
            &w.env.ctx,
            &w.owner,
            &CapitalInput {
                date: "10-10-2026".into(),
                partner_id: Some(w.partners[1]),
                amount: "50000".into(),
                narration: None,
                confirm_cash_below_zero: false,
            },
        )
        .expect("the capital");
    });
    let book = json!({
        "id": "R12", "from": "2026-10-10", "to": "2026-10-10", "period": null, "as_of": null,
        "party": null, "item": null, "item_group": null, "city": null, "adda": null,
        "collector": null, "partner": null, "trip": null, "garden": null, "bikri": null,
        "seller": null, "zamindar": null, "status": null, "voucher_type": null, "layout": null,
        "group_by": null, "where": null, "sort": null, "rows": 100
    });
    let (reply, requests) = h.ask(
        "aaj rokar mein kitna andar aaya aur kitna bahar gaya xyzzy",
        None,
        vec![
            calls(vec![tool_call("c1", "report", &book)]),
            says("اندر {{r1.totals.cash_in}}، باہر {{r1.totals.cash_out}}۔"),
        ],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 2, "no pause for the code");
    let shown: Vec<i64> = figures(answer_of(&reply))
        .iter()
        .map(|f| money(f.0))
        .collect();
    assert_eq!(
        shown,
        [22_800 + 50_000, 14_316],
        "PRD E2E-36 and the capital"
    );
    // The capital row and الف's own kharch row are there, as on the روکڑ screen (the result
    // names accounts; it holds no account code).
    let sent = result_of(&requests[1], "r1").to_string();
    assert!(
        sent.contains("Capital - Partner B") && sent.contains("50000"),
        "{sent}"
    );
    assert!(sent.contains("Drawings - Partner A"), "{sent}");
    // No other partner figure is opened: his statement still pauses for the code.
    let mut statement = book.clone();
    statement["id"] = json!("R31");
    let (locked, _) = h.ask(
        "partner ka hisab xyzzy",
        None,
        vec![calls(vec![tool_call("c1", "report", &statement)])],
    );
    assert_eq!(locked.outcome, AskOutcome::Locked, "{locked:#?}");
}

#[test]
fn m17_a_buyer_and_a_separate_khata_of_one_name_ask_which_one() {
    let s = shop();
    let env = &s.h.world.env;
    khata::create(
        &env.ctx,
        &s.h.world.owner,
        &KhataCreateInput {
            name_ur: "انس".into(),
            name_en: "Anas".into(),
            note: None,
            confirmed_rules_words: Vec::new(),
        },
    )
    .expect("the separate khata");
    let (reply, requests) = s.h.ask(
        "anas ka hisab dikhao aur batao kitna lena hai",
        None,
        Vec::new(),
    );
    assert_eq!(reply.outcome, AskOutcome::WhichOne, "{reply:#?}");
    assert!(requests.is_empty(), "no model call");
    assert_eq!(reply.options.len(), 2, "{:#?}", reply.options);
}

#[test]
fn m18_that_day_in_a_follow_up_is_the_day_of_the_bikri_asked_before() {
    let s = shop();
    let key = s.ehsan.clone();
    let (first, _) = s.h.ask(
        "pichli bikri kitni thi",
        None,
        vec![says("خام بکری {{r1.totals.gross}}۔")],
    );
    let (reply, requests) = s.h.ask(
        "aur us din sab se zyada commission kis beopari se mili",
        Some(&first.conversation_id),
        vec![says(&format!(
            "سب سے زیادہ کمیشن {{{{r3.rows.{key}.name}}}} سے: {{{{r3.rows.{key}.seller_comm}}}}"
        ))],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 1, "no extra model call");
    let input = read_input(&s, &reply, "r3");
    assert_eq!(
        (input["from"].as_str(), input["to"].as_str()),
        (Some("2026-10-10"), Some("2026-10-10")),
        "{input}"
    );
    assert!(
        text_of(&reply).contains("3,780 (کمیشن بیوپاری)"),
        "{}",
        text_of(&reply)
    );
}

/// The key of the first row of the result `id` that the app read ahead, found by asking once.
fn first_pre_read_row(s: &Shop, question: &str, id: &str) -> String {
    let (_, requests) =
        s.h.ask(question, None, vec![says("کچھ نہیں۔"), says("کچھ نہیں۔")]);
    result_of(&requests[0], id)["rows"][0]["key"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn m19_that_day_in_urdu_is_the_bikris_day_and_one_lot_is_never_the_top_seller() {
    // Live repeat, 30-11-2026: Urdu "اس دن" was read as today, no ranking was read ahead, and one
    // lot's commission from the seller summary was shown as the top seller's.
    let s = shop();
    let question = "آخری بکری کتنی تھی اور اس دن سب سے زیادہ کمیشن کس بیوپاری سے ملا؟";
    let lot = first_pre_read_row(&s, question, "r1");
    let key = s.ehsan.clone();
    let (reply, requests) = s.h.ask(
        question,
        None,
        vec![
            says(&format!(
                "سب سے زیادہ کمیشن: {{{{r1.rows.{lot}.commission}}}}"
            )),
            says(&format!(
                "سب سے زیادہ کمیشن {{{{r3.rows.{key}.name}}}} سے ملا: \
                 {{{{r3.rows.{key}.seller_comm}}}}"
            )),
        ],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 2, "the lot's figure is refused once");
    let ranked = result_of(&requests[0], "r3");
    assert_eq!(ranked["rows"][0]["key"], key.as_str(), "{ranked}");
    assert!(
        requests[1]
            .to_string()
            .contains(&format!("r3.rows.{key}.seller_comm")),
        "the rewrite names the seller's cell"
    );
    assert!(text_of(&reply).contains("3,780"), "{}", text_of(&reply));
}

#[test]
fn m20_the_biggest_buyer_asked_with_his_bill_is_ranked_by_bill() {
    // Live repeat, 30-11-2026: ranked by goods value, which has no bill; the answer showed the
    // bills of the whole بکری.
    let s = shop();
    let key = s.anas.clone();
    let (reply, requests) = s.h.ask(
        "pichli bikri mein sab se bara gahak kon tha aur us ka bill kitna tha?",
        None,
        vec![says(&format!(
            "سب سے بڑا گاہک {{{{r3.rows.{key}.name}}}} تھا؛ ان کا بل \
             {{{{r3.rows.{key}.buyer_total}}}}"
        ))],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 1);
    let ranked = result_of(&requests[0], "r3");
    assert_eq!(ranked["rows"][0]["key"], key.as_str(), "{ranked}");
    assert!(
        ranked["rows"][0]["buyer_total"].is_object(),
        "the bill is in the ranked row: {ranked}"
    );
}

#[test]
fn m21_the_payable_is_in_full_and_the_open_advance_is_its_own_line() {
    // Plan 110 replaces the net sides of plan 100: what the shop owes is not less the open advance.
    let s = shop();
    let seller: i64 = s.ehsan[1..].parse().unwrap();
    let owed = || {
        mandi_services::vouchers::open_payables(
            &s.h.world.env.ctx,
            &mandi_services::core::vouchers::OpenPayablesInput {
                seller_id: seller,
                include_settled: false,
            },
        )
        .expect("his payables")
    };
    let before = owed().net_payable_paisa;
    ehsan_takes_an_advance(&s);
    assert_eq!(
        owed().net_payable_paisa,
        before,
        "the advance takes nothing off"
    );
    // The shop's payable: R24's total, accepted at once, is the tile's figure.
    let (reply, requests) = s.h.ask(
        "beopariyon ko kitna dena hai xyzzy",
        None,
        vec![
            calls(vec![
                tool_call("c1", "tiles", &json!({})),
                tool_call("c2", "report", &whole_report("R24")),
            ]),
            says("ادائیگی باقی {{r2.totals.payable}}۔"),
        ],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 2, "the full payable is accepted at once");
    let tiles = result_of(&requests[1], "r1");
    let list = result_of(&requests[1], "r2");
    assert_eq!(
        tiles["sellers_payable"]["amount"]["rs"], list["totals"]["payable"]["rs"],
        "{tiles} {list}"
    );
    // "How much do I owe احسان": the app answers his payable, with the open advance named apart.
    let (reply, requests) = s.h.ask("ehsan ko kitne paise dene hain", None, Vec::new());
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert!(requests.is_empty(), "the app answers it");
    // His payable in full, the open advance on its own line, and the ledger balance (the two
    // together, PRD FR-7.76 side word on the balance).
    let figs = figures(answer_of(&reply));
    assert_eq!(money(figs[0].0), before.rupees(), "{reply:#?}");
    assert_eq!(money(figs[1].0), 1_000, "{reply:#?}");
    assert_eq!(
        harness::balance(figs[2].0),
        (before.rupees() - 1_000, BalanceSide::Cr),
        "{reply:#?}"
    );
}

#[test]
fn m22_how_much_a_bikri_was_is_answered_by_its_value_not_its_nag_alone() {
    // Live repeat, 30-11-2026: "آخری بکری ... کتنی تھی" was answered with "70 نگ".
    let s = shop();
    let key = s.ehsan.clone();
    let rank = format!(
        "سب سے زیادہ کمیشن {{{{r3.rows.{key}.name}}}} سے ملا: {{{{r3.rows.{key}.seller_comm}}}}"
    );
    let (reply, requests) = s.h.ask(
        "آخری بکری کتنی تھی اور اس دن سب سے زیادہ کمیشن کس بیوپاری سے ملا؟",
        None,
        vec![
            says(&format!(
                "آخری بکری میں {{{{r1.totals.qty}}}} نگ تھے۔\n• {rank}"
            )),
            says(&format!(
                "آخری بکری {{{{r1.totals.gross}}}} کی تھی۔\n• {rank}"
            )),
        ],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 2, "the نگ alone are refused once");
    assert!(
        requests[1].to_string().contains("r1.totals.gross"),
        "the rewrite names the value"
    );
}

#[test]
fn m23_unsold_stock_names_its_goods_and_a_count_of_rows_is_never_the_stock() {
    // Live repeat, 30-11-2026: asked the unsold stock and a trip, the app read only the trip
    // reports, and their two rows were shown as "باقی مال میں 2 اندراج".
    let w = worked::part_sold_world();
    let h = Harness::over(w);
    h.runtime.set_read_first(true);
    h.runtime.set_local(true);
    h.runtime.set_instant(true);
    let question = "baqi maal mein kya para hai aur trip ka maal kitna bacha hai?";
    let (_, probe) = h.ask(question, None, vec![says("کچھ نہیں۔"), says("کچھ نہیں۔")]);
    let stock = result_of(&probe[0], "r1");
    assert_eq!(stock["rows"].as_array().unwrap().len(), 1, "R10: {stock}");
    let key = stock["rows"][0]["key"].as_str().unwrap().to_owned();
    let (reply, requests) = h.ask(
        question,
        None,
        vec![
            says("باقی مال میں {{r2.count.n}} اندراج ہیں۔"),
            says(&format!(
                "باقی مال: {{{{r1.rows.{key}.item}}}}، {{{{r1.rows.{key}.balance}}}} نگ۔"
            )),
        ],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 2, "the count of rows is refused once");
    assert!(
        requests[1]
            .to_string()
            .contains(&format!("r1.rows.{key}.balance")),
        "the rewrite names the goods and their نگ"
    );
    let text = text_of(&reply);
    assert!(text.contains("کیلا-1، 5 نگ"), "{text}");
}

/// Every result a request holds, by its id.
fn results_of(request: &Value) -> Vec<Value> {
    request["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "tool")
        .map(|m| serde_json::from_str::<Value>(m["content"].as_str().unwrap()).unwrap())
        .collect()
}

fn id_of(results: &[Value], source: &str) -> String {
    results
        .iter()
        .find(|r| r["source"] == source)
        .unwrap_or_else(|| panic!("no result of {source}: {results:?}"))["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn m24_what_a_buyer_bought_is_the_buyers_side_never_view_as_sellers_amount() {
    // Live gate, 30-11-2026: the app read view A for the buyer, whose `gross` is the seller's
    // amount, and the answer showed it as what مانی bought.
    let s = shop();
    let question = "anas ne is mahine kitna khareeda?";
    let (_, probe) =
        s.h.ask(question, None, vec![says("کچھ نہیں۔"), says("کچھ نہیں۔")]);
    let read = results_of(&probe[0]);
    let bought = id_of(&read, "C");
    assert!(
        read.iter().all(|r| r["source"] != "A"),
        "view A is not read ahead: {read:?}"
    );
    let next = format!("r{}", read.len() + 1);
    let view_a = json!({
        "view": "A", "from": "2026-10-01", "to": "2026-10-10", "period": null, "item": null,
        "item_group": null, "seller": null, "buyer": s.anas, "city": null, "adda": null,
        "garden": null, "trip": null, "partner": null, "goods": null, "side": null,
        "compare": null, "group_by": null, "sort": null, "rows": null
    });
    let (reply, requests) = s.h.ask(
        question,
        None,
        vec![
            calls(vec![tool_call("c1", "analytics", &view_a)]),
            says(&format!("اس مہینے خریدا {{{{{next}.totals.gross}}}}۔")),
            says(&format!(
                "اس مہینے خریدا {{{{{bought}.totals.purchase_value}}}}۔"
            )),
        ],
    );
    let checks: Vec<&str> = requests
        .iter()
        .flat_map(|r| r["messages"].as_array().unwrap())
        .filter_map(|m| m["content"].as_str())
        .filter(|c| c.starts_with("{\"check_failed"))
        .collect();
    assert_eq!(
        reply.outcome,
        AskOutcome::Answered,
        "{} {checks:?}",
        requests.len()
    );
    assert_eq!(requests.len(), 3, "view A's figure is refused once");
    assert!(
        result_of(&requests[1], &next)["note"]
            .to_string()
            .contains("SELLERS"),
        "view A says whose figure its gross is"
    );
    assert!(
        requests[2]
            .to_string()
            .contains(&format!("{bought}.totals.purchase_value")),
        "the rewrite names the buyer's side"
    );
    assert_eq!(money(figures(answer_of(&reply))[0].0), 43_000);
}

#[test]
fn m25_money_paid_on_the_spot_is_never_the_day_summarys_cash_received() {
    // Live gate, 30-11-2026: R34's "cash received" (paid on the spot AND receipts) was shown as
    // paid on the spot.
    let s = shop();
    let question = "aaj gahakon ne mauqe par kitna paisa diya?";
    let summary = json!({
        "id": "R34", "from": "2026-10-10", "to": "2026-10-10", "period": null, "as_of": null,
        "party": null, "item": null, "item_group": null, "city": null, "adda": null,
        "collector": null, "partner": null, "trip": null, "garden": null, "bikri": null,
        "seller": null, "zamindar": null, "status": null, "voucher_type": null, "layout": null,
        "group_by": null, "where": null, "sort": null, "rows": 100
    });
    let reads = || calls(vec![tool_call("c1", "report", &summary)]);
    let (_, probe) = s.h.ask(
        question,
        None,
        vec![reads(), says("کچھ نہیں۔"), says("کچھ نہیں۔")],
    );
    let paid = id_of(&results_of(&probe[0]), "R5");
    let all = results_of(&probe[1]);
    let day = id_of(&all, "R34");
    let line = result_of(&probe[1], &day)["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| {
            r["item"]
                == Words::new()
                    .unwrap()
                    .text(Language::Ur, "report-r34-buyers-received")
        })
        .unwrap_or_else(|| panic!("no cash received line: {}", result_of(&probe[1], &day)))["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let (reply, requests) = s.h.ask(
        question,
        None,
        vec![
            reads(),
            says(&format!("موقع پر ملا {{{{{day}.rows.{line}.amount}}}}۔")),
            says(&format!("موقع پر ملا {{{{{paid}.totals.paid}}}}۔")),
        ],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 3, "cash received is refused once");
    assert!(
        requests[2]
            .to_string()
            .contains(&format!("{paid}.totals.paid")),
        "the rewrite names the paid on the spot total"
    );
}
