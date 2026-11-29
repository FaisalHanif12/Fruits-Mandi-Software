//! The reads of the روزنامچہ page (PRD FR-19.18, plan 103). Posted rows only (PRD FR-6.1); the
//! rules are in the other files of the module.
//!
//! The day's entries come from one query that walks the day index, so the cost grows with the
//! entries of the day, not with the years of books (NFR-SPD-24). Money is only `SUM()` of the
//! `INTEGER` paisa columns of each entry's lines; Rust adds those with checked maths. The details
//! of a block (lines, names, lot names, the edit mark) are read for the page only.

use std::collections::{HashMap, HashSet};

use mandi_core::accounts::RecordRef;
use mandi_core::bikri::LotName;
use mandi_db::rusqlite::types::Value;
use mandi_db::rusqlite::{Connection, OptionalExtension, params, params_from_iter};

use crate::error::ReportsError;
use crate::reports::business::sheet::activity::SAME_DAY_PAIR;
use crate::reports::common::{IN_CHUNK, placeholders};

/// One posted entry of the day, with what names its kind and the sums of its lines.
#[derive(Debug, Clone)]
pub(super) struct DayEntry {
    pub(super) id: i64,
    pub(super) saved_at: String,
    pub(super) saved_by: Option<i64>,
    /// The posting type; a reversal stands for the type of the entry it reverses.
    pub(super) base_type: String,
    pub(super) source_type: String,
    pub(super) source_id: i64,
    pub(super) reverses: Option<i64>,
    /// Set on a posting that an edit made to replace another (migration 0005).
    pub(super) order_key: Option<i64>,
    /// Half of a pair reversed on its own day ([`SAME_DAY_PAIR`]).
    pub(super) hidden: bool,
    /// A posted reversal of this entry exists.
    pub(super) reversed: bool,
    pub(super) narration: Option<String>,
    pub(super) number: Option<i64>,
    /// A payment typed as a پیشگی to a buyer (`vouchers.entered_as`).
    pub(super) peshgi: bool,
    pub(super) voucher_reason: Option<String>,
    /// The kind of a trip or garden entry (`cost`, `installment`, `refund` ...).
    pub(super) venture_entry_kind: Option<String>,
    /// `trip` or `garden`.
    pub(super) venture_kind: Option<String>,
    /// The trip or garden of a trip or garden entry or a purchase.
    pub(super) venture_id: Option<i64>,
    /// The record the entry came from is cancelled now.
    pub(super) cancelled: bool,
    /// A line of the entry is on a buyer account.
    pub(super) to_buyer: bool,
    pub(super) dr_paisa: i64,
    pub(super) cr_paisa: i64,
}

/// The query of [`day_entries`], public for the query plan test (Code Standards B18).
pub(super) fn day_entries_sql() -> String {
    let (venture_kind, venture_id) = (
        mandi_db::row_source_sql::VENTURE_KIND,
        mandi_db::row_source_sql::VENTURE_ID,
    );
    format!(
        "SELECT e.id, e.created_at, e.created_by, COALESCE(orig.posting_type, e.posting_type),
                e.source_type, e.source_id, e.reverses_entry_id, e.order_key,
                ({SAME_DAY_PAIR}),
                EXISTS (SELECT 1 FROM journal_entries rv
                         WHERE rv.reverses_entry_id = e.id AND rv.status = 'posted'),
                e.narration,
                CASE e.source_type
                    WHEN 'bikri' THEN b.number
                    WHEN 'voucher' THEN v.number
                    WHEN 'purchase' THEN pu.number
                    WHEN 'venture' THEN vn.number
                    WHEN 'fruit' THEN ft.number
                END,
                v.entered_as IS 'advance', v.reason, vn.kind, {venture_kind},
                COALESCE({venture_id}, pu.venture_id),
                COALESCE(b.status, v.status, pu.status, vn.status, ft.status) IS 'cancelled',
                EXISTS (SELECT 1 FROM journal_lines bl JOIN accounts ba ON ba.id = bl.account_id
                         WHERE bl.entry_id = e.id AND ba.party_type = 'buyer'),
                (SELECT COALESCE(SUM(l.dr_paisa), 0) FROM journal_lines l WHERE l.entry_id = e.id),
                (SELECT COALESCE(SUM(l.cr_paisa), 0) FROM journal_lines l WHERE l.entry_id = e.id)
         FROM journal_entries e INDEXED BY idx_journal_entries_entry_date
         LEFT JOIN journal_entries orig ON orig.id = e.reverses_entry_id
         LEFT JOIN bikri_entries b ON e.source_type = 'bikri' AND b.id = e.source_id
         LEFT JOIN vouchers v ON e.source_type = 'voucher' AND v.id = e.source_id
         LEFT JOIN purchases pu ON e.source_type = 'purchase' AND pu.id = e.source_id
         LEFT JOIN venture_entries vn ON e.source_type = 'venture' AND vn.id = e.source_id
         LEFT JOIN fruit_takes ft ON e.source_type = 'fruit' AND ft.id = e.source_id
         WHERE e.entry_date = ?1 AND e.status = 'posted'
           AND (?2 IS NULL OR EXISTS (SELECT 1 FROM journal_lines pl
                 WHERE pl.entry_id = e.id AND pl.account_id = ?2
                   AND (?3 IS NULL OR pl.chukta_person_key = ?3)))
         ORDER BY e.id"
    )
}

/// Every posted entry of the day, in the order it was saved. With `account`, only the entries with
/// a line on it (with `person`, only that چکتا buyer's lines on it).
///
/// # Errors
/// A database error.
pub(super) fn day_entries(
    conn: &Connection,
    day: &str,
    account: Option<i64>,
    person: Option<&str>,
) -> Result<Vec<DayEntry>, ReportsError> {
    let mut statement = conn.prepare(&day_entries_sql())?;
    let rows = statement
        .query_map(params![day, account, person], |r| {
            Ok(DayEntry {
                id: r.get(0)?,
                saved_at: r.get(1)?,
                saved_by: r.get(2)?,
                base_type: r.get(3)?,
                source_type: r.get(4)?,
                source_id: r.get(5)?,
                reverses: r.get(6)?,
                order_key: r.get(7)?,
                hidden: r.get(8)?,
                reversed: r.get(9)?,
                narration: r.get(10)?,
                number: r.get(11)?,
                peshgi: r.get::<_, Option<bool>>(12)?.unwrap_or(false),
                voucher_reason: r.get(13)?,
                venture_entry_kind: r.get(14)?,
                venture_kind: r.get(15)?,
                venture_id: r.get(16)?,
                cancelled: r.get::<_, Option<bool>>(17)?.unwrap_or(false),
                to_buyer: r.get(18)?,
                dr_paisa: r.get(19)?,
                cr_paisa: r.get(20)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// The debits and credits of the cash account on a day, leaving out the pairs reversed on their
/// own day ([`SAME_DAY_PAIR`]), so the cash in and out are those of the blocks that show without
/// the old versions.
///
/// # Errors
/// A database error.
pub(super) fn day_cash(
    conn: &Connection,
    cash: i64,
    day: &str,
) -> Result<(i64, i64), ReportsError> {
    Ok(conn.query_row(
        &format!(
            "SELECT COALESCE(SUM(l.dr_paisa), 0), COALESCE(SUM(l.cr_paisa), 0)
             FROM journal_entries e INDEXED BY idx_journal_entries_entry_date
             JOIN journal_lines l ON l.entry_id = e.id AND l.account_id = ?2
             WHERE e.entry_date = ?1 AND e.status = 'posted' AND NOT ({SAME_DAY_PAIR})"
        ),
        params![day, cash],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

/// The account of the party filter by its names, or `None` if there is no such account. With a
/// چکتا buyer's key, his own names (and no tag) with the account's code.
///
/// # Errors
/// A database error.
pub(super) fn filtered_party(
    conn: &Connection,
    account: i64,
    person: Option<&str>,
) -> Result<Option<RecordRef>, ReportsError> {
    Ok(conn
        .query_row(
            "SELECT a.id, a.code, COALESCE(c.name_ur, a.name_ur), COALESCE(c.name_en, a.name_en),
                    CASE WHEN c.person_key IS NULL THEN a.tag END
             FROM accounts a LEFT JOIN chukta_buyers c ON c.person_key = ?2
             WHERE a.id = ?1",
            params![account, person],
            |r| {
                Ok(RecordRef {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    name_ur: r.get(2)?,
                    name_en: r.get(3)?,
                    tag: r.get(4)?,
                })
            },
        )
        .optional()?)
}

/// The day of the first posted entry in the books, or `None` when there is none.
///
/// # Errors
/// A database error.
pub(super) fn first_entry_date(conn: &Connection) -> Result<Option<String>, ReportsError> {
    Ok(conn
        .query_row(
            "SELECT entry_date FROM journal_entries INDEXED BY idx_journal_entries_entry_date
             WHERE status = 'posted' ORDER BY entry_date LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?)
}

fn ints(ids: &[i64]) -> Vec<Value> {
    ids.iter().map(|id| Value::Integer(*id)).collect()
}

/// The narration typed on a line, by `(entry, line)`; only lines that have one.
///
/// # Errors
/// A database error.
pub(super) fn line_narrations(
    conn: &Connection,
    entry_ids: &[i64],
) -> Result<HashMap<(i64, i64), String>, ReportsError> {
    let mut out = HashMap::new();
    for chunk in entry_ids.chunks(IN_CHUNK) {
        let sql = format!(
            "SELECT entry_id, line_no, narration FROM journal_lines
             WHERE entry_id IN ({}) AND narration IS NOT NULL AND trim(narration) <> ''",
            placeholders(chunk.len())
        );
        let mut statement = conn.prepare(&sql)?;
        let rows = statement.query_map(params_from_iter(chunk.iter()), |r| {
            Ok(((r.get(0)?, r.get(1)?), r.get::<_, String>(2)?))
        })?;
        for row in rows {
            let (key, text) = row?;
            out.insert(key, text);
        }
    }
    Ok(out)
}

/// A trip or garden by id: its kind, number and names.
#[derive(Debug, Clone)]
pub(super) struct Venture {
    pub(super) id: i64,
    pub(super) kind: String,
    pub(super) number: i64,
    pub(super) name_ur: String,
    pub(super) name_en: String,
}

/// The trips and gardens of these ids.
///
/// # Errors
/// A database error.
pub(super) fn ventures(
    conn: &Connection,
    ids: &[i64],
) -> Result<HashMap<i64, Venture>, ReportsError> {
    let mut out = HashMap::new();
    for chunk in ids.chunks(IN_CHUNK) {
        let sql = format!(
            "SELECT id, kind, number, name_ur, name_en FROM ventures WHERE id IN ({})",
            placeholders(chunk.len())
        );
        let mut statement = conn.prepare(&sql)?;
        let rows = statement.query_map(params_from_iter(chunk.iter()), |r| {
            Ok(Venture {
                id: r.get(0)?,
                kind: r.get(1)?,
                number: r.get(2)?,
                name_ur: r.get(3)?,
                name_en: r.get(4)?,
            })
        })?;
        for row in rows {
            let venture = row?;
            out.insert(venture.id, venture);
        }
    }
    Ok(out)
}

/// Each partner by the account of his gardens, trips and fruit (0604), so a پھل block names him.
///
/// # Errors
/// A database error.
pub(super) fn partners_by_venture_account(
    conn: &Connection,
) -> Result<HashMap<i64, RecordRef>, ReportsError> {
    let mut statement = conn.prepare(
        "SELECT venture_account_id, id, name_ur, name_en FROM partners
         WHERE venture_account_id IS NOT NULL",
    )?;
    let rows = statement.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            RecordRef {
                id: r.get(1)?,
                code: String::new(),
                name_ur: r.get(2)?,
                name_en: r.get(3)?,
                tag: None,
            },
        ))
    })?;
    Ok(rows.collect::<Result<HashMap<_, _>, _>>()?)
}

/// The lot names of بکری postings (PRD FR-12.45), by the posting, in lot order. `postings` are
/// `(posting id, بکری id)`. A lot belongs to a posting when the posting has one of its sale lines,
/// or is the posting the lot was first saved in (a lot with no line yet).
///
/// # Errors
/// A database error.
pub(super) fn lot_names(
    conn: &Connection,
    postings: &[(i64, i64)],
) -> Result<HashMap<i64, Vec<LotName>>, ReportsError> {
    let mut out: HashMap<i64, Vec<LotName>> = HashMap::new();
    for chunk in postings.chunks(IN_CHUNK) {
        let marks = placeholders(chunk.len());
        let sql = format!(
            "SELECT x.entry_id, l.id, l.lot_counter,
                    sa.id, sa.code, COALESCE(l.chukta_name_ur, sa.name_ur),
                    COALESCE(l.chukta_name_en, sa.name_en), sa.tag,
                    i.id, i.code, i.name_ur, i.name_en
             FROM (SELECT s.journal_entry_id AS entry_id, s.lot_id AS lot_id FROM bikri_sales s
                    WHERE s.journal_entry_id IN ({marks})
                   UNION
                   SELECT f.first_entry_id, f.id FROM bikri_lots f
                    WHERE f.bikri_id IN ({marks}) AND f.first_entry_id IN ({marks})) x
             JOIN bikri_lots l ON l.id = x.lot_id
             JOIN accounts sa ON sa.id = l.seller_account_id
             JOIN items i ON i.id = l.item_id
             ORDER BY x.entry_id, l.lot_no, l.id"
        );
        let entries: Vec<i64> = chunk.iter().map(|p| p.0).collect();
        let bikris: Vec<i64> = chunk.iter().map(|p| p.1).collect();
        let mut args = ints(&entries);
        args.extend(ints(&bikris));
        args.extend(ints(&entries));
        let mut statement = conn.prepare(&sql)?;
        let rows = statement.query_map(params_from_iter(args.iter()), |r| {
            Ok((
                r.get::<_, i64>(0)?,
                LotName {
                    lot_id: r.get(1)?,
                    seller: RecordRef {
                        id: r.get(3)?,
                        code: r.get(4)?,
                        name_ur: r.get(5)?,
                        name_en: r.get(6)?,
                        tag: r.get(7)?,
                    },
                    item: RecordRef {
                        id: r.get(8)?,
                        code: r.get(9)?,
                        name_ur: r.get(10)?,
                        name_en: r.get(11)?,
                        tag: None,
                    },
                    counter: r.get(2)?,
                },
            ))
        })?;
        for row in rows {
            let (entry_id, lot) = row?;
            out.entry(entry_id).or_default().push(lot);
        }
    }
    Ok(out)
}

/// For each of these sources, the ids of its posted entries that were reversed: the older
/// versions an edit replaced. Read for one source type at a time.
///
/// # Errors
/// A database error.
pub(super) fn reversed_versions(
    conn: &Connection,
    source_type: &str,
    source_ids: &[i64],
) -> Result<HashMap<i64, HashSet<i64>>, ReportsError> {
    let mut out: HashMap<i64, HashSet<i64>> = HashMap::new();
    for chunk in source_ids.chunks(IN_CHUNK) {
        let sql = format!(
            "SELECT o.source_id, o.id FROM journal_entries o INDEXED BY idx_journal_entries_source
             WHERE o.source_type = ? AND o.source_id IN ({}) AND o.status = 'posted'
               AND EXISTS (SELECT 1 FROM journal_entries r
                            WHERE r.reverses_entry_id = o.id AND r.status = 'posted')",
            placeholders(chunk.len())
        );
        let mut args = vec![Value::Text(source_type.to_owned())];
        args.extend(ints(chunk));
        let mut statement = conn.prepare(&sql)?;
        let rows = statement.query_map(params_from_iter(args.iter()), |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })?;
        for row in rows {
            let (source_id, entry_id) = row?;
            out.entry(source_id).or_default().insert(entry_id);
        }
    }
    Ok(out)
}

/// The display names of these users (the user name when there is no display name).
///
/// # Errors
/// A database error.
pub(super) fn user_names(
    conn: &Connection,
    ids: &[i64],
) -> Result<HashMap<i64, String>, ReportsError> {
    let mut out = HashMap::new();
    for chunk in ids.chunks(IN_CHUNK) {
        let sql = format!(
            "SELECT id, COALESCE(NULLIF(display_name, ''), username) FROM users WHERE id IN ({})",
            placeholders(chunk.len())
        );
        let mut statement = conn.prepare(&sql)?;
        let rows = statement.query_map(params_from_iter(chunk.iter()), |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (id, name) = row?;
            out.insert(id, name);
        }
    }
    Ok(out)
}
