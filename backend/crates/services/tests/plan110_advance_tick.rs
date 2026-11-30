//! Plan 110 v2: a seller's پیشگی has the tick "پچھلے بقایا سے کاٹیں", off by default. Unticked it
//! is an open advance, shown on its own; ticked it comes off what the shop owes him like an
//! ادائیگی. The two tiles show both in full ("show both"). The numbers are the plan's worked
//! example on a seller who is owed 100,000 from an opening credit, with the partners at 40 / 30 /
//! 30.
#![cfg(test)]

mod common;
mod reports_world;
#[allow(dead_code)]
#[path = "bikri_preview/support.rs"]
mod support;

use common::raw;
use mandi_reports::audit::{EditHistoryInput, edit_history};
use mandi_reports::dashboard::{
    self, BackupFacts, DashboardTiles, SellerDuesInput, SellerDuesSide,
};
use mandi_reports::reports::{Cell, PartyFilter, ReportFilters, ReportId};
use mandi_services::core::accounts::{BalanceSide, OpeningLineInput, OpeningsInput};
use mandi_services::core::edit::EditEntity;
use mandi_services::core::error::ErrorCode;
use mandi_services::core::money::Paisa;
use mandi_services::core::vouchers::{
    AdvanceInput, OpenPayablesInput, RemovedPaymentFields, VoucherEditInput, VoucherEntry,
    VoucherPreview, VoucherPreviewInput, VoucherSaved,
};
use mandi_services::{ServiceError, accounts, assist, partners, vouchers};
use support::World;

fn rs(p: Paisa) -> i64 {
    p.as_paisa() / 100
}

/// A پیشگی of `amount` to `account`, with the tick or without it.
fn advance(account: i64, amount: &str, take_off_balance: bool) -> AdvanceInput {
    AdvanceInput {
        date: "10-10-2026".into(),
        seller_account_id: account,
        amount: amount.into(),
        removed: RemovedPaymentFields::default(),
        expected_goods: String::new(),
        narration: String::new(),
        confirm_cash_below_zero: true,
        take_off_balance,
        reason: None,
    }
}

fn pay(w: &World, account: i64, amount: &str) {
    let mut input = reports_world::payment(account, amount);
    input.confirm_cash_below_zero = true;
    vouchers::save_payment(&w.env.ctx, &w.owner, &input).unwrap();
}

fn give(w: &World, amount: &str, tick: bool) -> VoucherSaved {
    vouchers::save_advance(&w.env.ctx, &w.owner, &advance(w.karim, amount, tick)).unwrap()
}

/// Opens the voucher for editing, changes the tick and saves with the reason and the sign.
fn set_tick(w: &World, voucher_id: i64, tick: bool) {
    let row = vouchers::get(&w.env.ctx, voucher_id).unwrap();
    let opened = vouchers::open_for_edit(
        &w.env.ctx,
        &mandi_services::core::vouchers::VoucherGetInput { id: voucher_id },
    )
    .unwrap();
    let VoucherEntry::Advance(mut input) = opened.entry else {
        panic!("a seller's پیشگی opens as a پیشگی");
    };
    assert_eq!(
        input.take_off_balance, !tick,
        "the edit opens with the tick it has"
    );
    input.take_off_balance = tick;
    input.confirm_cash_below_zero = true;
    vouchers::edit(
        &w.env.ctx,
        &w.owner,
        &VoucherEditInput {
            id: voucher_id,
            version: row.version,
            entry: VoucherEntry::Advance(input),
            reason: "ٹک غلط تھا".into(),
            sign: "adnan".into(),
            confirm_cash_below_zero: true,
        },
    )
    .unwrap();
}

/// کریم, owed `owed` rupees from an opening credit.
fn owed_to_karim(owed: &str) -> World {
    let w = support::world();
    accounts::openings_save(
        &w.env.ctx,
        &w.owner,
        &OpeningsInput {
            lines: vec![OpeningLineInput {
                account_id: w.karim,
                version: accounts::get(&w.env.ctx, w.karim).unwrap().version,
                opening_date: "10-10-2026".into(),
                opening_dr: String::new(),
                opening_cr: owed.into(),
                opening_is_advance: false,
            }],
        },
    )
    .unwrap();
    w
}

fn tiles(w: &World) -> DashboardTiles {
    dashboard::get(
        w.env.ctx.db(),
        BackupFacts {
            cloud_on: false,
            cloud_age_hours: None,
        },
    )
    .unwrap()
    .tiles
}

/// The two tiles and the sellers' dues: payable, open advances, owed by sellers. کریم is the only
/// seller with an entry.
fn tile_figures(w: &World) -> [i64; 3] {
    let t = tiles(w);
    [
        rs(t.sellers_payable_paisa),
        rs(t.advances_open_paisa),
        rs(t.sellers_dues_paisa),
    ]
}

/// کریم on the party card, the payments screen, the seller dues page (سب) and R24: payable, open
/// advance, owed beyond advances.
fn karim_everywhere(w: &World, expected: [i64; 3]) {
    let [payable, open_advance, owes] = expected;
    let card = assist::party_card(&w.env.ctx, w.karim).unwrap();
    assert_eq!(
        card.advance_open.map(rs),
        Some(open_advance),
        "card advance"
    );
    assert_eq!(card.net_payable.map(rs), Some(payable), "card payable");
    assert_eq!(card.advance_covered, None);

    let open = vouchers::open_payables(
        &w.env.ctx,
        &OpenPayablesInput {
            seller_id: w.karim,
            include_settled: false,
        },
    )
    .unwrap();
    assert_eq!(
        [
            rs(open.open_paisa),
            rs(open.net_payable_paisa),
            rs(open.advances_open_paisa),
            rs(open.uncovered_advance_paisa),
            rs(open.owes_firm_paisa),
        ],
        [payable, payable, open_advance, open_advance, owes],
        "payments screen"
    );

    let page = dashboard::seller_dues(
        w.env.ctx.db(),
        &SellerDuesInput {
            side: SellerDuesSide::All,
            limit: 100,
            ..SellerDuesInput::default()
        },
    )
    .unwrap();
    let row = page.rows.iter().find(|r| r.party.account_id == w.karim);
    // A seller with a figure is listed, also with a 0 balance; with nothing at all he is not.
    assert_eq!(
        row.is_some(),
        expected != [0, 0, 0],
        "on the seller dues page"
    );
    if let Some(row) = row {
        assert_eq!(
            [
                rs(row.payable_paisa),
                rs(row.advance_open_paisa),
                rs(row.owes_paisa)
            ],
            expected,
            "seller dues page"
        );
    }

    let r24 = reports_world::report(
        w,
        ReportId::R24,
        ReportFilters {
            party: Some(PartyFilter {
                account_id: w.karim,
                person_key: None,
            }),
            ..ReportFilters::default()
        },
        0,
        50,
    );
    let cell = |key: &str| {
        let at = r24.columns.iter().position(|c| c.key == key).unwrap();
        match r24.rows.first().map(|r| &r.cells[at]) {
            Some(Cell::Money { paisa }) => rs(*paisa),
            // R24 leaves a cell of 0 empty.
            Some(Cell::Empty) => 0,
            other => panic!("{key}: {other:?}"),
        }
    };
    assert_eq!(r24.rows.is_empty(), expected == [0, 0, 0], "R24 rows");
    if !r24.rows.is_empty() {
        assert_eq!(
            [cell("payable"), cell("advance_open")],
            [payable, open_advance]
        );
    }
}

fn partner_totals(w: &World) -> Vec<i64> {
    partners::overview(&w.env.ctx)
        .unwrap()
        .iter()
        .map(|p| rs(p.total_paisa))
        .collect()
}

fn minus(a: &[i64], b: &[i64]) -> Vec<i64> {
    a.iter().zip(b).map(|(a, b)| a - b).collect()
}

fn balance(w: &World) -> (i64, BalanceSide) {
    let b = assist::party_card(&w.env.ctx, w.karim).unwrap().balance;
    (rs(b.amount_paisa), b.side)
}

fn preview(w: &World, entry: VoucherEntry, replacing: Option<i64>) -> VoucherPreview {
    vouchers::preview(
        &w.env.ctx,
        &VoucherPreviewInput {
            entry,
            replacing_voucher_id: replacing,
        },
    )
    .unwrap()
}

/// `(payable shown, over the payable)` of a preview.
fn warning(p: &VoucherPreview) -> (Option<i64>, Option<i64>) {
    let over = p
        .warnings
        .iter()
        .find(|w| w.code == ErrorCode::ErrPaymentAbovePayable)
        .map(|w| match w.values.get("over_paisa") {
            Some(mandi_services::core::error::ErrorValue::Number(n)) => n / 100,
            other => panic!("{other:?}"),
        });
    (p.payable_open_paisa.map(rs), over)
}

#[test]
fn the_worked_example_shows_both_until_the_advance_is_ticked() {
    let w = owed_to_karim("100,000");
    karim_everywhere(&w, [100_000, 0, 0]);

    // ادائیگی 50,000: owed 50,000, no advance.
    pay(&w, w.karim, "50,000");
    karim_everywhere(&w, [50_000, 0, 0]);
    assert_eq!(tile_figures(&w), [50_000, 0, 0]);
    let before = partner_totals(&w);
    let worth = tiles(&w).total_worth.net_paisa;

    // پیشگی 50,000, unticked: still owed 50,000, and 50,000 open. His books: 0.
    let saved = give(&w, "50,000", false);
    karim_everywhere(&w, [50_000, 50_000, 0]);
    assert_eq!(tile_figures(&w), [50_000, 50_000, 0]);
    assert_eq!(balance(&w), (0, BalanceSide::Zero));
    assert_eq!(
        minus(&partner_totals(&w), &before),
        [-20_000, -15_000, -15_000],
        "the partners carry the whole open advance (PRD FR-17.13)"
    );
    // Both sides of کل مالیت grow by the same amount, so its net does not move.
    assert_eq!(tiles(&w).total_worth.net_paisa, worth);
    assert_eq!(
        vouchers::get(&w.env.ctx, saved.voucher_id)
            .unwrap()
            .take_off_balance,
        Some(false)
    );

    // Edited and ticked: owed 0, no advance, the same books, and the partners have it back.
    set_tick(&w, saved.voucher_id, true);
    karim_everywhere(&w, [0, 0, 0]);
    assert_eq!(tile_figures(&w), [0, 0, 0]);
    assert_eq!(balance(&w), (0, BalanceSide::Zero));
    assert_eq!(partner_totals(&w), before);
    assert_eq!(tiles(&w).total_worth.net_paisa, worth);
    let row = vouchers::get(&w.env.ctx, saved.voucher_id).unwrap();
    assert_eq!(
        (row.take_off_balance, row.number),
        (Some(true), saved.number)
    );
    let matched: i64 = raw(&w.dir)
        .query_row(
            "SELECT COUNT(*) FROM advance_allocations a
             JOIN journal_lines l ON l.id = a.advance_line_id
             WHERE a.is_active = 1 AND l.account_id = ?1",
            [w.karim],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(matched, 0);
    // The edit history names the tick, old and new.
    let history = edit_history(
        w.env.ctx.db(),
        &EditHistoryInput {
            entity: EditEntity::Voucher,
            id: saved.voucher_id,
        },
    )
    .unwrap();
    let changed = format!("{:?}", history.versions.last().unwrap().changes);
    assert!(changed.contains("take_off_balance"), "{changed}");

    // And back again: the tick off makes it an open advance once more.
    set_tick(&w, saved.voucher_id, false);
    karim_everywhere(&w, [50_000, 50_000, 0]);
    assert_eq!(
        minus(&partner_totals(&w), &before),
        [-20_000, -15_000, -15_000]
    );
}

#[test]
fn a_ticked_advance_above_what_is_owed_leaves_the_seller_owing_the_shop() {
    // Owed 50,000: the ادائیگی clears it; an unticked پیشگی is open and nothing is "owed by him".
    let w = owed_to_karim("50,000");
    pay(&w, w.karim, "50,000");
    let saved = give(&w, "50,000", false);
    karim_everywhere(&w, [0, 50_000, 0]);
    assert_eq!(balance(&w), (50_000, BalanceSide::Dr));
    assert_eq!(tile_figures(&w), [0, 50_000, 0]);
    // Ticked: the same books, now what he owes the shop (بیوپاری کے ذمے), like an ادائیگی.
    set_tick(&w, saved.voucher_id, true);
    karim_everywhere(&w, [0, 0, 50_000]);
    assert_eq!(balance(&w), (50_000, BalanceSide::Dr));
    assert_eq!(tile_figures(&w), [0, 0, 50_000]);
}

#[test]
fn a_ticked_advance_warns_above_the_payable_like_a_payment() {
    let w = owed_to_karim("50,000");
    let typed = |amount: &str, tick| VoucherEntry::Advance(advance(w.karim, amount, tick));
    assert_eq!(
        warning(&preview(&w, typed("60,000", true), None)),
        (Some(50_000), Some(10_000))
    );
    // Unticked: no payable figure and no warning.
    assert_eq!(
        warning(&preview(&w, typed("60,000", false), None)),
        (None, None)
    );
    // An edit is judged as if the old voucher were not there.
    let saved = give(&w, "50,000", true);
    assert_eq!(
        warning(&preview(&w, typed("60,000", true), Some(saved.voucher_id))),
        (Some(50_000), Some(10_000))
    );
}

#[test]
fn the_warning_of_an_edit_leaves_out_an_old_advance_that_a_sale_adjusted() {
    // کریم takes 10,000 unticked, then his بکری of Event 2 (credit 10,160) adjusts it: 160 is
    // payable. Ticking the advance in an edit is judged on the books without it: 10,160.
    let w = support::world();
    let saved = give(&w, "10,000", false);
    reports_world::save(&w, &reports_world::event2(&w));
    karim_everywhere(&w, [160, 0, 0]);
    let entry = VoucherEntry::Advance(advance(w.karim, "10,000", true));
    assert_eq!(
        warning(&preview(&w, entry, Some(saved.voucher_id))),
        (Some(10_160), None)
    );
    set_tick(&w, saved.voucher_id, true);
    karim_everywhere(&w, [160, 0, 0]);
}

#[test]
fn the_tick_is_for_sellers_only() {
    let w = support::world();
    let ticked = advance(w.akram, "3,000", true);
    let error = vouchers::save_advance(&w.env.ctx, &w.owner, &ticked).unwrap_err();
    let ServiceError::Rejected(items) = error else {
        panic!("not a refusal");
    };
    assert_eq!(
        items
            .iter()
            .map(|r| (r.code, r.field.clone()))
            .collect::<Vec<_>>(),
        [(
            ErrorCode::ErrFormatInvalid,
            Some("take_off_balance".to_owned())
        )]
    );
    let shown = preview(&w, VoucherEntry::Advance(ticked), None);
    assert!(
        shown
            .errors
            .iter()
            .any(|e| e.code == ErrorCode::ErrFormatInvalid && e.field == "take_off_balance"),
        "{:?}",
        shown.errors
    );
    // Without the tick the buyer's پیشگی saves as before, as a payment to him with no tick.
    let saved =
        vouchers::save_advance(&w.env.ctx, &w.owner, &advance(w.akram, "3,000", false)).unwrap();
    assert_eq!(
        vouchers::get(&w.env.ctx, saved.voucher_id)
            .unwrap()
            .take_off_balance,
        None
    );
}
