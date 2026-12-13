//! The draft rows of the question panel's entry cards (PRD FR-7.94, plan 113 rule W13, T2): the
//! engine opens one row for each card, and the panel ends it when the Owner leaves the card or it
//! times out. The save of a card ends its own draft as `saved` in its transaction
//! (`origin::claim`), never through here.
//!
//! No amount is stored. A row changes once, from `open` to a final outcome.
//!
//! Example: the card of a وصولی opens with [`open`] (`d-1`, action `receipt`, mode `new`); the Owner
//! presses "رہنے دیں" and the panel calls [`close`] with `left`.

use mandi_db::DbError;
use mandi_db::assistant_drafts::{self as repo, DraftRow, NewDraft};
use mandi_domain::core::error::ErrorCode;
use mandi_domain::core::origin::{DRAFT_ID_FIELD, draft_id_is_valid};

use crate::context::Context;
use crate::error::ServiceError;

/// A card to open.
#[derive(Debug, Clone)]
pub struct OpenDraft<'a> {
    /// The id the card carries (1 to 64 of `A-Z a-z 0-9 - _`).
    pub draft_id: &'a str,
    /// The conversation of the panel.
    pub conversation_id: &'a str,
    /// The action word of the catalogue.
    pub action: &'a str,
    /// `new` or `edit`.
    pub mode: &'a str,
    /// The kind of record an edit changes (audit entity word), for an edit.
    pub entity: Option<&'a str>,
    /// The id of the record an edit changes.
    pub entity_id: Option<i64>,
}

fn user_id(ctx: &Context) -> Option<i64> {
    ctx.session_snapshot().map(|session| session.user_id)
}

/// Opens a draft row. The id is never reused.
///
/// # Errors
/// `ERR_FORMAT_INVALID` on `origin.draft_id` for an id the table would refuse; `ServiceError::Db`
/// (a repeated id fails the table's unique index).
pub fn open(ctx: &Context, draft: &OpenDraft<'_>) -> Result<(), ServiceError> {
    if !draft_id_is_valid(draft.draft_id) {
        return Err(ServiceError::reject_field(
            ErrorCode::ErrFormatInvalid,
            DRAFT_ID_FIELD,
        ));
    }
    let now = ctx.now_text();
    let user = user_id(ctx);
    ctx.db.write(|tx| {
        repo::insert(
            tx,
            &NewDraft {
                draft_id: draft.draft_id,
                conversation_id: draft.conversation_id,
                action: draft.action,
                mode: draft.mode,
                entity: draft.entity,
                entity_id: draft.entity_id,
                created_by: user,
            },
            &now,
        )
        .map_err(DbError::from)?;
        Ok(())
    })
}

/// One draft row, or `None`.
///
/// # Errors
/// `ServiceError::Db`.
pub fn get(ctx: &Context, draft_id: &str) -> Result<Option<DraftRow>, ServiceError> {
    ctx.db.read(|conn| {
        repo::get(conn, draft_id)
            .map_err(DbError::from)
            .map_err(Into::into)
    })
}

/// The record the newest new card of a conversation saved: its kind word and id.
///
/// # Errors
/// `ServiceError::Db`.
pub fn last_saved(
    ctx: &Context,
    conversation_id: &str,
) -> Result<Option<(String, i64)>, ServiceError> {
    ctx.db.read(|conn| {
        repo::last_saved(conn, conversation_id)
            .map_err(DbError::from)
            .map_err(Into::into)
    })
}

/// The action word of a card that still asks whether it is a new entry or a change of a saved one
/// (plan 114 E6). No save takes a draft under this word (`origin::claim`).
pub const ASKING_ACTION: &str = "asking";

/// Changes the action of an open draft (the Owner picked another `kind` on a shared card).
///
/// # Errors
/// `ERR_DRAFT_NOT_FOUND` / `ERR_DRAFT_NOT_OPEN` on `draft_id`.
pub fn set_action(ctx: &Context, draft_id: &str, action: &str) -> Result<(), ServiceError> {
    let now = ctx.now_text();
    let user = user_id(ctx);
    ctx.db.write(|tx| {
        let row = repo::get(tx, draft_id).map_err(DbError::from)?;
        let refuse = |code| ServiceError::reject_field(code, "draft_id");
        match row {
            None => return Err(refuse(ErrorCode::ErrDraftNotFound)),
            Some(row) if row.outcome != "open" => return Err(refuse(ErrorCode::ErrDraftNotOpen)),
            Some(_) => {}
        }
        repo::set_action(tx, draft_id, action, &now, user).map_err(DbError::from)?;
        Ok(())
    })
}

/// Ends every open draft as `expired`. Called on logout, on the idle lock and at app start, so a card
/// of an earlier time is never answered or saved (PRD FR-7.73, plan 113 state S14). A failure is
/// not an error of the sign-out: the draft row also says `open` only until the next read of it.
///
/// # Errors
/// `ServiceError::Db`.
pub fn expire_all_open(ctx: &Context) -> Result<usize, ServiceError> {
    let now = ctx.now_text();
    let user = user_id(ctx);
    ctx.db.write(|tx| {
        repo::expire_all_open(tx, &now, user)
            .map_err(DbError::from)
            .map_err(Into::into)
    })
}

/// Ends an open draft as `left`, `expired` or `failed`.
///
/// # Errors
/// `ERR_DRAFT_NOT_FOUND` for an unknown id; `ERR_DRAFT_NOT_OPEN` when it has ended already (a saved
/// draft is never changed), both on `draft_id`.
pub fn close(ctx: &Context, draft_id: &str, outcome: &str) -> Result<(), ServiceError> {
    let now = ctx.now_text();
    let user = user_id(ctx);
    ctx.db.write(|tx| {
        let row = repo::get(tx, draft_id).map_err(DbError::from)?;
        let refuse = |code| ServiceError::reject_field(code, "draft_id");
        match row {
            None => return Err(refuse(ErrorCode::ErrDraftNotFound)),
            Some(row) if row.outcome != "open" => return Err(refuse(ErrorCode::ErrDraftNotOpen)),
            Some(_) => {}
        }
        let changed = repo::close(tx, draft_id, outcome, &now, user).map_err(DbError::from)?;
        if changed == 0 {
            return Err(refuse(ErrorCode::ErrDraftNotOpen));
        }
        Ok(())
    })
}
