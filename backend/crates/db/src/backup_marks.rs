//! What the backup reads from the books to label a copy and to know whether the newest copy is
//! behind (PRD FR-20.3 v1.62, plan 104): the high-water mark and the newest data change. Reads
//! only: the backup writes nothing about itself into the books, so a restore puts back exactly
//! what the copy holds (PRD FR-20.11).

use rusqlite::{Connection, OptionalExtension};

/// The audit rows that change the books: every save writes one (Code Standards S7). Sign-ins,
/// wrong tries, refused saves, prints, day closes and the backup's own rows change no entry, so a
/// day with only these needs no new copy (plan 104 Section 6).
const DATA_CHANGE: &str = "a.action NOT IN ('login', 'login_failed', 'unlock', 'lockout_started', \
     'closed_day_refused', 'partner_code_failed', 'reveal', 'reveal_refused', 'check_failed', \
     'print', 'day_close', 'day_auto_close') \
     AND a.action NOT LIKE '%\\_wrong' ESCAPE '\\' AND a.entity NOT LIKE 'backup%'";

/// The marks of the books at one moment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Marks {
    /// The newest journal entry, 0 when there is none.
    pub journal_id: i64,
    /// The chain hash of that entry. It commits to every entry before it (NFR-SEC-6).
    pub journal_hash: Option<String>,
    /// The newest audit row, 0 when there is none.
    pub audit_id: i64,
    /// The chain hash of that row.
    pub audit_hash: Option<String>,
    /// When the newest audit row was written (UTC text).
    pub audit_at: Option<String>,
    /// The newest audit row that changed the books, 0 when there is none.
    pub data_mark: i64,
    /// When that change was made (UTC text).
    pub data_at: Option<String>,
    /// The latest saved time of any change that changed the books (UTC text). It is later than
    /// `data_at` only when a change was saved while the clock showed a later time.
    pub latest_change_at: Option<String>,
}

/// The marks of the books as `conn` sees them.
///
/// # Errors
/// Any SQLite error.
pub fn marks(conn: &Connection) -> rusqlite::Result<Marks> {
    let newest: Option<(i64, String)> = conn
        .query_row(
            &format!(
                "SELECT a.id, a.at FROM audit_log a WHERE {DATA_CHANGE} ORDER BY a.id DESC LIMIT 1"
            ),
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let newest_row = |sql: &str| -> rusqlite::Result<(i64, Option<String>, Option<String>)> {
        Ok(conn
            .query_row(sql, [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()?
            .unwrap_or((0, None, None)))
    };
    let (journal_id, journal_hash, _) = newest_row(
        "SELECT id, chain_hash, entry_date FROM journal_entries ORDER BY id DESC LIMIT 1",
    )?;
    let (audit_id, audit_hash, audit_at) =
        newest_row("SELECT id, chain_hash, at FROM audit_log ORDER BY id DESC LIMIT 1")?;
    Ok(Marks {
        journal_id,
        journal_hash,
        audit_id,
        audit_hash,
        audit_at,
        data_mark: newest.as_ref().map_or(0, |(id, _)| *id),
        data_at: newest.map(|(_, at)| at),
        latest_change_at: conn.query_row(
            &format!("SELECT MAX(a.at) FROM audit_log a WHERE {DATA_CHANGE}"),
            [],
            |r| r.get(0),
        )?,
    })
}

/// When the newest change that changed the books (the one saved last) was saved.
///
/// # Errors
/// Any SQLite error.
pub fn newest_change_at(conn: &Connection) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        &format!("SELECT a.at FROM audit_log a WHERE {DATA_CHANGE} ORDER BY a.id DESC LIMIT 1"),
        [],
        |r| r.get(0),
    )
    .optional()
}

/// True when the books of `conn` hold the journal entry `journal_id` and the audit row
/// `audit_id` with these chain hashes. Each hash commits to every row before it, so these books
/// then hold everything the books of those two rows held (plan 104 Section 15). An id of 0 means
/// "none" and needs no hash.
///
/// # Errors
/// Any SQLite error.
pub fn holds_rows(
    conn: &Connection,
    journal_id: i64,
    journal_hash: Option<&str>,
    audit_id: i64,
    audit_hash: Option<&str>,
) -> rusqlite::Result<bool> {
    let holds = |sql: &str, id: i64, hash: Option<&str>| -> rusqlite::Result<bool> {
        if id == 0 {
            return Ok(true);
        }
        let Some(hash) = hash else {
            return Ok(false);
        };
        let stored: Option<Option<String>> = conn.query_row(sql, [id], |r| r.get(0)).optional()?;
        Ok(stored.flatten().as_deref() == Some(hash))
    };
    Ok(holds(
        "SELECT chain_hash FROM journal_entries WHERE id = ?1",
        journal_id,
        journal_hash,
    )? && holds(
        "SELECT chain_hash FROM audit_log WHERE id = ?1",
        audit_id,
        audit_hash,
    )?)
}

/// The earliest saved time of a change made later than `at` (UTC text), or `None` when there is
/// none. For a state written before plan 104, which remembers only when its copy was made.
///
/// # Errors
/// Any SQLite error.
pub fn first_change_since(conn: &Connection, at: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        &format!("SELECT MIN(a.at) FROM audit_log a WHERE a.at > ?1 AND {DATA_CHANGE}"),
        [at],
        |r| r.get(0),
    )
}

/// The earliest saved time of a change after the audit row `after`, or `None` when there is none.
/// The earliest time, not the first row: a change saved while the clock showed a later year must
/// not hide the days saved after it.
///
/// # Errors
/// Any SQLite error.
pub fn first_change_after(conn: &Connection, after: i64) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        &format!("SELECT MIN(a.at) FROM audit_log a WHERE a.id > ?1 AND {DATA_CHANGE}"),
        [after],
        |r| r.get(0),
    )
}
