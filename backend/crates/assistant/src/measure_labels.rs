//! The app names the measure of a figure, never the model (plan 107, Umar 30-11-2026).
//!
//! "سب سے زیادہ کمیشن احسان سے حاصل ہوا: 7,720" was a real figure (all the commission on his goods)
//! shown as another (the commission taken from him, 3,780), with no word of which it was. So after a
//! checked answer is filled, the app writes the column's own words after each figure whose columns
//! look alike, from the Fluent files of the screens: in an answer to a ranking by commission or
//! bill, for a seller's row of view B (whose total is the commission on his goods, not the
//! commission taken from him), and for the sellers' commission of the sale reports. For a ranking
//! of sellers by the commission taken from them, it also adds the total on the top seller's goods
//! as a second line when the model left it out. Nothing is added up here.
//!
//! Example: `{{r3.rows.a29.seller_comm}}` shows "3,780 (کمیشن بیوپاری)", then "• اس کے مال پر
//! کمیشن: 7,720".

use crate::answer::{Answer, AnswerPart};
use crate::fill;
use crate::model_answer::{ModelAnswer, Piece, pieces};
use crate::results::Node;
use crate::sale_day::RankTurn;
use crate::tools::{Env, State, lookup};

/// The columns that look alike.
pub const LOOKALIKE: [&str; 6] = [
    "seller_comm",
    "buyer_comm",
    "total_comm",
    "laga",
    "buyer_total",
    "purchase_value",
];

/// The words of a seller's commission on all his goods (the commission page's column, PRD FR-9.3).
const ON_GOODS: &str = "commission-col-goods";

/// A reference to a cell of a row or of the totals: the result id, the row key (`None` for the
/// totals) and the column.
pub fn cell_of(path: &str) -> Option<(&str, Option<&str>, &str)> {
    let mut parts = path.split('.');
    let id = parts.next()?;
    match (parts.next()?, parts.next(), parts.next(), parts.next()) {
        ("rows", Some(key), Some(column), None) => Some((id, Some(key), column)),
        ("totals", Some(column), None, None) => Some((id, None, column)),
        _ => None,
    }
}

/// The Fluent messages that name a column of a view or report, joined with " + " when two.
fn names(view: &str, side: &str, row: bool, column: &str) -> Option<&'static [&'static str]> {
    Some(match column {
        "seller_comm" => &["report-col-seller-comm"],
        "buyer_comm" => &["report-col-buyer-comm"],
        "laga" => &["report-col-laga"],
        "buyer_total" => &["report-col-buyer-total"],
        "purchase_value" => &["analytics-col-purchase-value"],
        "total_comm" => match side {
            // The buyer side of a total is the buyers' commission and their Laga.
            "buyer" => &["report-col-buyer-comm", "report-col-laga"],
            "seller" => &["report-col-seller-comm"],
            // A seller's row of view B: all the commission on his goods.
            _ if view == "B" && row => &[ON_GOODS],
            _ => &["report-col-total-comm"],
        },
        _ => return None,
    })
}

/// True for the commission column of the seller bill, the seller summary and the trips (R1, R6,
/// R33): its heading says only "commission", and it is the sellers' side.
fn sellers_register_column(report: &str, column: &str) -> bool {
    column == "commission" && matches!(report, "R1" | "R6" | "R33")
}

/// The words after the figure of `path`, when the app names it: in a ranking held to a column
/// every figure of a column that looks like another; a seller's row of view B (whose total is the
/// commission on his goods); and the sellers' commission of the registers, whose heading does not
/// say whose it is (live gate of 30-11-2026: "کمیشن 5,580" was the sellers' side only).
fn label_of(env: &Env<'_>, state: &State, path: &str, held: bool) -> Option<String> {
    let (id, key, column) = cell_of(path)?;
    let result = state
        .find(id)
        .filter(|r| r.turn == state.turn && matches!(r.tool, "analytics" | "report"))?;
    let text = |field: &str| {
        result
            .input
            .get(field)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
    };
    let view = text("view");
    let register = result.tool == "report" && sellers_register_column(text("id"), column);
    let column = if register { "seller_comm" } else { column };
    let seller_row = view == "B"
        && key.is_some()
        && matches!(column, "seller_comm" | "buyer_comm" | "total_comm");
    if !(held || seller_row || register) || !LOOKALIKE.contains(&column) {
        return None;
    }
    let ids = names(view, text("side"), key.is_some(), column)?;
    Some(
        ids.iter()
            .map(|id| env.words.text(env.language, id))
            .collect::<Vec<_>>()
            .join(" + "),
    )
}

/// "Worth" words that are terms of their own: the total worth page and the net worth (FR-9.10).
const WORTH_TERMS: [&str; 2] = ["کل ", "خالص "];
/// The word a cost is never called by.
const WORTH: &str = "مالیت";
/// The Fluent message whose words are the glossary word for a cost.
const COST_ID: &str = "purchases-numbers-title";

/// `text` with every "worth" that stands for a cost written as `cost`; the terms "کل مالیت" and
/// "خالص مالیت" stay.
fn costs_named(text: &str, cost: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(WORTH) {
        out.push_str(before);
        let term = WORTH_TERMS.iter().any(|t| out.ends_with(t));
        out.push_str(if term { WORTH } else { cost });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// In an answer that shows a cost figure, the cost is called by its glossary word.
fn name_costs(answer: &mut Answer, env: &Env<'_>, model: &ModelAnswer) {
    let shows_a_cost = pieces(&model.text).iter().any(|p| match p {
        Piece::Ref(r) => cell_of(&r.path).is_some_and(|(_, _, column)| column.contains("cost")),
        Piece::Words(_) => false,
    });
    let cost = env.words.text(env.language, COST_ID);
    if !shows_a_cost || cost == COST_ID {
        return;
    }
    for part in &mut answer.parts {
        if let AnswerPart::Text { text } = part {
            *text = costs_named(text, &cost);
        }
    }
}

/// The second line of a ranking of sellers by their own commission: the key of the seller the answer
/// gave first, when it left out the total on his goods.
fn second_line<'a>(ranking: &RankTurn, cited: &[&'a str]) -> Option<(String, &'a str)> {
    let read = ranking
        .reads
        .iter()
        .find(|r| r.column == "seller_comm" && r.second == Some("total_comm"))?;
    let key = cited.iter().find_map(|path| match cell_of(path)? {
        (id, Some(key), "seller_comm") if id == read.id => Some(key),
        _ => None,
    })?;
    let total = format!("{}.rows.{key}.total_comm", read.id);
    (!cited.contains(&total.as_str())).then_some((total, key))
}

/// Writes the names after the figures of a filled answer of the model, and the second line.
pub fn apply(
    answer: &mut Answer,
    env: &Env<'_>,
    state: &State,
    model: &ModelAnswer,
    ranking: Option<&RankTurn>,
) {
    if !model.kind.has_text() {
        return;
    }
    name_costs(answer, env, model);
    let held = ranking.is_some_and(|r| r.held);
    // The label of each part, in the order the fill made them: one for each run of words and one
    // for each reference that holds a value.
    let mut labels: Vec<Option<String>> = Vec::new();
    let all = pieces(&model.text);
    let mut cited: Vec<&str> = Vec::new();
    for piece in &all {
        match piece {
            Piece::Words(_) => labels.push(None),
            Piece::Ref(r) => {
                let value = lookup(env, state, &r.path, "reference")
                    .is_ok_and(|found| matches!(found.node(), Node::Val(_)));
                if value {
                    labels.push(label_of(env, state, &r.path, held));
                    cited.push(r.path.as_str());
                }
            }
        }
    }
    if labels.len() != answer.parts.len() {
        return;
    }
    let mut parts = Vec::with_capacity(answer.parts.len());
    for (part, label) in std::mem::take(&mut answer.parts).into_iter().zip(labels) {
        parts.push(part);
        if let Some(label) = label {
            parts.push(AnswerPart::Text {
                text: format!(" ({label})"),
            });
        }
    }
    if let Some((path, _)) = ranking
        .filter(|_| held)
        .and_then(|r| second_line(r, &cited))
        && let Ok(found) = lookup(env, state, &path, "reference")
        && let Node::Val(value) = found.node()
    {
        parts.push(AnswerPart::Text {
            text: format!("\n• {}: ", env.words.text(env.language, ON_GOODS)),
        });
        parts.push(fill::part_of_val(value, None));
    }
    answer.parts = parts;
}

#[cfg(test)]
mod cost_word_tests {
    use super::costs_named;

    #[test]
    fn a_cost_is_never_called_worth_and_the_worth_terms_stay() {
        assert_eq!(costs_named("20 نگ، مالیت ", "لاگت"), "20 نگ، لاگت ");
        assert_eq!(costs_named("اس کی مالیت کی", "لاگت"), "اس کی لاگت کی");
        assert_eq!(
            costs_named("کل مالیت اور خالص مالیت", "لاگت"),
            "کل مالیت اور خالص مالیت"
        );
    }
}
