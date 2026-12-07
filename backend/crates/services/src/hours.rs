//! Shop hours (PRD FR-21.5, v1.62, plan 102). The books take saves from the opening time to the
//! closing time, shop time (Pakistan, UTC+5, whatever the computer's zone). Outside them a save
//! that posts, edits or cancels an entry needs a reason and the Owner's sign, for that one save.
//!
//! The one guard is [`gate`]: every such save calls it inside its own transaction. Inside the hours
//! it does nothing. Outside them it needs one of these, and writes the `after_hours_save` audit row
//! with the reason (never the sign) in the same save:
//!
//! - the pass the command sent (`afterHours`), checked by [`enter`] before the save, and in scope
//!   for that one command only;
//! - the reason and sign an entry's own box already took: a cancel (FR-7.93), a signed edit
//!   (FR-15.3) and a garden's rent change (FR-12.51), through [`verified`];
//! - the one box of a reopen-and-fix opened outside the hours (FR-21.4), for one save.
//!
//! The 10-second undo, reads, previews, accounts, lists, settings, backup and the automatic close
//! do not call the guard.
//!
//! Example: closing 21:00. At 20:59 a وصولی saves as usual; at 21:00 it fails with
//! `ERR_OUTSIDE_HOURS`; with the reason "دیر سے وصولی" and the sign "adnan" it saves.

use std::cell::RefCell;

use chrono::{Duration, Timelike};
use mandi_db::clock::PAKISTAN_OFFSET_HOURS;
use mandi_db::rusqlite::Connection;
use mandi_domain::core::error::{ErrorCode, ErrorValue, FieldError};
use mandi_domain::core::hours::{
    AfterHoursPass, DEFAULT_CLOSING_TIME, DEFAULT_OPENING_TIME, is_outside, minutes_of,
};
use mandi_domain::core::validate::{self, FieldErrors};
use serde_json::json;

use crate::audit::Event;
use crate::auth::{Actor, prove_owner};
use crate::context::Context;
use crate::error::{Rejection, ServiceError};
use crate::secret::Secret;

/// The field of [`ErrorCode::ErrOutsideHours`].
const PASS_FIELD: &str = "after_hours";
const REASON_FIELD: &str = "after_hours.reason";
const SIGN_FIELD: &str = "after_hours.sign";
/// The audit action of a wrong sign for a late save.
const SIGN_WRONG_ACTION: &str = "after_hours_sign_wrong";
/// The audit action of a save made outside the shop hours.
const SAVE_ACTION: &str = "after_hours_save";

thread_local! {
    /// The reason of the checked pass of the command running on this thread. A command body runs on
    /// one thread from start to end, so no other command can use it. The sign is never kept.
    static CHECKED_REASON: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Keeps a checked pass in scope; dropping it puts back what was there before, also after an error.
#[must_use = "the pass is in scope only while this value lives"]
#[derive(Debug)]
pub struct PassScope {
    previous: Option<String>,
}

impl Drop for PassScope {
    fn drop(&mut self) {
        let previous = self.previous.take();
        CHECKED_REASON.with(|slot| *slot.borrow_mut() = previous);
    }
}

fn scope_of(reason: Option<String>) -> PassScope {
    let previous = CHECKED_REASON.with(|slot| {
        let mut slot = slot.borrow_mut();
        let previous = slot.clone();
        if reason.is_some() {
            *slot = reason;
        }
        previous
    });
    PassScope { previous }
}

/// Checks the pass a command sent and puts it in scope until the returned value is dropped. With no
/// pass, or inside the shop hours, nothing is checked and the pass is not used.
///
/// A wrong sign writes one `after_hours_sign_wrong` audit entry with no typed text, in its own save,
/// and nothing else happens.
///
/// # Errors
/// With a pass outside the hours: `ERR_NOT_LOGGED_IN` or `ERR_SESSION_LOCKED`;
/// `ERR_REASON_REQUIRED` (`after_hours.reason`) and `ERR_SIGN_REQUIRED` (`after_hours.sign`),
/// together; the free text errors on `after_hours.reason`; `ERR_SIGN_WRONG` (`after_hours.sign`).
pub fn enter(ctx: &Context, pass: Option<AfterHoursPass>) -> Result<PassScope, ServiceError> {
    let Some(pass) = pass else {
        return Ok(scope_of(None));
    };
    if !shop_hours(ctx)?.outside_now {
        return Ok(scope_of(None));
    }
    let actor = crate::auth::require(ctx)?;
    let mut errors = FieldErrors::default();
    let reason = errors.take(validate::free_text(REASON_FIELD, &pass.reason));
    if pass.reason.trim().is_empty() {
        errors.push(FieldError::new(ErrorCode::ErrReasonRequired, REASON_FIELD));
    }
    if pass.sign.trim().is_empty() {
        errors.push(FieldError::new(ErrorCode::ErrSignRequired, SIGN_FIELD));
    }
    errors.finish()?;
    let configured = ctx.db.read(crate::owner_sign::configured)?;
    if crate::owner_sign::accepted(&pass.sign, configured.as_deref()).is_none() {
        ctx.db.write(|tx| {
            ctx.db.auditor().write(
                tx,
                &Event::new(Some(actor.user_id), SIGN_WRONG_ACTION, "day").into_entry(),
            )?;
            Ok::<(), ServiceError>(())
        })?;
        return Err(ServiceError::reject_field(
            ErrorCode::ErrSignWrong,
            SIGN_FIELD,
        ));
    }
    Ok(scope_of(reason))
}

/// Refuses a save command at once, before its other checks, when it would need the pass and has
/// none, so the screen asks for the reason and sign first. The guard inside each save ([`gate`])
/// still decides. A command whose own box can be the pass (a voucher edit, a garden's rent change)
/// does not call this.
///
/// # Errors
/// `ERR_NOT_LOGGED_IN` or `ERR_SESSION_LOCKED`; `ERR_OUTSIDE_HOURS` on `after_hours`.
pub fn ask_first(ctx: &Context) -> Result<(), ServiceError> {
    crate::auth::require(ctx)?;
    let hours = shop_hours(ctx)?;
    if !hours.outside_now || checked_reason().is_some() {
        return Ok(());
    }
    if ctx
        .db
        .read(|conn| crate::day::fix_for_late_save(ctx, conn))?
        .is_some()
    {
        return Ok(());
    }
    Err(outside(&hours))
}

/// A batch is one save by the user. When only the box of a reopen-and-fix opened outside the hours
/// lets it through, that box is used once, here, for all the rows of the batch.
pub(crate) fn batch(ctx: &Context) -> Result<PassScope, ServiceError> {
    if checked_reason().is_some() || !shop_hours(ctx)?.outside_now {
        return Ok(scope_of(None));
    }
    let reason = ctx
        .db
        .write(|tx| crate::day::take_fix_for_late_save(ctx, tx))?;
    Ok(scope_of(reason))
}

/// Puts in scope the reason of a box whose sign is already checked: a cancel, a signed edit or a
/// rent change. Those values count as the late-save pass, so the user is not asked twice.
pub(crate) fn verified(reason: &str) -> PassScope {
    scope_of(Some(reason.trim().to_owned()))
}

/// The one guard of the shop hours (PRD FR-21.5). Called inside the transaction of every save that
/// posts, edits or cancels an entry, before anything is written.
///
/// # Errors
/// `ERR_OUTSIDE_HOURS` on `after_hours` (values `opening`, `closing`); `ServiceError::Db`.
pub(crate) fn gate(ctx: &Context, tx: &Connection) -> Result<(), ServiceError> {
    // A save from the question panel uses up its draft in this same transaction (plan 113 rule W13).
    crate::origin::claim(ctx, tx)?;
    let hours = hours_in(ctx, tx)?;
    if !hours.outside_now {
        return Ok(());
    }
    let reason = match checked_reason() {
        Some(reason) => reason,
        None => match crate::day::take_fix_for_late_save(ctx, tx)? {
            Some(reason) => reason,
            None => return Err(outside(&hours)),
        },
    };
    let user = ctx.session_snapshot().map(|session| session.user_id);
    let now = shop_minutes(ctx);
    ctx.db.auditor().write(
        tx,
        &Event::new(user, SAVE_ACTION, "day")
            .new_value(json!({ "time": format!("{:02}:{:02}", now / 60, now % 60) }))
            .reason(&reason)
            .into_entry(),
    )?;
    Ok(())
}

fn checked_reason() -> Option<String> {
    CHECKED_REASON.with(|slot| slot.borrow().clone())
}

fn outside(hours: &ShopHours) -> ServiceError {
    ServiceError::Rejected(vec![Rejection::from(
        FieldError::new(ErrorCode::ErrOutsideHours, PASS_FIELD)
            .with("opening", ErrorValue::Text(hours.opening_time.clone()))
            .with("closing", ErrorValue::Text(hours.closing_time.clone())),
    )])
}

/// The shop hours and whether now is outside them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopHours {
    /// `HH:MM`, 05:00 unless changed.
    pub opening_time: String,
    /// `HH:MM`, 21:00 unless changed.
    pub closing_time: String,
    /// True when a save now needs the reason and the sign.
    pub outside_now: bool,
}

/// Minutes since midnight in shop time.
fn shop_minutes(ctx: &Context) -> u32 {
    let shop = ctx.clock().now_utc() + Duration::hours(PAKISTAN_OFFSET_HOURS);
    shop.hour().saturating_mul(60).saturating_add(shop.minute())
}

/// The shop hours now (PRD FR-21.5). Read only.
///
/// # Errors
/// `ServiceError::Db`; `ServiceError::Data` for a stored time that is not `HH:MM`.
pub fn shop_hours(ctx: &Context) -> Result<ShopHours, ServiceError> {
    ctx.db.read(|conn| hours_in(ctx, conn))
}

/// [`shop_hours`] read through the given connection.
pub(crate) fn hours_in(ctx: &Context, conn: &Connection) -> Result<ShopHours, ServiceError> {
    let (opening, closing) = mandi_db::hours::stored_times(conn)?;
    hours_at(
        opening.unwrap_or_else(|| DEFAULT_OPENING_TIME.to_owned()),
        closing.unwrap_or_else(|| DEFAULT_CLOSING_TIME.to_owned()),
        shop_minutes(ctx),
    )
}

/// Changing the opening or the closing time needs the Owner's password (PRD FR-21.5, Section 21),
/// proved with the same wrong-try waits as a password change. Nothing is asked when neither time
/// changes. The change itself is saved, with its audit row, by the settings.
///
/// # Errors
/// `ERR_REQUIRED` or `ERR_WRONG_PASSWORD` (value `tries_left`) on `password`; `ERR_LOCKED_WAIT`
/// (value `seconds`).
pub fn prove_time_change(
    ctx: &Context,
    actor: &Actor,
    changed: bool,
    password: &Secret,
) -> Result<(), ServiceError> {
    if !changed {
        return Ok(());
    }
    prove_owner(ctx, actor, password, "password", false)
}

fn hours_at(
    opening_time: String,
    closing_time: String,
    now: u32,
) -> Result<ShopHours, ServiceError> {
    let time = |text: &str| {
        minutes_of(text).ok_or_else(|| ServiceError::Data(format!("a shop time is {text}")))
    };
    let outside_now = is_outside(now, time(&opening_time)?, time(&closing_time)?);
    Ok(ShopHours {
        opening_time,
        closing_time,
        outside_now,
    })
}
