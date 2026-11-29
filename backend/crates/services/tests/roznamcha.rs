//! Plan 103, the روزنامچہ page (PRD FR-19.18, FR-19.11, FR-20.5), on the PRD worked day through the
//! real services. The expected figures are the PRD's (Section 4) and are never changed to suit
//! the code: start 50,000, in 22,800, out 14,316, end 58,484; بکری 2, وصولی 1, ادائیگی 1, خرچہ 2
//! (دکان 1, ذاتی 1); بکری 1 totals 36,564 = 36,564; the day 81,480 = 81,480 (36,564 + 25,600 +
//! 10,000 + 4,316 + 3,000 + 2,000).
#![cfg(test)]

mod common;
mod reports_world;
#[allow(dead_code)]
#[path = "bikri_preview/support.rs"]
mod support;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use common::{raw, set_today};
use mandi_reports::ReportsError;
use mandi_reports::export::export_table;
use mandi_reports::reports::{Cell, PartyFilter, ReportFilters, ReportId, TableSpec};
use mandi_reports::roznamcha::{
    RoznamchaDay, RoznamchaDayInput, RoznamchaDayState, RoznamchaEntry, RoznamchaFilters,
    RoznamchaKind, RoznamchaPrintInput, RoznamchaType, day, day_entries_query, excel_spec,
    print_data,
};
use mandi_services::core::accounts::BalanceSide;
use mandi_services::core::auth::Language;
use mandi_services::core::bikri::{EditOpenInput, EditSaveInput};
use mandi_services::core::cashbook::{CashKind, CashRowStatus, CashbookInput};
use mandi_services::core::error::{ErrorCode, ErrorValue};
use mandi_services::core::expenses::{PersonalExpenseInput, ShopExpenseInput};
use mandi_services::core::masters::{ExpenseHeadInput, MasterInput};
use mandi_services::core::vouchers::{
    DayCloseInput, ReceiptInput, VoucherCancelInput, VoucherEditInput, VoucherEntry,
};
use mandi_services::month::{MonthInput, MonthReverseInput};
use mandi_services::{
    ServiceError, bikri, cashbook, day as shop_day, ledger, masters, month, vouchers,
};
use reports_world::*;
use support::World;

/// The worked day, Events 1 to 5, with Event 5 on the خرچہ screen (real vouchers and numbers).
struct Worked {
    w: World,
    bikri1: mandi_services::core::bikri::BikriSaved,
    receipt: i64,
    personal: i64,
}

fn head(w: &World, name_ur: &str, name_en: &str) -> i64 {
    let mut words: Vec<String> = Vec::new();
    for _ in 0..5 {
        let input = ExpenseHeadInput {
            id: None,
            version: None,
            code: String::new(),
            name_ur: name_ur.into(),
            name_en: name_en.into(),
            confirmed_rules_words: words.clone(),
        };
        match masters::save(&w.env.ctx, &w.owner, &MasterInput::ExpenseHead(input)) {
            Ok(_) => break,
            Err(ServiceError::Rejected(items)) => {
                for item in items {
                    if let Some(ErrorValue::Text(text)) = item.values.get("words") {
                        words.extend(text.split(' ').map(str::to_owned));
                    }
                }
            }
            Err(other) => panic!("{other:?}"),
        }
    }
    masters::expense_heads(&w.env.ctx)
        .unwrap()
        .rows
        .iter()
        .find(|r| r.head.name_en == name_en)
        .unwrap()
        .id
}

fn shop_input(head: i64, amount: &str) -> ShopExpenseInput {
    ShopExpenseInput {
        date: "10-10-2026".into(),
        expense_head_id: Some(head),
        amount: amount.into(),
        paid_to: None,
        narration: None,
        confirm_cash_below_zero: false,
    }
}

fn personal_input(partner: i64, amount: &str) -> PersonalExpenseInput {
    PersonalExpenseInput {
        date: "10-10-2026".into(),
        partner_id: Some(partner),
        amount: amount.into(),
        reason: "گھر کا خرچ".into(),
        return_by: None,
        taken_by: None,
        narration: None,
        confirm_cash_below_zero: false,
    }
}

fn worked() -> Worked {
    let w = worked_day();
    let bikri1 = save(&w, &support::event1(&w));
    save(&w, &event2(&w));
    let receipt = vouchers::save_receipt(&w.env.ctx, &w.owner, &receipt(w.akram, "10,000"))
        .unwrap()
        .voucher_id;
    vouchers::save_payment(&w.env.ctx, &w.owner, &payment(w.rahim, "4,316")).unwrap();
    let electricity = head(&w, "بجلی", "Electricity");
    vouchers::save_shop_expense(&w.env.ctx, &w.owner, &shop_input(electricity, "3,000")).unwrap();
    let personal = vouchers::save_personal_expense(
        &w.env.ctx,
        &w.owner,
        &personal_input(w.partners[0], "2,000"),
    )
    .unwrap()
    .voucher_id;
    Worked {
        w,
        bikri1,
        receipt,
        personal,
    }
}

fn input(date: &str) -> RoznamchaDayInput {
    RoznamchaDayInput {
        date: Some(date.to_owned()),
        ..RoznamchaDayInput::default()
    }
}

fn read(w: &World, input: &RoznamchaDayInput) -> RoznamchaDay {
    day(w.env.ctx.db(), input).unwrap()
}

fn with_history(date: &str, show_history: bool) -> RoznamchaDayInput {
    RoznamchaDayInput {
        show_history,
        limit: 1_000,
        ..input(date)
    }
}

fn filtered(date: &str, filters: RoznamchaFilters) -> RoznamchaDayInput {
    RoznamchaDayInput {
        filters,
        ..input(date)
    }
}

/// (start, in, out, end), whole rupees.
fn cash_of(page: &RoznamchaDay) -> (i64, i64, i64, i64) {
    let s = &page.summary;
    (
        s.cash_start_paisa.rupees(),
        s.cash_in_paisa.rupees(),
        s.cash_out_paisa.rupees(),
        s.cash_end_paisa.rupees(),
    )
}

/// (type, count, total) of every chip.
fn chips(page: &RoznamchaDay) -> Vec<(RoznamchaType, i64, i64)> {
    page.summary
        .by_type
        .iter()
        .map(|t| (t.entry_type, t.count, t.total_paisa.rupees()))
        .collect()
}

/// What a munshi gets by adding up one column of the sheet (not its totals row), whole rupees.
fn column_sum(spec: &TableSpec, column: usize) -> i64 {
    spec.rows
        .iter()
        .map(|row| match &row.cells[column] {
            Cell::Money { paisa } => paisa.rupees(),
            Cell::Empty => 0,
            other => panic!("not money: {other:?}"),
        })
        .sum()
}

fn sum_of(entries: &[RoznamchaEntry]) -> (i64, i64) {
    entries.iter().fold((0, 0), |(dr, cr), e| {
        (
            dr + e.dr_total_paisa.rupees(),
            cr + e.cr_total_paisa.rupees(),
        )
    })
}

/// R12's closing of the day, signed (a debit is cash in hand).
fn r12_closing(w: &World, iso: &str) -> i64 {
    let filters = ReportFilters {
        from: iso.into(),
        to: iso.into(),
        ..ReportFilters::default()
    };
    let page = report(w, ReportId::R12, filters, 0, 1);
    let (side, amount) = balance(&page.summary[1].cell);
    if side == BalanceSide::Cr {
        -amount
    } else {
        amount
    }
}

fn cash_balance(w: &World) -> i64 {
    let balance = ledger::account_balance(&w.env.ctx, support::id_of(&w.env, "01010001")).unwrap();
    let amount = balance.amount_paisa.rupees();
    if balance.side == BalanceSide::Cr {
        -amount
    } else {
        amount
    }
}

fn names(refs: &[mandi_services::core::accounts::RecordRef]) -> Vec<String> {
    refs.iter().map(|r| r.name_en.clone()).collect()
}

#[test]
fn the_worked_day_shows_its_cash_its_types_and_every_block() {
    let t = worked();
    let w = &t.w;
    let page = read(w, &input("10-10-2026"));
    assert_eq!(
        (
            page.date.as_str(),
            page.today.as_str(),
            page.previous_date.as_str()
        ),
        ("2026-10-10", "2026-10-10", "2026-10-09")
    );
    assert_eq!(page.next_date, None, "never past today");
    assert_eq!(page.day_state, RoznamchaDayState::Open);
    assert_eq!(cash_of(&page), (50_000, 22_800, 14_316, 58_484));
    // Cash end is R12's closing, the روکڑ بک's and the cash account itself (the tile).
    assert_eq!(r12_closing(w, "2026-10-10"), 58_484);
    assert_eq!(cash_balance(w), 58_484);
    let book = cashbook::get(
        &w.env.ctx,
        &CashbookInput {
            from: Some("10-10-2026".into()),
            to: Some("10-10-2026".into()),
            ..CashbookInput::default()
        },
    )
    .unwrap();
    assert_eq!(
        (
            book.opening_paisa.rupees(),
            book.totals.in_paisa.rupees(),
            book.totals.out_paisa.rupees(),
            book.closing_paisa.rupees()
        ),
        (50_000, 22_800, 14_316, 58_484)
    );

    let s = &page.summary;
    assert_eq!(
        (
            s.entry_count,
            s.dr_total_paisa.rupees(),
            s.cr_total_paisa.rupees(),
            s.balanced
        ),
        (6, 81_480, 81_480, true)
    );
    assert_eq!(
        chips(&page),
        vec![
            (RoznamchaType::Bikri, 2, 62_164),
            (RoznamchaType::Receipt, 1, 10_000),
            (RoznamchaType::Payment, 1, 4_316),
            (RoznamchaType::Expense, 2, 5_000),
        ]
    );
    let expense = &page.summary.by_type[3];
    assert_eq!(
        expense
            .kinds
            .iter()
            .map(|k| (k.kind, k.count, k.total_paisa.rupees()))
            .collect::<Vec<_>>(),
        vec![
            (RoznamchaKind::ShopExpense, 1, 3_000),
            (RoznamchaKind::PersonalExpense, 1, 2_000)
        ]
    );

    assert_eq!((page.total_count, page.limit), (6, 100));
    let blocks: Vec<(RoznamchaKind, Option<i64>)> =
        page.entries.iter().map(|e| (e.kind, e.number)).collect();
    assert_eq!(
        blocks,
        vec![
            (RoznamchaKind::Bikri, Some(1)),
            (RoznamchaKind::Bikri, Some(2)),
            (RoznamchaKind::Receipt, Some(1)),
            (RoznamchaKind::Payment, Some(1)),
            (RoznamchaKind::ShopExpense, Some(1)),
            (RoznamchaKind::PersonalExpense, Some(1)),
        ]
    );
    assert_eq!(sum_of(&page.entries), (81_480, 81_480));
    // The first entry in the books is the opening of 31-08-26; the page can go back to it.
    assert_eq!(page.first_entry_date.as_deref(), Some("2026-08-31"));
    assert!(page.party.is_none());
    for e in &page.entries {
        // UTC, as stored; the screen shows it in Pakistan time.
        assert!(e.saved_at.ends_with('Z'), "{}", e.saved_at);
        assert_eq!(e.dr_total_paisa, e.cr_total_paisa, "{:?}", e.kind);
        assert_eq!(e.status, CashRowStatus::Live);
        assert!(!e.is_cancelled && e.edited.is_none());
    }

    // بکری 1: 36,564 = 36,564, its lot رحیم، کیلا-1, and the lines of PRD 4.4.
    let first = &page.entries[0];
    assert_eq!(
        (first.dr_total_paisa.rupees(), first.cr_total_paisa.rupees()),
        (36_564, 36_564)
    );
    assert_eq!(first.source.id, t.bikri1.bikri_id);
    assert_eq!(
        first
            .lots
            .iter()
            .map(|l| (l.seller.name_en.clone(), l.item.name_en.clone(), l.counter))
            .collect::<Vec<_>>(),
        vec![("Rahim".to_owned(), "Banana".to_owned(), 1)]
    );
    assert!(first.refs.parties.is_empty(), "the lots say whose goods");
    let line = |name: &str| -> Vec<(i64, i64)> {
        first
            .lines
            .iter()
            .filter(|l| l.account.name_en == name)
            .map(|l| (l.dr_paisa.rupees(), l.cr_paisa.rupees()))
            .collect()
    };
    assert_eq!(line("Akram Toll Tax"), vec![(12_880, 0)]);
    assert_eq!(line("Arshad Multani"), vec![(18_684, 0)]);
    assert_eq!(line("Rahim"), vec![(0, 24_316), (5_000, 0)]);
    assert_eq!(line("Cash"), vec![(0, 5_000)]);
    // بکری 2: the چکتا buyer's lines carry his own name with the code 0030.
    let second = &page.entries[1];
    assert_eq!(second.lots[0].seller.name_en, "Karim");
    assert!(
        second
            .lines
            .iter()
            .any(|l| l.account.name_en == "Shahid" && l.account.code == "0030")
    );

    assert_eq!(names(&page.entries[2].refs.parties), vec!["Akram Toll Tax"]);
    assert_eq!(names(&page.entries[3].refs.parties), vec!["Rahim"]);
    assert_eq!(
        page.entries[4].refs.expense_head.as_ref().unwrap().name_en,
        "Electricity"
    );
    assert!(page.entries[4].refs.parties.is_empty());
    assert_eq!(
        page.entries[5].refs.partner.as_ref().unwrap().name_en,
        "Partner A"
    );
    assert_eq!(page.entries[5].narration.as_deref(), Some("گھر کا خرچ"));

    // The day before the worked day was closed and has the opening of the پیشگی day only.
    let before = read(w, &input("2026-10-09"));
    assert_eq!(before.day_state, RoznamchaDayState::Closed);
    assert_eq!(before.next_date.as_deref(), Some("2026-10-10"));
    assert_eq!(cash_of(&before), (50_000, 0, 0, 50_000));
    assert_eq!((before.total_count, before.summary.balanced), (0, true));
}

#[test]
fn an_edit_and_a_cancel_change_no_total_with_history_on_or_off() {
    let t = worked();
    let w = &t.w;
    // اکرم's receipt 10,000 becomes 9,000; الف's ذاتی خرچہ is cancelled; بکری 1 is edited.
    let row = vouchers::get(&w.env.ctx, t.receipt).unwrap();
    vouchers::edit(
        &w.env.ctx,
        &w.owner,
        &VoucherEditInput {
            id: t.receipt,
            version: row.version,
            entry: VoucherEntry::Receipt(ReceiptInput {
                amount: "9,000".into(),
                ..receipt(w.akram, "9,000")
            }),
            reason: "رقم غلط تھی".into(),
            sign: "adnan".into(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    let row = vouchers::get(&w.env.ctx, t.personal).unwrap();
    vouchers::cancel(
        &w.env.ctx,
        &w.owner,
        &VoucherCancelInput {
            id: t.personal,
            version: row.version,
            reason: "غلط اندراج".into(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    let opened = bikri::open_for_edit(
        &w.env.ctx,
        &EditOpenInput {
            bikri_id: t.bikri1.bikri_id,
            entry_id: t.bikri1.entry_id,
        },
    )
    .unwrap();
    let mut draft = opened.draft;
    // PRD E2E-13: اکرم's rate 600 -> 610; he then pays 13,092.
    draft.lots[0].sales[0].seller_rate = "610".into();
    draft.lots[0].sales[0].buyer_rate = None;
    bikri::edit_save(
        &w.env.ctx,
        &w.owner,
        &EditSaveInput {
            entry_id: t.bikri1.entry_id,
            version: opened.version,
            draft,
            reason: Some("ریٹ غلط تھا".into()),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();

    let off = read(w, &with_history("10-10-2026", false));
    let on = read(w, &with_history("10-10-2026", true));
    assert_eq!(off.summary, on.summary, "the switch never changes a figure");
    // بکری 1 now 36,564 - 12,880 + 13,092 = 36,776; بکری 2 25,600; وصولی 9,000; ادائیگی 4,316;
    // دکان خرچہ 3,000. Cash in 12,800 + 9,000; out 5,000 + 4,316 + 3,000.
    let total = 36_776 + 25_600 + 9_000 + 4_316 + 3_000;
    assert_eq!(
        (
            off.summary.entry_count,
            off.summary.dr_total_paisa.rupees(),
            off.summary.cr_total_paisa.rupees()
        ),
        (5, total, total)
    );
    assert_eq!(cash_of(&off), (50_000, 21_800, 12_316, 59_484));
    assert_eq!(r12_closing(w, "2026-10-10"), 59_484);
    assert_eq!(cash_balance(w), 59_484);

    // Off: only the latest versions, which add up to the day.
    assert_eq!(off.total_count, 5);
    assert_eq!(sum_of(&off.entries), (total, total));
    assert!(off.entries.iter().all(|e| e.status == CashRowStatus::Live));
    // The edited ones carry the mark, with who and why; the others do not.
    let edited: Vec<RoznamchaKind> = off
        .entries
        .iter()
        .filter(|e| e.edited.is_some())
        .map(|e| e.kind)
        .collect();
    assert_eq!(
        edited,
        vec![RoznamchaKind::Receipt, RoznamchaKind::Bikri],
        "in the order they were saved"
    );
    let receipt_block = off
        .entries
        .iter()
        .find(|e| e.kind == RoznamchaKind::Receipt)
        .unwrap();
    let mark = receipt_block.edited.as_ref().unwrap();
    assert_eq!(mark.local_date, "2026-10-10");
    assert!(!mark.by.is_empty(), "who made it");
    assert_eq!(
        (mark.count, mark.reason.as_deref()),
        (1, Some("رقم غلط تھی"))
    );
    assert_eq!(receipt_block.dr_total_paisa.rupees(), 9_000);
    let bikri_block = off
        .entries
        .iter()
        .find(|e| e.number == Some(1) && e.kind == RoznamchaKind::Bikri)
        .unwrap();
    assert_eq!(bikri_block.lots.len(), 1);
    assert_eq!(
        bikri_block.edited.as_ref().unwrap().reason.as_deref(),
        Some("ریٹ غلط تھا")
    );

    // On: the same blocks plus each old version and its الٹا اندراج (three pairs: the receipt and
    // بکری 1 edited, ذاتی خرچہ cancelled), which net to nothing.
    assert_eq!(
        on.total_count,
        5 + 3 * 2,
        "{:?}",
        on.entries
            .iter()
            .map(|e| (e.kind, e.status))
            .collect::<Vec<_>>()
    );
    let live: Vec<i64> = on
        .entries
        .iter()
        .filter(|e| e.status == CashRowStatus::Live)
        .map(|e| e.entry_id)
        .collect();
    assert_eq!(
        live,
        off.entries.iter().map(|e| e.entry_id).collect::<Vec<_>>()
    );
    let count = |status: CashRowStatus| on.entries.iter().filter(|e| e.status == status).count();
    assert_eq!(
        (
            count(CashRowStatus::Reversed),
            count(CashRowStatus::Reversal)
        ),
        (3, 3)
    );
    let cancelled: Vec<RoznamchaKind> = on
        .entries
        .iter()
        .filter(|e| e.is_cancelled)
        .map(|e| e.kind)
        .collect();
    assert_eq!(
        cancelled,
        vec![
            RoznamchaKind::PersonalExpense,
            RoznamchaKind::PersonalExpense
        ]
    );
    assert!(
        on.entries
            .iter()
            .filter(|e| e.status != CashRowStatus::Live)
            .all(|e| e.edited.is_none())
    );
    // The old version of the edited بکری names no lots (its lot may be named differently now).
    assert!(
        on.entries
            .iter()
            .filter(|e| e.kind == RoznamchaKind::Bikri && e.status == CashRowStatus::Reversed)
            .all(|e| e.lots.is_empty())
    );
    // In the Excel sheet the بنام and جمع columns add up to the day's totals with the old
    // versions shown or not; the old versions have two columns of their own.
    for show_history in [false, true] {
        let spec = excel_spec(
            w.env.ctx.db(),
            &RoznamchaPrintInput {
                date: Some("10-10-2026".into()),
                filters: RoznamchaFilters::default(),
                show_history,
                language: Language::Ur,
                paper: None,
            },
        )
        .unwrap();
        let day_totals = (
            off.summary.dr_total_paisa.rupees(),
            off.summary.cr_total_paisa.rupees(),
        );
        assert_eq!((column_sum(&spec, 6), column_sum(&spec, 7)), day_totals);
        assert_eq!(spec.columns.len(), if show_history { 10 } else { 8 });
        assert_eq!(spec.totals.len(), spec.columns.len());
        if show_history {
            // The three pairs: the old بنام of each equals the old جمع of its reversal.
            let old = (column_sum(&spec, 8), column_sum(&spec, 9));
            assert_eq!(old.0, old.1);
            let listed = sum_of(&on.entries).0;
            assert_eq!(old.0, listed - day_totals.0);
        }
    }
    // Every block balances, and so does the whole list with its history.
    let (dr, cr) = sum_of(&on.entries);
    assert_eq!(dr, cr);
    ledger::verify_journal_chain(&w.env.ctx).unwrap();
}

/// The case the money review asked for: a cash reversal dated another day than its entry (the app
/// never posts one for a cash entry). Each half then shows on its own day, and the cash in and out
/// count it there, so start + in - out is still R12's closing of each day.
#[test]
fn a_cash_reversal_on_another_day_counts_in_the_cash_of_the_day_it_shows() {
    let t = worked();
    let w = &t.w;
    let row = vouchers::get(&w.env.ctx, t.receipt).unwrap();
    vouchers::cancel(
        &w.env.ctx,
        &w.owner,
        &VoucherCancelInput {
            id: t.receipt,
            version: row.version,
            reason: "غلط".into(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    // Move the receipt (not its reversal) to 09-10. Nothing is read first: the cash sums are kept
    // until a new journal line comes, and a moved date (which the app cannot make) adds none.
    let conn = raw(&w.dir);
    conn.execute_batch("DROP TRIGGER journal_entries_posted_is_final")
        .unwrap();
    let moved = conn
        .execute(
            "UPDATE journal_entries SET entry_date = '2026-10-09'
             WHERE posting_type = 'receipt' AND source_type = 'voucher' AND source_id = ?1",
            [t.receipt],
        )
        .unwrap();
    assert_eq!(moved, 1);
    for (date, iso, cash, status) in [
        (
            "09-10-2026",
            "2026-10-09",
            (50_000, 10_000, 0, 60_000),
            CashRowStatus::Reversed,
        ),
        (
            "10-10-2026",
            "2026-10-10",
            (60_000, 12_800, 24_316, 48_484),
            CashRowStatus::Reversal,
        ),
    ] {
        let page = read(w, &with_history(date, false));
        assert_eq!(cash_of(&page), cash, "{date}");
        assert_eq!(r12_closing(w, iso), cash.3, "{date}");
        let shown = page
            .entries
            .iter()
            .find(|e| e.status == status)
            .unwrap_or_else(|| panic!("{date}: no {status:?}"));
        assert_eq!(shown.kind, RoznamchaKind::Receipt);
        assert!(shown.is_cancelled);
        assert_eq!(
            sum_of(&page.entries).0,
            page.summary.dr_total_paisa.rupees()
        );
        assert!(page.summary.balanced);
    }
}

#[test]
fn a_month_close_reversed_on_a_later_day_shows_on_both_days() {
    let t = worked();
    let w = &t.w;
    set_today(&w.env, 2026, 11, 2);
    shop_day::close(
        &w.env.ctx,
        &w.owner,
        &DayCloseInput {
            up_to: "31-10-2026".into(),
        },
    )
    .unwrap();
    let closed = month::close(
        &w.env.ctx,
        &w.owner,
        &MonthInput {
            month: "2026-10".into(),
        },
    )
    .unwrap();
    month::reverse(
        &w.env.ctx,
        &w.owner,
        &MonthReverseInput {
            month: "2026-10".into(),
            reason: "دوبارہ".into(),
        },
    )
    .unwrap();
    let entry_day: String = raw(&w.dir)
        .query_row(
            "SELECT entry_date FROM journal_entries WHERE id = ?1",
            [closed.entry_id],
            |r| r.get(0),
        )
        .unwrap();
    // The close and its reversal are both dated 02-11, the day they were made, so they hide
    // together there.
    let the_day = read(w, &with_history(&entry_day, false));
    assert_eq!(the_day.total_count, 0);
    assert_eq!(cash_of(&the_day), (58_484, 0, 0, 58_484));
    let history = read(w, &with_history(&entry_day, true));
    assert_eq!(history.total_count, 2);
    assert!(
        history
            .entries
            .iter()
            .all(|e| e.kind == RoznamchaKind::MonthClose)
    );

    // A pair on two days (as a reversal dated later would be): each half shows on its own day.
    // Posting a reversal on another day is not possible through the app for a day's entry, so it
    // is made on the rows themselves: the original keeps 31-10 and the reversal stays on 02-11.
    raw(&w.dir)
        .execute_batch("DROP TRIGGER journal_entries_posted_is_final")
        .unwrap();
    raw(&w.dir)
        .execute(
            "UPDATE journal_entries SET entry_date = '2026-10-31' WHERE id = ?1",
            [closed.entry_id],
        )
        .unwrap();
    for (date, status) in [
        ("2026-10-31", CashRowStatus::Reversed),
        ("2026-11-02", CashRowStatus::Reversal),
    ] {
        let page = read(w, &with_history(date, false));
        assert_eq!(page.total_count, 1, "{date}");
        assert_eq!(page.entries[0].status, status, "{date}");
        assert_eq!(
            page.summary.entry_count, 1,
            "{date}: it is counted where it shows"
        );
        assert_eq!(
            sum_of(&page.entries).0,
            page.summary.dr_total_paisa.rupees()
        );
        assert!(page.summary.balanced);
    }
}

#[test]
fn the_pages_join_up_and_the_filters_follow_the_totals() {
    let t = worked();
    let w = &t.w;
    let whole = read(w, &input("10-10-2026"));
    let mut joined = Vec::new();
    for offset in [0, 2, 4] {
        let page = read(
            w,
            &RoznamchaDayInput {
                offset,
                limit: 2,
                ..input("10-10-2026")
            },
        );
        assert_eq!(page.summary, whole.summary, "totals are over the whole day");
        assert_eq!(
            (page.total_count, page.offset, page.limit),
            (6, i64::from(offset), 2)
        );
        joined.extend(page.entries);
    }
    assert_eq!(joined, whole.entries);
    let past = read(
        w,
        &RoznamchaDayInput {
            offset: 60,
            limit: 25,
            ..input("10-10-2026")
        },
    );
    assert!(past.entries.is_empty());

    // A type chip: the list and the totals narrow, the chips and the cash stay.
    let spent = read(
        w,
        &filtered(
            "10-10-2026",
            RoznamchaFilters {
                entry_type: Some(RoznamchaType::Expense),
                ..RoznamchaFilters::default()
            },
        ),
    );
    assert_eq!((spent.total_count, spent.summary.entry_count), (2, 2));
    assert_eq!(spent.summary.dr_total_paisa.rupees(), 5_000);
    assert_eq!(spent.summary.by_type, whole.summary.by_type);
    assert_eq!(cash_of(&spent), cash_of(&whole));

    // A party: every entry with a line on him, whole blocks.
    let party = |account_id: i64, person_key: Option<String>| RoznamchaFilters {
        party: Some(PartyFilter {
            account_id,
            person_key,
        }),
        ..RoznamchaFilters::default()
    };
    let rahim = read(w, &filtered("10-10-2026", party(w.rahim, None)));
    assert_eq!(
        rahim.party.as_ref().map(|p| p.name_en.as_str()),
        Some("Rahim")
    );
    assert_eq!(
        chips(&rahim),
        vec![
            (RoznamchaType::Bikri, 1, 36_564),
            (RoznamchaType::Payment, 1, 4_316)
        ]
    );
    assert_eq!(rahim.summary.dr_total_paisa.rupees(), 40_880);
    assert!(rahim.summary.balanced);
    let shahid: String = raw(&w.dir)
        .query_row("SELECT person_key FROM chukta_buyers", [], |r| r.get(0))
        .unwrap();
    let walk_in = read(
        w,
        &filtered("10-10-2026", party(w.chukta_khata, Some(shahid.clone()))),
    );
    assert_eq!(walk_in.total_count, 1);
    let person = walk_in.party.as_ref().unwrap();
    assert_eq!(
        (person.name_en.as_str(), person.code.as_str()),
        ("Shahid", "0030")
    );
    assert_eq!(walk_in.entries[0].number, Some(2));

    // A number: every entry numbered 1, of every series.
    let first = read(
        w,
        &filtered(
            "10-10-2026",
            RoznamchaFilters {
                number: Some("۱".into()),
                ..RoznamchaFilters::default()
            },
        ),
    );
    assert_eq!(first.total_count, 5);
    assert_eq!(first.summary.dr_total_paisa.rupees(), 81_480 - 25_600);

    // Refusals, each at its field.
    let refused = |input: RoznamchaDayInput| match day(w.env.ctx.db(), &input) {
        Err(ReportsError::Rejected(items)) => items
            .into_iter()
            .map(|e| (e.code, e.field))
            .collect::<Vec<_>>(),
        other => panic!("expected a refusal, got {other:?}"),
    };
    assert_eq!(
        refused(input("11-10-2026")),
        vec![(ErrorCode::ErrDateInFuture, "date".to_owned())]
    );
    assert_eq!(
        refused(input("31-09-2026")),
        vec![(ErrorCode::ErrDateInvalid, "date".to_owned())]
    );
    assert_eq!(
        refused(filtered("10-10-2026", party(999_999, None))),
        vec![(
            ErrorCode::ErrNotFound,
            "filters.party.account_id".to_owned()
        )]
    );
    assert_eq!(
        refused(RoznamchaDayInput {
            limit: 1_001,
            ..input("10-10-2026")
        }),
        vec![(ErrorCode::ErrOutOfRange, "limit".to_owned())]
    );
}

/// The روزنامچہ kind of each روکڑ بک kind, for entries that move cash.
fn matches_cash(kind: RoznamchaKind, cash: CashKind) -> bool {
    use CashKind as C;
    use RoznamchaKind as K;
    match cash {
        C::BikriPaid | C::BikriSellerCash => matches!(kind, K::Bikri | K::BikriLater),
        C::OpeningCash | C::OpeningCapital | C::OpeningBalance => kind == K::Opening,
        other => serde_json::to_value(kind).unwrap() == serde_json::to_value(other).unwrap(),
    }
}

#[test]
fn a_trip_a_garden_and_a_lot_advance_name_their_blocks_like_the_cash_book() {
    // E2E-34: a trip buys مالٹا from the shop's cash and sells 15 to اکرم.
    let (w, trip, _purchase, _sale) = trip_34_world();
    let garden = garden_made(&w);
    garden_pay(&w, garden.id, true, "10-10-2026", "1,000", "labour");
    garden_other_sale(&w, garden.id, "10-10-2026", "2", "900");
    // A lot of کریم with a پیشگی typed on it (PRD FR-12.52).
    let mut lot = support::with_sales(
        support::bare_lot(&w, "adv-1", w.karim, w.apple, "5"),
        vec![support::sale("s-1", w.arshad, "5", "1000")],
    );
    lot.advance = Some("2,000".into());
    save(&w, &support::draft(vec![lot]));
    let page = read(&w, &with_history("10-10-2026", false));
    assert!(page.summary.balanced);
    assert_eq!(
        sum_of(&page.entries).0,
        page.summary.dr_total_paisa.rupees()
    );
    assert_eq!(
        r12_closing(&w, "2026-10-10"),
        page.summary.cash_end_paisa.rupees()
    );
    let by_id: HashMap<i64, &RoznamchaEntry> =
        page.entries.iter().map(|e| (e.entry_id, e)).collect();
    let book = cashbook::get(
        &w.env.ctx,
        &CashbookInput {
            from: Some("10-10-2026".into()),
            to: Some("10-10-2026".into()),
            limit: 1_000,
            ..CashbookInput::default()
        },
    )
    .unwrap();
    for row in &book.rows {
        let block = by_id[&row.entry_id];
        assert!(
            matches_cash(block.kind, row.kind),
            "{:?} against {:?}",
            block.kind,
            row.kind
        );
        assert_eq!(block.number, row.number, "{:?}", block.kind);
        assert_eq!(block.refs.garden, row.refs.garden, "{:?}", block.kind);
        assert_eq!(block.refs.trip, row.refs.trip, "{:?}", block.kind);
    }
    let kinds: Vec<RoznamchaKind> = page.entries.iter().map(|e| e.kind).collect();
    for expected in [
        RoznamchaKind::Purchase,
        RoznamchaKind::GardenInstallment,
        RoznamchaKind::GardenCost,
        RoznamchaKind::GardenOtherSale,
        RoznamchaKind::BikriAdvance,
    ] {
        assert!(kinds.contains(&expected), "{expected:?} in {kinds:?}");
    }
    let purchase = page
        .entries
        .iter()
        .find(|e| e.kind == RoznamchaKind::Purchase)
        .unwrap();
    assert_eq!(purchase.refs.trip.as_ref().map(|r| r.id), Some(trip));
    let advance = page
        .entries
        .iter()
        .find(|e| e.kind == RoznamchaKind::BikriAdvance)
        .unwrap();
    assert_eq!(names(&advance.refs.parties), vec!["Karim"]);
    assert!(advance.lots.is_empty());
    // The trip's own lot is named like any lot, with the اپنا مال seller.
    let own = page
        .entries
        .iter()
        .find(|e| {
            e.kind == RoznamchaKind::Bikri && e.lots.iter().any(|l| l.item.name_en == "Orange")
        })
        .unwrap();
    assert_eq!(own.lots.len(), 1);
}

#[test]
fn the_print_holds_every_block_in_both_languages_and_builds_from_a_snapshot() {
    use mandi_services::db::rusqlite::{Connection, backup::Backup};
    use mandi_services::db::{Db, DbOptions};
    let t = worked();
    let w = &t.w;
    let print_input = |language: Language| RoznamchaPrintInput {
        date: Some("10-10-2026".into()),
        filters: RoznamchaFilters::default(),
        show_history: false,
        language,
        paper: None,
    };
    let en = print_data(w.env.ctx.db(), &print_input(Language::En)).unwrap();
    assert_eq!(en.frame.header.title_id, "print-roznamcha-title");
    assert_eq!(
        en.frame
            .header
            .facts
            .iter()
            .map(|f| (f.label_id.as_str(), f.value.as_str()))
            .collect::<Vec<_>>(),
        vec![("print-roznamcha-day", "10-10-2026")]
    );
    let s = &en.summary;
    assert_eq!(
        (
            s.cash_start.as_str(),
            s.cash_in.as_str(),
            s.cash_out.as_str(),
            s.cash_end.as_str(),
            s.entry_count.as_str(),
            s.dr_total.as_str(),
            s.cr_total.as_str(),
            s.balanced
        ),
        (
            "50,000", "22,800", "14,316", "58,484", "6", "81,480", "81,480", true
        )
    );
    assert_eq!(en.entries.len(), 6);
    let first = &en.entries[0];
    assert_eq!(
        (
            first.dr_total.as_str(),
            first.cr_total.as_str(),
            first.lots.clone()
        ),
        ("36,564", "36,564", vec!["Rahim, Banana-1".to_owned()])
    );
    let akram = first
        .lines
        .iter()
        .find(|l| l.name == "Akram Toll Tax")
        .unwrap();
    assert_eq!((akram.dr.as_str(), akram.cr.as_str()), ("12,880", ""));
    assert_eq!(first.saved_date, "10-10-2026");
    assert_eq!(first.saved_time.len(), 5);

    let ur = print_data(w.env.ctx.db(), &print_input(Language::Ur)).unwrap();
    assert_eq!(ur.entries[0].lots, vec!["رحیم، کیلا-1".to_owned()]);
    assert_eq!(ur.entries[4].expense_head.as_deref(), Some("بجلی"));
    let text = serde_json::to_string(&ur).unwrap();
    assert!(
        !text
            .chars()
            .any(|c| ('۰'..='۹').contains(&c) || ('٠'..='٩').contains(&c)),
        "digits 0 to 9 only"
    );

    // The party filter is a fact of the header.
    let mut one = print_input(Language::En);
    one.filters.party = Some(PartyFilter {
        account_id: w.rahim,
        person_key: None,
    });
    one.filters.number = Some("1".into());
    let one = print_data(w.env.ctx.db(), &one).unwrap();
    assert_eq!(
        one.frame
            .header
            .facts
            .iter()
            .map(|f| f.label_id.as_str())
            .collect::<Vec<_>>(),
        vec![
            "print-roznamcha-day",
            "report-filter-party",
            "print-roznamcha-number"
        ]
    );
    assert!(one.frame.header.facts[1].value.contains("Rahim"));

    // The Excel sheet (PRD FR-19.18) is the same blocks: a heading, the lines and a total for
    // each, and the day's totals. Every word comes from the Fluent files.
    for language in [Language::Ur, Language::En] {
        let spec = excel_spec(w.env.ctx.db(), &print_input(language)).unwrap();
        let lines: usize = en.entries.iter().map(|e| e.lines.len()).sum();
        // A heading and the lines of each block; no block total rows.
        assert_eq!(spec.rows.len(), lines + en.entries.len());
        assert_eq!(spec.columns.len(), 8);
        assert_eq!(column_sum(&spec, 6), 81_480);
        assert_eq!(column_sum(&spec, 7), 81_480);
        assert_eq!(spec.total_count, 6);
        let total = Cell::Money {
            paisa: rupees(81_480),
        };
        assert_eq!(spec.totals[6..], [total.clone(), total]);
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("day.xlsx");
        export_table(
            w.env.ctx.db(),
            &spec,
            language,
            file.to_str().unwrap(),
            &mut |_| {},
        )
        .unwrap();
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&file).unwrap()).unwrap();
        let mut strings = String::new();
        std::io::Read::read_to_string(
            &mut zip.by_name("xl/sharedStrings.xml").unwrap(),
            &mut strings,
        )
        .unwrap();
        for raw_id in ["roznamcha-", "print-", "report-", "glossary-", "edit-mark"] {
            assert!(
                !strings.contains(raw_id),
                "{language:?}: {raw_id} in {strings}"
            );
        }
    }

    // The daily pack (PRD FR-20.5): the same print from a read-only snapshot of the books, which
    // does not see what is saved after the copy was taken.
    let dir = tempfile::tempdir().unwrap();
    let snapshot = dir.path().join("snapshot.db");
    {
        let live = raw(&w.dir);
        let mut copy = Connection::open(&snapshot).unwrap();
        Backup::new(&live, &mut copy)
            .unwrap()
            .run_to_completion(64, Duration::ZERO, None)
            .unwrap();
    }
    vouchers::save_receipt(&w.env.ctx, &w.owner, &receipt(w.akram, "1,000")).unwrap();
    let options = DbOptions {
        clock: w.env.ctx.db().clock().clone(),
        ..DbOptions::new(dir.path())
    };
    let copy = Db::open_read_only(&snapshot, options).unwrap();
    let packed = print_data(&copy, &print_input(Language::Ur)).unwrap();
    assert_eq!(packed.summary.cash_end, "58,484");
    assert_eq!(packed.entries, ur.entries);
    let live = print_data(w.env.ctx.db(), &print_input(Language::Ur)).unwrap();
    assert_eq!(live.summary.cash_end, "59,484");
}

#[test]
fn a_day_of_a_thousand_entries_opens_fast_page_by_page() {
    use mandi_services::core::dates::BusinessDate;
    use mandi_services::core::ids::AccountId;
    use mandi_services::domain::ledger::{LedgerLine, PostingType, Side, SourceType, build_entry};
    use mandi_services::ledger::{PostingEvent, post};
    let t = worked();
    let w = &t.w;
    let cash = support::id_of(&w.env, "01010001");
    let date = BusinessDate::from_ymd(2026, 10, 10).unwrap();
    w.env
        .ctx
        .db()
        .write(|tx| {
            for n in 0..1_000_i64 {
                let entry = build_entry(vec![
                    LedgerLine::new(AccountId::new(cash), Side::Dr, rupees(10)),
                    LedgerLine::new(AccountId::new(w.akram), Side::Cr, rupees(10)),
                ])
                .unwrap();
                post(
                    &w.env.ctx,
                    tx,
                    w.owner.user_id,
                    &PostingEvent {
                        date,
                        posting_type: PostingType::Receipt,
                        source_type: SourceType::Voucher,
                        source_id: 100_000 + n,
                        narration: None,
                        reverses: None,
                        entry,
                    },
                )?;
            }
            Ok::<_, ServiceError>(())
        })
        .unwrap();
    // NFR-SPD-24: the first page with the totals under 1 s, each next page under 300 ms.
    let timed = |offset: u32| {
        let started = Instant::now();
        let page = read(
            w,
            &RoznamchaDayInput {
                offset,
                limit: 100,
                ..input("10-10-2026")
            },
        );
        (page, started.elapsed())
    };
    let (first, first_time) = timed(0);
    assert_eq!((first.total_count, first.entries.len()), (1_006, 100));
    assert_eq!(first.summary.dr_total_paisa.rupees(), 81_480 + 10_000);
    assert_eq!(cash_of(&first), (50_000, 32_800, 14_316, 68_484));
    let (last, next_time) = timed(1_000);
    assert_eq!(last.entries.len(), 6);
    println!("first page {first_time:?}, a later page {next_time:?}");
    assert!(
        first_time < Duration::from_secs(1),
        "first page {first_time:?}"
    );
    assert!(
        next_time < Duration::from_millis(300),
        "next page {next_time:?}"
    );
}

#[test]
fn the_day_is_found_through_the_day_index() {
    let t = worked();
    let conn = raw(&t.w.dir);
    let sql = format!("EXPLAIN QUERY PLAN {}", day_entries_query());
    let mut statement = conn.prepare(&sql).unwrap();
    let plan: Vec<String> = statement
        .query_map(
            mandi_services::db::rusqlite::params!["2026-10-10", None::<i64>, None::<String>],
            |r| r.get(3),
        )
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert!(
        plan[0].contains("idx_journal_entries_entry_date"),
        "{plan:#?}"
    );
    // No table is read from end to end.
    assert!(plan.iter().all(|row| !row.starts_with("SCAN")), "{plan:#?}");
}
