//! Plan 101 (PRD v1.62, Umar 29-11-2026): the payable khatas paid from the خرچہ screen as an
//! ادائیگی (FR-16.15, FR-14.2), and the ادھاری تفصیل as one list (R5). Every expected number is the
//! plan's worked numbers, the PRD's worked day or worked out in the comments.
#![cfg(test)]

mod common;
mod reports_world;
#[allow(dead_code)]
#[path = "bikri_preview/support.rs"]
mod support;

use mandi_reports::analytics::{AnalyticsFilters, AnalyticsRunInput, AnalyticsView};
use mandi_reports::dashboard::{self, BackupFacts};
use mandi_reports::reports::{
    AdhariSheet, AdhariSheetInput, AdhariSheetPrintInput, Cell, ReportFilters, ReportId,
    adhari_sheet, adhari_sheet_print_data,
};
use mandi_services::core::accounts::BalanceSide;
use mandi_services::core::auth::Language;
use mandi_services::core::cancel::VoucherCancelRequest;
use mandi_services::core::error::{ErrorCode, ErrorValue, FieldError};
use mandi_services::core::expenses::ShopExpenseInput;
use mandi_services::core::money::Paisa;
use mandi_services::core::partner_code::PartnerCodeSetInput;
use mandi_services::core::vouchers::{
    PayableKhatasInput, VoucherEditInput, VoucherEntry, VoucherPreview, VoucherPreviewInput,
    VoucherSaved, VoucherType, VouchersList, VouchersListInput,
};
use mandi_services::{ServiceError, cancel_guard, partner_code, partners, vouchers};
use reports_world::*;
use serde::de::DeserializeOwned;
use serde_json::json;

use common::{OWNER_PASSWORD, set_today};

const LABOUR: &str = "02010001";
const FREIGHT: &str = "02010002";
const STORE: &str = "02010003";
const MUNSHIANA: &str = "02010004";
const CODE: &str = "4826";

fn typed<T: DeserializeOwned>(value: serde_json::Value) -> T {
    serde_json::from_value(value).unwrap()
}

fn scalar(w: &support::World, sql: &str) -> i64 {
    common::raw(&w.dir)
        .query_row(sql, [], |r| r.get(0))
        .unwrap()
}

fn cash(w: &support::World) -> i64 {
    scalar(
        w,
        "SELECT COALESCE(SUM(l.dr_paisa - l.cr_paisa), 0) / 100
         FROM journal_lines l
         JOIN journal_entries e ON e.id = l.entry_id AND e.status = 'posted'
         JOIN accounts a ON a.id = l.account_id
         WHERE a.code = '01010001'",
    )
}

fn id_of(w: &support::World, code: &str) -> i64 {
    support::id_of(&w.env, code)
}

fn khatas(w: &support::World, text: &str) -> Vec<(String, BalanceSide, i64)> {
    vouchers::payable_khatas(&w.env.ctx, &PayableKhatasInput { text: text.into() })
        .unwrap()
        .rows
        .into_iter()
        .map(|k| (k.code, k.owes.side, k.owes.amount_paisa.rupees()))
        .collect()
}

/// What one khata owes, from the picker read.
fn owes(w: &support::World, code: &str) -> (BalanceSide, i64) {
    khatas(w, "")
        .into_iter()
        .find(|(c, _, _)| c == code)
        .map(|(_, side, amount)| (side, amount))
        .unwrap()
}

fn rupee_values(items: &[FieldError], code: ErrorCode) -> Option<(i64, i64)> {
    let item = items.iter().find(|i| i.code == code)?;
    let number = |key: &str| match item.values.get(key) {
        Some(ErrorValue::Number(v)) => *v / 100,
        other => panic!("{key}: {other:?}"),
    };
    Some((number("payable_paisa"), number("over_paisa")))
}

fn preview_payment(
    w: &support::World,
    account: i64,
    amount: &str,
    replacing: Option<i64>,
) -> VoucherPreview {
    vouchers::preview(
        &w.env.ctx,
        &VoucherPreviewInput {
            entry: VoucherEntry::Payment(payment(account, amount)),
            replacing_voucher_id: replacing,
        },
    )
    .unwrap()
}

fn pay(w: &support::World, account: i64, amount: &str) -> VoucherSaved {
    vouchers::save_payment(&w.env.ctx, &w.owner, &payment(account, amount)).unwrap()
}

/// The id of the دکان خرچہ head بجلی that the worked day made (`event5`).
fn head(w: &support::World) -> i64 {
    scalar(w, "SELECT MIN(id) FROM expense_heads")
}

fn shop_expense_input(w: &support::World, amount: &str) -> ShopExpenseInput {
    typed(json!({
        "date": "10-10-2026", "expense_head_id": head(w), "amount": amount,
        "paid_to": null, "narration": null, "confirm_cash_below_zero": false
    }))
}

fn rejections(error: &ServiceError) -> Vec<(ErrorCode, Option<String>)> {
    match error {
        ServiceError::Rejected(items) => items.iter().map(|r| (r.code, r.field.clone())).collect(),
        other => panic!("not a rejection: {other:?}"),
    }
}

fn edit_input(w: &support::World, voucher_id: i64, entry: VoucherEntry) -> VoucherEditInput {
    VoucherEditInput {
        id: voucher_id,
        version: vouchers::get(&w.env.ctx, voucher_id).unwrap().version,
        entry,
        reason: "غلط رقم".into(),
        sign: "adnan".into(),
        confirm_cash_below_zero: false,
    }
}

/// کرایہ کھاتہ owes 31,000 as in Umar's data: the worked day's freight of 4,000 and 27,000 more,
/// put in by a جنرل (روکڑ بنام, the khata جمع).
fn freight_owes_31_000() -> support::World {
    let w = full_day();
    let general = typed(json!({
        "date": "10-10-2026", "narration": null,
        "lines": [
            { "account_id": id_of(&w, "01010001"), "dr": "27,000", "cr": "", "narration": null },
            { "account_id": id_of(&w, FREIGHT), "dr": "", "cr": "27,000", "narration": null }
        ],
        "confirm_cash_below_zero": false
    }));
    vouchers::general_save(&w.env.ctx, &w.owner, &general).unwrap();
    assert_eq!(owes(&w, FREIGHT), (BalanceSide::Cr, 31_000));
    w
}

/// Every figure a khata payment must not move: the shop expense tile and reports, the partners'
/// totals and the partner share rows.
fn untouched(w: &support::World) -> (i64, String, String, Vec<i64>, i64) {
    let db = w.env.ctx.db();
    let tiles = dashboard::get(
        db,
        BackupFacts {
            cloud_on: false,
            cloud_age_hours: None,
        },
    )
    .unwrap()
    .tiles;
    let day = ReportFilters {
        from: "10-10-2026".into(),
        to: "10-10-2026".into(),
        ..ReportFilters::default()
    };
    let r29 = report(w, ReportId::R29, day, 0, 0);
    let view_m = mandi_reports::analytics::run(
        db,
        &AnalyticsRunInput {
            view: AnalyticsView::M,
            filters: AnalyticsFilters {
                from: "10-10-2026".into(),
                to: "10-10-2026".into(),
                ..AnalyticsFilters::default()
            },
            offset: 0,
            limit: 0,
            sort: None,
        },
    )
    .unwrap();
    let partner_totals = partners::overview(&w.env.ctx)
        .unwrap()
        .iter()
        .map(|p| p.total_paisa.rupees())
        .collect();
    (
        tiles.expenses_today_paisa.rupees(),
        format!("{:?} {:?}", r29.rows, r29.summary),
        format!("{:?} {:?}", view_m.rows, view_m.totals),
        partner_totals,
        scalar(w, "SELECT COUNT(*) FROM partner_share_rows"),
    )
}

fn total_worth_of(w: &support::World) -> (i64, i64, i64) {
    let tile = dashboard::get(
        w.env.ctx.db(),
        BackupFacts {
            cloud_on: false,
            cloud_age_hours: None,
        },
    )
    .unwrap()
    .tiles
    .total_worth;
    (
        tile.have_paisa.rupees(),
        tile.give_paisa.rupees(),
        tile.net_paisa.rupees(),
    )
}

/// The payments and the expenses lines of the day summary R34 for 10-10-26.
fn r34_lines(w: &support::World) -> (i64, i64) {
    let page = report(
        w,
        ReportId::R34,
        ReportFilters {
            from: "10-10-2026".into(),
            to: "10-10-2026".into(),
            ..ReportFilters::default()
        },
        0,
        0,
    );
    // Each line is a row: day, label, count, amount.
    let line = |wanted: &str| {
        page.rows
            .iter()
            .find(|r| matches!(&r.cells[1], Cell::Label { id } if id == wanted))
            .map(|r| money(&r.cells[3]))
            .unwrap_or_else(|| panic!("no row {wanted}"))
    };
    (line("report-r34-payments"), line("report-r34-expenses"))
}

/// The bell's line of one khata (PRD FR-7.44).
fn bell_owes(w: &support::World, account: i64) -> Option<i64> {
    dashboard::attention_panel(
        w.env.ctx.db(),
        BackupFacts {
            cloud_on: false,
            cloud_age_hours: None,
        },
        &[],
    )
    .unwrap()
    .payables
    .iter()
    .find(|r| r.account_id == account)
    .map(|r| r.amount_paisa.rupees())
}

#[test]
fn two_payments_of_10_000_take_the_freight_khata_to_11_000_and_touch_no_partner() {
    // Plan 101 Section 4: 31,000 → 21,000 → 11,000; روکڑ −20,000; the bell 11,000; کل مالیت give
    // −20,000 and have −20,000, the net unchanged; no partner کل رقم or profit change.
    let w = freight_owes_31_000();
    let freight = id_of(&w, FREIGHT);
    let cash_before = cash(&w);
    let (have, give, net) = total_worth_of(&w);
    let others = untouched(&w);
    let (payments_before, expenses_before) = r34_lines(&w);
    assert_eq!(bell_owes(&w, freight), Some(31_000));

    let preview = preview_payment(&w, freight, "10,000", None);
    assert_eq!(preview.errors, vec![]);
    assert_eq!(preview.warnings, vec![]);
    assert_eq!(
        preview.payable_open_paisa,
        Some(Paisa::from_rupees(31_000).unwrap())
    );
    assert!(!preview.payable_is_zero_for_seller);
    assert!(preview.linked_parts.is_empty());
    assert_eq!(preview.current_balance.side, BalanceSide::Cr);
    assert_eq!(preview.current_balance.amount_paisa.rupees(), 31_000);
    assert_eq!(preview.new_balance.amount_paisa.rupees(), 21_000);
    assert!(preview.cash.lowers_cash);

    let first = pay(&w, freight, "10,000");
    assert_eq!(first.voucher_type, VoucherType::Payment);
    // رحیم's 4,316 of the worked day was ادائیگی 1: the khata payment takes the next number.
    assert_eq!(first.number, 2);
    assert_eq!(first.new_balance.amount_paisa.rupees(), 21_000);
    assert_eq!(owes(&w, FREIGHT), (BalanceSide::Cr, 21_000));
    let second = pay(&w, freight, "10,000");
    assert_eq!(second.number, 3);
    assert_eq!(owes(&w, FREIGHT), (BalanceSide::Cr, 11_000));

    assert_eq!(cash(&w), cash_before - 20_000);
    assert_eq!(bell_owes(&w, freight), Some(11_000));
    assert_eq!(total_worth_of(&w), (have - 20_000, give - 20_000, net));
    assert_eq!(untouched(&w), others);
    // The day summary (R34) counts them among the payments, never among the expenses.
    assert_eq!(r34_lines(&w), (payments_before + 20_000, expenses_before));
}

#[test]
fn paying_a_khata_takes_cash_below_zero_only_with_the_confirm() {
    // PRD FR-6.7, as every payment.
    let w = freight_owes_31_000();
    let more = cash(&w) + 1_000;
    let input = payment(id_of(&w, FREIGHT), &more.to_string());
    let error = vouchers::save_payment(&w.env.ctx, &w.owner, &input).unwrap_err();
    assert_eq!(
        rejections(&error)[0].0,
        ErrorCode::ErrCashBelowZeroNotConfirmed
    );
    let mut confirmed = input;
    confirmed.confirm_cash_below_zero = true;
    vouchers::save_payment(&w.env.ctx, &w.owner, &confirmed).unwrap();
    assert_eq!(cash(&w), -1_000);
}

#[test]
fn more_than_the_khata_owes_warns_and_saves_and_an_edit_takes_the_old_payment_back_first() {
    // The worked day's freight is 4,000. Paying 6,000 warns 2,000 over, and saves.
    let w = full_day();
    let freight = id_of(&w, FREIGHT);
    let over = preview_payment(&w, freight, "6,000", None);
    assert_eq!(over.errors, vec![]);
    assert_eq!(
        rupee_values(&over.warnings, ErrorCode::ErrPaymentAbovePayable),
        Some((4_000, 2_000))
    );
    let saved = pay(&w, freight, "6,000");
    assert_eq!(owes(&w, FREIGHT), (BalanceSide::Dr, 2_000));

    // An overpaid khata owes nothing: a new payment warns the whole amount, with no پیشگی note.
    let next = preview_payment(&w, freight, "100", None);
    assert_eq!(next.payable_open_paisa, Some(Paisa::ZERO));
    assert_eq!(
        rupee_values(&next.warnings, ErrorCode::ErrPaymentAbovePayable),
        Some((0, 100))
    );
    assert!(!next.payable_is_zero_for_seller);

    // The edit takes the 6,000 back first, then floors at 0: it owed 4,000. Flooring first would
    // give 6,000 and no warning.
    let edit = preview_payment(&w, freight, "6,000", Some(saved.voucher_id));
    assert_eq!(
        edit.payable_open_paisa,
        Some(Paisa::from_rupees(4_000).unwrap())
    );
    assert_eq!(
        rupee_values(&edit.warnings, ErrorCode::ErrPaymentAbovePayable),
        Some((4_000, 2_000))
    );

    // Edit to 3,000: no warning, and the khata owes 1,000 (PRD FR-15.3: reason and sign).
    let down = preview_payment(&w, freight, "3,000", Some(saved.voucher_id));
    assert_eq!(down.warnings, vec![]);
    vouchers::edit(
        &w.env.ctx,
        &w.owner,
        &edit_input(
            &w,
            saved.voucher_id,
            VoucherEntry::Payment(payment(freight, "3,000")),
        ),
    )
    .unwrap();
    assert_eq!(owes(&w, FREIGHT), (BalanceSide::Cr, 1_000));

    // Cancel as an ادائیگی, with the code and the sign (PRD FR-7.93): 4,000 again.
    partner_code::set(
        &w.env.ctx,
        &w.owner,
        &PartnerCodeSetInput {
            password: OWNER_PASSWORD.into(),
            code: CODE.into(),
            code_again: CODE.into(),
        },
    )
    .unwrap();
    let version = vouchers::get(&w.env.ctx, saved.voucher_id).unwrap().version;
    let request: VoucherCancelRequest = typed(json!({
        "id": saved.voucher_id, "version": version, "reason": "غلط",
        "partner_code": CODE, "sign": "adnan"
    }));
    cancel_guard::cancel_voucher(&w.env.ctx, &w.owner, &request).unwrap();
    assert_eq!(owes(&w, FREIGHT), (BalanceSide::Cr, 4_000));
}

#[test]
fn a_khata_payment_never_becomes_a_shop_expense_nor_the_other_way() {
    // A voucher keeps its type (the two are separate number series and only one has partner rows).
    let w = full_day();
    let freight = id_of(&w, FREIGHT);
    let paid = pay(&w, freight, "1,000");
    let expense =
        vouchers::save_shop_expense(&w.env.ctx, &w.owner, &shop_expense_input(&w, "500")).unwrap();
    let to_expense = edit_input(
        &w,
        paid.voucher_id,
        VoucherEntry::ShopExpense(shop_expense_input(&w, "1,000")),
    );
    let error = vouchers::edit(&w.env.ctx, &w.owner, &to_expense).unwrap_err();
    assert_eq!(
        rejections(&error),
        vec![(ErrorCode::ErrFormatInvalid, Some("entry.type".into()))]
    );
    let to_payment = edit_input(
        &w,
        expense.voucher_id,
        VoucherEntry::Payment(payment(freight, "500")),
    );
    let error = vouchers::edit(&w.env.ctx, &w.owner, &to_payment).unwrap_err();
    assert_eq!(
        rejections(&error),
        vec![(ErrorCode::ErrFormatInvalid, Some("entry.type".into()))]
    );
}

fn list(w: &support::World, value: serde_json::Value) -> VouchersList {
    let input: VouchersListInput = typed(value);
    vouchers::list(&w.env.ctx, &input).unwrap()
}

fn rows_of(list: &VouchersList) -> Vec<(VoucherType, i64, i64)> {
    list.rows
        .iter()
        .map(|r| (r.voucher_type, r.number, r.amount_paisa.rupees()))
        .collect()
}

#[test]
fn the_dakan_kharcha_list_shows_khata_payments_with_their_own_total() {
    // رحیم's ادائیگی 1 of the worked day is not a khata and is not listed.
    let w = full_day();
    let freight = id_of(&w, FREIGHT);
    vouchers::save_shop_expense(&w.env.ctx, &w.owner, &shop_expense_input(&w, "500")).unwrap();
    pay(&w, freight, "10,000");
    pay(&w, id_of(&w, LABOUR), "100");

    let both = list(
        &w,
        json!({ "voucher_type": "shop_expense", "from": "", "to": "", "group_by_month": true,
                "khata_payments": true }),
    );
    assert_eq!(
        rows_of(&both),
        vec![
            (VoucherType::ShopExpense, 1, 500),
            (VoucherType::Payment, 2, 10_000),
            (VoucherType::Payment, 3, 100),
        ]
    );
    assert_eq!(both.total_count, 3);
    assert_eq!(both.totals.total_paisa.map(Paisa::rupees), Some(500));
    assert_eq!(
        both.totals.khata_payments_paisa.map(Paisa::rupees),
        Some(10_100)
    );
    let month_total: Vec<i64> = both
        .months
        .iter()
        .flat_map(|m| m.figures.iter())
        .filter(|f| f.key == "total_paisa")
        .map(|f| f.value / 100)
        .collect();
    assert_eq!(month_total, vec![500]);

    let shop_only = list(
        &w,
        json!({ "voucher_type": "shop_expense", "from": "", "to": "" }),
    );
    assert_eq!(
        rows_of(&shop_only),
        vec![(VoucherType::ShopExpense, 1, 500)]
    );
    assert_eq!(shop_only.totals.total_paisa.map(Paisa::rupees), Some(500));
    assert_eq!(shop_only.totals.khata_payments_paisa, None);

    // Ignored for any other type: the payments list is as before.
    let payments = list(
        &w,
        json!({ "voucher_type": "payment", "from": "", "to": "", "khata_payments": true }),
    );
    assert_eq!(payments.total_count, 3);
    assert_eq!(payments.totals.khata_payments_paisa, None);

    // One khata only.
    let of_freight = list(
        &w,
        json!({ "voucher_type": "shop_expense", "from": "", "to": "", "account_id": freight,
                "khata_payments": true }),
    );
    assert_eq!(
        rows_of(&of_freight),
        vec![(VoucherType::Payment, 2, 10_000)]
    );
    assert_eq!(of_freight.totals.total_paisa.map(Paisa::rupees), Some(0));
    assert_eq!(
        of_freight.totals.khata_payments_paisa.map(Paisa::rupees),
        Some(10_000)
    );
}

#[test]
fn the_khata_picker_gives_the_four_payables_and_matches_like_a_master_search() {
    // The payables of the worked day (E2E-10): مزدوری 300, کرایہ 4,000, منشیانہ 100.
    let w = full_day();
    assert_eq!(
        khatas(&w, ""),
        vec![
            (LABOUR.to_owned(), BalanceSide::Cr, 300),
            (FREIGHT.to_owned(), BalanceSide::Cr, 4_000),
            (STORE.to_owned(), BalanceSide::Zero, 0),
            (MUNSHIANA.to_owned(), BalanceSide::Cr, 100),
        ]
    );
    let codes =
        |text: &str| -> Vec<String> { khatas(&w, text).into_iter().map(|(c, _, _)| c).collect() };
    assert_eq!(codes("freight"), [FREIGHT]);
    assert_eq!(codes("کرایہ"), [FREIGHT, STORE]);
    assert_eq!(codes("0201"), [LABOUR, FREIGHT, STORE, MUNSHIANA]);
    assert!(codes("xyzq").is_empty());
    let error = vouchers::payable_khatas(
        &w.env.ctx,
        &PayableKhatasInput {
            text: "a".repeat(201),
        },
    )
    .unwrap_err();
    assert_eq!(rejections(&error)[0].0, ErrorCode::ErrTextTooLong);
}

// ---- R5: the ادھاری تفصیل as one list -------------------------------------------------------------

fn adhari(w: &support::World, date: &str, offset: u32, limit: u32) -> AdhariSheet {
    adhari_sheet(
        w.env.ctx.db(),
        &AdhariSheetInput {
            date: date.into(),
            offset,
            limit,
        },
    )
    .unwrap()
}

/// On 11-10-26 اکرم buys 10 کیلا at 100 and pays it all on the spot: value 1,000 + 6% 60 + لاگا 80
/// = 1,140. ارشد, who sorts first by name, buys nothing and still owes 18,684.
fn next_day_akram_buys() -> support::World {
    let w = full_day();
    set_today(&w.env, 2026, 10, 11);
    let lot = support::bare_lot(&w, "lot-1", w.rahim, w.banana, "10");
    let mut line = support::sale("line-1", w.akram, "10", "100");
    line.paid = Some("1,140".into());
    let mut draft = support::draft(vec![support::with_sales(lot, vec![line])]);
    draft.header.entry_date = "11-10-2026".into();
    save(&w, &draft);
    w
}

fn one_row(
    r: &mandi_reports::reports::AdhariSheetRow,
) -> (String, bool, Option<i64>, Option<i64>, i64, i64) {
    (
        r.party.name_en.clone(),
        r.bought_today,
        r.bill_paisa.map(Paisa::rupees),
        r.today_credit_paisa.map(Paisa::rupees),
        r.previous_due.amount_paisa.rupees(),
        r.total_due.amount_paisa.rupees(),
    )
}

#[test]
fn the_adhari_sheet_is_one_list_todays_buyers_first_across_the_pages() {
    let w = next_day_akram_buys();
    let sheet = adhari(&w, "11-10-2026", 0, 0);
    // A buyer who paid in full today bought today: 0, not "-".
    assert_eq!(
        sheet.rows.iter().map(one_row).collect::<Vec<_>>(),
        vec![
            (
                "Akram Toll Tax".to_owned(),
                true,
                Some(1_140),
                Some(0),
                2_880,
                2_880
            ),
            (
                "Arshad Multani".to_owned(),
                false,
                None,
                None,
                18_684,
                18_684
            ),
        ]
    );
    assert_eq!(sheet.total_count, 2);
    let totals = &sheet.all_totals;
    assert_eq!(
        [
            totals.bill_paisa.rupees(),
            totals.today_credit_paisa.rupees(),
            totals.previous_due.amount_paisa.rupees(),
            totals.total_due.amount_paisa.rupees()
        ],
        [1_140, 0, 21_564, 21_564]
    );
    assert!(sheet.dead_totals.is_none() && sheet.credit_totals.is_none());
    // Page by page: the same order and the same totals over the whole list.
    for (offset, name) in [(0, "Akram Toll Tax"), (1, "Arshad Multani")] {
        let page = adhari(&w, "11-10-2026", offset, 1);
        assert_eq!(page.rows.len(), 1);
        assert_eq!(page.rows[0].party.name_en, name);
        assert_eq!(page.total_count, 2);
        assert_eq!(page.all_totals, sheet.all_totals);
    }
}

#[test]
fn the_adhari_print_is_one_list_with_dashes_and_one_total_row() {
    let w = next_day_akram_buys();
    for language in [Language::Ur, Language::En] {
        let print = adhari_sheet_print_data(
            w.env.ctx.db(),
            &AdhariSheetPrintInput {
                date: "11-10-2026".into(),
                language,
                paper: None,
            },
        )
        .unwrap();
        // Two rows and no heading or subtotal row; the one totals row is کل ادھار، سب گاہک.
        assert_eq!(print.rows.len(), 2);
        assert!(
            print
                .rows
                .iter()
                .all(|r| r.kind == mandi_reports::reports::RowKind::Normal)
        );
        assert_eq!(print.row_count, "2");
        assert_eq!(print.totals_label_id, "print-adhari-sheet-all");
        assert!(print.extra_totals.is_empty());
        let cell = |row: usize, column: usize| format!("{:?}", print.rows[row].cells[column]);
        for column in 1..=3 {
            assert!(cell(1, column).contains("\"-\""), "{}", cell(1, column));
            assert!(!cell(0, column).contains("\"-\""), "{}", cell(0, column));
        }
        assert!(cell(0, 3).contains('0'), "{}", cell(0, 3));
        let totals: String = print
            .totals
            .iter()
            .map(|c| format!("{c:?}"))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            totals.contains("21,564") && totals.contains("1,140"),
            "{totals}"
        );
    }
}
