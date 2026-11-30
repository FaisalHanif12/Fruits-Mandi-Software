//! Plan 106 (PRD FR-7.77, FR-7.87): the ranking of the day of "the last بکری", read by the app for
//! a later part of the question that names no period (`understand::SaleDayAsk` says when).
//!
//! The app reads the view of that one day before the first call and marks it with `sale_day`, so the
//! model answers that part with no extra call and cites the day. The scope guard
//! (`scope_guard::sale_day_failures`) then keeps the answer on that day. Nothing here works out a
//! figure.
//!
//! Example (worked day): "pichli bikri kitni thi aur sab se zyada kis gahak ne khareeda" reads R1
//! and R5 of بکری 2 and view C of 10-10-26, whose result carries `sale_day` 10-10-26.

use crate::results::{Node, ToolResult, Val};
use crate::tools::typed;

/// The sentence the day's ranking carries for the model.
const NOTE: &str = "the question's part that asks who or what sold or bought the most names no \
                    period of its own, so it is about this day, the day of the بکری asked first: \
                    answer it from this result, say the day with sale_day, and never answer it for \
                    a month, a year or all the books";

/// What the app read for the day of a question's بکری. The scope guard holds the answer to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaleDayRead {
    /// The day, `YYYY-MM-DD`.
    pub day: String,
    /// The ids of the rankings read for that day.
    pub reads: Vec<String>,
}

/// Marks a ranking of the day `day`: the field `sale_day` (a date the answer cites), after
/// `filters`, and the note that says what it is for.
pub fn mark(node: &mut Node, day: &str) {
    if let Node::Obj(fields) = node {
        let at = fields
            .iter()
            .position(|(key, _)| key == "filters")
            .map_or(0, |i| i.saturating_add(1));
        fields.insert(
            at,
            ("sale_day".to_owned(), Node::Val(Val::Date(day.to_owned()))),
        );
    }
    typed::add_note(node, NOTE);
}

/// The day of the latest بکری a read of this question gave (`latest_bikri.date`), the first one.
pub fn day_of_latest(results: &[ToolResult], turn: u32) -> Option<String> {
    results
        .iter()
        .filter(|r| r.turn == turn && r.tool == "report")
        .find_map(|r| match r.node.get(&["latest_bikri", "date"]) {
            Some(Node::Val(Val::Date(day))) => Some(day.clone()),
            _ => None,
        })
}
