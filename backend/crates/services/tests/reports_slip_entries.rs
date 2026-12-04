//! The named entries of a party's day slip (plan 112, PRD FR-19.12, FR-12.43): every entry of the
//! day under its own name and number instead of "other entries", what makes up "paid today", and
//! no sale line on a day with no sale. The figures of the slip are the ones R35 always gave.
#![cfg(test)]

mod common;
mod reports_world;
#[allow(dead_code)]
#[path = "bikri_preview/support.rs"]
mod support;
mod xlsx_support;

use mandi_reports::reports::{
    Cell, DaySlipsInput, PartyFilter, PrintCell, ReportFilters, ReportId, ReportPage,
    ReportPrintInput, SlipSections, day_slips, print_data,
};
use mandi_services::core::accounts::BalanceSide;
use mandi_services::core::auth::Language;
use mandi_services::core::general::{GeneralInput, GeneralLineInput};
use mandi_services::core::vouchers::AdvanceInput;
use mandi_services::vouchers;
use reports_world::*;
use support::World;

fn slip(w: &World, day: &str, account: i64) -> ReportPage {
    let filters = ReportFilters {
        as_of: day.into(),
        party: Some(PartyFilter {
            account_id: account,
            person_key: None,
        }),
        ..ReportFilters::default()
    };
    report(w, ReportId::R35, filters, 0, 0)
}

fn pesghi(w: &World, account: i64, amount: &str, reason: Option<&str>) {
    vouchers::save_advance(
        &w.env.ctx,
        &w.owner,
        &AdvanceInput {
            take_off_balance: false,
            confirm_cash_below_zero: true,
            date: "10-10-2026".into(),
            seller_account_id: account,
            amount: amount.into(),
            removed: Default::default(),
            expected_goods: String::new(),
            narration: String::new(),
            reason: reason.map(str::to_owned),
        },
    )
    .unwrap();
}

/// A signed amount: a debit (بنام) is positive.
fn amount(cell: &Cell) -> i64 {
    match cell {
        Cell::Balance { paisa, side } => match side {
            BalanceSide::Cr => -paisa.rupees(),
            _ => paisa.rupees(),
        },
        Cell::Money { paisa } => paisa.rupees(),
        Cell::Empty => 0,
        Cell::Number { value } => *value,
        other => panic!("not an amount: {other:?}"),
    }
}

fn figure(page: &ReportPage, label: &str) -> Option<i64> {
    page.summary
        .iter()
        .find(|l| l.label_id == label)
        .map(|l| amount(&l.cell))
}

/// (word, number, signed amount) of the named entries of a line.
fn entries(page: &ReportPage, label: &str) -> Vec<(String, Option<i64>, i64)> {
    page.summary
        .iter()
        .find(|l| l.label_id == label)
        .map(|l| {
            l.entries
                .iter()
                .map(|e| (e.type_id.clone(), e.number, amount(&e.cell)))
                .collect()
        })
        .unwrap_or_default()
}

fn quiet(page: &ReportPage) -> Vec<&str> {
    page.summary
        .iter()
        .filter(|l| l.quiet)
        .map(|l| l.label_id.as_str())
        .collect()
}

fn named(word: &str, number: Option<i64>, amount: i64) -> (String, Option<i64>, i64) {
    (word.to_owned(), number, amount)
}

fn account_named(w: &World, name_en: &str) -> i64 {
    w.env
        .ctx
        .db()
        .read(|conn| {
            conn.query_row(
                "SELECT id FROM accounts WHERE name_en = ?1",
                [name_en],
                |r| r.get(0),
            )
        })
        .unwrap()
}

const OTHER: &str = "report-r35-other";
const PAID: &str = "report-r35-paid-today";

#[test]
fn a_buyers_day_with_only_a_pesghi_names_it_and_has_no_sale_lines() {
    let w = worked_day();
    pesghi(&w, w.akram, "200,000", Some("ادھار"));
    let page = slip(&w, "10-10-2026", w.akram);
    assert!(page.rows.is_empty());
    assert_eq!(
        entries(&page, OTHER),
        vec![named("report-doc-advance", Some(1), 200_000)]
    );
    // The line keeps its figure; the entries add up to it.
    assert_eq!(figure(&page, OTHER), Some(200_000));
    assert!(entries(&page, PAID).is_empty());
    assert_eq!(
        quiet(&page),
        vec![
            "report-r35-goods",
            "report-r35-commission",
            "report-r35-laga",
            "report-r35-today-total",
            "report-r35-total-qty",
        ]
    );
    assert_eq!(figure(&page, "report-r35-today-left"), Some(200_000));
    assert_eq!(figure(&page, "report-r35-new-balance"), Some(200_000));

    // The print carries the same entry, written in the print language.
    let data = print_data(
        w.env.ctx.db(),
        &ReportPrintInput {
            group_by_month: false,
            sort: None,
            id: ReportId::R35,
            filters: ReportFilters {
                as_of: "10-10-2026".into(),
                party: Some(PartyFilter {
                    account_id: w.akram,
                    person_key: None,
                }),
                ..ReportFilters::default()
            },
            language: Language::En,
            paper: None,
        },
    )
    .unwrap();
    let line = data.summary.iter().find(|l| l.label_id == OTHER).unwrap();
    assert_eq!(line.entries.len(), 1);
    assert_eq!(line.entries[0].type_id, "report-doc-advance");
    assert_eq!(line.entries[0].number.as_deref(), Some("1"));
    assert!(
        matches!(&line.entries[0].cell, PrintCell::Balance { text, side_id }
            if text == "200,000" && side_id == "report-side-dr")
    );
    assert!(data.rows.is_empty());
}

#[test]
fn a_sellers_day_with_only_a_pesghi_names_it_and_has_no_sale_lines() {
    let w = worked_day();
    pesghi(&w, w.rahim, "17,000", None);
    let page = slip(&w, "10-10-2026", w.rahim);
    assert!(page.rows.is_empty());
    // پیشگی 1 is the one of 01-09-26 in the opening position.
    assert_eq!(
        entries(&page, OTHER),
        vec![named("report-doc-advance", Some(2), 17_000)]
    );
    assert_eq!(
        quiet(&page),
        vec![
            "report-r35-gross",
            "report-r35-net-sale",
            "report-r35-sale-rest",
        ]
    );
    // 15,000 بنام from before and 17,000 today.
    assert_eq!(figure(&page, "report-r35-previous"), Some(15_000));
    assert_eq!(figure(&page, "report-r35-new-balance"), Some(32_000));
}

#[test]
fn a_sale_day_with_a_wasooli_names_it_under_paid_today() {
    // The worked day: اکرم bought for 12,880 and his وصولی 1 is 10,000 (E2E-43).
    let w = full_day();
    let page = slip(&w, "10-10-2026", w.akram);
    assert_eq!(figure(&page, PAID), Some(10_000));
    assert_eq!(
        entries(&page, PAID),
        vec![named("report-doc-receipt", Some(1), 10_000)]
    );
    assert!(entries(&page, OTHER).is_empty());
    assert!(quiet(&page).is_empty());

    // رحیم: نقد 5,000 with his lot and ادائیگی 1 of 4,316.
    let seller = slip(&w, "10-10-2026", w.rahim);
    assert_eq!(figure(&seller, PAID), Some(9_316));
    assert_eq!(
        entries(&seller, PAID),
        vec![
            named("report-r35-entry-lot-cash", None, 5_000),
            named("report-doc-payment", Some(1), 4_316),
        ]
    );
    assert!(quiet(&seller).is_empty());
}

#[test]
fn cash_lent_a_pesghi_and_a_general_line_each_have_their_own_name() {
    let w = full_day();
    vouchers::save_payment(&w.env.ctx, &w.owner, &payment(w.akram, "3,000")).unwrap();
    pesghi(&w, w.akram, "1,000", Some("ادھار"));
    vouchers::general_save(
        &w.env.ctx,
        &w.owner,
        &GeneralInput {
            date: "10-10-2026".into(),
            narration: Some("credit".into()),
            lines: vec![
                GeneralLineInput {
                    account_id: Some(support::id_of(&w.env, "01010001")),
                    dr: "500".into(),
                    cr: String::new(),
                    narration: None,
                },
                GeneralLineInput {
                    account_id: Some(w.akram),
                    dr: String::new(),
                    cr: "500".into(),
                    narration: None,
                },
            ],
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    let page = slip(&w, "10-10-2026", w.akram);
    let others = entries(&page, OTHER);
    let words: Vec<&str> = others.iter().map(|e| e.0.as_str()).collect();
    assert_eq!(
        words,
        vec![
            "report-detail-cash-lent-plain",
            "report-doc-advance",
            "report-doc-general",
        ]
    );
    let amounts: Vec<i64> = others.iter().map(|e| e.2).collect();
    assert_eq!(amounts, vec![3_000, 1_000, -500]);
    assert!(others.iter().all(|e| e.1.is_some()));
    assert_eq!(figure(&page, OTHER), Some(3_500));
    // 2,880 after the sale and the وصولی, plus 3,500.
    assert_eq!(figure(&page, "report-r35-new-balance"), Some(6_380));
}

#[test]
fn money_paid_on_the_spot_and_a_wasooli_add_up_to_paid_today() {
    // D8 (E2E-65): انس paid 10,000 on the spot of 48,100.
    let (w, _) = d8_paid_world();
    let anas = account_named(&w, "Anas");
    vouchers::save_receipt(&w.env.ctx, &w.owner, &receipt(anas, "5,000")).unwrap();
    let page = slip(&w, "10-10-2026", anas);
    assert_eq!(figure(&page, PAID), Some(15_000));
    assert_eq!(
        entries(&page, PAID),
        vec![
            named("glossary-mauqa-par-jama", None, 10_000),
            named("report-doc-receipt", Some(1), 5_000),
        ]
    );
    // With no voucher there is nothing to name.
    let (quiet_world, _) = d8_paid_world();
    let anas = account_named(&quiet_world, "Anas");
    let page = slip(&quiet_world, "10-10-2026", anas);
    assert_eq!(figure(&page, PAID), Some(10_000));
    assert!(entries(&page, PAID).is_empty());
}

#[test]
fn the_parchi_of_one_bikri_names_the_other_bikri_and_the_wasooli() {
    // اکرم: بکری 1 12,880, a second بکری of 5 نگ at 600 (3,240 with commission and لاگا) and the
    // وصولی of 10,000. The slip of بکری 1 shows the rest of the day by name.
    let w = full_day();
    let lot = support::with_sales(
        support::lot(&w, "lot-x", w.karim, w.apple, "5"),
        vec![support::sale("s-x", w.akram, "5", "600")],
    );
    let second = support::save_old(&w, &support::draft(vec![lot]), false);
    let data = day_slips(
        w.env.ctx.db(),
        &DaySlipsInput {
            date: "10-10-2026".into(),
            bikri_id: Some(1),
            bikri_ids: None,
            buyer_ids: Some(vec![w.akram]),
            sections: SlipSections::Buyers,
            language: Language::En,
            paper: None,
        },
        "print-parchi-title",
    )
    .unwrap();
    let line = data.buyers[0]
        .summary
        .iter()
        .find(|l| l.label_id == OTHER)
        .unwrap();
    let words: Vec<(&str, Option<&str>)> = line
        .entries
        .iter()
        .map(|e| (e.type_id.as_str(), e.number.as_deref()))
        .collect();
    let number = second.number.to_string();
    assert_eq!(
        words,
        vec![
            ("report-doc-receipt", Some("1")),
            ("report-doc-bikri-first", Some(number.as_str())),
        ]
    );
}
