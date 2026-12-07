//! Plan 113 B1: the روکڑ بک lists its rows NEWEST first, 50 to a page, so page 1 holds the newest
//! money (PRD FR-16.14 v1.69, FR-19.11, Code Standards B31).
//!
//! The Owner could not find بکری 7's money paid on the spot: the book listed its rows oldest first,
//! 25 to a page, and the screen opened on page 1, so the newest rows were on page 2 and the last
//! balance on page 1 looked like the closing. The books were right (cash 916,360); the page order
//! misled. These tests prove the fix at the backend:
//!
//! * with no sort and a limit of 0 the page holds 50 rows, page 1 starts with the newest entry, and
//!   its first row has the closing cash as its balance after the row;
//! * the closing cash is on every page and equals the tile, R12 and the journal balance;
//! * every row keeps its own balance after the row, the same in either order;
//! * a book of 51 rows has 2 pages and page 2 holds the single oldest row; 50 rows are one page;
//! * an explicit `entry_date` sort still gives oldest first, and `desc` equals the default;
//! * the totals of the whole range and of the page are apart, and the pages add up to the range;
//! * a month that a page cuts says on which side it goes on, with the same counts the months give;
//! * every cash of a بکری is its own row with the بکری's number, shown once.
//!
//! The story (the worked day of PRD Section 4, then more days, dates in 2026). Every amount is in
//! whole rupees; the numbers of the first rows are the PRD worked numbers (E2E-8, E2E-35):
//!
//! | day | entry | cash | running |
//! |---|---|---|---|
//! | 31-08 | opening cash | +65,000 | 65,000 |
//! | 01-09 | پیشگی رحیم | −15,000 | 50,000 |
//! | 10-10 | بکری 1 نقد ادائیگی | −5,000 | 45,000 |
//! | 10-10 | بکری 2 موقع پر جمع | +12,800 | 57,800 |
//! | 10-10 | وصولی 1 | +10,000 | 67,800 |
//! | 10-10 | ادائیگی 1 | −4,316 | 63,484 |
//! | 10-10 | دکان خرچہ 1 | −3,000 | 60,484 |
//! | 10-10 | ذاتی خرچہ 1 | −2,000 | 58,484 |
//! | 11-10 | سرمایہ جمع ب | +50,000 | 108,484 |
//! | 12-10 | سرمایہ واپسی ب | −10,000 | 98,484 |
//! | 10-11 | بکری 3 پیشگی (the lot's) | −20,000 | 78,484 |
//! | 10-11 | بکری 3 موقع پر جمع (21,000 + 26,900) | +47,900 | 126,384 |
//! | 10-11 | بکری 3 نقد ادائیگی | −5,000 | 121,384 |
//! | 12-11 | ادائیگی 2, edited 3,000 to 3,500 (shown once) | −3,500 | 117,884 |
//! | 13-11 | وصولی 2, cancelled (not shown) | 0 | |
//! | 14-11 to 23-11 | ten دکان خرچہ of 100 | −1,000 | 116,884 |
//! | 02-12 | trip purchase خ-1 (10 نگ at 500) | −5,000 | 111,884 |
//! | 03-12 | trip cost | −600 | 111,284 |
//! | 05-12 | garden first installment (الف 60% of 30,000 from the shop) | −18,000 | 93,284 |
//! | 06-12 | garden installment (60% of 10,000) | −6,000 | 87,284 |
//! | 06-12 | بکری 4 پیشگی (the lot's) | −10,000 | 77,284 |
//! | 06-12 | بکری 4 موقع پر جمع (15,000 + 20,000) | +35,000 | 112,284 |
//! | 06-12 | بکری 4 نقد ادائیگی | −3,000 | 109,284 |
//! | 07-12 | two دکان خرچہ of 100 | −200 | 109,084 |
//!
//! 33 rows in force: Aug 1, Sep 1, Oct 8, Nov 14, Dec 9 (newest first: Dec, Nov, then Oct, Sep, Aug).
//! Closing 109,084. In: 65,000 + 12,800 +
//! 10,000 + 50,000 + 47,900 + 35,000 = 220,700. Out: 15,000 + 5,000 + 4,316 + 3,000 + 2,000 +
//! 10,000 + 20,000 + 5,000 + 3,500 + 1,000 + 5,000 + 600 + 18,000 + 6,000 + 10,000 + 3,000 + 200 =
//! 111,616. 220,700 − 111,616 = 109,084.
#![cfg(test)]

mod common;
mod reports_world;
#[allow(dead_code)]
#[path = "bikri_preview/support.rs"]
mod support;

use std::collections::BTreeMap;

use common::set_today;
use mandi_reports::dashboard::{self, BackupFacts};
use mandi_reports::reports::{Cell, ReportFilters, ReportId};
use mandi_services::core::accounts::BalanceSide;
use mandi_services::core::capital::CapitalInput;
use mandi_services::core::cashbook::{
    CashKind, CashRowStatus, Cashbook, CashbookInput, CashbookRow,
};
use mandi_services::core::expenses::ShopExpenseInput;
use mandi_services::core::gardens::GardenInput;
use mandi_services::core::paging::{SortDirection, SortInput};
use mandi_services::core::purchases::PurchaseInput;
use mandi_services::core::trips::{TripCostInput, TripInput};
use mandi_services::core::ventures::{EntryPartInput, MoneySource, VenturePartnerInput};
use mandi_services::core::vouchers::{VoucherCancelInput, VoucherEditInput, VoucherEntry};
use mandi_services::{cashbook, ledger, masters, trips, vouchers};
use reports_world::*;
use support::World;

/// What the story builds: the world, and the numbers of the two بکری with three cash rows each.
struct Story {
    w: World,
    bikri_numbers: [i64; 2],
}

fn shop_expense(head: i64, date: &str, amount: &str) -> ShopExpenseInput {
    ShopExpenseInput {
        date: date.into(),
        expense_head_id: Some(head),
        amount: amount.into(),
        paid_to: None,
        narration: None,
        confirm_cash_below_zero: false,
    }
}

fn capital(date: &str, partner: i64, amount: &str) -> CapitalInput {
    CapitalInput {
        date: date.into(),
        partner_id: Some(partner),
        amount: amount.into(),
        narration: None,
        confirm_cash_below_zero: false,
    }
}

/// The story of the module text, saved through the real services.
fn story() -> Story {
    let w = full_day();
    let [_, b, _] = w.partners;

    // October: ب puts in 50,000 and takes 10,000 back (E2E-35).
    set_today(&w.env, 2026, 10, 11);
    vouchers::save_capital_in(&w.env.ctx, &w.owner, &capital("11-10-2026", b, "50,000")).unwrap();
    set_today(&w.env, 2026, 10, 12);
    vouchers::save_capital_out(&w.env.ctx, &w.owner, &capital("12-10-2026", b, "10,000")).unwrap();

    // 10-11: بکری 3. Two buyers pay part of their bills on the spot (21,000 and 26,900), the seller
    // takes 5,000 as نقد, and the lot carries a پیشگی of 20,000. No tick, so nothing is matched.
    set_today(&w.env, 2026, 11, 10);
    let mut first = support::sale("s-1", w.akram, "50", "600");
    first.paid = Some("21,000".into());
    let mut second = support::sale("s-2", w.arshad, "60", "600");
    second.paid = Some("26,900".into());
    let mut lot = support::with_sales(
        support::bare_lot(&w, "n-1", w.rahim, w.banana, "110"),
        vec![first, second],
    );
    lot.adjust_advance = false;
    lot.cash_paid = Some("5,000".into());
    lot.advance = Some("20,000".into());
    let mut draft = support::draft(vec![lot]);
    draft.header.entry_date = "10-11-2026".into();
    let first_number = save(&w, &draft).number;

    // 12-11: a payment to رحیم of 3,000, edited to 3,500 (the old posting and its reversal stay in
    // the journal and are hidden by default). 13-11: a وصولی of 1,000, cancelled.
    set_today(&w.env, 2026, 11, 12);
    let mut paid = payment(w.rahim, "3,000");
    paid.date = "12-11-2026".into();
    let saved = vouchers::save_payment(&w.env.ctx, &w.owner, &paid).unwrap();
    let row = vouchers::get(&w.env.ctx, saved.voucher_id).unwrap();
    let mut edited = payment(w.rahim, "3,500");
    edited.date = "12-11-2026".into();
    vouchers::edit(
        &w.env.ctx,
        &w.owner,
        &VoucherEditInput {
            id: saved.voucher_id,
            version: row.version,
            entry: VoucherEntry::Payment(edited),
            reason: "typing mistake".into(),
            sign: "adnan".into(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    set_today(&w.env, 2026, 11, 13);
    let mut back = receipt(w.akram, "1,000");
    back.date = "13-11-2026".into();
    let saved = vouchers::save_receipt(&w.env.ctx, &w.owner, &back).unwrap();
    let row = vouchers::get(&w.env.ctx, saved.voucher_id).unwrap();
    vouchers::cancel(
        &w.env.ctx,
        &w.owner,
        &VoucherCancelInput {
            id: saved.voucher_id,
            version: row.version,
            reason: "wrong party".into(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();

    // 14-11 to 23-11: ten shop expenses of 100, to make the book longer than a page.
    let head = masters::expense_heads(&w.env.ctx).unwrap().rows[0].id;
    for day in 14..=23 {
        set_today(&w.env, 2026, 11, day);
        vouchers::save_shop_expense(
            &w.env.ctx,
            &w.owner,
            &shop_expense(head, &format!("{day:02}-11-2026"), "100"),
        )
        .unwrap();
    }

    // December: a trip purchase and a trip cost, a garden with two installments.
    set_today(&w.env, 2026, 12, 2);
    let item = support::add_item(&w.env, &w.owner, "مالٹا", "Orange", "fruit", "unit");
    let [a, b, c] = w.partners;
    let shop = |partner_id: i64, share: &str| VenturePartnerInput {
        partner_id,
        share: share.into(),
        source: MoneySource::Shop,
    };
    let trip = trips::create(
        &w.env.ctx,
        &w.owner,
        &TripInput {
            date: "02-12-2026".into(),
            market: Some("Lahore".into()),
            sent_person: None,
            note: None,
            partners: vec![shop(a, "40"), shop(b, "30"), shop(c, "30")],
        },
    )
    .unwrap()
    .id;
    mandi_services::purchases::save(
        &w.env.ctx,
        &w.owner,
        &PurchaseInput {
            other_qty: None,
            shop_name: None,
            sell_date: None,
            trip_id: Some(trip),
            date: "02-12-2026".into(),
            supplier: None,
            item_id: Some(item),
            packing_id: Some(w.box_),
            qty: "10".into(),
            weight: None,
            rate: "500".into(),
            freight: None,
            labour: None,
            other_cost: None,
            note: None,
            parts: Vec::<EntryPartInput>::new(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    set_today(&w.env, 2026, 12, 3);
    trips::cost_save(
        &w.env.ctx,
        &w.owner,
        &TripCostInput {
            trip_id: Some(trip),
            date: "03-12-2026".into(),
            amount: "600".into(),
            reason: "truck".into(),
            parts: Vec::new(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    set_today(&w.env, 2026, 12, 5);
    let garden = mandi_services::gardens::create(
        &w.env.ctx,
        &w.owner,
        &GardenInput {
            name_ur: "شاہ پور باغ".into(),
            name_en: "Shahpur Garden".into(),
            confirmed_rules_words: vec![
                "شاہ".into(),
                "پور".into(),
                "باغ".into(),
                "Shahpur".into(),
                "Garden".into(),
            ],
            date: "05-12-2026".into(),
            item_id: Some(w.banana),
            item_ids: Vec::new(),
            rent: "50,000".into(),
            season_end: None,
            note: None,
            partners: vec![
                VenturePartnerInput {
                    partner_id: a,
                    share: "60".into(),
                    source: MoneySource::Shop,
                },
                VenturePartnerInput {
                    partner_id: b,
                    share: "40".into(),
                    source: MoneySource::Pocket,
                },
            ],
            paid_now: Some("30,000".into()),
            paid_now_reason: Some("first installment".into()),
            parts: Vec::new(),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap()
    .row
    .id;
    set_today(&w.env, 2026, 12, 6);
    garden_pay(&w, garden, false, "06-12-2026", "10,000", "installment");
    // 06-12: بکری 4, the same shape as بکری 3 (late in the book, so a page boundary between its two
    // rows is met from the other half of the list too): 15,000 and 20,000 paid on the spot, نقد
    // 3,000, پیشگی 10,000.
    let mut first = support::sale("t-1", w.akram, "20", "1000");
    first.paid = Some("15,000".into());
    let mut second = support::sale("t-2", w.arshad, "30", "850");
    second.paid = Some("20,000".into());
    let mut lot = support::with_sales(
        support::bare_lot(&w, "n-2", w.rahim, w.banana, "50"),
        vec![first, second],
    );
    lot.adjust_advance = false;
    lot.cash_paid = Some("3,000".into());
    lot.advance = Some("10,000".into());
    let mut draft = support::draft(vec![lot]);
    draft.header.entry_date = "06-12-2026".into();
    let second_number = save(&w, &draft).number;
    set_today(&w.env, 2026, 12, 7);
    for _ in 0..2 {
        vouchers::save_shop_expense(
            &w.env.ctx,
            &w.owner,
            &shop_expense(head, "07-12-2026", "100"),
        )
        .unwrap();
    }
    Story {
        w,
        bikri_numbers: [first_number, second_number],
    }
}

fn input(limit: u32) -> CashbookInput {
    CashbookInput {
        limit,
        group_by_month: true,
        ..CashbookInput::default()
    }
}

fn book(s: &Story, input: &CashbookInput) -> Cashbook {
    cashbook::get(&s.w.env.ctx, input).unwrap()
}

/// Every page of the list in the order of the list, by offsets (what the page buttons ask): with no
/// sort page 1 is the newest.
fn walk(s: &Story, base: &CashbookInput) -> Vec<Cashbook> {
    let first = book(s, base);
    let mut pages = vec![first.clone()];
    let mut offset = first.limit;
    while offset < first.total_count {
        pages.push(book(
            s,
            &CashbookInput {
                offset: u32::try_from(offset).unwrap(),
                ..base.clone()
            },
        ));
        offset += first.limit;
    }
    // The count of the whole list is the rows of its pages: no row is lost or shown twice, so the
    // newest one is never hidden behind a wrong count (plan 113 B1).
    let rows: i64 = pages
        .iter()
        .map(|p| i64::try_from(p.rows.len()).unwrap())
        .sum();
    assert_eq!(
        rows, first.total_count,
        "the rows of every page of the walk"
    );
    assert!(pages.iter().all(|p| !p.rows.is_empty()), "no page is empty");
    pages
}

/// The day sort asked for by name: `Desc` is newest first (the default), `Asc` oldest first.
fn by_day(direction: SortDirection) -> Option<SortInput> {
    Some(SortInput {
        language: None,
        column: "entry_date".into(),
        direction,
    })
}

/// The list oldest first: the one order that needs an explicit sort now.
fn oldest_first() -> Option<SortInput> {
    by_day(SortDirection::Asc)
}

/// The list oldest first, whole (every row, one page): the truth the other orders and page sizes
/// are compared with.
fn truth(s: &Story) -> Cashbook {
    let all = book(
        s,
        &CashbookInput {
            sort: oldest_first(),
            ..input(1_000)
        },
    );
    assert_eq!(all.page_count, 1, "the truth is one page");
    all
}

fn rupees(p: mandi_services::core::money::Paisa) -> i64 {
    p.rupees()
}

/// The row: its entry and the word of its kind (an entry can give two rows).
fn key(row: &CashbookRow) -> (i64, &'static str) {
    (row.entry_id, row.kind.as_str())
}

fn month_of(row: &CashbookRow) -> &str {
    &row.entry_date[..7]
}

/// The tile, R12 and the journal agree with the closing card (the same day: today).
fn assert_closing_agrees(w: &World, closing: i64) {
    let tile = dashboard::get(
        w.env.ctx.db(),
        BackupFacts {
            cloud_on: false,
            cloud_age_hours: None,
        },
    )
    .unwrap()
    .tiles
    .cash_in_hand_paisa;
    assert_eq!(rupees(tile), closing, "the tile موجود روکڑ");
    let journal = ledger::account_balance(&w.env.ctx, support::id_of(&w.env, "01010001")).unwrap();
    assert_eq!(
        (journal.side, journal.amount_paisa.rupees()),
        (BalanceSide::Dr, closing),
        "the journal balance of the cash account"
    );
    let r12 = report(w, ReportId::R12, ReportFilters::default(), 0, 1_000);
    assert_eq!(
        balance(&r12.summary.last().unwrap().cell),
        (BalanceSide::Dr, closing),
        "the closing of R12"
    );
}

#[test]
fn page_1_holds_the_newest_money_with_the_closing_as_its_first_balance() {
    let s = story();
    // No sort and a limit of 0: the cash book's own page of 50, newest first. The story has 33 rows
    // in force, so the whole book is page 1.
    let opened = book(&s, &input(0));
    assert_eq!(opened.limit, 50);
    assert_eq!(
        (opened.offset, opened.page_number, opened.page_count),
        (0, 1, 1)
    );
    assert_eq!((opened.total_count, opened.rows.len()), (33, 33));
    // Page 1 starts with the newest entry: the two shop expenses of 07-12, newest of them first.
    let first = opened.rows.first().unwrap();
    assert_eq!(first.entry_date, "2026-12-07");
    assert_eq!(first.kind, CashKind::ShopExpense);
    let newest_id =
        s.w.env
            .ctx
            .db()
            .read(|c| {
                c.query_row(
                    "SELECT MAX(id) FROM journal_entries WHERE status = 'posted'",
                    [],
                    |row| row.get::<_, i64>(0),
                )
            })
            .unwrap();
    assert_eq!(
        first.entry_id, newest_id,
        "the newest entry is the first row"
    );
    // Its balance after the row is the closing, and the closing agrees with the tile, the journal
    // balance of روکڑ and R12.
    assert_eq!(first.running_paisa, Some(opened.closing_paisa));
    assert_eq!(rupees(opened.closing_paisa), 109_084);
    assert_closing_agrees(&s.w, 109_084);
    // The last row of the page is the oldest: the opening cash, with its own balance, 65,000.
    let last = opened.rows.last().unwrap();
    assert_eq!(
        (last.entry_date.as_str(), last.kind),
        ("2026-08-31", CashKind::OpeningCash)
    );
    assert_eq!(last.running_paisa.map(rupees), Some(65_000));
    // Newest first all the way down: the days never go up.
    assert!(
        opened
            .rows
            .windows(2)
            .all(|pair| pair[0].entry_date >= pair[1].entry_date)
    );
    // The default, `entry_date` descending and the real page size give the same answer.
    let spelled = book(
        &s,
        &CashbookInput {
            sort: by_day(SortDirection::Desc),
            limit: 50,
            ..input(0)
        },
    );
    assert_eq!(spelled.rows, opened.rows);
    assert_eq!(spelled.closing_paisa, opened.closing_paisa);

    // Every row keeps its own balance after the row: the same figure as in the oldest-first truth,
    // and the order is exactly the truth turned round.
    let oldest = truth(&s);
    let mut turned = oldest.rows.clone();
    turned.reverse();
    assert_eq!(opened.rows, turned);
    // The balance after a row less what it moved is the balance after the row below it (the older).
    for pair in opened.rows.windows(2) {
        let (newer, older) = (&pair[0], &pair[1]);
        assert_eq!(
            rupees(newer.running_paisa.unwrap()) - rupees(newer.in_paisa) + rupees(newer.out_paisa),
            rupees(older.running_paisa.unwrap()),
            "{:?} then {:?}",
            key(newer),
            key(older)
        );
    }
}

#[test]
fn every_page_size_walks_newest_first_and_adds_up_to_the_book() {
    let s = story();
    let oldest = truth(&s);
    let mut newest: Vec<CashbookRow> = oldest.rows.clone();
    newest.reverse();
    // Every page size, with the old postings shown or not.
    for limit in [3_u32, 5, 7, 25, 33, 100] {
        let base = input(limit);
        let pages = walk(&s, &base);
        let all: Vec<&CashbookRow> = pages.iter().flat_map(|p| p.rows.iter()).collect();
        let total = pages[0].total_count;
        assert_eq!(i64::try_from(all.len()).unwrap(), total, "limit {limit}");
        // The story has 33 cash rows in force.
        assert_eq!(total, 33, "limit {limit}");
        // The pages in order are the book newest first, row for row, each with its own balance.
        assert!(
            all.iter().zip(&newest).all(|(a, b)| *a == b),
            "limit {limit}"
        );

        // Where each page is: its offset, its number, how many pages there are.
        let count = i64::try_from(pages.len()).unwrap();
        for (index, page) in pages.iter().enumerate() {
            let index = i64::try_from(index).unwrap();
            assert_eq!(
                (page.offset, page.limit, page.page_number, page.page_count),
                (index * i64::from(limit), i64::from(limit), index + 1, count),
                "limit {limit}"
            );
        }
        // Page 1 is the newest: its first row has the closing as its balance. The last page ends with
        // the oldest row, the opening cash.
        assert_eq!(
            pages[0].rows.first().and_then(|r| r.running_paisa),
            Some(pages[0].closing_paisa),
            "limit {limit}"
        );
        assert_eq!(
            pages.last().and_then(|p| p.rows.last()).map(|r| r.kind),
            Some(CashKind::OpeningCash)
        );

        // The closing is on every page.
        for page in &pages {
            assert_eq!(rupees(page.closing_paisa), 109_084, "limit {limit}");
            assert_eq!(page.opening_paisa.rupees(), 0);
        }
        assert_closing_agrees(&s.w, 109_084);

        // The totals of the whole range are on every page, and the pages add up to them.
        let (mut sum_in, mut sum_out) = (0_i64, 0_i64);
        for page in &pages {
            assert_eq!(page.totals, pages[0].totals);
            sum_in += rupees(page.page_totals.in_paisa);
            sum_out += rupees(page.page_totals.out_paisa);
        }
        assert_eq!(
            (sum_in, sum_out),
            (
                rupees(pages[0].totals.in_paisa),
                rupees(pages[0].totals.out_paisa)
            ),
            "limit {limit}"
        );
        assert_eq!((sum_in, sum_out), (220_700, 111_616), "limit {limit}");
        // The cards and the totals agree on every page: opening + in - out = closing.
        for page in &pages {
            assert_eq!(
                rupees(page.opening_paisa) + rupees(page.totals.in_paisa)
                    - rupees(page.totals.out_paisa),
                rupees(page.closing_paisa),
                "limit {limit}"
            );
        }
        // With the old postings shown, the cards, the totals and the sum of the page totals are the
        // same (the pages add up to the totals of the rows in force).
        let shown_pages = walk(
            &s,
            &CashbookInput {
                show_reversed: true,
                ..base.clone()
            },
        );
        let (shown_in, shown_out) = shown_pages.iter().fold((0, 0), |(i, o), p| {
            (
                i + rupees(p.page_totals.in_paisa),
                o + rupees(p.page_totals.out_paisa),
            )
        });
        assert_eq!((shown_in, shown_out), (sum_in, sum_out), "limit {limit}");
        assert_eq!(shown_pages[0].totals, pages[0].totals);
        assert_eq!(shown_pages[0].closing_paisa, pages[0].closing_paisa);
        // The rows of a page add up to its page totals.
        for page in &pages {
            let in_rows: i64 = page.rows.iter().map(|r| rupees(r.in_paisa)).sum();
            let out_rows: i64 = page.rows.iter().map(|r| rupees(r.out_paisa)).sum();
            assert_eq!(
                (in_rows, out_rows),
                (
                    rupees(page.page_totals.in_paisa),
                    rupees(page.page_totals.out_paisa)
                )
            );
        }
    }
    // A book of one page has page totals equal to its totals; an empty range is one page.
    let one = book(&s, &input(100));
    assert_eq!((one.page_number, one.page_count, one.offset), (1, 1, 0));
    assert_eq!(one.page_totals, one.totals);
    let empty = book(
        &s,
        &CashbookInput {
            from: Some("01-01-2027".into()),
            to: Some("31-01-2027".into()),
            ..input(25)
        },
    );
    assert_eq!(
        (empty.rows.len(), empty.total_count, empty.page_count),
        (0, 0, 1)
    );
    assert_eq!((empty.offset, empty.page_number), (0, 1));
    // An offset past the end is an empty page that still says where it is (no panic, no wrong row).
    let past = book(
        &s,
        &CashbookInput {
            offset: 9_999,
            ..input(25)
        },
    );
    assert!(past.rows.is_empty());
    assert_eq!(rupees(past.closing_paisa), 109_084);
}

/// The worked day (PRD 4.4 to 4.8, closing 58,484) and then `extra` shop expenses of 100 on 11-10-2026,
/// saved one after another: the book has 8 + `extra` rows.
fn worked_day_and_expenses(extra: usize) -> (World, mandi_services::core::money::Paisa) {
    let w = full_day();
    set_today(&w.env, 2026, 10, 11);
    let head = masters::expense_heads(&w.env.ctx).unwrap().rows[0].id;
    for _ in 0..extra {
        vouchers::save_shop_expense(
            &w.env.ctx,
            &w.owner,
            &shop_expense(head, "11-10-2026", "100"),
        )
        .unwrap();
    }
    let closing = cashbook::get(&w.env.ctx, &CashbookInput::default())
        .unwrap()
        .closing_paisa;
    (w, closing)
}

#[test]
fn a_book_of_51_rows_has_two_pages_and_page_2_holds_the_one_oldest_row() {
    // 8 rows of the worked day (closing 58,484, E2E-8) and 42 expenses of 100: exactly 50 rows, one
    // page; cash 58,484 - 4,200 = 54,284.
    let (w, closing) = worked_day_and_expenses(42);
    let get = |offset: u32| {
        cashbook::get(
            &w.env.ctx,
            &CashbookInput {
                offset,
                ..CashbookInput::default()
            },
        )
        .unwrap()
    };
    let fifty = get(0);
    assert_eq!(
        (
            fifty.total_count,
            fifty.limit,
            fifty.page_count,
            fifty.rows.len()
        ),
        (50, 50, 1, 50)
    );
    assert_eq!(rupees(closing), 54_284);

    // One more expense: 51 rows, 2 pages.
    let head = masters::expense_heads(&w.env.ctx).unwrap().rows[0].id;
    vouchers::save_shop_expense(
        &w.env.ctx,
        &w.owner,
        &shop_expense(head, "11-10-2026", "100"),
    )
    .unwrap();
    // Default page size 50, no sort: page 1 is the 50 newest rows, page 2 the one oldest.
    let first = get(0);
    let second = get(50);
    for page in [&first, &second] {
        assert_eq!((page.total_count, page.limit, page.page_count), (51, 50, 2));
        // 58,484 - 43 × 100 = 54,184, on every page.
        assert_eq!(rupees(page.closing_paisa), 54_184);
        assert_eq!(page.opening_paisa.rupees(), 0);
        // In: 65,000 + 12,800 + 10,000; out: 15,000 + 5,000 + 4,316 + 3,000 + 2,000 + 4,300.
        assert_eq!(
            page.totals,
            mandi_services::core::cashbook::CashbookTotals {
                in_paisa: mandi_services::core::money::Paisa::try_from_paisa(8_780_000).unwrap(),
                out_paisa: mandi_services::core::money::Paisa::try_from_paisa(3_361_600).unwrap(),
            }
        );
    }
    assert_eq!(
        (first.offset, first.page_number, first.rows.len()),
        (0, 1, 50)
    );
    assert_eq!(
        (second.offset, second.page_number, second.rows.len()),
        (50, 2, 1)
    );
    // Page 1 starts with the newest entry, and its balance after the row is the closing.
    let newest = first.rows.first().unwrap();
    assert_eq!(newest.kind, CashKind::ShopExpense);
    assert_eq!(newest.running_paisa, Some(first.closing_paisa));
    // The last row of page 1 is the second oldest: the old پیشگی of 01-09, with 50,000 after it.
    let last = first.rows.last().unwrap();
    assert_eq!(
        (last.entry_date.as_str(), last.kind),
        ("2026-09-01", CashKind::Advance)
    );
    assert_eq!(last.running_paisa.map(rupees), Some(50_000));
    // Page 2 holds the single oldest row: the opening cash of 31-08, 65,000 after it.
    let only = second.rows.first().unwrap();
    assert_eq!(
        (only.entry_date.as_str(), only.kind),
        ("2026-08-31", CashKind::OpeningCash)
    );
    assert_eq!(rupees(only.in_paisa), 65_000);
    assert_eq!(only.running_paisa.map(rupees), Some(65_000));
    // The pages add up to the totals, and the two pages hold 51 different rows.
    assert_eq!(
        rupees(first.page_totals.in_paisa) + rupees(second.page_totals.in_paisa),
        rupees(first.totals.in_paisa)
    );
    assert_eq!(
        rupees(first.page_totals.out_paisa) + rupees(second.page_totals.out_paisa),
        rupees(first.totals.out_paisa)
    );
    let mut seen = std::collections::BTreeSet::new();
    assert!(
        first
            .rows
            .iter()
            .chain(&second.rows)
            .all(|r| seen.insert(key(r)))
    );
    assert_eq!(seen.len(), 51);
    // The closing is the tile, the journal balance of روکڑ and the closing of R12.
    assert_closing_agrees(&w, 54_184);
}

#[test]
fn the_first_eight_rows_and_the_running_cash_are_the_prd_worked_numbers() {
    // Oldest first needs an explicit sort now; the balance after each row is the PRD worked number.
    let s = story();
    let all = truth(&s);
    let line = |r: &CashbookRow| {
        (
            r.entry_date.clone(),
            r.kind,
            rupees(r.in_paisa) - rupees(r.out_paisa),
            r.running_paisa.map(rupees),
        )
    };
    let rows: Vec<_> = all.rows.iter().map(line).collect();
    let d = |s: &str| s.to_owned();
    let expected = [
        (d("2026-08-31"), CashKind::OpeningCash, 65_000, 65_000),
        (d("2026-09-01"), CashKind::Advance, -15_000, 50_000),
        (d("2026-10-10"), CashKind::BikriSellerCash, -5_000, 45_000),
        (d("2026-10-10"), CashKind::BikriPaid, 12_800, 57_800),
        (d("2026-10-10"), CashKind::Receipt, 10_000, 67_800),
        (d("2026-10-10"), CashKind::Payment, -4_316, 63_484),
        (d("2026-10-10"), CashKind::ShopExpense, -3_000, 60_484),
        (d("2026-10-10"), CashKind::PersonalExpense, -2_000, 58_484),
        (d("2026-10-11"), CashKind::CapitalIn, 50_000, 108_484),
        (d("2026-10-12"), CashKind::CapitalOut, -10_000, 98_484),
        // بکری 3: the lot's پیشگی is its own entry, written first; then the buyers' money, then the
        // seller's نقد.
        (d("2026-11-10"), CashKind::BikriAdvance, -20_000, 78_484),
        (d("2026-11-10"), CashKind::BikriPaid, 47_900, 126_384),
        (d("2026-11-10"), CashKind::BikriSellerCash, -5_000, 121_384),
        // The edited payment shows once, in its latest form.
        (d("2026-11-12"), CashKind::Payment, -3_500, 117_884),
    ];
    let head: Vec<_> = rows
        .iter()
        .take(expected.len())
        .map(|(date, kind, net, run)| (date.clone(), *kind, *net, run.unwrap()))
        .collect();
    assert_eq!(head, expected);
    // Ten expenses, then the trip, the garden, بکری 4 and two expenses.
    let tail: Vec<_> = rows
        .iter()
        .skip(expected.len() + 10)
        .map(|(_, kind, net, run)| (*kind, *net, run.unwrap()))
        .collect();
    assert_eq!(
        tail,
        [
            (CashKind::Purchase, -5_000, 111_884),
            (CashKind::TripCost, -600, 111_284),
            (CashKind::GardenInstallment, -18_000, 93_284),
            (CashKind::GardenInstallment, -6_000, 87_284),
            // بکری 4: the lot's پیشگی, the buyers' money, the seller's نقد.
            (CashKind::BikriAdvance, -10_000, 77_284),
            (CashKind::BikriPaid, 35_000, 112_284),
            (CashKind::BikriSellerCash, -3_000, 109_284),
            (CashKind::ShopExpense, -100, 109_184),
            (CashKind::ShopExpense, -100, 109_084),
        ]
    );
}

#[test]
fn every_cash_of_a_bikri_is_its_own_row_with_its_number_and_shown_once() {
    use mandi_services::core::cashbook::CashGroup;
    let s = story();
    let pages = walk(&s, &input(5));
    // The pages come newest first; the story below is told in day order, so turn the rows round.
    let mut rows: Vec<&CashbookRow> = pages.iter().flat_map(|p| p.rows.iter()).collect();
    rows.reverse();
    let names = |r: &CashbookRow| -> Vec<String> {
        r.refs.parties.iter().map(|p| p.name_en.clone()).collect()
    };
    // For each of the two بکری: the lot's پیشگی, then the buyers' money, then the seller's نقد.
    let expected_money = [
        [(0, 20_000), (47_900, 0), (0, 5_000)],
        [(0, 10_000), (35_000, 0), (0, 3_000)],
    ];
    for (number, money) in s.bikri_numbers.iter().zip(expected_money) {
        let of_bikri: Vec<&&CashbookRow> = rows
            .iter()
            .filter(|r| r.number == Some(*number) && r.kind.group() == CashGroup::Bikri)
            .collect();
        let kinds: Vec<CashKind> = of_bikri.iter().map(|r| r.kind).collect();
        assert_eq!(
            kinds,
            [
                CashKind::BikriAdvance,
                CashKind::BikriPaid,
                CashKind::BikriSellerCash
            ],
            "بکری {number}"
        );
        let got: Vec<(i64, i64)> = of_bikri
            .iter()
            .map(|r| (rupees(r.in_paisa), rupees(r.out_paisa)))
            .collect();
        assert_eq!(got, money, "بکری {number}");
        // Each says whom it is about: the seller, the two buyers, the seller.
        assert_eq!(names(of_bikri[0]), ["Rahim"]);
        assert_eq!(names(of_bikri[1]), ["Akram Toll Tax", "Arshad Multani"]);
        assert_eq!(of_bikri[1].refs.party_count, 2);
        assert_eq!(names(of_bikri[2]), ["Rahim"]);
        // The پیشگی of a lot is read as a lot's پیشگی, never as a voucher's.
        assert_eq!(of_bikri[0].posting_type, "bikri_advance");
    }
    // Every row is in force, and no entry shows twice (the edited payment once).
    assert!(rows.iter().all(|r| r.status == CashRowStatus::Live));
    let mut seen = std::collections::BTreeSet::new();
    assert!(rows.iter().all(|r| seen.insert(key(r))));
    assert_eq!(
        rows.iter().filter(|r| r.kind == CashKind::Payment).count(),
        2,
        "ادائیگی 1 of the worked day and the edited ادائیگی 2, once each"
    );

    // The page the Owner opens (page 1, 25 rows) holds the newest بکری, with its three rows; newest
    // first, the lot's seller نقد (the last thing posted) comes before the buyers' money, and the
    // lot's پیشگی (written first) comes after both.
    let opened = book(&s, &input(25));
    let newest: Vec<CashKind> = opened
        .rows
        .iter()
        .filter(|r| r.number == Some(s.bikri_numbers[1]) && r.kind.group() == CashGroup::Bikri)
        .map(|r| r.kind)
        .collect();
    assert_eq!(
        newest,
        [
            CashKind::BikriSellerCash,
            CashKind::BikriPaid,
            CashKind::BikriAdvance
        ]
    );

    // R12 keeps one row for each journal entry: the بکری's money in and out are one row with the
    // بکری's number, and its lot پیشگی is its own row, named for the بکری.
    let r12 = report(
        &s.w,
        ReportId::R12,
        ReportFilters {
            from: "10-11-2026".into(),
            to: "10-11-2026".into(),
            ..ReportFilters::default()
        },
        0,
        100,
    );
    let r12_rows: Vec<(String, Option<i64>, i64, i64)> = r12
        .rows
        .iter()
        .map(|row| match &row.cells[1] {
            Cell::Doc { type_id, number } => (
                type_id.clone(),
                *number,
                money(&row.cells[4]),
                money(&row.cells[5]),
            ),
            other => panic!("not a doc: {other:?}"),
        })
        .collect();
    assert_eq!(
        r12_rows,
        [
            (
                "report-doc-bikri-advance".to_owned(),
                Some(s.bikri_numbers[0]),
                0,
                20_000
            ),
            (
                "report-doc-bikri-first".to_owned(),
                Some(s.bikri_numbers[0]),
                47_900,
                5_000
            ),
        ]
    );
}

/// One month on one page: the page, its rows on it, goes on before, goes on after, rows in the month.
type MonthPart = (usize, i64, bool, bool, i64);

/// What a page says about its months, checked against the rows of the whole list (the pages in the
/// order they were asked for). A month goes on exactly when it has rows on a neighbouring page.
fn assert_month_pages(pages: &[Cashbook], shown: bool) {
    let mut by_month: BTreeMap<String, Vec<MonthPart>> = BTreeMap::new();
    for (index, page) in pages.iter().enumerate() {
        // The months of the page are the months of its rows, in order, each once.
        let mut from_rows: Vec<(String, i64)> = Vec::new();
        for row in &page.rows {
            match from_rows.last_mut() {
                Some((m, n)) if m == month_of(row) => *n += 1,
                _ => from_rows.push((month_of(row).to_owned(), 1)),
            }
        }
        let said: Vec<(String, i64)> = page
            .month_pages
            .iter()
            .map(|m| (m.month.clone(), m.rows_on_page))
            .collect();
        assert_eq!(said, from_rows, "page {index}");
        // The same months as the month headings, with their whole-month counts (rows in force).
        let headings: Vec<&str> = page.months.iter().map(|m| m.month.as_str()).collect();
        let said_months: Vec<&str> = page.month_pages.iter().map(|m| m.month.as_str()).collect();
        assert_eq!(headings, said_months, "page {index}");
        for (m, heading) in page.month_pages.iter().zip(&page.months) {
            if shown {
                assert!(m.rows_in_month >= heading.count, "page {index}");
            } else {
                assert_eq!(m.rows_in_month, heading.count, "page {index}");
            }
            by_month.entry(m.month.clone()).or_default().push((
                index,
                m.rows_on_page,
                m.continues_before,
                m.continues_after,
                m.rows_in_month,
            ));
        }
    }
    let mut counted = 0;
    for (month, parts) in &by_month {
        let whole = parts[0].4;
        // The pages of a month are next to each other and add up to the month.
        assert!(parts.windows(2).all(|w| w[1].0 == w[0].0 + 1), "{month}");
        assert_eq!(parts.iter().map(|p| p.1).sum::<i64>(), whole, "{month}");
        assert!(parts.iter().all(|p| p.4 == whole), "{month}");
        counted += whole;
        let last = parts.len() - 1;
        for (i, p) in parts.iter().enumerate() {
            assert_eq!(p.2, i != 0, "{month} continues before, part {i}");
            assert_eq!(p.3, i != last, "{month} continues after, part {i}");
        }
    }
    assert_eq!(counted, pages[0].total_count);
}

#[test]
fn a_month_split_over_pages_says_it_goes_on_with_its_own_count() {
    let s = story();
    // Newest first (the default) and oldest first (an explicit sort), every page size, rows in force
    // and with the old postings.
    for limit in [1_u32, 3, 5, 7, 25] {
        for desc in [false, true] {
            for shown in [false, true] {
                let base = CashbookInput {
                    show_reversed: shown,
                    sort: if desc { None } else { oldest_first() },
                    ..input(limit)
                };
                let pages = walk(&s, &base);
                assert_month_pages(&pages, shown);
                // The money of a month heading is the whole month's, the same on every page.
                for page in &pages {
                    for heading in &page.months {
                        let same = pages
                            .iter()
                            .flat_map(|p| p.months.iter())
                            .filter(|m| m.month == heading.month)
                            .all(|m| m == heading);
                        assert!(same, "{}", heading.month);
                    }
                }
            }
        }
    }
    // Newest first, pages of 25: December (9 rows), November (14) and 2 of October's 8 are on page 1;
    // the other 6 of October, September and August are on page 2.
    let pages = walk(&s, &input(25));
    assert_eq!(pages.len(), 2);
    let months = |p: &Cashbook| -> Vec<(String, i64, i64, bool, bool)> {
        p.month_pages
            .iter()
            .map(|m| {
                (
                    m.month.clone(),
                    m.rows_on_page,
                    m.rows_in_month,
                    m.continues_before,
                    m.continues_after,
                )
            })
            .collect()
    };
    let m = |name: &str, on: i64, whole: i64, before: bool, after: bool| {
        (name.to_owned(), on, whole, before, after)
    };
    assert_eq!(
        months(&pages[0]),
        [
            m("2026-12", 9, 9, false, false),
            m("2026-11", 14, 14, false, false),
            m("2026-10", 2, 8, false, true),
        ]
    );
    assert_eq!(
        months(&pages[1]),
        [
            m("2026-10", 6, 8, true, false),
            m("2026-09", 1, 1, false, false),
            m("2026-08", 1, 1, false, false),
        ]
    );
    // The headings come newest month first, and a cut month's heading is the same on both pages and
    // counts the whole month: October has 8 rows, 72,800 in (12,800 + 10,000 + 50,000) and 24,316
    // out (5,000 + 4,316 + 3,000 + 2,000 + 10,000).
    let heads =
        |p: &Cashbook| -> Vec<String> { p.months.iter().map(|h| h.month.clone()).collect() };
    assert_eq!(heads(&pages[0]), ["2026-12", "2026-11", "2026-10"]);
    assert_eq!(heads(&pages[1]), ["2026-10", "2026-09", "2026-08"]);
    for page in &pages {
        let october = page.months.iter().find(|h| h.month == "2026-10").unwrap();
        assert_eq!(october.count, 8);
        let figure = |key: &str| {
            october
                .figures
                .iter()
                .find(|f| f.key == key)
                .map(|f| f.value / 100)
                .unwrap()
        };
        assert_eq!((figure("in_paisa"), figure("out_paisa")), (72_800, 24_316));
    }
    // December is whole on page 1: 9 rows, 35,000 in (بکری 4's buyers) and 42,800 out (5,000 + 600 +
    // 18,000 + 6,000 + 10,000 + 3,000 + 200).
    let december = pages[0]
        .months
        .iter()
        .find(|h| h.month == "2026-12")
        .unwrap();
    assert_eq!(december.count, 9);
    let in_out = |key: &str| {
        december
            .figures
            .iter()
            .find(|f| f.key == key)
            .map(|f| f.value / 100)
            .unwrap()
    };
    assert_eq!((in_out("in_paisa"), in_out("out_paisa")), (35_000, 42_800));

    // Oldest first (explicit sort): the same cut, on the other side. Pages of 25: August, September,
    // October, November (24 rows) and the first row of December on page 1.
    let pages = walk(
        &s,
        &CashbookInput {
            sort: oldest_first(),
            ..input(25)
        },
    );
    assert_eq!(
        months(&pages[0]).last(),
        Some(&m("2026-12", 1, 9, false, true))
    );
    assert_eq!(months(&pages[1]), [m("2026-12", 8, 9, true, false)]);

    // The type filter and a window that cuts a month work the same way. The heading of a month the
    // window cuts counts the days of the window.
    let only = CashbookInput {
        kinds: Some(vec![CashKind::ShopExpense]),
        ..input(5)
    };
    let pages = walk(&s, &only);
    assert_month_pages(&pages, false);
    assert!(
        pages
            .iter()
            .all(|p| p.rows.iter().all(|r| r.running_paisa.is_none()))
    );
    let cut = CashbookInput {
        from: Some("20-11-2026".into()),
        to: Some("03-12-2026".into()),
        ..input(4)
    };
    let pages = walk(&s, &cut);
    assert_month_pages(&pages, false);
    // Page 1 is the newest day of the window: 03-12 (the trip cost), the window's own closing.
    let opened = book(&s, &cut);
    assert_eq!(opened.rows, pages[0].rows);
    assert_eq!(opened.rows[0].entry_date, "2026-12-03");
    // Never a day before the window.
    assert!(
        pages
            .iter()
            .flat_map(|p| &p.rows)
            .all(|r| r.entry_date.as_str() >= "2026-11-20")
    );
}

#[test]
fn a_page_may_end_between_the_two_cash_rows_of_one_bikri_and_every_row_keeps_its_running_cash() {
    let s = story();
    // One big page is the truth (oldest first, an explicit sort); every page size from 1 to 9, both
    // orders (newest first is the default), must give each row the running cash it has there, also when a page starts or ends between the buyers' money and the
    // seller's نقد of one بکری (both are rows of one entry). بکری 3 is in the first half of the list
    // and بکری 4 in the second, so both ways of reading the running cash from the nearer end are met.
    let truth = truth(&s);
    let by_key: BTreeMap<(i64, &'static str), (i64, i64, Option<i64>)> = truth
        .rows
        .iter()
        .map(|r| {
            (
                key(r),
                (
                    rupees(r.in_paisa),
                    rupees(r.out_paisa),
                    r.running_paisa.map(rupees),
                ),
            )
        })
        .collect();
    for desc in [false, true] {
        let mut split_somewhere = 0;
        for limit in 1_u32..=9 {
            let base = CashbookInput {
                sort: if desc { None } else { oldest_first() },
                ..input(limit)
            };
            let pages = walk(&s, &base);
            let mut listed: Vec<(i64, &'static str)> = Vec::new();
            for page in &pages {
                for row in &page.rows {
                    assert_eq!(
                        by_key[&key(row)],
                        (
                            rupees(row.in_paisa),
                            rupees(row.out_paisa),
                            row.running_paisa.map(rupees)
                        ),
                        "desc {desc} limit {limit}"
                    );
                    listed.push(key(row));
                }
            }
            let mut expected: Vec<(i64, &'static str)> = truth.rows.iter().map(key).collect();
            if desc {
                expected.reverse();
            }
            // The order inside one entry follows the order of the list too (the two rows of a
            // بکری swap places when the list is newest first).
            assert_eq!(listed, expected, "desc {desc} limit {limit}");
            // A page boundary between two rows of one entry.
            for pair in pages.windows(2) {
                let (before, after) = (pair[0].rows.last(), pair[1].rows.first());
                if let (Some(a), Some(b)) = (before, after)
                    && a.entry_id == b.entry_id
                {
                    split_somewhere += 1;
                }
            }
        }
        assert!(split_somewhere >= 2, "desc {desc}: {split_somewhere}");
    }
}

#[test]
fn old_and_cancelled_postings_show_only_when_asked_and_change_no_card_or_total() {
    let s = story();
    let plain = book(&s, &input(100));
    let shown = book(
        &s,
        &CashbookInput {
            show_reversed: true,
            ..input(100)
        },
    );
    // The cards and the totals are the same either way.
    assert_eq!(
        (
            plain.opening_paisa,
            plain.closing_paisa,
            plain.totals.clone()
        ),
        (
            shown.opening_paisa,
            shown.closing_paisa,
            shown.totals.clone()
        )
    );
    // The page totals count the rows in force only, so they are the totals of the book either way.
    assert_eq!(plain.page_totals, shown.page_totals);
    assert_eq!(shown.page_totals, shown.totals);
    // 4 more rows: the first ادائیگی 2 and its الٹا اندراج (the edit), and the cancelled وصولی 2 and
    // its الٹا اندراج.
    assert_eq!(shown.total_count, plain.total_count + 4);
    let count = |book: &Cashbook, status: CashRowStatus| {
        book.rows.iter().filter(|r| r.status == status).count()
    };
    assert_eq!(count(&plain, CashRowStatus::Live), plain.rows.len());
    assert_eq!(count(&shown, CashRowStatus::Reversed), 2);
    assert_eq!(count(&shown, CashRowStatus::Reversal), 2);
    // The first row (the newest) still has the closing as its running cash: a reversed pair nets to
    // zero.
    assert_eq!(
        shown.rows.first().and_then(|r| r.running_paisa),
        Some(shown.closing_paisa)
    );
    assert_closing_agrees(&s.w, 109_084);
    // Every reversal is dated on the day of the entry it reverses (the pair is in one range).
    let dates_match: i64 = s
        .w
        .env
        .ctx
        .db()
        .read(|c| {
            c.query_row(
                "SELECT COUNT(*) FROM journal_entries r JOIN journal_entries o ON o.id = r.reverses_entry_id
                 WHERE r.entry_date <> o.entry_date",
                [],
                |row| row.get(0),
            )
        })
        .unwrap();
    assert_eq!(dates_match, 0);
}
