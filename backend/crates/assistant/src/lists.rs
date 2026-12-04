//! Long lists (plan 108, Umar 30-11-2026): with years of data a list cannot fit in the panel.
//! A list in an answer names at most 20 rows of one read (newest or biggest first), as many as
//! fit in the 130 words. The app, never the model, then writes how many more there are ("اور 10
//! مزید") and marks the source, whose button the panel calls "مزید دیکھیں": it opens the section
//! with the same filters. Counts come from the read's own count over the whole filter, never from
//! the rows shown.
//!
//! Example: 30 days with sales; the answer names 20 dates and shows a table of 20: the app adds
//! "• اور 10 مزید" and puts the read in `show_more`.

use mandi_reports::reports::Cell;

use crate::answer::{Answer, AnswerPart};
use crate::check::Failure;
use crate::model_answer::{AnswerKind, ModelAnswer, Piece, pieces};
use crate::results::{Node, ToolResult, Val};
use crate::tools::{Env, State};

/// The most rows of one read a list in the text names (Umar, 30-11-2026).
pub const MAX_LISTED: usize = 20;
/// Rows of one read named from which the text reads as a list (two rows are a comparison).
const LIST_FROM: usize = 3;
/// Added to a read with more rows than a list may name.
pub const LIST_NOTE: &str = "a list in your text names up to 20 of these rows, the newest or the \
                             biggest first, as many as fit in 130 words; never write how many \
                             more there are: the app does";
/// The message "اور { $count } مزید".
const MORE_ID: &str = "assistant-list-more";
/// Where the count stands in that message.
const COUNT_MARK: &str = "\u{1}";

/// The rows of one read that the text names, in the order named.
struct Listed<'a> {
    result: &'a ToolResult,
    keys: Vec<String>,
    paths: Vec<String>,
}

/// True for a read whose rows are records: not the day summary (R34), whose rows are its lines.
fn is_list_of_records(result: &ToolResult) -> bool {
    matches!(result.tool, "report" | "analytics")
        && result.input.get("id").and_then(serde_json::Value::as_str) != Some("R34")
}

fn listed<'a>(state: &'a State, answer: &ModelAnswer) -> Vec<Listed<'a>> {
    let mut out: Vec<Listed<'a>> = Vec::new();
    for piece in pieces(&answer.text) {
        let Piece::Ref(r) = piece else { continue };
        let Some((id, Some(key), _)) = crate::measure_labels::cell_of(&r.path) else {
            continue;
        };
        let Some(result) = state
            .find(id)
            .filter(|x| x.turn == state.turn && is_list_of_records(x))
        else {
            continue;
        };
        match out.iter_mut().find(|l| l.result.id == result.id) {
            Some(one) if one.keys.iter().any(|k| k == key) => {}
            Some(one) => {
                one.keys.push(key.to_owned());
                one.paths.push(r.path.clone());
            }
            None => out.push(Listed {
                result,
                keys: vec![key.to_owned()],
                paths: vec![r.path.clone()],
            }),
        }
    }
    out
}

/// A list that names more than 20 rows of one read.
pub fn failures(state: &State, answer: &ModelAnswer) -> Vec<Failure> {
    listed(state, answer)
        .iter()
        .filter_map(|l| l.paths.get(MAX_LISTED))
        .map(|path| Failure::new("list", path))
        .collect()
}

/// How many rows the read's whole filter has: the matching rows when it was narrowed by `where`.
fn count_of(result: &ToolResult) -> Option<i64> {
    let count = |path: &[&str]| match result.node.get(path) {
        Some(Node::Val(Val::Count(n))) => Some(*n),
        _ => None,
    };
    count(&["matched", "count"]).or_else(|| count(&["count"]))
}

/// "• اور 15 مزید", the count as a number the panel formats.
fn more_line(env: &Env<'_>, left: i64) -> Option<Vec<AnswerPart>> {
    let sentence = env
        .words
        .text_with(env.language, MORE_ID, &[("count", COUNT_MARK)]);
    let (before, after) = sentence.split_once(COUNT_MARK)?;
    Some(vec![
        AnswerPart::Text {
            text: format!("\n• {before}"),
        },
        AnswerPart::Figure {
            cell: Cell::Number { value: left },
            dir: None,
            checked: false,
            working: None,
        },
        AnswerPart::Text {
            text: after.to_owned(),
        },
    ])
}

/// Marks the reads whose rows were left out of a filled answer, and after a list writes how many
/// more there are. The count is the read's own count less the rows named.
pub fn apply(filled: &mut Answer, env: &Env<'_>, state: &State, answer: &ModelAnswer) {
    let mut line: Option<i64> = None;
    for l in listed(state, answer) {
        let named = i64::try_from(l.keys.len()).unwrap_or(i64::MAX);
        let left = count_of(l.result).and_then(|total| total.checked_sub(named));
        if let Some(left) = left.filter(|n| *n > 0)
            && l.keys.len() >= LIST_FROM
        {
            filled.show_more.push(l.result.id.clone());
            line = line.or(Some(left));
        }
    }
    for table in &filled.tables {
        let shown = i64::try_from(table.rows.len()).unwrap_or(i64::MAX);
        let total = state
            .find(&table.result_id)
            .and_then(count_of)
            .unwrap_or(table.count);
        if total > shown && !filled.show_more.contains(&table.result_id) {
            filled.show_more.push(table.result_id.clone());
        }
    }
    // Advice names the parties to act on, not a list of the books: no line follows it.
    if answer.kind != AnswerKind::Advice
        && let Some(parts) = line.and_then(|left| more_line(env, left))
    {
        filled.parts.extend(parts);
    }
}
