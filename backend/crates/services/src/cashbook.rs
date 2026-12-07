//! The روکڑ بک (PRD 16.1, FR-16.14 v1.60, FR-19.11, plan 17, plan 99): every cash in and out from all
//! modules, one page at a time, with the cards (کل سرمایہ, شروع میں روکڑ, آخر میں روکڑ), the totals
//! and the in and out of each type over the whole range. There is no cash count (PRD FR-16.1): the
//! book only shows what was posted.
//!
//! A row is one journal entry that moves cash, or, for a بکری posting, what cash received from the
//! buyers or what it gave the sellers. By default only the entries in force are rows (an edited entry
//! shows once; a cancelled one not at all); `show_reversed` adds the reversed ones and their الٹا
//! اندراج. Totals, summary and cards are over the entries in force, so the switch never changes them.
//!
//! **Newest first (PRD FR-16.14 v1.69, plan 113 B1).** With no sort the rows are newest first, 50 to a
//! page, so page 1 holds the newest money and the first row of it has the closing cash as its running
//! cash. An explicit sort is honoured as it is asked for (by day it can be oldest first).
//!
//! The running cash of a row is the opening cash plus the sums of the rows up to it in day order, over
//! the whole range, so a page far down has the right figure in either order. The sums are `SUM()` on
//! INTEGER columns; the differences are worked out here with checked maths.

use std::collections::HashMap;

use mandi_db::accounts as account_repo;
use mandi_db::cashbook as repo;
use mandi_db::rusqlite::Connection;
use mandi_domain::core::accounts::RecordRef;
use mandi_domain::core::cashbook::{
    CashGroup, CashGroupSummary, CashKind, CashMonthPage, CashRefs, CashRowStatus, Cashbook,
    CashbookInput, CashbookRow, CashbookTotals,
};
use mandi_domain::core::codes::{CodeType, number_code};
use mandi_domain::core::dates::BusinessDate;
use mandi_domain::core::money::Paisa;
use mandi_domain::core::paging::SortDirection;
use mandi_domain::core::row_source::RowSource;
use mandi_domain::core::validate::{self, FieldErrors};

use crate::cash::CASH_ACCOUNT_CODE;
use crate::context::Context;
use crate::day;
use crate::error::{ServiceError, money_error};
use crate::page;

/// How many rows a page of the cash book holds when the screen sends a limit of 0 (PRD FR-16.14 v1.69,
/// plan 113 B1). The other lists keep the global default of `page::DEFAULT_PAGE`.
pub const CASHBOOK_DEFAULT_PAGE: u32 = 50;

/// The controls whose lines are the partners' side of linked money (PRD FR-16.6, FR-16.13): never
/// the party of a cash row.
const LINKED_CONTROLS: [&str; 2] = ["0605", "0307"];

fn paisa(value: i64) -> Result<Paisa, ServiceError> {
    Paisa::try_from_paisa(value).map_err(money_error)
}

/// In less out, signed.
fn net(in_paisa: i64, out_paisa: i64) -> Result<Paisa, ServiceError> {
    paisa(in_paisa)?
        .checked_sub(paisa(out_paisa)?)
        .map_err(money_error)
}

fn data(message: &str) -> ServiceError {
    ServiceError::Data(message.to_owned())
}

/// A date bound of the range: empty is open.
fn bound(
    errors: &mut FieldErrors,
    field: &str,
    text: Option<&str>,
    today: BusinessDate,
) -> Option<BusinessDate> {
    let text = text.map(str::trim).filter(|t| !t.is_empty())?;
    errors.take(validate::date(field, text, today))
}

/// The order of the sort asked for. No sort is by day, newest first (plan 113 B1).
fn order_of(input: &CashbookInput) -> Result<repo::Order, ServiceError> {
    let Some(sort) = &input.sort else {
        return Ok(repo::Order::Date { desc: true });
    };
    // The sort is checked first: an unknown column is refused (plan 38 R4).
    let chosen = sort
        .order_by(&repo::SORT_COLUMNS)
        .map_err(|e| ServiceError::reject_field(e.code, &e.field))?;
    Ok(match sort.column.as_str() {
        "entry_date" => repo::Order::Date {
            desc: sort.direction == SortDirection::Desc,
        },
        "in_paisa" | "out_paisa" => repo::Order::Amount {
            out: sort.column == "out_paisa",
            desc: sort.direction == SortDirection::Desc,
        },
        _ => repo::Order::Other(chosen),
    })
}

/// The page size of the cash book: the limit asked for, or [`CASHBOOK_DEFAULT_PAGE`] when it is 0.
fn limit_of(limit: u32) -> i64 {
    i64::from(if limit == 0 {
        CASHBOOK_DEFAULT_PAGE
    } else {
        limit
    })
}

/// How many pages `total` rows make (at least 1). Example: 0 rows: 1; 25 rows: 1; 26 rows: 2.
fn page_count_of(total: i64, limit: i64) -> i64 {
    if total <= 0 || limit <= 0 {
        return 1;
    }
    total
        .saturating_sub(1)
        .checked_div(limit)
        .and_then(|pages_before| pages_before.checked_add(1))
        .unwrap_or(1)
}

/// One page of the cash book with the cards, the totals and the summary over the whole range (PRD
/// FR-16.14, FR-19.11, plan 113 B1). Without `from` the book starts at the first entry and the opening
/// is 0.
///
/// With no sort the rows are newest first and a page holds 50 (`CASHBOOK_DEFAULT_PAGE`) when
/// `input.limit` is 0, so page 1 (`input.offset` 0) holds the newest money. `input.offset` is used as
/// given: the answer says where the page is (`offset`, `page_number`, `page_count`). Each row keeps
/// its running cash (the cash after that row, in day order), so the first row of page 1 has
/// `closing_paisa` as its running cash. Read only.
///
/// # Errors
/// The date codes on `from` and `to`; the sort codes; `ServiceError::Db`.
pub fn get(ctx: &Context, input: &CashbookInput) -> Result<Cashbook, ServiceError> {
    let (_, today) = day::window(ctx)?;
    let mut errors = FieldErrors::default();
    let from = bound(&mut errors, "from", input.from.as_deref(), today);
    let to = bound(&mut errors, "to", input.to.as_deref(), today);
    errors.finish()?;
    let (from_iso, to_iso) = (from.map(BusinessDate::to_iso), to.map(BusinessDate::to_iso));
    let order = order_of(input)?;
    let in_date_order = matches!(order, repo::Order::Date { .. });
    let kinds: Vec<&str> = input.kinds.iter().flatten().map(|k| k.as_str()).collect();
    ctx.db.read_snapshot(|conn| {
        let cash = account_repo::id_by_code(conn, CASH_ACCOUNT_CODE)?
            .ok_or_else(|| data("the cash account is missing"))?;
        let (from, to) = (from_iso.as_deref(), to_iso.as_deref());
        let filter = repo::Filter {
            cash_id: cash,
            from,
            to,
            show_reversed: input.show_reversed,
            kinds: &kinds,
            split: true,
        };
        let live_filter = repo::Filter {
            show_reversed: false,
            ..filter
        };
        let sums = repo::range_sums(conn, cash, from, to)?;
        let opening = opening_cash(conn, cash, from)?;
        // A reversed pair adds the same to cash in and out, so the net of every entry is the net of
        // the entries in force.
        let closing = opening
            .checked_add(net(sums.live.in_paisa, sums.live.out_paisa)?)
            .map_err(money_error)?;
        // The rows shown, and what the totals are over: the entries in force of the same filter.
        let (set, totals) = if kinds.is_empty() {
            let set = if input.show_reversed {
                sums.all
            } else {
                sums.live
            };
            (set, sums.live)
        } else {
            let set = repo::filtered_sums(conn, &filter)?;
            let totals = if input.show_reversed {
                repo::filtered_sums(conn, &live_filter)?
            } else {
                set
            };
            (set, totals)
        };
        let limit = limit_of(input.limit);
        let offset = i64::from(input.offset);
        let keys = repo::page(conn, &filter, set, &order, offset, limit)?;
        let rows = rows_of(conn, cash, &keys, opening)?;
        // Month headings with their subtotals, for the months this page touches (plan 38 B2), and
        // for each whether it goes on in another page (plan 113 B1).
        let grouped = input.group_by_month && in_date_order;
        let newest_first = matches!(order, repo::Order::Date { desc: true });
        let months = match (grouped, rows.first(), rows.last()) {
            (true, Some(first), Some(last)) => page::month_subtotals(
                repo::months_between(conn, &filter, (&first.entry_date, &last.entry_date))?,
                &[("in_paisa", true), ("out_paisa", true)],
                newest_first,
            ),
            _ => Vec::new(),
        };
        let month_pages = if grouped {
            month_pages_of(conn, cash, (&filter, set, &order), offset, &rows)?
        } else {
            Vec::new()
        };
        let page_number = offset
            .checked_div(limit)
            .and_then(|before| before.checked_add(1))
            .unwrap_or(1);
        let (capital_dr, capital_cr) = repo::capital_sums(conn, to)?;
        let page_totals = page_totals_of(&rows)?;
        Ok(Cashbook {
            total_capital_paisa: net(capital_cr, capital_dr)?,
            opening_paisa: opening,
            closing_paisa: closing,
            first_entry_date: repo::first_entry_date(conn, cash)?,
            rows,
            page_totals,
            total_count: set.rows,
            totals: CashbookTotals {
                in_paisa: paisa(totals.in_paisa)?,
                out_paisa: paisa(totals.out_paisa)?,
            },
            offset,
            limit,
            page_number,
            page_count: page_count_of(set.rows, limit),
            summary: summary_of(&repo::sums_by_kind(
                conn,
                &repo::Filter {
                    kinds: &[],
                    ..live_filter
                },
            )?)?,
            months,
            month_pages,
        })
    })
}

/// What the rows of a page in force add up to, in checked `Paisa` maths (plan 113 B1). A reversed
/// posting and its الٹا اندراج (shown only with `show_reversed`) are left out, as in the totals of the
/// whole range, so the pages of a book add up to its totals.
fn page_totals_of(rows: &[CashbookRow]) -> Result<CashbookTotals, ServiceError> {
    let (mut cash_in, mut cash_out) = (Paisa::ZERO, Paisa::ZERO);
    for row in rows.iter().filter(|r| r.status == CashRowStatus::Live) {
        cash_in = cash_in.checked_add(row.in_paisa).map_err(money_error)?;
        cash_out = cash_out.checked_add(row.out_paisa).map_err(money_error)?;
    }
    Ok(CashbookTotals {
        in_paisa: cash_in,
        out_paisa: cash_out,
    })
}

/// The month (`YYYY-MM`) of the row at position `at` of the list (0 is the first row in the order
/// shown), or `None` when the list has no such row. One row of the same query the page is read with,
/// so it agrees with the page by construction.
fn month_at(
    conn: &Connection,
    cash: i64,
    list: (&repo::Filter<'_>, repo::RowSums, &repo::Order),
    at: i64,
) -> Result<Option<String>, ServiceError> {
    let (filter, set, order) = list;
    if at < 0 || at >= set.rows {
        return Ok(None);
    }
    let keys = repo::page(conn, filter, set, order, at, 1)?;
    let Some(key) = keys.first() else {
        return Ok(None);
    };
    let facts = repo::rows(conn, cash, &[key.key])?;
    Ok(facts.get(&key.key).map(|row| {
        row.entry_date
            .get(..7)
            .unwrap_or(&row.entry_date)
            .to_owned()
    }))
}

/// The months of a page of rows in day order (newest first or oldest first), in the order of the
/// page, each with how many of its rows are on the page and whether it goes on in another page (plan
/// 113 B1).
///
/// A month in the middle of the page is whole. Only the first and the last month of the page may go
/// on, and that is told by the rows beside the page: the month goes on BEFORE when the row just
/// before the page is in the same month as the first row, and AFTER when the row just after the page
/// is in the same month as the last row. That reads the list itself, not a count, so it cannot
/// disagree with what the pages show. The whole count of a month that goes on is the rows the list
/// has in it (`rows_in_days`). Example, newest first: 33 rows in pages of 25, October having 8 of
/// them after December's 9 and November's 14: page 1 holds 2 of October and it goes on; page 2 holds
/// the other 6 and it goes on from before.
fn month_pages_of(
    conn: &Connection,
    cash: i64,
    list: (&repo::Filter<'_>, repo::RowSums, &repo::Order),
    offset: i64,
    rows: &[CashbookRow],
) -> Result<Vec<CashMonthPage>, ServiceError> {
    // The months of the page and their rows on it, in the order of the page.
    let mut months: Vec<(String, i64)> = Vec::new();
    for row in rows {
        let month = row.entry_date.get(..7).unwrap_or(&row.entry_date);
        match months.last_mut() {
            Some((last, count)) if last == month => {
                *count = count
                    .checked_add(1)
                    .ok_or_else(|| data("the rows of the cash book do not fit"))?;
            }
            _ => months.push((month.to_owned(), 1)),
        }
    }
    let after_page = offset
        .checked_add(i64::try_from(rows.len()).unwrap_or(i64::MAX))
        .ok_or_else(|| data("the rows of the cash book do not fit"))?;
    let before_month = month_at(conn, cash, list, offset.saturating_sub(1))?.filter(|_| offset > 0);
    let after_month = month_at(conn, cash, list, after_page)?;
    let last_index = months.len().saturating_sub(1);
    let (filter, _, _) = list;
    months
        .into_iter()
        .enumerate()
        .map(|(index, (month, rows_on_page))| {
            let continues_before = index == 0 && before_month.as_deref() == Some(month.as_str());
            let continues_after =
                index == last_index && after_month.as_deref() == Some(month.as_str());
            let rows_in_month = if continues_before || continues_after {
                let (first_day, last_day) = (format!("{month}-01"), format!("{month}-31"));
                repo::rows_in_days(conn, filter, Some(&first_day), Some(&last_day))?.rows
            } else {
                rows_on_page
            };
            Ok(CashMonthPage {
                month,
                rows_on_page,
                rows_in_month,
                continues_before,
                continues_after,
            })
        })
        .collect::<Result<_, ServiceError>>()
}

/// Cash in hand at the end of the day before the first day of the range: the whole book less what
/// is dated from the first day on (both are kept sums, so a page after the first does not read the
/// book again). 0 without a first day.
fn opening_cash(conn: &Connection, cash: i64, from: Option<&str>) -> Result<Paisa, ServiceError> {
    let Some(first) = from else {
        return Ok(Paisa::ZERO);
    };
    let whole = repo::range(conn, cash, None, None)?;
    let from_first = repo::range(conn, cash, Some(first), None)?;
    net(whole.in_paisa, whole.out_paisa)?
        .checked_sub(net(from_first.in_paisa, from_first.out_paisa)?)
        .map_err(money_error)
}

/// In and out of every group of the type filter, in filter order (PRD FR-16.14).
fn summary_of(by_kind: &[(String, repo::RowSums)]) -> Result<Vec<CashGroupSummary>, ServiceError> {
    CashGroup::ALL
        .into_iter()
        .map(|group| {
            let (mut count, mut cash_in, mut cash_out) = (0_i64, Paisa::ZERO, Paisa::ZERO);
            for (kind, sums) in by_kind {
                let kind =
                    CashKind::parse(kind).ok_or_else(|| data("an unknown kind of cash row"))?;
                if kind.group() != group {
                    continue;
                }
                count = count
                    .checked_add(sums.rows)
                    .ok_or_else(|| data("the rows of the cash book do not fit"))?;
                cash_in = cash_in
                    .checked_add(paisa(sums.in_paisa)?)
                    .map_err(money_error)?;
                cash_out = cash_out
                    .checked_add(paisa(sums.out_paisa)?)
                    .map_err(money_error)?;
            }
            Ok(CashGroupSummary {
                group,
                kinds: CashKind::ALL
                    .into_iter()
                    .filter(|k| k.group() == group)
                    .collect(),
                count,
                in_paisa: cash_in,
                out_paisa: cash_out,
            })
        })
        .collect()
}

/// The rows of a page, in the order of its keys, with their names and running cash.
fn rows_of(
    conn: &Connection,
    cash: i64,
    keys: &[repo::PageKey],
    opening: Paisa,
) -> Result<Vec<CashbookRow>, ServiceError> {
    let row_keys: Vec<repo::RowKey> = keys.iter().map(|k| k.key).collect();
    let facts = repo::rows(conn, cash, &row_keys)?;
    let mut entry_ids: Vec<i64> = row_keys.iter().map(|k| k.entry_id).collect();
    entry_ids.sort_unstable();
    entry_ids.dedup();
    let lines = repo::entry_lines(conn, &entry_ids)?;
    let none = Vec::new();
    keys.iter()
        .map(|key| {
            let row = facts
                .get(&key.key)
                .ok_or_else(|| data("a row of the cash book is missing"))?;
            let kind =
                CashKind::parse(&row.kind).ok_or_else(|| data("an unknown kind of cash row"))?;
            let running = match (key.run_in_paisa, key.run_out_paisa) {
                (Some(run_in), Some(run_out)) => Some(
                    opening
                        .checked_add(net(run_in, run_out)?)
                        .map_err(money_error)?,
                ),
                _ => None,
            };
            Ok(CashbookRow {
                entry_id: key.key.entry_id,
                entry_date: row.entry_date.clone(),
                // The پیشگی typed on a lot is its own entry with a بکری as its source (PRD FR-12.52
                // v1.57): its row says `bikri_advance` and carries the number of the SALE, so it is
                // never read as the number of a پیشگی voucher.
                posting_type: if row.posting_type == "advance" && row.source_type == "bikri" {
                    "bikri_advance".to_owned()
                } else {
                    row.posting_type.clone()
                },
                kind,
                group: kind.group(),
                status: match row.status.as_str() {
                    "reversed" => CashRowStatus::Reversed,
                    "reversal" => CashRowStatus::Reversal,
                    _ => CashRowStatus::Live,
                },
                number: row.number,
                refs: refs_of(
                    cash,
                    kind,
                    row,
                    lines.get(&key.key.entry_id).unwrap_or(&none),
                ),
                narration: if row.narration.is_empty() {
                    row.reason.clone()
                } else {
                    row.narration.clone()
                },
                in_paisa: paisa(row.in_paisa)?,
                out_paisa: paisa(row.out_paisa)?,
                running_paisa: running,
                source: Some(source_of(row)),
            })
        })
        .collect()
}

fn record(named: &repo::Named) -> RecordRef {
    RecordRef {
        id: named.id,
        code: named.code.clone(),
        name_ur: named.name_ur.clone(),
        name_en: named.name_en.clone(),
        tag: named.tag.clone(),
    }
}

/// The records a row names (PRD FR-16.14): read from the lines of its entry, so an old version of an
/// edited entry names its own parties.
fn refs_of(cash: i64, kind: CashKind, row: &repo::CashRow, lines: &[repo::EntryLine]) -> CashRefs {
    let mut refs = CashRefs::default();
    if let Some(venture) = &row.venture {
        let (code_type, slot) = if venture.kind == "garden" {
            (CodeType::Garden, &mut refs.garden)
        } else {
            (CodeType::Trip, &mut refs.trip)
        };
        *slot = Some(RecordRef {
            id: venture.id,
            code: number_code(code_type, venture.number),
            name_ur: venture.name_ur.clone(),
            name_en: venture.name_en.clone(),
            tag: None,
        });
        return refs;
    }
    let others = || {
        lines.iter().filter(move |l| {
            l.account.id != cash && !LINKED_CONTROLS.contains(&l.control_code.as_str())
        })
    };
    match kind {
        CashKind::OpeningCash => {}
        CashKind::OpeningCapital
        | CashKind::CapitalIn
        | CashKind::CapitalOut
        | CashKind::PersonalExpense
        | CashKind::PersonalReturn => {
            refs.partner = others().find_map(|l| l.partner.as_ref().map(record));
        }
        CashKind::ShopExpense => {
            refs.expense_head = others().find_map(|l| l.expense_head.as_ref().map(record));
        }
        CashKind::BikriPaid | CashKind::BikriSellerCash => {
            // The cash part of a بکری posts each نقد as seller then cash, and each payment on the
            // spot as cash then buyer (PRD FR-12.9); a reversal keeps the order of the lines.
            let buyers = kind == CashKind::BikriPaid;
            let by_line: HashMap<i64, &repo::EntryLine> =
                lines.iter().map(|l| (l.line_no, l)).collect();
            let found = lines
                .iter()
                .filter(|l| l.account.id == cash)
                // Part 1 is cash in, part 2 cash out: only the cash lines of this row's side.
                .filter(|l| (l.dr_paisa > 0) == (row.key.part == 1))
                .filter_map(|l| {
                    let beside = if buyers {
                        l.line_no.checked_add(1)
                    } else {
                        l.line_no.checked_sub(1)
                    };
                    beside.and_then(|n| by_line.get(&n).copied())
                });
            refs.set_parties(found.map(|l| record(&l.account)));
        }
        _ => refs.set_parties(others().map(|l| record(&l.account))),
    }
    refs
}

/// The record a row opens (PRD FR-19.4). An entry of a trip or a garden opens the trip or the
/// garden itself: its stored source id is the id of one of its entries.
fn source_of(row: &repo::CashRow) -> RowSource {
    RowSource::of_stored(
        &row.source_type,
        row.source_id,
        row.key.entry_id,
        row.venture_kind.as_deref(),
        row.venture_id,
    )
}
