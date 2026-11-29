//! The روزنامچہ page (PRD FR-19.18, plan 103): the day book of one day, a block for each journal
//! entry with its lines, in the order they were saved. The top of the day holds the cash at the
//! start and the end, the cash in and out, the entries by type and the check Σ بنام = Σ جمع. Read
//! only (PRD FR-18.8); the report R11 is not changed.
//!
//! [`excel_spec`] gives the same blocks as the table of the Excel sheet.
//!
//! No money is worked out again. Entry sums are `SUM()` of the posted lines, the cash is read the
//! way the روکڑ بک and R12 read it, and Rust only adds and subtracts them with checked maths.
//! [`day`] gives one page; [`print_data`] gives every block, formatted, from the same reads.
//!
//! Example (the worked day, 10-10-2026): cash at the start 50,000, in 22,800, out 14,316, end
//! 58,484; بکری 2, وصولی 1, ادائیگی 1, خرچہ 2; Σ بنام = Σ جمع = 81,480; the block of بکری 1
//! totals 36,564 = 36,564.

mod blocks;
mod excel;
mod model;
mod print;
mod read;
mod rules;

use mandi_core::accounts::RecordRef;
use mandi_core::dates::{BusinessDate, format_ddmmyyyy};
use mandi_core::error::{ErrorCode, ErrorValue, FieldError};
use mandi_core::money::Paisa;
use mandi_core::validate;
use mandi_db::Db;
use mandi_db::accounts as account_repo;
use mandi_db::cashbook::{self as cash_repo, CashRange};
use mandi_db::rusqlite::Connection;

pub use excel::excel_spec;
pub use model::{
    RoznamchaDay, RoznamchaDayInput, RoznamchaDayState, RoznamchaEntry, RoznamchaFilters,
    RoznamchaKind, RoznamchaKindTotal, RoznamchaLine, RoznamchaPrintData, RoznamchaPrintEdited,
    RoznamchaPrintEntry, RoznamchaPrintInput, RoznamchaPrintKindTotal, RoznamchaPrintLine,
    RoznamchaPrintSummary, RoznamchaPrintTypeTotal, RoznamchaSummary, RoznamchaType,
    RoznamchaTypeTotal,
};
pub use print::print_data;

use crate::error::ReportsError;
use crate::reports::common::{in_snapshot, parse_day, today as today_of};

/// The blocks of a page when the screen sends no limit, and the most it may ask for.
const DEFAULT_PAGE: u32 = 100;
const MAX_PAGE: u32 = 1_000;

/// The day and the filters, read and checked.
#[derive(Debug, Clone)]
struct Request {
    day: BusinessDate,
    today: BusinessDate,
    account: Option<i64>,
    person: Option<String>,
    number: Option<i64>,
    entry_type: Option<RoznamchaType>,
    show_history: bool,
}

/// A number typed in the search box. A sum such as `1+1` is not a number to search for.
fn number_of(text: &str) -> Result<Option<i64>, FieldError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let refused = || FieldError::new(ErrorCode::ErrNotANumber, "filters.number");
    if text.contains(['+', '-', '−']) {
        return Err(refused());
    }
    let number = validate::qty("filters.number", text).map_err(|_| refused())?;
    Ok(Some(number.get()))
}

/// The day: `YYYY-MM-DD`, `DD-MM-YYYY` or a shortcut; empty is today; never after today.
fn day_of(text: Option<&str>, today: BusinessDate) -> Result<BusinessDate, FieldError> {
    let Some(text) = text.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(today);
    };
    let day = parse_day(text, today).map_err(|code| FieldError::new(code, "date"))?;
    if day > today {
        return Err(FieldError::new(ErrorCode::ErrDateInFuture, "date")
            .with("today", ErrorValue::Text(format_ddmmyyyy(today))));
    }
    Ok(day)
}

/// Reads the day and the filters; every wrong field is told at once (Code Standards 4.3).
fn request(
    date: Option<&str>,
    filters: &RoznamchaFilters,
    show_history: bool,
    today: BusinessDate,
) -> Result<Request, Vec<FieldError>> {
    let day = day_of(date, today);
    let number = number_of(filters.number.as_deref().unwrap_or_default());
    match (day, number) {
        (Ok(day), Ok(number)) => Ok(Request {
            day,
            today,
            account: filters.party.as_ref().map(|p| p.account_id),
            person: filters.party.as_ref().and_then(|p| p.person_key.clone()),
            number,
            entry_type: filters.entry_type,
            show_history,
        }),
        (day, number) => Err([day.err(), number.err()].into_iter().flatten().collect()),
    }
}

/// The cash of one day (PRD FR-19.18).
#[derive(Debug, Clone, Copy)]
struct DayCash {
    start: Paisa,
    inward: Paisa,
    outward: Paisa,
    end: Paisa,
}

/// In less out of a range of cash, signed.
fn net_of(range: CashRange) -> Result<Paisa, ReportsError> {
    let inward = Paisa::try_from_paisa(range.in_paisa)?;
    Ok(inward.checked_sub(Paisa::try_from_paisa(range.out_paisa)?)?)
}

fn cash_account(conn: &Connection) -> Result<i64, ReportsError> {
    account_repo::id_by_code(conn, mandi_db::seed::CASH_ACCOUNT_CODE)?
        .ok_or_else(|| ReportsError::Data("the cash account is missing".to_owned()))
}

/// The cash at the start of the day, in, out and at the end. The start is the whole book less
/// what is dated from the day on, and the end is the closing of R12 (every entry of the day), both
/// read as the روکڑ بک and R12 read them. The in and out leave out the pairs reversed on their own
/// day, the same rule as the blocks; each such pair nets to nothing, so start + in - out is the end.
/// With every cash reversal dated the day of its entry (the app posts them so), the in and out are
/// those of the روکڑ بک.
fn cash_of(conn: &Connection, day: &str) -> Result<DayCash, ReportsError> {
    let cash = cash_account(conn)?;
    let whole = cash_repo::range(conn, cash, None, None)?;
    let from_day = cash_repo::range(conn, cash, Some(day), None)?;
    let start = net_of(whole)?.checked_sub(net_of(from_day)?)?;
    let end = start.checked_add(net_of(cash_repo::range(conn, cash, Some(day), Some(day))?)?)?;
    let (inward, outward) = read::day_cash(conn, cash, day)?;
    Ok(DayCash {
        start,
        inward: Paisa::try_from_paisa(inward)?,
        outward: Paisa::try_from_paisa(outward)?,
        end,
    })
}

/// What a day shows: its totals and cash, and every entry the filter shows, in order.
struct Selection {
    day_state: RoznamchaDayState,
    party: Option<RecordRef>,
    summary: RoznamchaSummary,
    shown: Vec<rules::Classified>,
}

/// Reads the day once: its entries, their kinds, the totals over the whole filter and the cash.
/// Call it inside a read snapshot.
fn select(conn: &Connection, asked: &Request) -> Result<Selection, ReportsError> {
    let party = match asked.account {
        Some(account) => Some(
            read::filtered_party(conn, account, asked.person.as_deref())?.ok_or_else(|| {
                ReportsError::Rejected(vec![FieldError::new(
                    ErrorCode::ErrNotFound,
                    "filters.party.account_id",
                )])
            })?,
        ),
        None => None,
    };
    let day = asked.day.to_iso();
    let entries = read::day_entries(conn, &day, asked.account, asked.person.as_deref())?;
    let mut classified = rules::classify(entries);
    if let Some(number) = asked.number {
        classified.retain(|c| c.entry.number == Some(number));
    }
    let totals = rules::totals(&classified, asked.entry_type)?;
    classified.retain(|c| {
        (asked.show_history || !c.entry.hidden)
            && asked.entry_type.is_none_or(|t| c.kind.entry_type() == t)
    });
    let cash = cash_of(conn, &day)?;
    let closed = mandi_db::month::closed_up_to(conn)?.is_some_and(|last| day <= last);
    Ok(Selection {
        party,
        day_state: if closed {
            RoznamchaDayState::Closed
        } else {
            RoznamchaDayState::Open
        },
        summary: RoznamchaSummary {
            cash_start_paisa: cash.start,
            cash_in_paisa: cash.inward,
            cash_out_paisa: cash.outward,
            cash_end_paisa: cash.end,
            entry_count: totals.count,
            dr_total_paisa: totals.dr,
            cr_total_paisa: totals.cr,
            balanced: totals.dr == totals.cr,
            by_type: totals.by_type,
        },
        shown: classified,
    })
}

/// The blocks of these entries.
fn blocks_of(
    conn: &Connection,
    entries: &[&rules::Classified],
) -> Result<Vec<RoznamchaEntry>, ReportsError> {
    blocks::blocks(conn, cash_account(conn)?, entries)
}

/// One day of the books: the top of the day and one page of entry blocks (PRD FR-19.18,
/// FR-19.11). The summary and the page come from one read snapshot.
///
/// # Errors
/// `ERR_DATE_INVALID` or `ERR_DATE_IN_FUTURE` on `date`; `ERR_NOT_A_NUMBER` on `filters.number`;
/// `ERR_NOT_FOUND` on `filters.party.account_id`; `ERR_OUT_OF_RANGE` on `limit`; a database or
/// money error.
pub fn day(db: &Db, input: &RoznamchaDayInput) -> Result<RoznamchaDay, ReportsError> {
    if input.limit > MAX_PAGE {
        return Err(ReportsError::Rejected(vec![
            FieldError::new(ErrorCode::ErrOutOfRange, "limit")
                .with("max", ErrorValue::Number(i64::from(MAX_PAGE))),
        ]));
    }
    let limit = if input.limit == 0 {
        DEFAULT_PAGE
    } else {
        input.limit
    };
    let today = today_of(db.clock().now_utc())?;
    let asked = request(
        input.date.as_deref(),
        &input.filters,
        input.show_history,
        today,
    )
    .map_err(ReportsError::Rejected)?;
    db.read(|conn| {
        in_snapshot(conn, |conn| {
            let selection = select(conn, &asked)?;
            let page: Vec<&rules::Classified> = selection
                .shown
                .iter()
                .skip(usize::try_from(input.offset).unwrap_or(usize::MAX))
                .take(usize::try_from(limit).unwrap_or(usize::MAX))
                .collect();
            let entries = blocks_of(conn, &page)?;
            Ok(RoznamchaDay {
                date: asked.day.to_iso(),
                today: asked.today.to_iso(),
                previous_date: asked.day.previous_day().unwrap_or(asked.day).to_iso(),
                next_date: asked
                    .day
                    .next_day()
                    .filter(|next| *next <= asked.today)
                    .map(BusinessDate::to_iso),
                first_entry_date: read::first_entry_date(conn)?,
                party: selection.party,
                day_state: selection.day_state,
                total_count: i64::try_from(selection.shown.len()).unwrap_or(i64::MAX),
                entries,
                summary: selection.summary,
                offset: i64::from(input.offset),
                limit: i64::from(limit),
            })
        })
    })
}

/// The query of the day's entries, for the query plan test (Code Standards B18).
#[doc(hidden)]
pub fn day_entries_query() -> String {
    read::day_entries_sql()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: u32) -> BusinessDate {
        BusinessDate::from_ymd(2026, 10, day).unwrap()
    }

    #[test]
    fn the_day_is_today_when_empty_and_never_after_today() {
        assert_eq!(day_of(None, d(10)).unwrap(), d(10));
        assert_eq!(day_of(Some("  "), d(10)).unwrap(), d(10));
        assert_eq!(day_of(Some("2026-10-09"), d(10)).unwrap(), d(9));
        assert_eq!(day_of(Some("9-10-2026"), d(10)).unwrap(), d(9));
        assert_eq!(day_of(Some("9"), d(10)).unwrap(), d(9));
        let future = day_of(Some("11-10-2026"), d(10)).unwrap_err();
        assert_eq!(future.code, ErrorCode::ErrDateInFuture);
        assert_eq!(
            future.values.get("today"),
            Some(&ErrorValue::Text("10-10-2026".to_owned()))
        );
        assert_eq!(
            day_of(Some("31-02-2026"), d(10)).unwrap_err().code,
            ErrorCode::ErrDateInvalid
        );
    }

    #[test]
    fn the_search_takes_one_number() {
        assert_eq!(number_of("").unwrap(), None);
        assert_eq!(number_of(" 12 ").unwrap(), Some(12));
        assert_eq!(number_of("۱۲").unwrap(), Some(12));
        assert_eq!(number_of("1,000").unwrap(), Some(1_000));
        for wrong in ["abc", "0", "-1", "1+1", "1.5"] {
            let error = number_of(wrong).unwrap_err();
            assert_eq!(
                (error.code, error.field.as_str()),
                (ErrorCode::ErrNotANumber, "filters.number"),
                "{wrong}"
            );
        }
    }

    #[test]
    fn every_wrong_field_is_told_at_once() {
        let filters = RoznamchaFilters {
            number: Some("x".to_owned()),
            ..RoznamchaFilters::default()
        };
        let errors = request(Some("99-99-2026"), &filters, false, d(10)).unwrap_err();
        assert_eq!(
            errors.iter().map(|e| e.field.as_str()).collect::<Vec<_>>(),
            vec!["date", "filters.number"]
        );
    }
}
