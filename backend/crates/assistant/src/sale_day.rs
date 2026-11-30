//! Plans 106 and 107 (PRD FR-7.77, FR-7.87): the rankings the app reads before the first call, when
//! the words of the question say exactly what is ranked (`understand::RankAsk`).
//!
//! The ranking of the day of "the last بکری" is marked with `sale_day`, so the model answers that
//! part with no extra call and says the day; the scope guard (`scope_guard::sale_day_failures`)
//! keeps the answer on that day. A ranking by commission or bill carries a note that says which
//! column answers; the measure guard (`measure_guard::ranking_failures`) holds the answer to it,
//! and the app names each such figure (`measure_labels`). Nothing here works out a figure.
//!
//! Example (worked day): "pichli bikri kitni thi aur sab se zyada kis gahak ne khareeda" reads R1
//! and R5 of بکری 2 and view C of 10-10-26, whose result carries `sale_day` 10-10-26.

use crate::results::{Node, ToolResult, Val};
use crate::tools::typed;
use crate::understand::RankedSide;

/// The sentence the day's ranking carries for the model.
const DAY_NOTE: &str = "the question's part that asks who or what sold or bought the most names no \
                        period of its own, so it is about this day, the day of the بکری asked \
                        first: answer it from this result, say the day with sale_day, and never \
                        answer it for a month, a year or all the books";

/// One ranking the app read: its result and the column it is ranked by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankResult {
    /// The result id, `r3`.
    pub id: String,
    /// Whom or what it ranks.
    pub side: RankedSide,
    /// The column of the measure asked.
    pub column: &'static str,
    /// The column that may stand beside it, as a second line.
    pub second: Option<&'static str>,
}

/// What the app read for a question's ranking. The guards hold the answer to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankTurn {
    /// The day of the بکری the ranking is of, `YYYY-MM-DD`, when it is of one.
    pub day: Option<String>,
    /// The rankings read.
    pub reads: Vec<RankResult>,
    /// True for a ranking by commission or bill: the answer is held to its column.
    pub held: bool,
}

impl RankTurn {
    /// The ids of the rankings read.
    pub fn ids(&self) -> Vec<String> {
        self.reads.iter().map(|r| r.id.clone()).collect()
    }
}

/// What a ranking read is marked with.
#[derive(Debug, Clone, Copy)]
pub struct Mark<'a> {
    /// The day of the بکری, `YYYY-MM-DD`, given as the field `sale_day` (a date the answer cites).
    pub day: Option<&'a str>,
    /// What the column asked is.
    pub note: Option<&'static str>,
}

/// Marks a ranking: `sale_day` after `filters`, and the notes.
pub fn mark(node: &mut Node, mark: Mark<'_>) {
    if let Some(note) = mark.note {
        typed::add_note(node, note);
    }
    let Some(day) = mark.day else {
        return;
    };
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
    typed::add_note(node, DAY_NOTE);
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
