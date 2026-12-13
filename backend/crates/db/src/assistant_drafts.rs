//! The drafts of the question panel's entry cards (PRD FR-7.94, plan 113 rule W13, Architecture 15.3,
//! migration 0032). One row for each card the assistant opens. A card saves ONCE: the save that the
//! Owner's press runs marks its draft `saved` in its own transaction, and a second press finds the
//! draft already `saved` and is refused.
//!
//! A row changes once: `open` to a final outcome (`saved`, `left`, `expired`, `failed`). The triggers
//! of the table refuse anything else. No amount is stored.
//!
//! Every statement uses parameters (Code Standards B14).
//!
//! Example: the engine opens a card with [`insert`]; the save of that card calls [`mark_saved`] inside
//! its transaction; a later [`get`] shows `outcome = "saved"` and the entry it saved.

use rusqlite::{Connection, OptionalExtension, params};

/// A draft to open.
#[derive(Debug, Clone)]
pub struct NewDraft<'a> {
    /// The id the card carries: 1 to 64 of letters, digits, `-` and `_`.
    pub draft_id: &'a str,
    /// The conversation of the panel.
    pub conversation_id: &'a str,
    /// The action word of the catalogue, for example `receipt` or `capital_in`.
    pub action: &'a str,
    /// `new` or `edit`.
    pub mode: &'a str,
    /// The kind of record an edit changes (the audit entity word). None for a new entry.
    pub entity: Option<&'a str>,
    /// The id of the record an edit changes. None for a new entry.
    pub entity_id: Option<i64>,
    /// The user who opened it.
    pub created_by: Option<i64>,
}

/// A stored draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftRow {
    /// The draft id.
    pub draft_id: String,
    /// The conversation of the panel.
    pub conversation_id: String,
    /// The action word.
    pub action: String,
    /// `new` or `edit`.
    pub mode: String,
    /// `open`, `saved`, `left`, `expired` or `failed`.
    pub outcome: String,
    /// The kind of record the entry is (an edit's target, or what a new draft saved).
    pub entity: Option<String>,
    /// The id of that record.
    pub entity_id: Option<i64>,
    /// When it was saved, UTC. Only when `outcome` is `saved`.
    pub saved_at: Option<String>,
    /// When the card was opened, UTC.
    pub created_at: String,
}

/// Opens a draft. The draft id is never reused: a repeated id fails (the table refuses it).
///
/// # Errors
/// Any SQLite error. A draft id that is not 1 to 64 characters, a mode that is not `new` or `edit`,
/// or an entity without its id fails a CHECK of the table.
pub fn insert(conn: &Connection, draft: &NewDraft<'_>, now: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO assistant_drafts (created_at, created_by, updated_at, updated_by, draft_id,
             conversation_id, action, mode, entity, entity_id)
         VALUES (?1, ?2, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            now,
            draft.created_by,
            draft.draft_id,
            draft.conversation_id,
            draft.action,
            draft.mode,
            draft.entity,
            draft.entity_id
        ],
    )?;
    Ok(())
}

const COLUMNS: &str =
    "draft_id, conversation_id, action, mode, outcome, entity, entity_id, saved_at,
    created_at";

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<DraftRow> {
    Ok(DraftRow {
        draft_id: r.get(0)?,
        conversation_id: r.get(1)?,
        action: r.get(2)?,
        mode: r.get(3)?,
        outcome: r.get(4)?,
        entity: r.get(5)?,
        entity_id: r.get(6)?,
        saved_at: r.get(7)?,
        created_at: r.get(8)?,
    })
}

/// One draft by its id, or None.
///
/// # Errors
/// Any SQLite error.
pub fn get(conn: &Connection, draft_id: &str) -> rusqlite::Result<Option<DraftRow>> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM assistant_drafts WHERE draft_id = ?1"),
        [draft_id],
        row,
    )
    .optional()
}

/// The newest audit id, used to find the audit rows a save writes after this point.
///
/// # Errors
/// Any SQLite error.
pub fn last_audit_id(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("SELECT COALESCE(MAX(id), 0) FROM audit_log", [], |r| {
        r.get(0)
    })
}

/// The record a save of this draft changed, found in the audit rows it wrote after `after_audit_id`:
/// the newest row that carries the draft id and names a record (the audit row of the day, written for
/// a late save, names no entry). None when the save wrote no such row.
///
/// # Errors
/// Any SQLite error.
pub fn saved_entity(
    conn: &Connection,
    draft_id: &str,
    after_audit_id: i64,
) -> rusqlite::Result<Option<(String, i64)>> {
    conn.query_row(
        "SELECT entity, entity_id FROM audit_log
         WHERE id > ?1 AND entity <> 'day' AND entity_id IS NOT NULL
           AND json_extract(new_json, '$.draft_id') = ?2
         ORDER BY id DESC LIMIT 1",
        params![after_audit_id, draft_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

/// The record the newest new card of a conversation saved, as its kind word and id. None when the
/// conversation saved no new entry.
///
/// # Errors
/// Any SQLite error.
pub fn last_saved(
    conn: &Connection,
    conversation_id: &str,
) -> rusqlite::Result<Option<(String, i64)>> {
    conn.query_row(
        "SELECT entity, entity_id FROM assistant_drafts
         WHERE conversation_id = ?1 AND outcome = 'saved' AND mode = 'new'
           AND entity IS NOT NULL AND entity_id IS NOT NULL
         ORDER BY saved_at DESC, id DESC LIMIT 1",
        [conversation_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

/// Marks an open draft saved, with the record it saved when it is a new entry (an edit keeps the
/// entry it was opened for). Returns how many rows changed: 0 when the draft is not open.
///
/// # Errors
/// Any SQLite error.
pub fn mark_saved(
    conn: &Connection,
    draft_id: &str,
    entity: Option<(&str, i64)>,
    now: &str,
    user: Option<i64>,
) -> rusqlite::Result<usize> {
    let (entity, entity_id) = entity.map_or((None, None), |(e, id)| (Some(e), Some(id)));
    conn.execute(
        "UPDATE assistant_drafts
         SET outcome = 'saved', saved_at = ?2, updated_at = ?2, updated_by = ?3, version = version + 1,
             entity = COALESCE(entity, ?4), entity_id = COALESCE(entity_id, ?5)
         WHERE draft_id = ?1 AND outcome = 'open'",
        params![draft_id, now, user, entity, entity_id],
    )
}

/// Ends every open draft as `expired`: the Owner logged out, the app locked or it started again, so no
/// card of an earlier time can be answered or saved (PRD FR-7.73, plan 113 state S14). Returns how
/// many drafts ended. A saved or left draft never changes.
///
/// # Errors
/// Any SQLite error.
pub fn expire_all_open(conn: &Connection, now: &str, user: Option<i64>) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE assistant_drafts
         SET outcome = 'expired', updated_at = ?1, updated_by = ?2, version = version + 1
         WHERE outcome = 'open'",
        params![now, user],
    )
}

/// Changes the action of an open draft: the Owner picked another `kind` on a card that several
/// types share (the خرچہ types, PRD FR-7.67). The id stays. Returns how many rows changed: 0 when
/// the draft is not open.
///
/// # Errors
/// Any SQLite error.
pub fn set_action(
    conn: &Connection,
    draft_id: &str,
    action: &str,
    now: &str,
    user: Option<i64>,
) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE assistant_drafts
         SET action = ?2, updated_at = ?3, updated_by = ?4, version = version + 1
         WHERE draft_id = ?1 AND outcome = 'open'",
        params![draft_id, action, now, user],
    )
}

/// Ends an open draft without a save: `left` (the Owner closed the card), `expired` or `failed`.
/// Returns how many rows changed: 0 when the draft is not open, so a saved draft never changes.
///
/// # Errors
/// Any SQLite error. An outcome other than `left`, `expired` or `failed` fails here with a SQLite
/// error: use [`mark_saved`] for `saved`.
pub fn close(
    conn: &Connection,
    draft_id: &str,
    outcome: &str,
    now: &str,
    user: Option<i64>,
) -> rusqlite::Result<usize> {
    if !matches!(outcome, "left" | "expired" | "failed") {
        return Err(rusqlite::Error::InvalidParameterName(format!(
            "a draft cannot be closed as {outcome}"
        )));
    }
    conn.execute(
        "UPDATE assistant_drafts
         SET outcome = ?2, updated_at = ?3, updated_by = ?4, version = version + 1
         WHERE draft_id = ?1 AND outcome = 'open'",
        params![draft_id, outcome, now, user],
    )
}
