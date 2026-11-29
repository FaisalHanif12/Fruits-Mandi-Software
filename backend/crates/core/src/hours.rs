//! Shop hours (PRD FR-21.5, v1.62, plan 102). The books take saves from the opening time to the
//! closing time, shop time (Pakistan). Outside them a save that posts, edits or cancels an entry
//! needs a reason and the Owner's sign, and that pass covers that one save only.
//!
//! The window is `[opening, closing)`: with 05:00 and 21:00, a save at 04:59 or 21:00 needs the
//! pass, and one at 05:00 or 20:59 does not.

use std::fmt;

use serde::Deserialize;
use ts_rs::TS;

/// The opening time of a new shop (PRD Section 21).
pub const DEFAULT_OPENING_TIME: &str = "05:00";
/// The closing time of a new shop (PRD Section 21).
pub const DEFAULT_CLOSING_TIME: &str = "21:00";

/// `HH:MM` as minutes since midnight, or `None` when it is not a time.
#[must_use]
pub fn minutes_of(text: &str) -> Option<u32> {
    let (hours, minutes) = text.split_once(':')?;
    if hours.len() != 2 || minutes.len() != 2 {
        return None;
    }
    let (hours, minutes): (u32, u32) = (hours.parse().ok()?, minutes.parse().ok()?);
    (hours < 24 && minutes < 60).then(|| hours.saturating_mul(60).saturating_add(minutes))
}

/// The reason and the sign that let one save through outside the shop hours. Every command that
/// saves an entry takes it as its optional `afterHours` argument; it is not read inside the hours.
/// The sign is a secret: it is never logged or stored.
#[derive(Clone, Deserialize, TS)]
pub struct AfterHoursPass {
    /// Why the entry is saved outside the shop hours. Kept in the audit log.
    pub reason: String,
    /// The Owner's sign (دستخط, PRD FR-21.4).
    pub sign: String,
}

impl fmt::Debug for AfterHoursPass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AfterHoursPass")
            .field("reason", &self.reason)
            .field("sign", &"[hidden]")
            .finish()
    }
}

/// True when `now` is outside `[opening, closing)`. All three are minutes since midnight.
///
/// ```
/// use mandi_core::hours::is_outside;
/// let (open, close) = (5 * 60, 21 * 60);
/// assert!(is_outside(4 * 60 + 59, open, close));
/// assert!(!is_outside(5 * 60, open, close));
/// assert!(!is_outside(20 * 60 + 59, open, close));
/// assert!(is_outside(21 * 60, open, close));
/// assert!(is_outside(30, open, close));
/// ```
#[must_use]
pub fn is_outside(now: u32, opening: u32, closing: u32) -> bool {
    now < opening || now >= closing
}
