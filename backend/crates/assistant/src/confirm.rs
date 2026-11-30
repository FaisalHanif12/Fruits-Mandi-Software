//! Ask back instead of guessing (plan 107 section 2b, Umar 30-11-2026).
//!
//! A seller has two commission figures: the one taken from him (`seller_comm`) and all of it on his
//! goods (`total_comm`). When the words do not say which is asked ("ehsan se kitna commission bana")
//! and the two differ, the answer is a short question with ہاں and نہیں, and shows no figure. ہاں
//! answers with the first reading and نہیں with the second, from the read already made, with no
//! model call. It is asked only where no period is named, so it is about every day up to today (a
//! question with a period keeps its two named lines, plan 82). Nothing here works out a figure: the
//! two cells are only compared for equality (Code Standards Q5).

use mandi_services::core::auth::Language;

use crate::answer::ConfirmOption;
use crate::model_answer::{AnswerKind, ModelAnswer, Piece, pieces};
use crate::results::{Node, Val, Words};
use crate::tools::State;

/// One reading of the question: the column it shows (also the key of its button), the Fluent
/// message that names it, and the role of the sentence that answers it.
struct Reading {
    column: &'static str,
    label: &'static str,
    role: &'static str,
}

/// The two readings, the one ہاں stands for first.
const READINGS: [Reading; 2] = [
    Reading {
        column: "seller_comm",
        label: "report-col-seller-comm",
        role: "seller-own",
    },
    Reading {
        column: "total_comm",
        label: "commission-col-goods",
        role: "seller-goods",
    },
];

/// The seller's row both readings come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmCase {
    /// The view B result, read with no dates.
    pub result: String,
    /// The seller's row key, `a29`.
    pub row: String,
}

impl ConfirmCase {
    fn cell(&self, column: &str) -> String {
        format!("{{{{{}.rows.{}.{column}}}}}", self.result, self.row)
    }
}

/// The buttons, in order.
pub fn options() -> Vec<ConfirmOption> {
    READINGS
        .iter()
        .map(|r| ConfirmOption {
            key: r.column.to_owned(),
            label_id: r.label.to_owned(),
        })
        .collect()
}

/// The case of a seller's row in a view B read of every day: `None` when the read is of another view
/// or of some days only, the row is missing, or the two figures are the same (nothing to ask).
pub fn case_of(state: &State, result: &str, row: &str) -> Option<ConfirmCase> {
    let read = state
        .find(result)
        .filter(|r| r.turn == state.turn && r.tool == "analytics")?;
    let input = |field: &str| read.input.get(field).and_then(serde_json::Value::as_str);
    if input("view") != Some("B") || input("from").is_some() || input("to").is_some() {
        return None;
    }
    let money = |column: &str| match read.node.get(&["rows", row, column]) {
        Some(Node::Val(Val::Money(m))) => Some(m.paisa),
        _ => None,
    };
    let [first, second] = [money(READINGS[0].column)?, money(READINGS[1].column)?];
    let named = matches!(read.node.get(&["rows", row, "name"]), Some(Node::Val(_)));
    (first != second && named).then(|| ConfirmCase {
        result: result.to_owned(),
        row: row.to_owned(),
    })
}

/// The case the model asked back with: its text holds exactly the two readings of one seller's row,
/// and no other reference (plan 107 section 2b point 3).
pub fn case_of_reply(state: &State, reply: &ModelAnswer) -> Option<ConfirmCase> {
    let refs: Vec<String> = pieces(&reply.text)
        .into_iter()
        .filter_map(|p| match p {
            Piece::Ref(r) => Some(r.path),
            Piece::Words(_) => None,
        })
        .collect();
    let [first, second] = refs.as_slice() else {
        return None;
    };
    let cell = |path: &str| {
        let (id, key, column) = crate::measure_labels::cell_of(path)?;
        Some((id.to_owned(), key?.to_owned(), column.to_owned()))
    };
    let (a, b) = (cell(first)?, cell(second)?);
    let readings = [READINGS[0].column, READINGS[1].column];
    let both = a.2 != b.2 && readings.contains(&a.2.as_str()) && readings.contains(&b.2.as_str());
    (a.0 == b.0 && a.1 == b.1 && both)
        .then(|| case_of(state, &a.0, &a.1))
        .flatten()
}

fn written(text: String) -> ModelAnswer {
    ModelAnswer {
        kind: AnswerKind::Answer,
        text,
        show: Vec::new(),
        next: Vec::new(),
        choose: None,
        entry: None,
        nearest: None,
    }
}

/// A Fluent message with its arguments, `None` when the message is missing.
fn message(words: &Words, language: Language, id: &str, args: &[(&str, &str)]) -> Option<String> {
    let text = words.text_with(language, id, args);
    (text != id && !text.trim().is_empty()).then_some(text)
}

fn name_and_period(
    words: &Words,
    language: Language,
    case: &ConfirmCase,
) -> Option<(String, String)> {
    let period = message(
        words,
        language,
        "assistant-instant-period",
        &[("shape", "all")],
    )?;
    Some((case.cell("name"), period))
}

/// The question: whom it is about and what ہاں and نہیں stand for. It holds no figure.
pub fn question(words: &Words, language: Language, case: &ConfirmCase) -> Option<ModelAnswer> {
    let (name, period) = name_and_period(words, language, case)?;
    let args = [("name", name.as_str()), ("period", period.as_str())];
    message(words, language, "assistant-confirm-commission", &args).map(written)
}

/// The answer of the reading `column`, in the reviewed sentence of a commission.
pub fn answer(
    words: &Words,
    language: Language,
    case: &ConfirmCase,
    column: &str,
) -> Option<ModelAnswer> {
    let reading = READINGS.iter().find(|r| r.column == column)?;
    let (name, period) = name_and_period(words, language, case)?;
    let figure = case.cell(reading.column);
    let args = [
        ("role", reading.role),
        ("name", name.as_str()),
        ("period", period.as_str()),
        ("figure", figure.as_str()),
    ];
    message(words, language, "assistant-instant-commission", &args).map(written)
}
