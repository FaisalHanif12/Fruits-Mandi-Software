//! The print of a روکڑ list (plan 112, PRD FR-19.10, FR-19.11, FR-19.3): the list on screen,
//! every row of the days chosen, with the totals of the whole filter. The rows and the totals come
//! from the services that give the screen its pages; this builds the table. Nothing is added up
//! here (Code Standards B31).
//!
//! The columns mirror the screen's list. A list that holds two kinds of entry (money lent and
//! returned, a khata's paid out and received) has no one total: the total of the first kind is the
//! totals row and the other kind has a row under it.
//!
//! Example (after Events 1 to 5, 10-10-26): the وصولی list has one row, "و-1، اکرم، 10,000",
//! total 10,000.

use mandi_core::accounts::AccountType;
use mandi_core::auth::Language;
use mandi_core::dates::format_ddmmyyyy;
use mandi_core::expenses::{PartnerTakes, PartnerTakesInput, TakeSource};
use mandi_core::money::Paisa;
use mandi_core::vouchers::{
    VoucherEnteredAs, VoucherRow, VoucherType, VouchersList, VouchersListInput,
};
use mandi_db::Db;

use super::common::{load_parties, parse_day, today};
use super::ids;
use super::model::{ArgValue, Cell, Column, ColumnKind, MessageArg, Names, Row, RowKind};
use super::print_data::fact;
use super::table_print::TableSpec;
use crate::error::ReportsError;
use crate::print::PrintFact;

/// What a list is called and what its columns are headed.
struct Shape {
    title: &'static str,
    /// The heading of the account column; `None` for a list with no account (جنرل).
    account: Option<&'static str>,
    /// The heading of the column of the reason or note.
    text: &'static str,
    /// True for the lists of the خرچہ, ادھار رقم, الگ کھاتہ and جنرل forms, which always show it.
    always_text: bool,
}

const fn shape(
    title: &'static str,
    account: Option<&'static str>,
    text: &'static str,
    always_text: bool,
) -> Shape {
    Shape {
        title,
        account,
        text,
        always_text,
    }
}

const NARRATION: &str = "cashbook-col-narration";
const REASON: &str = "cashbook-col-reason";
const ACCOUNT: &str = "vouchers-col-account";

/// The kinds a list asks for: `voucher_types` when given, else `voucher_type`.
fn list_kinds(input: &VouchersListInput) -> Vec<VoucherType> {
    let mut kinds = input.voucher_types.clone().unwrap_or_default();
    if kinds.is_empty() {
        return input.voucher_type.into_iter().collect();
    }
    // The first kind of each pair is the one given out; it heads the totals.
    kinds.sort_by_key(|kind| kind.as_str().ends_with("_return") || kind.as_str() == "khata_in");
    kinds.dedup();
    kinds
}

fn shape_of(kinds: &[VoucherType]) -> Shape {
    match kinds.first() {
        Some(VoucherType::Receipt) => shape(
            "vouchers-list-title-receipt",
            Some(ACCOUNT),
            NARRATION,
            false,
        ),
        Some(VoucherType::Payment) => shape(
            "vouchers-list-title-payment",
            Some(ACCOUNT),
            NARRATION,
            false,
        ),
        Some(VoucherType::Advance) => shape(
            "vouchers-list-title-advance",
            Some(ACCOUNT),
            NARRATION,
            false,
        ),
        Some(VoucherType::ShopExpense) => shape(
            "cashbook-entries-shop-title",
            Some("cashbook-col-head"),
            REASON,
            true,
        ),
        Some(VoucherType::MoneyLent | VoucherType::MoneyLentReturn) => shape(
            "cashbook-entries-lent-title",
            Some("cashbook-col-person"),
            REASON,
            true,
        ),
        Some(VoucherType::KhataOut | VoucherType::KhataIn) => shape(
            "cashbook-entries-khata-title",
            Some("cashbook-col-khata"),
            REASON,
            true,
        ),
        Some(VoucherType::General) => shape("cashbook-general-list-title", None, NARRATION, true),
        _ => shape("vouchers-list-label", Some(ACCOUNT), NARRATION, false),
    }
}

/// The word of the kind of entry, as the cashbook lists write it.
fn cashbook_kind(kind: VoucherType) -> String {
    match kind {
        VoucherType::ShopExpense => "cashbook-type-shop-expense",
        VoucherType::MoneyLent => "cashbook-type-money-lent",
        VoucherType::MoneyLentReturn => "cashbook-type-money-lent-return",
        VoucherType::KhataOut => "cashbook-type-khata-out",
        VoucherType::KhataIn => "cashbook-type-khata-in",
        // A payment in the shop expense list is a payable khata paid there (PRD FR-16.15).
        _ => "cashbook-khata-mark",
    }
    .to_owned()
}

/// Who a ادائیگی or پیشگی is with, in words, as the voucher screen writes it (PRD FR-15.11).
fn party_kind(row: &VoucherRow) -> Cell {
    let id = if row.entered_as == Some(VoucherEnteredAs::Advance) {
        "vouchers-kind-buyer-advance".to_owned()
    } else {
        match row.account_type {
            Some(AccountType::Buyer) => "vouchers-kind-buyer-lent",
            Some(AccountType::Seller) => "accounts-type-seller",
            Some(AccountType::MoneyLent) => "accounts-type-money_lent",
            Some(AccountType::Other) => "accounts-type-other",
            None => return Cell::Empty,
        }
        .to_owned()
    };
    Cell::Label { id }
}

/// The number as the screen writes it: "و-12".
fn number_cell(row: &VoucherRow) -> Cell {
    Cell::Message {
        id: format!(
            "vouchers-number-{}",
            row.voucher_type.as_str().replace('_', "-")
        ),
        args: vec![MessageArg {
            name: "number".to_owned(),
            value: ArgValue::Text {
                text: row.number.to_string(),
            },
        }],
    }
}

fn state_cell(row: &VoucherRow) -> Cell {
    let id = if row.status == "cancelled" {
        "vouchers-state-cancelled"
    } else if row.flags.edited.is_some() {
        "edit-mark"
    } else {
        "vouchers-state-saved"
    };
    Cell::Label { id: id.to_owned() }
}

fn text_of(row: &VoucherRow) -> &str {
    if row.reason.is_empty() {
        &row.narration
    } else {
        &row.reason
    }
}

fn column(key: &str, title: &str, kind: ColumnKind) -> Column {
    Column {
        key: key.to_owned(),
        title_id: title.to_owned(),
        kind,
    }
}

/// `DD-MM-YYYY` of a day typed on the screen (it may be a shortcut); nothing for an empty one.
fn day_fact(db: &Db, label: &str, typed: &str) -> Result<Option<PrintFact>, ReportsError> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Ok(None);
    }
    let value = parse_day(typed, today(db.clock().now_utc())?)
        .map_or_else(|_| typed.to_owned(), format_ddmmyyyy);
    Ok(Some(fact(label, value)))
}

fn name_in(language: Language, name_ur: &str, name_en: &str) -> String {
    match language {
        Language::Ur => name_ur.to_owned(),
        Language::En => name_en.to_owned(),
    }
}

/// The table of a voucher list. `list` holds every row of the filter; `per_kind` the totals of a
/// list that holds two kinds, empty for any other.
///
/// # Errors
/// A database error; `ReportsError::Data` for an account that is missing.
pub fn voucher_list_spec(
    db: &Db,
    input: &VouchersListInput,
    language: Language,
    list: &VouchersList,
    per_kind: &[(VoucherType, Paisa)],
) -> Result<TableSpec, ReportsError> {
    let kinds = list_kinds(input);
    let shape = shape_of(&kinds);
    let two_kinds = kinds.len() > 1;
    let khata_payments = list.totals.khata_payments_paisa.is_some();
    let side_kind = !two_kinds
        && !khata_payments
        && matches!(
            kinds.first(),
            Some(VoucherType::Payment | VoucherType::Advance)
        );
    let with_kind = two_kinds || khata_payments || side_kind;
    let with_text = shape.always_text || list.rows.iter().any(|r| !text_of(r).is_empty());

    let ids_of: Vec<i64> = list
        .rows
        .iter()
        .filter_map(|r| r.account.as_ref().map(|a| a.id))
        .collect();
    // The account of the filter is read with the rows' accounts: a filter with no row still names it.
    let mut wanted = ids_of;
    wanted.extend(input.account_id);
    let parties = db.read(|conn| load_parties(conn, &wanted))?;

    let mut columns = vec![
        column("number", "cashbook-col-number", ColumnKind::Message),
        column("date", "cashbook-col-date", ColumnKind::Date),
    ];
    if let Some(title) = shape.account {
        columns.push(column("account", title, ColumnKind::Party));
    } else if with_text {
        columns.push(column("text", shape.text, ColumnKind::Text));
    }
    if with_kind {
        let title = if side_kind {
            "vouchers-col-kind"
        } else {
            "cashbook-col-kind"
        };
        columns.push(column("kind", title, ColumnKind::Label));
    }
    let amount_at = columns.len();
    columns.push(column("amount", "cashbook-col-amount", ColumnKind::Money));
    columns.push(column("state", "cashbook-col-state", ColumnKind::Label));
    if shape.account.is_some() && with_text {
        columns.push(column("text", shape.text, ColumnKind::Text));
    }

    let mut rows = Vec::with_capacity(list.rows.len());
    for row in &list.rows {
        let text = Cell::Text {
            text: text_of(row).to_owned(),
        };
        let mut cells = vec![
            number_cell(row),
            Cell::Date {
                iso: row.entry_date.clone(),
            },
        ];
        if shape.account.is_some() {
            cells.push(match &row.account {
                Some(account) => Cell::Party {
                    party: parties.get(&account.id).cloned().ok_or_else(|| {
                        ReportsError::Data(format!("account {} is missing", account.id))
                    })?,
                },
                None => Cell::Empty,
            });
        } else if with_text {
            cells.push(text.clone());
        }
        if with_kind {
            cells.push(if side_kind {
                party_kind(row)
            } else {
                Cell::Label {
                    id: cashbook_kind(row.voucher_type),
                }
            });
        }
        cells.push(Cell::Money {
            paisa: row.amount_paisa,
        });
        cells.push(state_cell(row));
        if shape.account.is_some() && with_text {
            cells.push(text);
        }
        rows.push(Row {
            cells,
            source: None,
            kind: RowKind::Normal,
        });
    }

    // A totals row: every cell empty but the amount.
    let total_row = |amount: Option<Paisa>| -> Vec<Cell> {
        let mut cells = vec![Cell::Empty; columns.len()];
        if let (Some(paisa), Some(cell)) = (amount, cells.get_mut(amount_at)) {
            *cell = Cell::Money { paisa };
        }
        cells
    };
    let mut extra_totals = Vec::new();
    // The totals of a list of two kinds, in the order of the list: the kind given out first.
    let mut of_kinds: Vec<(VoucherType, Paisa)> = kinds
        .iter()
        .filter_map(|kind| per_kind.iter().find(|(k, _)| k == kind).copied())
        .collect();
    let (totals_label_id, totals) = match (!of_kinds.is_empty()).then(|| of_kinds.remove(0)) {
        Some((first, total)) => {
            for (kind, total) in of_kinds {
                extra_totals.push((cashbook_kind(kind), total_row(Some(total))));
            }
            (cashbook_kind(first), total_row(Some(total)))
        }
        None => {
            let khata = list
                .totals
                .khata_payments_paisa
                .filter(|p| *p != Paisa::ZERO);
            if let Some(paid) = khata {
                // Not a shop expense, so it has a row of its own (PRD FR-16.15).
                extra_totals.push(("cashbook-khata-mark".to_owned(), total_row(Some(paid))));
            }
            let label = if khata.is_some() {
                "cashbook-khata-shop-total"
            } else {
                "glossary-meezan"
            };
            (label.to_owned(), total_row(list.totals.total_paisa))
        }
    };

    let mut facts = Vec::new();
    facts.extend(day_fact(db, ids::FILTER_FROM, &input.from)?);
    facts.extend(day_fact(db, ids::FILTER_TO, &input.to)?);
    if let Some(account) = input.account_id
        && let Some(party) = parties.get(&account)
    {
        facts.push(fact(
            "vouchers-list-account",
            name_in(language, &party.name_ur, &party.name_en),
        ));
    }
    if let Some(search) = input
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        facts.push(fact("print-fact-search", search.to_owned()));
    }

    Ok(TableSpec {
        title_id: shape.title.to_owned(),
        facts,
        column_names: vec![None; columns.len()],
        total_count: list.total_count,
        columns,
        rows,
        totals_label_id,
        totals,
        words_of: None,
        plain_sale: false,
        extra_totals,
    })
}

/// The table of the partners' money taken (PRD FR-16.2): every row of the filter in `takes`.
///
/// # Errors
/// A database error.
pub fn partner_takes_spec(
    db: &Db,
    input: &PartnerTakesInput,
    language: Language,
    takes: &PartnerTakes,
) -> Result<TableSpec, ReportsError> {
    // Every partner's list names the partner on each row (plan 98).
    let everyone = takes.partner.is_none();
    let mut columns = vec![column("date", "cashbook-col-date", ColumnKind::Date)];
    if everyone {
        columns.push(column("partner", "cashbook-col-partner", ColumnKind::Names));
    }
    let amount_at = columns.len().saturating_add(3);
    columns.extend([
        column("reason", REASON, ColumnKind::Text),
        column("taken_by", "cashbook-col-taken-by", ColumnKind::Text),
        column("return_by", "cashbook-col-return-by", ColumnKind::Date),
        column("amount", "cashbook-col-taken", ColumnKind::Money),
        column("returned", "cashbook-col-returned", ColumnKind::Money),
        column("open", "cashbook-col-open", ColumnKind::Money),
        column("days_past", "cashbook-col-days-past", ColumnKind::Number),
    ]);

    let mut rows = Vec::with_capacity(takes.rows.len());
    for row in &takes.rows {
        let mut cells = vec![Cell::Date {
            iso: row.entry_date.clone(),
        }];
        if everyone {
            cells.push(Cell::Names {
                names: Names {
                    ur: row.partner.name_ur.clone(),
                    en: row.partner.name_en.clone(),
                },
            });
        }
        cells.extend([
            // An opening debit on his drawings account has no reason: the word says what it is.
            if row.source == TakeSource::Opening && row.reason.is_empty() {
                Cell::Label {
                    id: "cashbook-take-opening".to_owned(),
                }
            } else {
                Cell::Text {
                    text: row.reason.clone(),
                }
            },
            Cell::Text {
                text: row.taken_by.clone(),
            },
            row.return_by
                .clone()
                .map_or(Cell::Empty, |iso| Cell::Date { iso }),
            Cell::Money {
                paisa: row.amount_paisa,
            },
            Cell::Money {
                paisa: row.returned_paisa,
            },
            Cell::Money {
                paisa: row.open_paisa,
            },
            row.days_past_return_by
                .map_or(Cell::Empty, |value| Cell::Number { value }),
        ]);
        rows.push(Row {
            cells,
            source: None,
            kind: RowKind::Normal,
        });
    }

    let mut totals = vec![Cell::Empty; columns.len()];
    for (at, paisa) in [
        takes.totals.taken_paisa,
        takes.totals.returned_paisa,
        takes.totals.open_paisa,
    ]
    .into_iter()
    .enumerate()
    {
        if let Some(cell) = totals.get_mut(amount_at.saturating_add(at)) {
            *cell = Cell::Money { paisa };
        }
    }

    let mut facts = Vec::new();
    facts.extend(day_fact(
        db,
        ids::FILTER_FROM,
        input.from.as_deref().unwrap_or_default(),
    )?);
    facts.extend(day_fact(
        db,
        ids::FILTER_TO,
        input.to.as_deref().unwrap_or_default(),
    )?);
    if let Some(partner) = &takes.partner {
        facts.push(fact(
            "print-fact-partner",
            name_in(language, &partner.name_ur, &partner.name_en),
        ));
    }

    Ok(TableSpec {
        title_id: if everyone {
            "cashbook-all-takes-title"
        } else {
            "cashbook-takes-title"
        }
        .to_owned(),
        facts,
        column_names: vec![None; columns.len()],
        total_count: takes.total_count,
        columns,
        rows,
        totals_label_id: "glossary-meezan".to_owned(),
        totals,
        words_of: None,
        plain_sale: false,
        extra_totals: Vec::new(),
    })
}
