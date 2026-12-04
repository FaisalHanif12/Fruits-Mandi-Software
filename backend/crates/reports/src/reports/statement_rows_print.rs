//! The statement print with a row for each entry (plan 78 A7, PRD FR-12.47, FR-19.7, FR-19.13).
//!
//! The rows are those of the statement screen (`statement_rows`), so the print cannot differ from
//! it. A buyer's table: date, entry, detail, مال کی رقم, کمیشن, لاگا, بنام, جمع, بقایا. A
//! seller's: date, entry, detail, خام بکری, کمیشن, کٹوتی, جمع, بنام, بقایا (plan 109). The
//! balance brought forward (when the period starts after the first entry) is the first row, the
//! totals and the closing balance are the last, with the closing amount in words.
//!
//! The detail of a بکری row is its goods, one short line each: "آم 20 . 1,000" (the rate the
//! party was charged or credited). Any other row shows its reason or narration as typed. Item
//! lines always print (Umar, 01-12-2026, which changes PRD FR-12.47).
//!
//! Example (plan 109, مانی): بکری 1, آم 20 . 1,000; goods 20,000, commission 1,200, لاگا 160,
//! بنام 21,360.

use mandi_core::accounts::BalanceSide;
use mandi_core::auth::Language;
use mandi_core::money::Paisa;
use mandi_core::party_ledgers::LedgerSide;
use mandi_core::printing::Paper;
use mandi_db::Db;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::ids;
use super::model::{Cell, Column, ColumnKind, DetailPart, PartyRef, Row, RowKind};
use super::print_data::{Fmt, PrintOptions, fact};
use super::statement_figures::Figures;
use super::statement_rows::{StatementRowsInput, StatementRowsRow, whole};
use super::table_print::{TablePrintData, TableSpec, table_print_data};
use crate::error::ReportsError;
use crate::print::load::load_grouping;

/// Fluent message IDs of the print (the words are in the Fluent files of the frontend).
pub const TITLE_ID: &str = "print-statement-rows-title";
const TOTAL_ID: &str = "print-statement-rows-total";
const BROUGHT_FORWARD_ID: &str = "print-statement-rows-brought-forward";
const COL_DATE: &str = "print-statement-rows-col-date";
const COL_ENTRY: &str = "print-statement-rows-col-entry";
const COL_DETAIL: &str = "print-statement-rows-col-detail";
const COL_DEBIT: &str = "print-statement-rows-col-debit";
const COL_CREDIT: &str = "print-statement-rows-col-credit";
const COL_BALANCE: &str = "print-statement-rows-col-balance";
const COL_GOODS: &str = "print-statement-rows-col-goods";
const COL_COMMISSION: &str = "print-statement-rows-col-commission";
const COL_LAGA: &str = "print-statement-rows-col-laga";
const COL_GROSS: &str = "print-statement-rows-col-gross";
const COL_DEDUCTIONS: &str = "print-statement-rows-col-deductions";

/// Input of `party_ledgers_statement_rows_print_data`.
#[derive(Debug, Clone, Deserialize, Serialize, TS)]
pub struct StatementRowsPrintInput {
    /// The party: a buyer or a seller.
    #[ts(type = "number")]
    pub account_id: i64,
    /// The first day, `DD-MM-YYYY` or a shortcut. Missing: from the first entry.
    #[serde(default)]
    #[ts(optional)]
    pub from: Option<String>,
    /// The last day. Missing: up to now.
    #[serde(default)]
    #[ts(optional)]
    pub to: Option<String>,
    /// Not used from plan 109: the goods lines always print. Kept so the screen may still send it.
    #[serde(default)]
    pub items: bool,
    /// An entry that an edit or a cancel replaced is left out, as on the screen. True prints every
    /// entry, the replaced ones too.
    #[serde(default)]
    pub include_history: bool,
    /// The print language (PRD FR-7.36).
    pub language: Language,
    /// The paper; A4 when missing.
    #[serde(default)]
    #[ts(optional)]
    pub paper: Option<Paper>,
}

/// An amount in a cell, left empty when it is 0.
fn amount(paisa: Paisa) -> Cell {
    if paisa == Paisa::ZERO {
        Cell::Empty
    } else {
        Cell::Money { paisa }
    }
}

/// The three goods amounts of a side: a buyer's goods, commission and لاگا; a seller's خام بکری,
/// commission and other deductions.
fn goods_amounts(side: LedgerSide, figures: Figures) -> [Paisa; 3] {
    match side {
        LedgerSide::Buyer => [figures.goods, figures.commission, figures.laga],
        LedgerSide::Seller => [figures.goods, figures.commission, figures.other],
    }
}

/// The detail of a row: its goods lines, else its parts (cash lent, a reason), else the
/// narration as typed.
fn detail_of(row: &StatementRowsRow) -> Cell {
    if !row.goods.is_empty() {
        Cell::Detail {
            parts: row
                .goods
                .iter()
                .map(|line| DetailPart::Goods {
                    item: line.item.clone(),
                    grade: line.grade,
                    qty: line.qty,
                    rate_paisa: line.rate_paisa,
                    weight_grams: line.weight_grams,
                })
                .collect(),
        }
    } else if !row.parts.is_empty() {
        Cell::Detail {
            parts: row.parts.clone(),
        }
    } else if let Some(text) = &row.narration {
        Cell::Text { text: text.clone() }
    } else {
        Cell::Empty
    }
}

/// The table of the statement for the print and Excel.
///
/// # Errors
/// As `statement_rows`; a stored amount that cannot be written in words.
pub fn statement_rows_spec(
    db: &Db,
    input: &StatementRowsPrintInput,
) -> Result<TableSpec, ReportsError> {
    let data = whole(
        db,
        &StatementRowsInput {
            account_id: input.account_id,
            from: input.from.clone(),
            to: input.to.clone(),
            include_history: input.include_history,
            newest_first: false,
            offset: 0,
            limit: 0,
        },
    )?;
    let grouping = db.read(load_grouping)?;
    let fmt = Fmt::new(&PrintOptions {
        language: input.language,
        grouping,
        paper: input.paper.unwrap_or(Paper::A4),
    });
    let column = |key: &str, title: &str, kind: ColumnKind| Column {
        key: key.to_owned(),
        title_id: title.to_owned(),
        kind,
    };
    let side = data.head.kind;
    let goods_titles = match side {
        LedgerSide::Buyer => [
            ("goods", COL_GOODS),
            ("commission", COL_COMMISSION),
            ("laga", COL_LAGA),
        ],
        LedgerSide::Seller => [
            ("gross", COL_GROSS),
            ("commission", COL_COMMISSION),
            ("deductions", COL_DEDUCTIONS),
        ],
    };
    // A buyer reads what he owes first, a seller what he is credited.
    let money_titles = match side {
        LedgerSide::Buyer => [("debit", COL_DEBIT), ("credit", COL_CREDIT)],
        LedgerSide::Seller => [("credit", COL_CREDIT), ("debit", COL_DEBIT)],
    };
    let in_order = |dr: Cell, cr: Cell| match side {
        LedgerSide::Buyer => [dr, cr],
        LedgerSide::Seller => [cr, dr],
    };
    let mut columns = vec![
        column("date", COL_DATE, ColumnKind::Date),
        column("entry", COL_ENTRY, ColumnKind::Doc),
        column("detail", COL_DETAIL, ColumnKind::Detail),
    ];
    columns.extend(
        goods_titles
            .iter()
            .chain(money_titles.iter())
            .map(|(key, title)| column(key, title, ColumnKind::Money)),
    );
    columns.push(column("balance", COL_BALANCE, ColumnKind::Balance));
    let balance_cell = |b: &mandi_core::accounts::Balance| Cell::Balance {
        paisa: b.amount_paisa,
        side: b.side,
    };

    let mut rows = Vec::with_capacity(data.rows.len().saturating_add(1));
    // What stood before the first day is the first row.
    if let (Some(from), true) = (
        data.from.as_ref(),
        data.brought_forward.side != BalanceSide::Zero,
    ) {
        let mut cells = vec![
            Cell::Date { iso: from.clone() },
            Cell::Label {
                id: BROUGHT_FORWARD_ID.to_owned(),
            },
        ];
        cells.resize(columns.len().saturating_sub(1), Cell::Empty);
        cells.push(balance_cell(&data.brought_forward));
        rows.push(Row {
            cells,
            source: None,
            kind: RowKind::Normal,
        });
    }
    for row in &data.rows {
        let figures = Figures {
            goods: row.goods_paisa,
            commission: row.commission_paisa,
            laga: row.laga_paisa,
            other: row.other_deductions_paisa,
        };
        let mut cells = vec![
            Cell::Date {
                iso: row.date.clone(),
            },
            Cell::Doc {
                type_id: row.type_id.clone(),
                number: row.number,
            },
            detail_of(row),
        ];
        cells.extend(goods_amounts(side, figures).map(amount));
        cells.extend(in_order(amount(row.dr_paisa), amount(row.cr_paisa)));
        cells.push(balance_cell(&row.balance));
        rows.push(Row {
            cells,
            source: Some(row.source),
            kind: RowKind::Normal,
        });
    }
    let mut totals = vec![Cell::Empty, Cell::Empty, Cell::Empty];
    totals.extend(goods_amounts(side, data.goods_totals).map(|paisa| Cell::Money { paisa }));
    totals.extend(in_order(
        Cell::Money {
            paisa: data.dr_total,
        },
        Cell::Money {
            paisa: data.cr_total,
        },
    ));
    totals.push(balance_cell(&data.closing));
    let total_count = i64::try_from(data.rows.len()).unwrap_or(i64::MAX);

    let party = PartyRef {
        phone: None,
        dead: None,
        account_id: data.head.account_id,
        short_code: mandi_core::accounts::short_code_of(&data.head.code),
        code: data.head.code.clone(),
        name_ur: data.head.name_ur.clone(),
        name_en: data.head.name_en.clone(),
        tag: data.head.tag.clone(),
        person_key: None,
    };
    let mut facts = Vec::new();
    if let Some(from) = &data.from {
        facts.push(fact(ids::FILTER_FROM, fmt.style.date(from)?));
    }
    if let Some(to) = &data.to {
        facts.push(fact(ids::FILTER_TO, fmt.style.date(to)?));
    }
    facts.push(fact(ids::FILTER_PARTY, fmt.party_text(&party)));
    Ok(TableSpec {
        title_id: TITLE_ID.to_owned(),
        facts,
        column_names: vec![None; columns.len()],
        columns,
        rows,
        totals_label_id: TOTAL_ID.to_owned(),
        totals,
        total_count,
        words_of: Some(data.closing.amount_paisa).filter(|a| *a != mandi_core::money::Paisa::ZERO),
        plain_sale: false,
        extra_totals: Vec::new(),
    })
}

/// The print of one party's statement, a row for each entry, with every row of the period.
///
/// # Errors
/// As [`statement_rows_spec`].
pub fn statement_rows_print_data(
    db: &Db,
    input: &StatementRowsPrintInput,
) -> Result<TablePrintData, ReportsError> {
    let spec = statement_rows_spec(db, input)?;
    table_print_data(db, input.language, input.paper, spec)
}
