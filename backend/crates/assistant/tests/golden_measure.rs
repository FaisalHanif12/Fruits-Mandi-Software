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
use mandi_services::core::accounts::AccountType;
use mandi_services::core::auth::Language;
use mandi_services::core::bikri::{BikriDraft, BikriSaveInput};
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
