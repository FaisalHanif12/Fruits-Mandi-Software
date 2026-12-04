//! The answer to a question about something the app does not keep, with no model call (plan 55
//! Section 4 gate 5; plan 108): the weather, a tax, a bank balance, the rate in another market,
//! news, games and the like. The app answers only with the panel's fixed words
//! (`assistant-outside-books`): no figure, no other text and no button (Umar, 30-11-2026).
//!
//! Example: "bank balance kitna hai": outside the books, with no answer block.

use super::compose_common::Composed;
use super::{Intent, Understanding};
use crate::ask::AskOutcome;

/// The answer to a question outside the books. `None` when the understanding is not that. Outside
/// talk with nothing about the books is refused even when the app is not sure of every word.
pub fn compose_outside(u: &Understanding) -> Option<Composed> {
    if u.intent.value != Intent::NotInApp || !(u.sure || u.off_topic) {
        return None;
    }
    u.outside?;
    Some(Composed {
        outcome: AskOutcome::OutsideBooks,
        answer: None,
        asked_role: None,
        found_as: None,
        entry_route: None,
    })
}
