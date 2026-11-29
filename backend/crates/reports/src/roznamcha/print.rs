//! The print data of the روزنامچہ (PRD FR-19.18, FR-19.3, FR-19.13, plan 103): the same reads as
//! the screen, every block of the filter, and every number, date and name written in the print
//! language by the backend. The template writes only the words (types, kinds, headings). The
//! Excel sheet ([`super::excel`]) is made from the same read.
//!
//! It reads any [`Db`], a read-only snapshot of a backup too (`Db::open_read_only`), so the
//! روزنامچہ PDF of the daily readable pack (PRD FR-20.5) is made from the books of the copy it
//! travels with.

use std::collections::HashSet;

use mandi_core::accounts::RecordRef;
use mandi_core::auth::Language;
use mandi_core::bikri::{LotName, lot_label};
use mandi_core::money::Paisa;
use mandi_core::printing::Paper;
use mandi_db::Db;
use mandi_db::rusqlite::{Connection, OptionalExtension, params};

use super::blocks::stamp_of;
use super::model::{
    RoznamchaDayState, RoznamchaEntry, RoznamchaFilters, RoznamchaPrintData, RoznamchaPrintEdited,
    RoznamchaPrintEntry, RoznamchaPrintInput, RoznamchaPrintKindTotal, RoznamchaPrintLine,
    RoznamchaPrintSummary, RoznamchaPrintTypeTotal, RoznamchaSummary,
};
use super::{Request, Selection, blocks_of, request, rules, select};
use crate::error::ReportsError;
use crate::print::load::load_grouping;
use crate::print::{PrintFact, PrintFrameInput, print_frame};
use crate::reports::common::{in_snapshot, load_party, today as today_of};
use crate::reports::ids;
use crate::reports::print_data::{Fmt, PrintOptions, fact};

/// Fluent message IDs of the print (the words are in the Fluent files of the frontend).
pub(super) const TITLE_ID: &str = "print-roznamcha-title";
const DAY_ID: &str = "print-roznamcha-day";
const NUMBER_ID: &str = "print-roznamcha-number";

/// A name with its tag after it, as `displayName` shows it (PRD 10.2).
pub(super) fn named(fmt: &Fmt, record: &RecordRef) -> String {
    let name = fmt.name(&record.name_ur, &record.name_en);
    match &record.tag {
        Some(tag) => format!("{name} {tag}"),
        None => name,
    }
}

/// The separator of a list of names in the print language.
pub(super) fn comma(fmt: &Fmt) -> &'static str {
    match fmt.language {
        Language::Ur => "، ",
        Language::En => ", ",
    }
}

/// "احسان، آم-2" (PRD FR-12.45).
pub(super) fn lot_text(fmt: &Fmt, lot: &LotName) -> String {
    format!(
        "{}{}{}",
        named(fmt, &lot.seller),
        comma(fmt),
        lot_label(&fmt.name(&lot.item.name_ur, &lot.item.name_en), lot.counter)
    )
}

/// The party of the filter as the header names him, with his short code. A چکتا buyer by his own
/// name and phone.
fn party_text(
    conn: &Connection,
    fmt: &Fmt,
    account: i64,
    person: Option<&str>,
) -> Result<String, ReportsError> {
    let mut party = load_party(conn, account)?
        .ok_or_else(|| ReportsError::Data("the filtered account is missing".to_owned()))?;
    if let Some(person) = person {
        let found: Option<(String, String, Option<String>)> = conn
            .query_row(
                "SELECT name_ur, name_en, phone FROM chukta_buyers WHERE person_key = ?1",
                params![person],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        if let Some((name_ur, name_en, phone)) = found {
            (party.name_ur, party.name_en, party.tag, party.phone) =
                (name_ur, name_en, None, phone);
        }
    }
    Ok(fmt.party_text(&party))
}

/// Every block of a day and the header facts, for the print and the Excel sheet.
pub(super) struct Whole {
    pub(super) fmt: Fmt,
    pub(super) asked: Request,
    pub(super) day_state: RoznamchaDayState,
    pub(super) summary: RoznamchaSummary,
    pub(super) entries: Vec<RoznamchaEntry>,
    /// The entries among them that the day's totals do not count (a pair reversed on its day,
    /// listed only with the old versions).
    pub(super) not_counted: HashSet<i64>,
    /// The day, then the party and number filters when set (PRD FR-19.10).
    pub(super) facts: Vec<PrintFact>,
}

/// Reads the whole filtered day in one snapshot, with the formatting of the print language.
///
/// # Errors
/// As [`super::day`], without the page limit.
pub(super) fn read_whole(
    db: &Db,
    date: Option<&str>,
    filters: &RoznamchaFilters,
    show_history: bool,
    language: Language,
    paper: Paper,
) -> Result<Whole, ReportsError> {
    let grouping = db.read(load_grouping)?;
    let fmt = Fmt::new(&PrintOptions {
        language,
        grouping,
        paper,
    });
    let today = today_of(db.clock().now_utc())?;
    let asked = request(date, filters, show_history, today).map_err(ReportsError::Rejected)?;
    let (selection, entries, party) = db.read(|conn| {
        in_snapshot(conn, |conn| {
            let selection = select(conn, &asked)?;
            let all: Vec<&rules::Classified> = selection.shown.iter().collect();
            let entries = blocks_of(conn, &all)?;
            let party = asked
                .account
                .map(|account| party_text(conn, &fmt, account, asked.person.as_deref()))
                .transpose()?;
            Ok::<_, ReportsError>((selection, entries, party))
        })
    })?;
    let Selection {
        day_state,
        summary,
        shown,
        ..
    } = selection;
    let not_counted = shown
        .iter()
        .filter(|c| c.entry.hidden)
        .map(|c| c.entry.id)
        .collect();
    let mut facts = vec![fact(DAY_ID, fmt.style.date(&asked.day.to_iso())?)];
    if let Some(party) = party {
        facts.push(fact(ids::FILTER_PARTY, party));
    }
    if let Some(number) = asked.number {
        facts.push(fact(NUMBER_ID, fmt.style.count(number)));
    }
    Ok(Whole {
        fmt,
        asked,
        day_state,
        summary,
        entries,
        not_counted,
        facts,
    })
}

/// A debit or credit of a line: empty when 0.
fn side_text(fmt: &Fmt, amount: Paisa) -> Result<String, ReportsError> {
    if amount == Paisa::ZERO {
        Ok(String::new())
    } else {
        fmt.style.money(amount)
    }
}

fn entry_of(fmt: &Fmt, block: &RoznamchaEntry) -> Result<RoznamchaPrintEntry, ReportsError> {
    let edited = match &block.edited {
        Some(mark) => Some(RoznamchaPrintEdited {
            date: fmt.style.date(&mark.local_date)?,
            time: mark.local_time.clone(),
            by: (!mark.by.is_empty()).then(|| mark.by.clone()),
            reason: mark.reason.clone(),
        }),
        None => None,
    };
    let shown = i64::try_from(block.refs.parties.len()).unwrap_or(i64::MAX);
    let more = block.refs.party_count.saturating_sub(shown);
    let mut lines = Vec::with_capacity(block.lines.len());
    for line in &block.lines {
        lines.push(RoznamchaPrintLine {
            code: line.account.code.clone(),
            name: named(fmt, &line.account),
            narration: line.narration.clone(),
            dr: side_text(fmt, line.dr_paisa)?,
            cr: side_text(fmt, line.cr_paisa)?,
        });
    }
    let one = |record: &Option<RecordRef>| record.as_ref().map(|r| named(fmt, r));
    // The Pakistan date and time of the save, worked out the one way the edit marks are.
    let saved = stamp_of(&block.saved_at, None, 0, None)?;
    Ok(RoznamchaPrintEntry {
        entry_type: block.entry_type,
        kind: block.kind,
        number: block.number.map(|n| fmt.style.count(n)),
        saved_date: fmt.style.date(&saved.local_date)?,
        saved_time: saved.local_time,
        status: block.status,
        is_cancelled: block.is_cancelled,
        edited,
        parties: block.refs.parties.iter().map(|p| named(fmt, p)).collect(),
        more_parties: (more > 0).then(|| fmt.style.count(more)),
        partner: one(&block.refs.partner),
        expense_head: one(&block.refs.expense_head),
        garden: one(&block.refs.garden),
        trip: one(&block.refs.trip),
        lots: block.lots.iter().map(|l| lot_text(fmt, l)).collect(),
        narration: block.narration.clone(),
        lines,
        dr_total: fmt.style.money(block.dr_total_paisa)?,
        cr_total: fmt.style.money(block.cr_total_paisa)?,
    })
}

fn summary_of(
    fmt: &Fmt,
    summary: &RoznamchaSummary,
) -> Result<RoznamchaPrintSummary, ReportsError> {
    let money = |amount: Paisa| fmt.style.money(amount);
    let mut by_type = Vec::with_capacity(summary.by_type.len());
    for group in &summary.by_type {
        let mut kinds = Vec::with_capacity(group.kinds.len());
        for kind in &group.kinds {
            kinds.push(RoznamchaPrintKindTotal {
                kind: kind.kind,
                count: fmt.style.count(kind.count),
                total: money(kind.total_paisa)?,
            });
        }
        by_type.push(RoznamchaPrintTypeTotal {
            entry_type: group.entry_type,
            count: fmt.style.count(group.count),
            total: money(group.total_paisa)?,
            kinds,
        });
    }
    Ok(RoznamchaPrintSummary {
        cash_start: money(summary.cash_start_paisa)?,
        cash_in: money(summary.cash_in_paisa)?,
        cash_out: money(summary.cash_out_paisa)?,
        cash_end: money(summary.cash_end_paisa)?,
        entry_count: fmt.style.count(summary.entry_count),
        dr_total: money(summary.dr_total_paisa)?,
        cr_total: money(summary.cr_total_paisa)?,
        balanced: summary.balanced,
        by_type,
    })
}

/// The print of the روزنامچہ of a day: every block of the filter, formatted.
///
/// # Errors
/// As [`super::day`], without the page limit.
pub fn print_data(
    db: &Db,
    input: &RoznamchaPrintInput,
) -> Result<RoznamchaPrintData, ReportsError> {
    let paper = input.paper.unwrap_or(Paper::A4);
    let whole = read_whole(
        db,
        input.date.as_deref(),
        &input.filters,
        input.show_history,
        input.language,
        paper,
    )?;
    let fmt = &whole.fmt;
    let date_iso = whole.asked.day.to_iso();
    let frame = print_frame(
        db,
        &PrintFrameInput {
            language: input.language,
            title_id: TITLE_ID.to_owned(),
            facts: whole.facts.clone(),
        },
    )?;
    Ok(RoznamchaPrintData {
        frame,
        paper,
        date: fmt.style.date(&date_iso)?,
        date_iso,
        day_state: whole.day_state,
        entry_type: whole.asked.entry_type,
        show_history: whole.asked.show_history,
        summary: summary_of(fmt, &whole.summary)?,
        entries: whole
            .entries
            .iter()
            .map(|block| entry_of(fmt, block))
            .collect::<Result<Vec<_>, _>>()?,
    })
}
