//! The slip of one selected entry for every voucher kind (plan 112, PRD FR-19.10, FR-15.2): the
//! party or the lines, the stored amount, and what was typed with it.
#![cfg(test)]

mod common;
mod reports_world;
#[allow(dead_code)]
#[path = "bikri_preview/support.rs"]
mod support;
mod xlsx_support;

use mandi_reports::print::{PrintData, VoucherPrintDataInput, voucher_print_data};
use mandi_services::core::auth::Language;
use mandi_services::core::expenses::{PersonalExpenseInput, ShopExpenseInput};
use mandi_services::core::general::{GeneralInput, GeneralLineInput};
use mandi_services::core::masters::{ExpenseHeadInput, MasterInput};
use mandi_services::core::vouchers::VoucherCancelInput;
use mandi_services::{ServiceError, masters, vouchers};
use reports_world::*;
use support::World;

fn slip(w: &World, voucher_id: i64) -> PrintData {
    voucher_print_data(
        w.env.ctx.db(),
        &VoucherPrintDataInput {
            voucher_id,
            language: Language::En,
        },
    )
    .unwrap()
}

fn facts(data: &PrintData) -> Vec<(&str, &str)> {
    data.header
        .facts
        .iter()
        .map(|f| (f.label_id.as_str(), f.value.as_str()))
        .collect()
}

/// The expense head بجلی, whose id the expense voucher takes.
fn electricity(w: &World) -> i64 {
    let mut words: Vec<String> = Vec::new();
    loop {
        let input = ExpenseHeadInput {
            id: None,
            version: None,
            code: String::new(),
            name_ur: "بجلی".into(),
            name_en: "Electricity".into(),
            confirmed_rules_words: words.clone(),
        };
        match masters::save(&w.env.ctx, &w.owner, &MasterInput::ExpenseHead(input)) {
            Ok(_) => break,
            Err(ServiceError::Rejected(items)) => {
                for item in items {
                    if let Some(mandi_services::core::error::ErrorValue::Text(text)) =
                        item.values.get("words")
                    {
                        words.extend(text.split(' ').map(str::to_owned));
                    }
                }
            }
            Err(other) => panic!("{other:?}"),
        }
    }
    number(w, "SELECT id FROM expense_heads ORDER BY id LIMIT 1")
}

fn number(w: &World, sql: &str) -> i64 {
    w.env
        .ctx
        .db()
        .read(|conn| conn.query_row(sql, [], |r| r.get(0)))
        .unwrap()
}

#[test]
fn a_shop_expense_slip_names_the_head_and_who_was_paid() {
    let w = worked_day();
    let head = electricity(&w);
    let saved = vouchers::save_shop_expense(
        &w.env.ctx,
        &w.owner,
        &ShopExpenseInput {
            date: "10-10-2026".into(),
            expense_head_id: Some(head),
            amount: "3,000".into(),
            paid_to: Some("WAPDA".into()),
            narration: Some("October".into()),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    let data = slip(&w, saved.voucher_id);
    assert_eq!(data.header.title_id, "print-shop-expense-slip-title");
    let page = &data.pages[0];
    assert_eq!(page.party.role_id, "print-party-account");
    assert_eq!(page.party.name, "Electricity");
    assert_eq!(page.amounts[0].label_id, "print-slip-amount-paid");
    assert_eq!(page.amounts[0].amount, "3,000");
    assert!(page.journal.is_empty());
    assert!(facts(&data).contains(&("print-fact-paid-to", "WAPDA")));
    assert!(facts(&data).contains(&("print-fact-narration", "October")));
}

#[test]
fn a_partners_expense_slip_names_the_partner_and_the_return_day() {
    let w = worked_day();
    let partner = number(&w, "SELECT id FROM partners ORDER BY id LIMIT 1");
    let saved = vouchers::save_personal_expense(
        &w.env.ctx,
        &w.owner,
        &PersonalExpenseInput {
            date: "10-10-2026".into(),
            partner_id: Some(partner),
            amount: "2,000".into(),
            reason: "home".into(),
            return_by: Some("15-10-2026".into()),
            taken_by: Some("Ali".into()),
            narration: None,
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    let data = slip(&w, saved.voucher_id);
    assert_eq!(data.header.title_id, "print-personal-expense-slip-title");
    let page = &data.pages[0];
    assert_eq!(page.party.role_id, "print-fact-partner");
    assert!(!page.party.name.is_empty());
    assert_eq!(page.party.code, None);
    assert_eq!(page.amounts[0].amount, "2,000");
    for fact in [
        ("print-fact-reason", "home"),
        ("print-fact-taken-by", "Ali"),
        ("print-fact-return-by", "15-10-2026"),
    ] {
        assert!(facts(&data).contains(&fact), "{fact:?}");
    }
}

#[test]
fn a_general_slip_lists_its_lines_also_after_a_cancel() {
    let w = worked_day();
    let line = |account: i64, dr: &str, cr: &str| GeneralLineInput {
        account_id: Some(account),
        dr: dr.into(),
        cr: cr.into(),
        narration: None,
    };
    let saved = vouchers::general_save(
        &w.env.ctx,
        &w.owner,
        &GeneralInput {
            date: "10-10-2026".into(),
            narration: Some("transfer".into()),
            lines: vec![
                line(support::id_of(&w.env, "01010001"), "500", ""),
                line(w.akram, "", "500"),
            ],
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    let lines = |data: &PrintData| {
        data.pages[0]
            .journal
            .iter()
            .map(|l| (l.code.clone(), l.debit.clone(), l.credit.clone()))
            .collect::<Vec<_>>()
    };
    let expected = vec![
        ("01010001".to_owned(), Some("500".to_owned()), None),
        ("0020".to_owned(), None, Some("500".to_owned())),
    ];
    let data = slip(&w, saved.voucher_id);
    assert_eq!(data.header.title_id, "print-general-slip-title");
    assert_eq!(data.pages[0].party.name, "");
    assert_eq!(
        data.pages[0].amounts[0].label_id,
        "print-slip-amount-general"
    );
    assert_eq!(data.pages[0].amounts[0].amount, "500");
    assert_eq!(lines(&data), expected);

    let row = vouchers::get(&w.env.ctx, saved.voucher_id).unwrap();
    vouchers::cancel(
        &w.env.ctx,
        &w.owner,
        &VoucherCancelInput {
            id: row.id,
            version: row.version,
            reason: "x".into(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    let cancelled = slip(&w, saved.voucher_id);
    assert!(cancelled.cancelled);
    // The sides as they were entered, not those of the reversal.
    assert_eq!(lines(&cancelled), expected);
}
