//! The Excel sheet of the روزنامچہ (PRD FR-19.18, FR-19.3, plan 103): the same read as the print
//! ([`super::print::read_whole`]) laid out as a table for `export_table`, so the sheet, the print
//! and the screen hold the same figures. Money cells are the stored amounts (Code Standards M13
//! writes them); nothing is worked out here.
//!
//! Each block is a bold heading row (time, entry, who, narration, marks) and its lines. There is
//! no total row for a block, so adding up the بنام or جمع column gives exactly the day's Σ بنام or
//! Σ جمع, the totals row. With "پرانے اور منسوخ بھی دکھائیں", the lines of the old versions and
//! their الٹا اندراج, which the day does not count, are in two columns of their own, so the two
//! sums stay exact. The cash at the start and the end, the cash in and out and the filters are the
//! facts above the table.
//!
//! Example (10-10-26): the بنام column of the lines adds up to 81,480, the totals row.

use mandi_core::cashbook::CashRowStatus;
use mandi_core::money::Paisa;
use mandi_core::printing::Paper;
use mandi_db::Db;

use super::blocks::stamp_of;
use super::model::{RoznamchaEntry, RoznamchaKind, RoznamchaPrintInput, RoznamchaType};
use super::print::{TITLE_ID, comma, lot_text, named, read_whole};
use crate::error::ReportsError;
use crate::export::l10n::L10n;
use crate::print::PrintFact;
use crate::reports::common::{amount_or_empty, col};
use crate::reports::ids;
use crate::reports::print_data::{Fmt, fact};
use crate::reports::{Cell, ColumnKind, Row, RowKind, TableSpec};

/// The words of a kind, the same as the screen's and the print's.
fn kind_id(kind: RoznamchaKind) -> &'static str {
    use RoznamchaKind as K;
    match kind {
        K::Bikri => "roznamcha-entry-bikri",
        K::BikriLater => "roznamcha-entry-bikri-later",
        K::Receipt => "roznamcha-entry-receipt",
        K::Payment => "roznamcha-entry-payment",
        K::Advance => "roznamcha-entry-advance",
        K::BikriAdvance => "roznamcha-entry-bikri-advance",
        K::BuyerAdvance => "roznamcha-entry-buyer-advance",
        K::ShopExpense => "roznamcha-entry-shop-expense",
        K::PersonalExpense => "roznamcha-entry-personal-expense",
        K::PersonalReturn => "roznamcha-entry-personal-return",
        K::MoneyLent => "roznamcha-entry-money-lent",
        K::MoneyLentReturn => "roznamcha-entry-money-lent-return",
        K::CashLent => "roznamcha-entry-cash-lent",
        K::KhataOut => "roznamcha-entry-khata-out",
        K::KhataIn => "roznamcha-entry-khata-in",
        K::CapitalIn => "roznamcha-entry-capital-in",
        K::CapitalOut => "roznamcha-entry-capital-out",
        K::GardenInstallment => "roznamcha-entry-garden-installment",
        K::GardenCost => "roznamcha-entry-garden-cost",
        K::GardenOtherSale => "roznamcha-entry-garden-other-sale",
        K::GardenRefund => "roznamcha-entry-garden-refund",
        K::GardenClose => "roznamcha-entry-garden-close",
        K::Purchase => "roznamcha-entry-purchase",
        K::TripCost => "roznamcha-entry-trip-cost",
        K::TripOtherSale => "roznamcha-entry-trip-other-sale",
        K::Fruit => "roznamcha-entry-fruit",
        K::General => "roznamcha-entry-general",
        K::Opening => "roznamcha-entry-opening",
        K::MonthClose => "roznamcha-entry-month-close",
        K::Other => "roznamcha-entry-other",
    }
}

/// The word of a type chip.
fn type_id(entry_type: RoznamchaType) -> &'static str {
    use RoznamchaType as T;
    match entry_type {
        T::Bikri => "roznamcha-type-bikri",
        T::Receipt => "roznamcha-type-receipt",
        T::Payment => "roznamcha-type-payment",
        T::Advance => "roznamcha-type-advance",
        T::Expense => "roznamcha-type-expense",
        T::Lent => "roznamcha-type-lent",
        T::Khata => "roznamcha-type-khata",
        T::Capital => "roznamcha-type-capital",
        T::Garden => "roznamcha-type-garden",
        T::Trip => "roznamcha-type-trip",
        T::Fruit => "roznamcha-type-fruit",
        T::General => "roznamcha-type-general",
        T::Opening => "roznamcha-type-opening",
        T::MonthClose => "roznamcha-type-month-close",
        T::Other => "roznamcha-type-other",
    }
}

const TIME_ID: &str = "print-roznamcha-col-time";
const OLD_DEBIT_ID: &str = "print-roznamcha-col-old-debit";
const OLD_CREDIT_ID: &str = "print-roznamcha-col-old-credit";
const TYPE_FACT_ID: &str = "roznamcha-types-label";
const DAY_TOTAL_ID: &str = "roznamcha-print-day-total";
const EDITED_ID: &str = "edit-mark";
const OLD_ID: &str = "roznamcha-status-old";
const REVERSAL_ID: &str = "roznamcha-status-reversal";
const CANCELLED_ID: &str = "roznamcha-status-cancelled";
const MORE_ID: &str = "roznamcha-more-parties";

fn text(value: String) -> Cell {
    if value.is_empty() {
        Cell::Empty
    } else {
        Cell::Text { text: value }
    }
}

/// Who a block is about: its parties, partner, expense head, garden or trip, and its lot names.
fn who(fmt: &Fmt, l10n: &L10n, block: &RoznamchaEntry) -> String {
    let refs = &block.refs;
    let mut names: Vec<String> = refs.parties.iter().map(|p| named(fmt, p)).collect();
    let shown = i64::try_from(names.len()).unwrap_or(i64::MAX);
    let more = refs.party_count.saturating_sub(shown);
    if more > 0 {
        names.push(l10n.text_with(MORE_ID, &[("count", &fmt.style.count(more))]));
    }
    names.extend(
        [&refs.partner, &refs.expense_head, &refs.garden, &refs.trip]
            .into_iter()
            .flatten()
            .map(|r| named(fmt, r)),
    );
    let mut parts = Vec::new();
    if !names.is_empty() {
        parts.push(names.join(comma(fmt)));
    }
    // A lot name has a comma in it, so lots are set apart by a semicolon.
    parts.extend(block.lots.iter().map(|l| lot_text(fmt, l)));
    parts.join(if comma(fmt) == ", " { "; " } else { "؛ " })
}

/// The marks of a block: edited (with its date), an old version, a reversal, cancelled.
fn marks(fmt: &Fmt, l10n: &L10n, block: &RoznamchaEntry) -> Result<String, ReportsError> {
    let mut words = Vec::new();
    if let Some(edit) = &block.edited {
        words.push(format!(
            "{} {}",
            l10n.text(EDITED_ID),
            fmt.style.date(&edit.local_date)?
        ));
    }
    match block.status {
        CashRowStatus::Live => {}
        CashRowStatus::Reversed => words.push(l10n.text(OLD_ID)),
        CashRowStatus::Reversal => words.push(l10n.text(REVERSAL_ID)),
    }
    if block.is_cancelled {
        words.push(l10n.text(CANCELLED_ID));
    }
    Ok(words.join(comma(fmt)))
}

/// Where a block's line amounts go: the day's own columns, or, for a block the day does not count,
/// the columns of the old versions (only when the sheet has them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Amounts {
    Counted,
    NotCounted,
}

/// The rows of one block: its heading and its lines. `old_columns` is true when the sheet has the
/// two columns of the old versions.
fn block_rows(
    fmt: &Fmt,
    l10n: &L10n,
    block: &RoznamchaEntry,
    (amounts, old_columns): (Amounts, bool),
    rows: &mut Vec<Row>,
) -> Result<(), ReportsError> {
    let row = |cells: Vec<Cell>, kind: RowKind| Row {
        cells,
        source: Some(block.source),
        kind,
    };
    // The four money cells: the day's two, then the two of the old versions when the sheet has
    // them. The amounts of a line go in the pair of its block; the other pair stays empty.
    let money = |dr: Cell, cr: Cell| -> Vec<Cell> {
        let empty = [Cell::Empty, Cell::Empty];
        let pair = [dr, cr];
        let [first, second] = match amounts {
            Amounts::Counted => [pair, empty],
            Amounts::NotCounted => [empty, pair],
        };
        let mut cells = first.to_vec();
        if old_columns {
            cells.extend(second);
        }
        cells
    };
    let saved = stamp_of(&block.saved_at, None, 0, None)?;
    let mut heading = vec![
        text(saved.local_time),
        Cell::Doc {
            type_id: kind_id(block.kind).to_owned(),
            number: block.number,
        },
        Cell::Empty,
        text(who(fmt, l10n, block)),
        text(block.narration.clone().unwrap_or_default()),
        text(marks(fmt, l10n, block)?),
    ];
    heading.extend(money(Cell::Empty, Cell::Empty));
    rows.push(row(heading, RowKind::Group));
    for line in &block.lines {
        let mut cells = vec![
            Cell::Empty,
            Cell::Empty,
            text(line.account.code.clone()),
            text(named(fmt, &line.account)),
            text(line.narration.clone().unwrap_or_default()),
            Cell::Empty,
        ];
        cells.extend(money(
            amount_or_empty(line.dr_paisa),
            amount_or_empty(line.cr_paisa),
        ));
        rows.push(row(cells, RowKind::Normal));
    }
    Ok(())
}

/// The table of the روزنامچہ of a day for `export_table` (the paper of the input is not used).
///
/// # Errors
/// As [`super::day`], without the page limit.
pub fn excel_spec(db: &Db, input: &RoznamchaPrintInput) -> Result<TableSpec, ReportsError> {
    let whole = read_whole(
        db,
        input.date.as_deref(),
        &input.filters,
        input.show_history,
        input.language,
        Paper::A4,
    )?;
    let fmt = &whole.fmt;
    let l10n = L10n::new(input.language)?;
    let money = |amount: Paisa| fmt.style.money(amount);
    let mut facts: Vec<PrintFact> = whole.facts.clone();
    if let Some(entry_type) = whole.asked.entry_type {
        facts.push(fact(TYPE_FACT_ID, l10n.text(type_id(entry_type))));
    }
    let s = &whole.summary;
    for (label, amount) in [
        ("roznamcha-card-cash-start", s.cash_start_paisa),
        ("roznamcha-card-cash-in", s.cash_in_paisa),
        ("roznamcha-card-cash-out", s.cash_out_paisa),
        ("roznamcha-card-cash-end", s.cash_end_paisa),
    ] {
        facts.push(fact(label, money(amount)?));
    }
    let old_columns = whole.asked.show_history;
    let mut columns = vec![
        col("time", TIME_ID, ColumnKind::Text),
        col("doc", ids::COL_DOC, ColumnKind::Doc),
        col("code", ids::COL_CODE, ColumnKind::Text),
        col("account", ids::COL_ACCOUNT, ColumnKind::Text),
        col("narration", ids::COL_NARRATION, ColumnKind::Text),
        col("status", ids::COL_STATUS, ColumnKind::Text),
        col("debit", ids::COL_DEBIT, ColumnKind::Money),
        col("credit", ids::COL_CREDIT, ColumnKind::Money),
    ];
    if old_columns {
        columns.push(col("old_debit", OLD_DEBIT_ID, ColumnKind::Money));
        columns.push(col("old_credit", OLD_CREDIT_ID, ColumnKind::Money));
    }
    let mut rows = Vec::new();
    for block in &whole.entries {
        // A block that is not counted shows only with the old versions on.
        let amounts = if whole.not_counted.contains(&block.entry_id) {
            Amounts::NotCounted
        } else {
            Amounts::Counted
        };
        block_rows(fmt, &l10n, block, (amounts, old_columns), &mut rows)?;
    }
    // The day's own columns end the sheet with the day's totals; the old versions are not added up.
    let mut totals = vec![Cell::Empty; 6];
    totals.push(Cell::Money {
        paisa: s.dr_total_paisa,
    });
    totals.push(Cell::Money {
        paisa: s.cr_total_paisa,
    });
    totals.resize(columns.len(), Cell::Empty);
    Ok(TableSpec {
        title_id: TITLE_ID.to_owned(),
        facts,
        column_names: vec![None; columns.len()],
        columns,
        rows,
        totals_label_id: DAY_TOTAL_ID.to_owned(),
        totals,
        total_count: i64::try_from(whole.entries.len()).unwrap_or(i64::MAX),
        words_of: None,
        plain_sale: false,
        extra_totals: Vec::new(),
    })
}
