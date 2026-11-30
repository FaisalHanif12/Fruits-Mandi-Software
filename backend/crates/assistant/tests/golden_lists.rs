//! Plan 108 (Umar, 30-11-2026): long lists name at most 20 rows, then "اور N مزید" and a "مزید
//! دیکھیں" button (tables show up to 20 rows too); a partner's own kharch never asks the partner code; and questions outside the
//! books and the app get only the fixed words, with no model call when the app is sure. The
//! replies of the model are recorded; no test calls the network.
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

use harness::{Harness, answer_of};
use mandi_assistant::ask::{AskOutcome, AskReply};
use mandi_assistant::results::Words;
use mandi_services::bikri;
use mandi_services::core::auth::Language;
use mandi_services::core::bikri::{BikriDraft, BikriSaveInput, HeaderInput};
use mandi_services::core::expenses::ShopExpenseInput;
use mandi_services::core::partner_code::PartnerCodeSetInput;
use mandi_services::core::vouchers::ReceiptInput;
use mandi_services::{assistant, partner_code, vouchers};
use serde_json::{Value, json};

/// Thirty days with one sale each (10-10 to 08-11, after the shares begin), 22 receipts from اکرم
/// and 22 shop expenses, so every list is longer than the panel shows.
fn busy_shop() -> Harness {
    let w = world::world_with(100_000, true);
    common::set_today(&w.env, 2026, 11, 8);
    let days = (10..=31)
        .map(|d| format!("{d:02}-10-2026"))
        .chain((1..=8).map(|d| format!("{d:02}-11-2026")));
    for date in days {
        let mut lot = world::bare_lot(&w, "lot-1", w.rahim, w.banana, "5");
        lot.sales = vec![world::sale("s-1", w.akram, "5", "100")];
        bikri::save(
            &w.env.ctx,
            &w.owner,
            &BikriSaveInput {
                draft: BikriDraft {
                    header: HeaderInput {
                        entry_date: date,
                        ..world::header()
                    },
                    lots: vec![lot],
                },
                confirm_cash_below_zero: false,
            },
        )
        .expect("the بکری");
    }
    let head = worked::expense_head(&w, "بجلی", "Electricity");
    for n in 1..=22 {
        let receipt = ReceiptInput {
            date: "08-11-2026".into(),
            ..worked::receipt(w.akram, &format!("{}", n * 10))
        };
        vouchers::save_receipt(&w.env.ctx, &w.owner, &receipt).expect("a receipt");
        vouchers::save_shop_expense(
            &w.env.ctx,
            &w.owner,
            &ShopExpenseInput {
                date: "08-11-2026".into(),
                expense_head_id: Some(head),
                amount: format!("{}", n * 100),
                paid_to: None,
                narration: None,
                confirm_cash_below_zero: true,
            },
        )
        .expect("an expense");
    }
    ready(Harness::over(w))
}

fn ready(h: Harness) -> Harness {
    h.runtime.set_read_first(true);
    h.runtime.set_local(true);
    h.runtime.set_instant(true);
    h
}

fn reply_of(content: &Value) -> Value {
    json!({"model": "openai/gpt-6-luna",
           "usage": {"completion_tokens": 90, "prompt_tokens": 7000,
                     "prompt_tokens_details": {"cached_tokens": 6000}},
           "choices": [{"finish_reason": "stop",
                        "message": {"role": "assistant", "content": content.to_string()}}]})
}

fn says_kind(kind: &str, text: &str, show: &Value) -> Value {
    reply_of(
        &json!({"kind": kind, "text": text, "show": show, "next": [], "choose": null,
                     "entry": null, "nearest": null}),
    )
}

fn says(text: &str) -> Value {
    says_kind("answer", text, &json!([]))
}

fn tool_call(id: &str, name: &str, input: &Value) -> Value {
    json!({"id": id, "type": "function",
           "function": {"name": name, "arguments": input.to_string()}})
}

fn calls(list: Vec<Value>) -> Value {
    let message = json!({"role": "assistant", "content": null, "tool_calls": list});
    json!({"model": "openai/gpt-6-luna",
           "usage": {"completion_tokens": 90, "prompt_tokens": 7000,
                     "prompt_tokens_details": {"cached_tokens": 6000}},
           "choices": [{"finish_reason": "tool_calls", "message": message}]})
}

fn results_of(request: &Value) -> Vec<Value> {
    request["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "tool")
        .map(|m| serde_json::from_str::<Value>(m["content"].as_str().unwrap()).unwrap())
        .collect()
}

fn result_from(request: &Value, source: &str) -> Value {
    results_of(request)
        .into_iter()
        .find(|r| r["source"] == source)
        .unwrap_or_else(|| panic!("no result of {source}"))
}

fn keys_of(result: &Value, n: usize) -> Vec<String> {
    result["rows"]
        .as_array()
        .unwrap()
        .iter()
        .take(n)
        .map(|r| r["key"].as_str().unwrap().to_owned())
        .collect()
}

/// A count line, then one bullet for each row: `{{id.rows.k.column}}`.
fn list_text(id: &str, keys: &[String], column: &str) -> String {
    let mut text = format!("کل {{{{{id}.count.n}}}} ہیں۔");
    for key in keys {
        text.push_str(&format!("\n• {{{{{id}.rows.{key}.{column}}}}}"));
    }
    text
}

fn text_of(reply: &AskReply) -> String {
    plain::plain_text(answer_of(reply), Language::Ur, &Words::new().unwrap())
}

#[test]
fn how_many_days_of_sales_counts_them_names_twenty_and_offers_the_rest() {
    let h = busy_shop();
    let question = "abhi tak hum kitne din ke bikri kr chukay hai?";
    let (_, probe) = h.ask(question, None, vec![says("کچھ نہیں۔"), says("کچھ نہیں۔")]);
    let days = result_from(&probe[0], "G");
    assert_eq!(days["count"]["n"], 30, "{days}");
    let id = days["id"].as_str().unwrap().to_owned();
    let (reply, requests) = h.ask(
        question,
        None,
        vec![says_kind(
            "answer",
            &list_text(&id, &keys_of(&days, 20), "period"),
            &json!([{"as": "table", "result": id, "rows": null}]),
        )],
    );
    assert_eq!(reply.outcome, AskOutcome::Answered, "{reply:#?}");
    assert_eq!(requests.len(), 1);
    let answer = answer_of(&reply);
    let text = text_of(&reply);
    assert!(text.starts_with("کل 30 ہیں"), "{text}");
    assert!(text.contains("08-11-26"), "the newest first: {text}");
    assert!(!text.contains("19-10-26"), "only twenty dates: {text}");
    assert!(text.ends_with("\n• اور 10 مزید"), "{text}");
    assert_eq!(answer.tables[0].rows.len(), 20);
    assert_eq!(answer.tables[0].count, 30);
    assert_eq!(answer.show_more, [id]);
}

#[test]
fn receipts_expense_entries_and_a_ledger_name_twenty_rows_and_say_how_many_more() {
    let h = busy_shop();
    let akram = format!("a{}", h.world.akram);
    let report = |id: &str, party: Value, voucher_type: Value| {
        json!({"id": id, "from": null, "to": null, "period": null, "as_of": null,
               "party": party, "item": null, "item_group": null, "city": null, "adda": null,
               "collector": null, "partner": null, "trip": null, "garden": null, "bikri": null,
               "seller": null, "zamindar": null, "status": null, "voucher_type": voucher_type,
               "layout": null, "group_by": null, "where": null, "sort": null, "rows": 25})
    };
    let lists = [
        ("R23", report("R23", Value::Null, Value::Null), "amount"),
        (
            "R15",
            report("R15", Value::Null, json!("shop_expense")),
            "amount",
        ),
        ("R13", report("R13", json!(akram), Value::Null), "balance"),
    ];
    for (source, input, column) in lists {
        let question = "yeh list dikhao xyzzy";
        // A ledger's party is found first, in the same reply (PRD FR-7.87).
        let reads = || {
            let find = json!({"role": "buyer", "text": "akram"});
            calls(vec![
                tool_call("c1", "find", &find),
                tool_call("c2", "report", &input),
            ])
        };
        let (_, probe) = h.ask(
            question,
            None,
            vec![reads(), says("کچھ نہیں۔"), says("کچھ نہیں۔")],
        );
        let result = result_from(&probe[1], source);
        let id = result["id"].as_str().unwrap().to_owned();
        let count = result["count"]["n"].as_i64().unwrap();
        assert!(count > 20, "{source}: {count}");
        let (reply, requests) = h.ask(
            question,
            None,
            vec![
                reads(),
                says(&list_text(&id, &keys_of(&result, 21), column)),
                says(&list_text(&id, &keys_of(&result, 20), column)),
            ],
        );
        assert_eq!(reply.outcome, AskOutcome::Answered, "{source}: {reply:#?}");
        assert_eq!(requests.len(), 3, "{source}: 21 rows are refused once");
        let text = text_of(&reply);
        assert!(
            text.ends_with(&format!("\n• اور {} مزید", count - 20)),
            "{source}: {text}"
        );
        assert_eq!(answer_of(&reply).show_more, [id], "{source}");
        if source != "R13" {
            let dates: Vec<&str> = result["rows"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|r| r["date"]["date"].as_str())
                .collect();
            let mut newest = dates.clone();
            newest.sort_unstable_by(|a, b| b.cmp(a));
            assert_eq!(dates, newest, "{source}: newest first");
        }
    }
}

/// The worked day with the partner section locked behind its code.
fn locked_day() -> Harness {
    let w = worked::worked_day();
    worked::events_1_to_5(&w);
    partner_code::set(
        &w.env.ctx,
        &w.owner,
        &PartnerCodeSetInput {
            password: common::OWNER_PASSWORD.to_owned(),
            code: "4826".to_owned(),
            code_again: "4826".to_owned(),
        },
    )
    .expect("the code");
    partner_code::lock(&w.env.ctx).expect("lock");
    ready(Harness::over(w))
}

#[test]
fn a_partners_own_kharch_never_asks_the_code_and_his_total_still_does() {
    for question in [
        "alif ka zati kharcha kitna hai",
        "الف کا ذاتی خرچہ کتنا ہے؟",
        "zati kharche ki list dikhao",
    ] {
        let h = locked_day();
        let partner = json!({"role": "partner", "text": "alif"});
        let (_, probe) = h.ask(
            question,
            None,
            vec![
                calls(vec![tool_call("c1", "find", &partner)]),
                says("کچھ نہیں۔"),
                says("کچھ نہیں۔"),
            ],
        );
        let month = result_from(&probe[0], "M");
        let id = month["id"].as_str().unwrap().to_owned();
        let h = locked_day();
        let (reply, _) = h.ask(
            question,
            None,
            vec![
                calls(vec![tool_call("c1", "find", &partner)]),
                says(&format!("ذاتی خرچہ: {{{{{id}.totals.own}}}}۔")),
            ],
        );
        assert_eq!(
            reply.outcome,
            AskOutcome::Answered,
            "{question}: {reply:#?}"
        );
        assert!(text_of(&reply).contains("2,000"), "{question}");
    }
    // His کل رقم still waits for the code.
    let h = locked_day();
    let statement = json!({"id": "R31", "from": null, "to": null, "period": null, "as_of": null,
        "party": null, "item": null, "item_group": null, "city": null, "adda": null,
        "collector": null, "partner": null, "trip": null, "garden": null, "bikri": null,
        "seller": null, "zamindar": null, "status": null, "voucher_type": null, "layout": null,
        "group_by": null, "where": null, "sort": null, "rows": null});
    let (reply, _) = h.ask(
        "alif ki kul raqam kitni hai",
        None,
        vec![calls(vec![tool_call("c1", "report", &statement)])],
    );
    assert_eq!(reply.outcome, AskOutcome::Locked, "{reply:#?}");
}

#[test]
fn outside_questions_are_refused_by_the_app_with_no_model_call_and_no_count() {
    let h = busy_shop();
    let before = assistant::count_today(&h.world.env.ctx).unwrap();
    for question in [
        "mosam kaisa hai",
        "snake game ka code batao",
        "AI ki definition batao",
        "aaj ki khabrein sunao",
        "cricket match ka score kya hai",
        "ek biryani ki recipe batao",
        "ایک لطیفہ سنائیں",
    ] {
        let (reply, requests) = h.ask(question, None, vec![says("کچھ بھی")]);
        assert_eq!(
            reply.outcome,
            AskOutcome::OutsideBooks,
            "{question}: {reply:#?}"
        );
        assert!(requests.is_empty(), "{question}: no model call");
        assert!(reply.answer.is_none(), "{question}: only the fixed words");
    }
    assert_eq!(assistant::count_today(&h.world.env.ctx).unwrap(), before);
}

#[test]
fn a_model_never_answers_a_question_with_nothing_about_the_books_in_its_own_words() {
    let h = busy_shop();
    let (reply, _) = h.ask(
        "duniya ka sab se uncha pahar konsa hai",
        None,
        vec![says("سب سے اونچا پہاڑ ایورسٹ ہے۔")],
    );
    assert_eq!(reply.outcome, AskOutcome::OutsideBooks, "{reply:#?}");
    assert!(reply.answer.is_none(), "{reply:#?}");
}

#[test]
fn shop_advice_app_help_and_a_books_question_with_the_weather_are_still_answered() {
    let h = busy_shop();
    for question in ["sale kaise barhayen", "udhar kaise kam karun"] {
        let (reply, requests) = h.ask(
            question,
            None,
            vec![says_kind(
                "general_advice",
                "• پرانے بقایا ہر ہفتے وصول کریں۔",
                &json!([]),
            )],
        );
        assert!(
            matches!(reply.outcome, AskOutcome::Advice | AskOutcome::Answered),
            "{question}: {reply:#?}"
        );
        assert_eq!(requests.len(), 1, "{question}: {reply:#?}");
        assert!(text_of(&reply).contains("وصول"), "{question}");
    }
    for question in [
        "bikri kaise add karun",
        "aaj mosam kharab hai bikri kitni hui",
    ] {
        let (reply, _) = h.ask(question, None, vec![says("آج کی بکری درج ہے۔")]);
        assert_ne!(
            reply.outcome,
            AskOutcome::OutsideBooks,
            "{question}: {reply:#?}"
        );
    }
}
