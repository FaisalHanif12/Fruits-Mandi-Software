//! The shop hours as stored (PRD FR-21.5, plan 102). The opening time is the `opening_time`
//! setting; the closing time lives in the `backup` settings, which the Day group and the backup
//! screen share.

use rusqlite::{Connection, OptionalExtension};

/// The stored opening and closing times, `HH:MM`. `None` for one never saved: the caller uses the
/// default (05:00 and 21:00).
///
/// # Errors
/// Any SQLite error.
pub fn stored_times(conn: &Connection) -> rusqlite::Result<(Option<String>, Option<String>)> {
    let read = |sql: &str| -> rusqlite::Result<Option<String>> {
        Ok(conn
            .query_row(sql, [], |r| r.get::<_, Option<String>>(0))
            .optional()?
            .flatten())
    };
    Ok((
        read("SELECT json_extract(value_json, '$') FROM settings WHERE key = 'opening_time'")?,
        read(
            "SELECT json_extract(value_json, '$.closing_time') FROM settings WHERE key = 'backup'",
        )?,
    ))
}
