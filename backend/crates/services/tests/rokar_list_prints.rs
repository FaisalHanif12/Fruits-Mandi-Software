//! The prints of the روکڑ lists (plan 112, PRD FR-19.10, FR-19.11, B31): a print holds every row
//! of the filter, not a page of it, and its total is the backend's over the whole filter.
#![cfg(test)]

mod common;
mod reports_world;
#[allow(dead_code)]
#[path = "bikri_preview/support.rs"]
mod support;
mod xlsx_support;

use std::path::Path;

use mandi_reports::reports::{
    Cell, TablePrintData, TableSpec, partner_takes_spec, table_print_data, voucher_list_spec,
};
use mandi_services::core::auth::Language;
use mandi_services::core::error::{ErrorCode, ErrorValue};
use mandi_services::core::expenses::{
    PartnerTakesPrintInput, PersonalExpenseInput, ShopExpenseInput,
};
use mandi_services::core::lent::{
    LentPersonCreateInput, LentReturnMode, MoneyLentInput, MoneyLentReturnInput,
};
use mandi_services::core::vouchers::{VoucherType, VouchersListInput, VouchersListPrintInput};
use mandi_services::{ServiceError, lent, partners, vouchers};
use reports_world::*;
use serde_json::{Value, json};
use support::World;

fn receipts(from: &str, to: &str) -> VouchersListInput {
    VouchersListInput {
        voucher_type: Some(VoucherType::Receipt),
        voucher_types: None,
        from: from.into(),
        to: to.into(),
        account_id: None,
        offset: 0,
        limit: 0,
        show_finished: false,
        search: None,
        sort: None,
        group_by_month: false,
        advance_view: None,
        khata_payments: None,
    }
}

#[test]
fn the_print_holds_every_row_and_the_total_of_the_filter() {
    // 105 وصولی of 100 from اکرم: a page of the screen holds 100, the print all 105, total 10,500.
    let w = worked_day();
    for _ in 0..105 {
        vouchers::save_receipt(&w.env.ctx, &w.owner, &receipt(w.akram, "100")).unwrap();
    }
    let input = receipts("10-10-2026", "10-10-2026");
    let page = vouchers::list(&w.env.ctx, &input).unwrap();
    assert_eq!(page.rows.len(), 100);
    let whole = vouchers::list_for_print(&w.env.ctx, &input).unwrap().list;
    assert_eq!(whole.rows.len(), 105);
    assert_eq!(whole.total_count, 105);

    let spec = voucher_list_spec(w.env.ctx.db(), &input, Language::En, &whole, &[]).unwrap();
    assert_eq!(spec.title_id, "vouchers-list-title-receipt");
    assert_eq!(spec.rows.len(), 105);
    assert_eq!(spec.total_count, 105);
    let amount = spec.columns.iter().position(|c| c.key == "amount").unwrap();
    assert_eq!(money(&spec.totals[amount]), 10_500);
    // The header names the days of the list (FR-19.10).
    let days: Vec<&str> = spec.facts.iter().map(|f| f.value.as_str()).collect();
    assert_eq!(days, vec!["10-10-2026", "10-10-2026"]);
    // The number is written as the screen writes it.
    assert!(matches!(
        &spec.rows[0].cells[0],
        Cell::Message { id, .. } if id == "vouchers-number-receipt"
    ));

    // A day with nothing prints an empty list with a total of 0.
    let empty = receipts("09-10-2026", "09-10-2026");
    let none = vouchers::list_for_print(&w.env.ctx, &empty).unwrap().list;
    let spec = voucher_list_spec(w.env.ctx.db(), &empty, Language::Ur, &none, &[]).unwrap();
    assert!(spec.rows.is_empty());
    assert_eq!(money(&spec.totals[amount]), 0);
}

/// Writes the file with `MANDI_WRITE_FIXTURES=1`, else holds the answer to what is on disk.
fn write_or_check(file: &str, value: &Value) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let path = folder.join(file);
    let text = serde_json::to_string_pretty(value).unwrap() + "\n";
    if std::env::var_os("MANDI_WRITE_FIXTURES").is_some() {
        std::fs::write(&path, text).unwrap();
        return;
    }
    assert!(
        std::fs::read_to_string(&path).unwrap_or_default() == text,
        "{file} is not the real answer any more. If the change is on purpose, run with \
         MANDI_WRITE_FIXTURES=1, read the diff and tell frontend."
    );
}

fn pair(name: &str, request: &Value, w: &World, language: Language, spec: TableSpec) {
    let data: TablePrintData = table_print_data(w.env.ctx.db(), language, None, spec).unwrap();
    write_or_check(&format!("{name}_request.json"), request);
    write_or_check(
        &format!("{name}.json"),
        &serde_json::to_value(data).unwrap(),
    );
}

/// `vouchers_list_print_data` as the command answers it.
fn voucher_pair(w: &World, name: &str, request: Value) {
    let input: VouchersListPrintInput = serde_json::from_value(request.clone()).unwrap();
    let read = vouchers::list_for_print(&w.env.ctx, &input.list).unwrap();
    let spec = voucher_list_spec(
        w.env.ctx.db(),
        &input.list,
        input.language,
        &read.list,
        &read.per_kind,
    )
    .unwrap();
    pair(name, &request, w, input.language, spec);
}

fn confirming<T>(mut attempt: impl FnMut(&[String]) -> Result<T, ServiceError>) -> T {
    let mut words: Vec<String> = Vec::new();
    for _ in 0..5 {
        match attempt(&words) {
            Ok(done) => return done,
            Err(ServiceError::Rejected(items))
                if items
                    .iter()
                    .all(|i| i.code == ErrorCode::ErrSpellingUnconfirmed) =>
            {
                for item in items {
                    if let Some(ErrorValue::Text(text)) = item.values.get("words") {
                        words.extend(text.split(' ').map(str::to_owned));
                    }
                }
            }
            Err(other) => panic!("{other:?}"),
        }
    }
    panic!("the spelling question did not end");
}

fn number(w: &World, sql: &str) -> i64 {
    w.env
        .ctx
        .db()
        .read(|conn| conn.query_row(sql, [], |r| r.get(0)))
        .unwrap()
}

fn list(voucher_type: Value, extra: Value) -> Value {
    let mut list = json!({
        "voucher_type": voucher_type, "from": "10-10-2026", "to": "10-10-2026",
        "account_id": null, "offset": 0, "limit": 0, "show_finished": false, "search": null,
        "sort": null, "group_by_month": false
    });
    if let (Some(list), Some(extra)) = (list.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            list.insert(key.clone(), value.clone());
        }
    }
    list
}

fn print_of(list: Value, language: &str) -> Value {
    json!({ "list": list, "language": language, "paper": null })
}

#[test]
fn the_rokar_list_print_fixtures_are_the_real_answers() {
    // The worked day: اکرم's وصولی of 10,000.
    let w = full_day();
    for language in ["ur", "en"] {
        voucher_pair(
            &w,
            &format!("rokar_list_receipts_{language}"),
            print_of(list(json!("receipt"), json!({})), language),
        );
    }

    // دکان خرچہ with a payable khata paid from the same screen: بجلی 3,000 and 1,000 of کرایہ.
    let head = number(&w, "SELECT id FROM expense_heads ORDER BY id LIMIT 1");
    vouchers::save_shop_expense(
        &w.env.ctx,
        &w.owner,
        &ShopExpenseInput {
            date: "10-10-2026".into(),
            expense_head_id: Some(head),
            amount: "3,000".into(),
            paid_to: Some("WAPDA".into()),
            narration: None,
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    let freight = support::id_of(&w.env, "02010002");
    vouchers::save_payment(&w.env.ctx, &w.owner, &payment(freight, "1,000")).unwrap();
    voucher_pair(
        &w,
        "rokar_list_shop_khata_ur",
        print_of(
            list(json!("shop_expense"), json!({ "khata_payments": true })),
            "ur",
        ),
    );

    // Money lent and returned: اسلم 5,000, of which 3,000 came back.
    let person = confirming(|words| {
        lent::person_create(
            &w.env.ctx,
            &w.owner,
            &LentPersonCreateInput {
                name_ur: "اسلم".into(),
                name_en: "Aslam".into(),
                phone: None,
                staff_id: None,
                confirmed_rules_words: words.to_vec(),
            },
        )
    })
    .account
    .id;
    vouchers::save_money_lent(
        &w.env.ctx,
        &w.owner,
        &MoneyLentInput {
            date: "10-10-2026".into(),
            person_account_id: Some(person),
            amount: "5,000".into(),
            reason: "گھریلو ضرورت".into(),
            return_by: None,
            narration: None,
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    vouchers::save_money_lent_return(
        &w.env.ctx,
        &w.owner,
        &MoneyLentReturnInput {
            date: "10-10-2026".into(),
            person_account_id: Some(person),
            amount: "3,000".into(),
            mode: LentReturnMode::Cash,
            salary_head_id: None,
            narration: None,
        },
    )
    .unwrap();
    voucher_pair(
        &w,
        "rokar_list_lent_en",
        print_of(
            list(
                Value::Null,
                json!({ "voucher_types": ["money_lent", "money_lent_return"] }),
            ),
            "en",
        ),
    );

    // Every partner's money taken: الف 2,000 and ب 1,000, on a day with no other take (the full
    // day posts one with no voucher behind it).
    let w = worked_day();
    let first = number(&w, "SELECT id FROM partners ORDER BY id LIMIT 1");
    let second = number(&w, "SELECT id FROM partners ORDER BY id LIMIT 1 OFFSET 1");
    for (partner, amount, reason) in [(first, "2,000", "گھر کا خرچ"), (second, "1,000", "سفر")]
    {
        vouchers::save_personal_expense(
            &w.env.ctx,
            &w.owner,
            &PersonalExpenseInput {
                date: "10-10-2026".into(),
                partner_id: Some(partner),
                amount: amount.into(),
                reason: reason.into(),
                return_by: Some("15-10-2026".into()),
                taken_by: None,
                narration: None,
                confirm_cash_below_zero: false,
            },
        )
        .unwrap();
    }
    let request = json!({
        "list": { "partner_id": null, "from": "10-10-2026", "to": "10-10-2026", "offset": 0,
            "limit": 0, "sort": null, "group_by_month": false, "show_finished": false },
        "language": "ur", "paper": null
    });
    let input: PartnerTakesPrintInput = serde_json::from_value(request.clone()).unwrap();
    let mut whole = input.list.clone();
    whole.limit = u32::MAX;
    let takes = partners::takes(&w.env.ctx, &whole).unwrap();
    let spec = partner_takes_spec(w.env.ctx.db(), &whole, input.language, &takes).unwrap();
    pair("rokar_list_takes_ur", &request, &w, input.language, spec);
}
