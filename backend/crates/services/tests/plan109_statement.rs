//! Plan 109: the party statement shows each sale's goods as "qty . rate" with the goods value,
//! commission and لاگا (a seller: خام بکری, commission and the other deductions), so each total is
//! justified. The buyer's numbers are the plan's worked example (مانی), the seller's are the PRD's
//! worked day (4.4, رحیم).
#![cfg(test)]

mod common;
mod reports_world;
#[allow(dead_code)]
#[path = "bikri_preview/support.rs"]
mod support;

use mandi_reports::reports::{
    StatementRows, StatementRowsInput, StatementRowsPrintInput, StatementRowsRow, statement_rows,
    statement_rows_by_whole, statement_rows_print_data,
};
use mandi_services::core::accounts::{BalanceSide, OpeningLineInput, OpeningsInput};
use mandi_services::core::auth::Language;
use mandi_services::core::money::Paisa;
use mandi_services::{accounts, vouchers};

fn rs(p: Paisa) -> i64 {
    p.as_paisa() / 100
}

fn rows_of(w: &support::World, account: i64, include_history: bool) -> StatementRows {
    let input = StatementRowsInput {
        account_id: account,
        from: None,
        to: None,
        include_history,
        newest_first: false,
        offset: 0,
        limit: 0,
    };
    let page = statement_rows(w.env.ctx.db(), &input).unwrap();
    // The page read and the whole read are one statement.
    assert_eq!(
        page,
        statement_rows_by_whole(w.env.ctx.db(), &input).unwrap()
    );
    page
}

/// goods, commission, لاگا, other deductions, debit, credit.
fn money(row: &StatementRowsRow) -> [i64; 6] {
    [
        rs(row.goods_paisa),
        rs(row.commission_paisa),
        rs(row.laga_paisa),
        rs(row.other_deductions_paisa),
        rs(row.dr_paisa),
        rs(row.cr_paisa),
    ]
}

fn totals(s: &StatementRows) -> [i64; 6] {
    [
        rs(s.goods_total_paisa),
        rs(s.commission_total_paisa),
        rs(s.laga_total_paisa),
        rs(s.other_deductions_total_paisa),
        rs(s.dr_total_paisa),
        rs(s.cr_total_paisa),
    ]
}

/// Each goods line as (item, qty, rate).
fn lines(row: &StatementRowsRow) -> Vec<(String, i64, i64)> {
    row.goods
        .iter()
        .map(|g| (g.item.en.clone(), g.qty, rs(g.rate_paisa)))
        .collect()
}

/// The print as JSON: its column keys, its rows and its totals.
fn print(w: &support::World, account: i64) -> serde_json::Value {
    let data = statement_rows_print_data(
        w.env.ctx.db(),
        &StatementRowsPrintInput {
            account_id: account,
            from: None,
            to: None,
            items: false,
            include_history: false,
            language: Language::En,
            paper: None,
        },
    )
    .unwrap();
    serde_json::to_value(data).unwrap()
}

fn column_keys(print: &serde_json::Value) -> Vec<String> {
    print["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["key"].as_str().unwrap().to_owned())
        .collect()
}

/// The text of each cell of a printed row ("" for an empty one).
fn texts(cells: &serde_json::Value) -> Vec<String> {
    cells
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["text"].as_str().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn a_buyers_statement_justifies_each_bill_with_goods_commission_and_laga() {
    // بکری 1 is مانی's 20 آم at 1,000 of E2E-64, paid on the spot in full.
    let (w, _) = reports_world::d8_paid_world();
    let id = |name: &str| -> i64 {
        mandi_services::db::rusqlite::Connection::open(w.dir.path().join("data").join("mandi.db"))
            .unwrap()
            .query_row("SELECT id FROM accounts WHERE name_en = ?1", [name], |r| {
                r.get(0)
            })
            .unwrap()
    };
    let (mani, ehsan) = (id("Mani"), id("Ehsan"));
    accounts::openings_save(
        &w.env.ctx,
        &w.owner,
        &OpeningsInput {
            lines: vec![OpeningLineInput {
                account_id: mani,
                version: accounts::get(&w.env.ctx, mani).unwrap().version,
                opening_date: "10-10-2026".into(),
                opening_dr: "30,000".into(),
                opening_cr: String::new(),
                opening_is_advance: false,
            }],
        },
    )
    .unwrap();
    let orange = support::add_item(&w.env, &w.owner, "مالٹا", "Orange", "fruit", "unit");
    let mango = support::add_item(&w.env, &w.owner, "آم دوم", "Mango B", "fruit", "unit");
    let mut last = None;
    for (item, qty, rate) in [
        (w.banana, "40", "400"),
        (orange, "30", "2000"),
        (mango, "10", "3000"),
    ] {
        let lot = support::with_sales(
            support::bare_lot(&w, "lot", ehsan, item, qty),
            vec![support::sale("line", mani, qty, rate)],
        );
        last = Some(reports_world::save(&w, &support::draft(vec![lot])));
    }
    let mut lent = reports_world::payment(mani, "50,000");
    lent.reason = "نقد ادھار".into();
    lent.confirm_cash_below_zero = true;
    vouchers::save_payment(&w.env.ctx, &w.owner, &lent).unwrap();

    let statement = rows_of(&w, mani, false);
    let got: Vec<[i64; 6]> = statement.rows.iter().map(money).collect();
    assert_eq!(
        got,
        [
            [0, 0, 0, 0, 30_000, 0],
            [20_000, 1_200, 160, 0, 21_360, 21_360],
            [16_000, 960, 320, 0, 17_280, 0],
            [60_000, 3_600, 240, 0, 63_840, 0],
            [30_000, 1_800, 80, 0, 31_880, 0],
            [0, 0, 0, 0, 50_000, 0],
        ]
    );
    assert_eq!(lines(&statement.rows[1]), [("Mango".into(), 20, 1_000)]);
    assert!(statement.rows[0].goods.is_empty() && statement.rows[5].goods.is_empty());
    let all = [126_000, 7_560, 800, 0, 214_360, 21_360];
    assert_eq!(totals(&statement), all);
    assert_eq!(
        (rs(statement.closing.amount_paisa), statement.closing.side),
        (193_000, BalanceSide::Dr)
    );

    let page = print(&w, mani);
    assert_eq!(
        column_keys(&page),
        [
            "date",
            "entry",
            "detail",
            "goods",
            "commission",
            "laga",
            "debit",
            "credit",
            "balance"
        ]
    );
    let first_sale = &page["rows"][1]["cells"];
    assert_eq!(
        texts(first_sale)[3..8],
        ["20,000", "1,200", "160", "21,360", "21,360"]
    );
    let detail = &first_sale[2]["parts"][0];
    assert_eq!(
        (
            detail["kind"].as_str(),
            detail["item"].as_str(),
            detail["qty"].as_str(),
            detail["rate"].as_str()
        ),
        (Some("goods"), Some("Mango"), Some("20"), Some("1,000"))
    );
    assert_eq!(texts(&page["rows"][0]["cells"])[3..6], ["", "", ""]);
    assert_eq!(
        texts(&page["totals"])[3..8],
        ["126,000", "7,560", "800", "214,360", "21,360"]
    );

    // An edit leaves the old bill and its reversal behind: with the history they net to 0.
    let last = last.unwrap();
    let opened = mandi_services::bikri::open_for_edit(
        &w.env.ctx,
        &mandi_services::core::bikri::EditOpenInput {
            bikri_id: last.bikri_id,
            entry_id: last.entry_id,
        },
    )
    .unwrap();
    let mut draft = opened.draft.clone();
    draft.lots[0].sales[0].seller_rate = "3100".into();
    mandi_services::bikri::edit_save(
        &w.env.ctx,
        &w.owner,
        &mandi_services::core::bikri::EditSaveInput {
            entry_id: opened.entry_id,
            version: opened.version,
            draft,
            reason: Some("ریٹ".into()),
            confirm_cash_below_zero: false,
        },
    )
    .unwrap();
    let normal = rows_of(&w, mani, false);
    let history = rows_of(&w, mani, true);
    assert_eq!(totals(&normal)[..4], [127_000, 7_620, 800, 0]);
    assert_eq!(totals(&history)[..4], totals(&normal)[..4]);
    assert!(history.rows.iter().any(|r| rs(r.goods_paisa) < 0));
}

#[test]
fn a_sellers_statement_shows_gross_commission_and_the_other_deductions() {
    // PRD 4.4: خام 29,400; commission 1,764; کرایہ 3,000 + مزدوری 250 + منشیانہ 50 + فون 20 =
    // 3,320; credit 24,316. His نقد 5,000 is money paid, in بنام.
    let w = reports_world::full_day();
    let statement = rows_of(&w, w.rahim, false);
    let sale = statement.rows.iter().find(|r| !r.goods.is_empty()).unwrap();
    assert_eq!(money(sale), [29_400, 1_764, 0, 3_320, 5_000, 24_316]);
    assert_eq!(29_400 - 1_764 - 3_320, 24_316);
    assert_eq!(
        lines(sale),
        [("Banana-1".into(), 20, 600), ("Banana-1".into(), 30, 580),]
    );
    assert_eq!(totals(&statement)[..4], [29_400, 1_764, 0, 3_320]);

    let page = print(&w, w.rahim);
    assert_eq!(
        column_keys(&page),
        [
            "date",
            "entry",
            "detail",
            "gross",
            "commission",
            "deductions",
            "credit",
            "debit",
            "balance"
        ]
    );
    let row = page["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["cells"][2]["parts"][0]["kind"] == "goods")
        .unwrap();
    assert_eq!(
        texts(&row["cells"])[3..8],
        ["29,400", "1,764", "3,320", "24,316", "5,000"]
    );
}
