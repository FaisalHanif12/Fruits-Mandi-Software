//! The origin of the save or edit running on this thread (PRD FR-7.94 to FR-7.96, plan 113 rules W1,
//! W2, W5, W6, W12, W13).
//!
//! A command that saves or edits an entry takes the optional argument `origin` (see
//! `mandi_domain::core::origin`). It puts the origin in scope with [`enter`] for the one call, the
//! way `hours::enter` does for the late-save pass: a command body runs on one thread from start to
//! end, so no other command can see it.
//!
//! What a save from the question panel (`Origin::Assistant`) goes through:
//!
//! - [`enter`] reads the draft (`assistant_drafts`): it must exist and be open, else
//!   `ERR_DRAFT_NOT_FOUND`, `ERR_DRAFT_NOT_OPEN` or `ERR_DRAFT_ALREADY_SAVED` on `origin.draft_id`.
//!   For a draft of an edit it also checks the proof of rule W5: the reason and the Owner's sign, on
//!   any day (`ERR_REASON_REQUIRED` on `reason`, `ERR_SIGN_REQUIRED` and `ERR_SIGN_WRONG` on `sign`;
//!   a wrong sign writes the audit row `assistant_edit_sign_wrong` and changes nothing), and for a
//!   سرمایہ edit the partner unlock (rule W6, `ERR_PARTNER_LOCKED`). A proof that passes counts as
//!   the late-save pass of the shop hours, like a signed edit on a screen (PRD FR-21.5).
//! - [`claim`] runs inside the transaction of the save (the shop-hours guard `hours::gate` calls it,
//!   and so do the few saves that have no such guard). It checks the draft again and registers the
//!   step that marks it `saved`, with the record it changed, in the same transaction (rule W13).
//!   One scope claims once, so a batch of rows counts as one save.
//! - Every audit row of the save carries `origin: "assistant"` and the draft id (rule W12), and
//!   `sign_given: true` after a proof (`audit::Event::into_entry`). The sign is never stored.
//!
//! A cancel or a بکری command calls [`enter_marked`] and then [`refuse_cancel`] or [`refuse_bikri`]
//! (rules W1 and W2). `day_fix_open` and `day_fix_close` only mark: they are part of the closed-day
//! flow of a save (PRD FR-21.4) and must not use up the draft.
//!
//! Example: the card of a وصولی has the draft `d-7`. The Owner presses محفوظ کریں twice: the first
//! save marks `d-7` saved together with the voucher; the second finds it saved and is refused with
//! `ERR_DRAFT_ALREADY_SAVED`, so only one voucher exists.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use mandi_db::DbError;
use mandi_db::assistant_checks as checks;
use mandi_db::assistant_drafts::{self, DraftRow};
use mandi_db::rusqlite::Connection;
use mandi_domain::core::error::{ErrorCode, FieldError};
use mandi_domain::core::money::Paisa;
use mandi_domain::core::origin::{DRAFT_ID_FIELD, ORIGIN_FIELD, Origin};
use mandi_domain::core::validate::{self, FieldErrors};
use serde_json::json;

use crate::audit::Event;
use crate::auth::Actor;
use crate::context::Context;
use crate::error::ServiceError;
use crate::hours::PassScope;

/// The field of the reason of an edit proof.
const REASON_FIELD: &str = "reason";
/// The field of the sign of an edit proof.
const SIGN_FIELD: &str = "sign";
/// The field name of a partner code error.
const CODE_FIELD: &str = "code";
/// The audit action of a wrong sign on an edit from the panel.
const SIGN_WRONG_ACTION: &str = "assistant_edit_sign_wrong";
/// The audit entity of that row when the draft names no record.
const DRAFT_ENTITY: &str = "assistant_draft";

/// The draft actions of سرمایہ: their edits need the partner unlock (rule W6).
const CAPITAL_ACTIONS: [&str; 2] = ["capital_in", "capital_out"];

/// What is in scope for the command running on this thread.
struct State {
    /// Where the command came from.
    origin: Origin,
    /// True when the save of this command uses up the draft (every scope but `enter_marked`).
    claims: bool,
    /// True after the transaction that saved the draft ran its step. Shared with that step.
    claimed: Rc<Cell<bool>>,
    /// True when a proof of rule W5 was checked: the audit rows say `sign_given`.
    proof_given: bool,
    /// True when the proof was of a سرمایہ edit, so the partner code was checked with it.
    code_proven: bool,
}

impl State {
    fn screen() -> Self {
        Self {
            origin: Origin::Screen,
            claims: false,
            claimed: Rc::new(Cell::new(false)),
            proof_given: false,
            code_proven: false,
        }
    }
}

thread_local! {
    /// The state of the command running on this thread. `Screen` when nothing was put in scope.
    static CURRENT: RefCell<State> = RefCell::new(State::screen());
}

/// Keeps an origin in scope; dropping it puts back what was there before, also after an error.
#[must_use = "the origin is in scope only while this value lives"]
pub struct OriginScope {
    previous: Option<State>,
    /// The checked edit proof counts as the late-save pass while the scope lives.
    _pass: Option<PassScope>,
}

impl std::fmt::Debug for OriginScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OriginScope").finish_non_exhaustive()
    }
}

impl Drop for OriginScope {
    fn drop(&mut self) {
        if let Some(previous) = self.previous.take() {
            CURRENT.with(|slot| *slot.borrow_mut() = previous);
        }
    }
}

fn push(state: State, pass: Option<PassScope>) -> OriginScope {
    let previous = CURRENT.with(|slot| std::mem::replace(&mut *slot.borrow_mut(), state));
    OriginScope {
        previous: Some(previous),
        _pass: pass,
    }
}

fn check_format(origin: &Origin) -> Result<(), ServiceError> {
    origin
        .check()
        .map_err(|e| ServiceError::reject_field(e.code, &e.field))
}

/// Puts the origin in scope for a command that only marks its audit rows and refuses or lets
/// something through by origin, with no draft check: the cancel and بکری commands (which then call
/// [`refuse_cancel`] or [`refuse_bikri`]) and the reopen-and-fix of a day. No origin is the screen.
///
/// # Errors
/// `ERR_REQUIRED` or `ERR_FORMAT_INVALID` on `origin.draft_id` for a wrong draft id.
pub fn enter_marked(origin: Option<Origin>) -> Result<OriginScope, ServiceError> {
    let origin = origin.unwrap_or_default();
    check_format(&origin)?;
    Ok(push(
        State {
            origin,
            claims: false,
            claimed: Rc::new(Cell::new(false)),
            proof_given: false,
            code_proven: false,
        },
        None,
    ))
}

/// Checks the origin a command sent and puts it in scope until the returned value is dropped: for a
/// command that saves or edits an entry. No origin is the screen and nothing more is checked. Call
/// it after the sign-in check.
///
/// # Errors
/// `ERR_REQUIRED` or `ERR_FORMAT_INVALID` on `origin.draft_id`; `ERR_DRAFT_NOT_FOUND`,
/// `ERR_DRAFT_NOT_OPEN`, `ERR_DRAFT_ALREADY_SAVED` on `origin.draft_id`; for the draft of an edit
/// `ERR_PARTNER_LOCKED` (سرمایہ only), `ERR_REASON_REQUIRED` (`reason`), `ERR_SIGN_REQUIRED` and
/// `ERR_SIGN_WRONG` (`sign`) and the text codes on `reason`.
pub fn enter(ctx: &Context, origin: Option<Origin>) -> Result<OriginScope, ServiceError> {
    let origin = origin.unwrap_or_default();
    check_format(&origin)?;
    let mut pass = None;
    let mut proof_given = false;
    let mut code_proven = false;
    if let Origin::Assistant {
        draft_id,
        reason,
        sign,
        code,
    } = &origin
    {
        let actor = crate::auth::require(ctx)?;
        let draft = ctx.db.read(|conn| open_draft(conn, draft_id))?;
        // An edit, and a new جنرل, are proved by the reason and the Owner's sign (rules W5 and A103,
        // PRD FR-7.94): a جنرل is the one entry that can change any account.
        if draft.mode == "edit" || PROVEN_ACTIONS.contains(&draft.action.as_str()) {
            pass = Some(prove_edit(
                ctx,
                &actor,
                &draft,
                reason.as_deref(),
                sign.as_deref(),
                code.as_deref(),
            )?);
            proof_given = true;
            code_proven = draft.mode == "edit" && CAPITAL_ACTIONS.contains(&draft.action.as_str());
        }
    }
    let claims = origin.is_assistant();
    Ok(push(
        State {
            origin,
            claims,
            claimed: Rc::new(Cell::new(false)),
            proof_given,
            code_proven,
        },
        pass,
    ))
}

/// The actions that always need the reason and the sign, also as a new entry (plan 113 A103).
const PROVEN_ACTIONS: [&str; 1] = ["general"];

/// The draft, which must exist and be open.
fn open_draft(conn: &Connection, draft_id: &str) -> Result<DraftRow, ServiceError> {
    let draft = assistant_drafts::get(conn, draft_id).map_err(DbError::from)?;
    let refuse = |code| ServiceError::reject_field(code, DRAFT_ID_FIELD);
    match draft {
        None => Err(refuse(ErrorCode::ErrDraftNotFound)),
        Some(draft) if draft.outcome == "open" => Ok(draft),
        Some(draft) if draft.outcome == "saved" => Err(refuse(ErrorCode::ErrDraftAlreadySaved)),
        Some(_) => Err(refuse(ErrorCode::ErrDraftNotOpen)),
    }
}

/// The proof of rule W5: the reason and the Owner's sign for an edit from the panel, on any day.
/// A wrong sign writes one audit row (never the sign) in its own save and changes nothing.
fn prove_edit(
    ctx: &Context,
    actor: &Actor,
    draft: &DraftRow,
    reason: Option<&str>,
    sign: Option<&str>,
    code: Option<&str>,
) -> Result<PassScope, ServiceError> {
    // Rule W6: the partner code first, so the panel opens its box before it asks for the sign.
    let capital = CAPITAL_ACTIONS.contains(&draft.action.as_str());
    if capital {
        crate::partner_code::require_unlocked(ctx)?;
    }
    // A سرمایہ edit asks the code again, even while the section is open (PRD FR-7.95). With no
    // partner code set there is nothing to ask.
    let ask_code = capital && draft.mode == "edit" && crate::partner_code::is_set(ctx)?;
    let typed_code = code.unwrap_or_default().trim();
    let mut errors = FieldErrors::default();
    let reason_text = reason.unwrap_or_default();
    let clean_reason = errors.take(validate::free_text(REASON_FIELD, reason_text));
    if reason_text.trim().is_empty() {
        errors.push(FieldError::new(ErrorCode::ErrReasonRequired, REASON_FIELD));
    }
    let typed = sign.unwrap_or_default().trim();
    if typed.is_empty() {
        errors.push(FieldError::new(ErrorCode::ErrSignRequired, SIGN_FIELD));
    }
    if ask_code && typed_code.is_empty() {
        errors.push(FieldError::new(ErrorCode::ErrRequired, CODE_FIELD));
    }
    errors.finish()?;
    if ask_code {
        // Wrong tries count and wait, as at the partner section's own door (NFR-SEC-2).
        crate::partner_code::check_code(ctx, actor, typed_code, CODE_FIELD)?;
    }
    let configured = ctx.db.read(crate::owner_sign::configured)?;
    if crate::owner_sign::accepted(typed, configured.as_deref()).is_none() {
        let entity = draft.entity.as_deref().unwrap_or(DRAFT_ENTITY);
        ctx.db.write(|tx| {
            let mut event = Event::new(Some(actor.user_id), SIGN_WRONG_ACTION, entity)
                .new_value(json!({ "draft_id": draft.draft_id, "action": draft.action }));
            if let Some(id) = draft.entity_id {
                event = event.entity_id(id);
            }
            ctx.db.auditor().write(tx, &event.into_entry())?;
            Ok::<(), ServiceError>(())
        })?;
        return Err(ServiceError::reject_field(
            ErrorCode::ErrSignWrong,
            SIGN_FIELD,
        ));
    }
    Ok(crate::hours::verified(&clean_reason.unwrap_or_default()))
}

/// Inside the transaction of a save: for the origin `assistant`, checks the draft is still open and
/// registers the step that marks it `saved`, with the record the save changed, in this same
/// transaction (rule W13). Does nothing for a screen, for a scope that only marks, and after this
/// scope already saved its draft (a batch of rows is one save). Called first by `hours::gate`, and by
/// the saves that have no such guard.
///
/// # Errors
/// `ERR_DRAFT_NOT_FOUND`, `ERR_DRAFT_NOT_OPEN`, `ERR_DRAFT_ALREADY_SAVED` on `origin.draft_id`.
pub(crate) fn claim(ctx: &Context, tx: &Connection) -> Result<(), ServiceError> {
    let Some((draft_id, claimed)) = CURRENT.with(|slot| {
        let state = slot.borrow();
        if !state.claims || state.claimed.get() {
            return None;
        }
        state
            .origin
            .draft_id()
            .map(|id| (id.to_owned(), Rc::clone(&state.claimed)))
    }) else {
        return Ok(());
    };
    // A card that still asks "new or change?" is no entry yet: nothing is saved under it,
    // whatever the screen sends (plan 114 E6). Else the expense would be saved beside the saved one.
    if open_draft(tx, &draft_id)?.action == crate::assistant_drafts::ASKING_ACTION {
        return Err(ServiceError::reject_field(
            ErrorCode::ErrDraftNotOpen,
            DRAFT_ID_FIELD,
        ));
    }
    let after_audit_id = assistant_drafts::last_audit_id(tx).map_err(DbError::from)?;
    // Plan 114 17.6: one entry through the assistant is never above the Owner's limit, whatever
    // the card sends. The save rolls back.
    let limit = crate::assistant::entry_limit_of(tx)?.as_paisa();
    let after_entry_id = checks::last_journal_entry(tx).map_err(DbError::from)?;
    let user = ctx.session_snapshot().map(|session| session.user_id);
    let now = ctx.now_text();
    mandi_db::before_commit(move |conn| {
        if checks::largest_total_after(conn, after_entry_id)? > limit {
            return Err(DbError::AssistantAmountAboveLimit);
        }
        let entity = assistant_drafts::saved_entity(conn, &draft_id, after_audit_id)?;
        let marked = assistant_drafts::mark_saved(
            conn,
            &draft_id,
            entity.as_ref().map(|(kind, id)| (kind.as_str(), *id)),
            &now,
            user,
        )?;
        if marked != 1 {
            return Err(DbError::Constraint(
                "the draft was not open when its save ended".to_owned(),
            ));
        }
        claimed.set(true);
        Ok(())
    });
    Ok(())
}

/// Plan 114 17.6: money that posts no journal entry (partners' pockets, a garden's rent) is held
/// to the same limit as an entry of the books, for a save through the assistant. Inside the
/// transaction of the save.
///
/// # Errors
/// `ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT` on `amount`.
pub(crate) fn check_amount(tx: &Connection, amount: Paisa) -> Result<(), ServiceError> {
    if current().is_assistant() {
        let limit = crate::assistant::entry_limit_of(tx)?;
        if amount > limit {
            return Err(crate::assistant::above_limit("amount", amount, limit).into());
        }
    }
    Ok(())
}

/// A سرمایہ record edited from the panel needs the partner code, whatever the draft it names says
/// (PRD FR-7.95): a draft of another kind never proved it. Inside the transaction of the edit.
///
/// # Errors
/// `ERR_REQUIRED` on `code`.
pub(crate) fn require_capital_code(tx: &Connection) -> Result<(), ServiceError> {
    let unproven = CURRENT.with(|slot| {
        let state = slot.borrow();
        state.origin.is_assistant() && !state.code_proven
    });
    if unproven && crate::partner_code::stored_hash_of(tx)?.is_some() {
        return Err(ServiceError::reject_field(
            ErrorCode::ErrRequired,
            CODE_FIELD,
        ));
    }
    Ok(())
}

/// The origin in scope: where the save running on this thread came from.
#[must_use]
pub fn current() -> Origin {
    CURRENT.with(|slot| slot.borrow().origin.clone())
}

/// True when a proof of rule W5 (reason and sign) was checked for the command in scope.
#[must_use]
pub(crate) fn proof_given() -> bool {
    CURRENT.with(|slot| slot.borrow().proof_given)
}

/// Refuses the command when it came from the question panel: `code` is
/// `ERR_ASSISTANT_CANNOT_CANCEL` for a cancel, an undo or a make-inactive, and
/// `ERR_ASSISTANT_NO_BIKRI` for a بکری command (rules W1 and W2). Nothing is changed.
///
/// # Errors
/// `code`, on the field `origin`, when the origin in scope is the assistant.
pub fn refuse_assistant(code: ErrorCode) -> Result<(), ServiceError> {
    if current().is_assistant() {
        return Err(ServiceError::reject_field(code, ORIGIN_FIELD));
    }
    Ok(())
}

/// [`refuse_assistant`] for a cancel, an undo, a make-inactive or active, a move to the dead
/// amount, a day or month close or reopen, and the one-time openings fix (plan 113 rule W1,
/// PRD FR-7.96): `ERR_ASSISTANT_CANNOT_CANCEL`. Call it after the sign-in check and [`enter_marked`].
///
/// # Errors
/// `ERR_ASSISTANT_CANNOT_CANCEL` on `origin` when the origin in scope is the assistant.
pub fn refuse_cancel() -> Result<(), ServiceError> {
    refuse_assistant(ErrorCode::ErrAssistantCannotCancel)
}

/// [`refuse_assistant`] for every بکری command and the چکتا buyer (plan 113 rule W2, PRD
/// FR-7.96): `ERR_ASSISTANT_NO_BIKRI`. Call it after the sign-in check and [`enter_marked`].
///
/// # Errors
/// `ERR_ASSISTANT_NO_BIKRI` on `origin` when the origin in scope is the assistant.
pub fn refuse_bikri() -> Result<(), ServiceError> {
    refuse_assistant(ErrorCode::ErrAssistantNoBikri)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assistant(id: &str) -> Option<Origin> {
        Some(Origin::Assistant {
            draft_id: id.into(),
            reason: None,
            sign: None,
            code: None,
        })
    }

    #[test]
    fn the_origin_is_in_scope_only_while_the_scope_lives() {
        assert_eq!(current(), Origin::Screen);
        {
            let _outer = enter_marked(assistant("d-1")).unwrap();
            assert_eq!(current().draft_id(), Some("d-1"));
            {
                let _inner = enter_marked(None).unwrap();
                assert_eq!(current(), Origin::Screen);
            }
            assert_eq!(current().draft_id(), Some("d-1"));
        }
        assert_eq!(current(), Origin::Screen);
    }

    #[test]
    fn a_wrong_draft_id_is_refused_and_leaves_no_origin_behind() {
        let error = enter_marked(assistant("a b")).unwrap_err();
        assert_eq!(error.code(), ErrorCode::ErrFormatInvalid);
        assert_eq!(current(), Origin::Screen);
        assert_eq!(
            enter_marked(assistant("")).unwrap_err().code(),
            ErrorCode::ErrRequired
        );
    }

    #[test]
    fn the_assistant_is_refused_where_it_may_not_go() {
        assert!(refuse_assistant(ErrorCode::ErrAssistantCannotCancel).is_ok());
        let _scope = enter_marked(assistant("d-2")).unwrap();
        for code in [
            ErrorCode::ErrAssistantCannotCancel,
            ErrorCode::ErrAssistantNoBikri,
        ] {
            let error = refuse_assistant(code).unwrap_err();
            assert_eq!(error.code(), code);
        }
    }
}
