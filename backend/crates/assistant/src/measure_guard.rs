//! The measure guard (D7, plan 59 F1): an answer to "how much commission was taken from this buyer"
//! must cite the buyer side, never the total of both sides and Laga.
//!
//! Q2062 "pichle mahine Faisal se kele par kitna commission liya" read the right view (view A, Faisal,
//! banana, October) and the model cited its `total_comm`: 15,716, the seller commission 7,586 plus the
//! buyer commission 7,586 plus Laga 544. Commission taken from the buyer is his own column,
//! `buyer_comm`, 7,586. The scope guard checks the party, the item and the dates a read carries, not
//! which COLUMN of its row is cited, so the figure was real, checked, and for the wrong thing.
//!
//! When the app understood that the question asks one side's commission (`Understanding::commission_side`),
//! a cited analytics figure of the other column is not shown as it is:
//!
//! - If the answer cites the `total_comm` of a row (or of the totals), no word of it asks for the whole,
//!   and the same row of the same result has the right column, the reference is rewritten to it by the
//!   app and every check runs again. Nothing is worked out or changed: only which existing cell is
//!   cited.
//! - Anything else is refused with the reference to cite, and the model writes it again once: the
//!   other side's column (a deliberate "بیوپاری کمیشن" must not be turned into another number under the
//!   same words), more than one commission column of a row (a breakdown), a right column that is not in
//!   the result (an empty cell of a side filter), a "total" word beside the figure, and the figures
//!   made from the total (`compare`, `change`, `share`).
//!
//! The total (`total_comm`) stays the figure of a question that names no side. Nothing is added or
//! rounded here (Code Standards Q5).
//!
//! Example: the model cites `{{r4.totals.total_comm}}` for the question above; the guard rewrites it to
//! `{{r4.totals.buyer_comm}}` and the answer shows 7,586.

use mandi_services::core::auth::Language;
use mandi_services::core::money::Paisa;

use crate::check::Failure;
use crate::measure_labels::{LOOKALIKE, cell_of};
use crate::model_answer::{ModelAnswer, Piece, pieces};
use crate::results::{Node, ToolResult, Val, Words};
use crate::sale_day::{RankResult, RankTurn};
use crate::tools::State;
use crate::understand::{CommissionSide, RankedSide};

/// The commission columns of the analytics views.
const COLUMNS: [&str; 3] = ["total_comm", "seller_comm", "buyer_comm"];

/// The last names of the figures a view works out from its total commission: the compared period, the
/// change and the share of all commission. They are no figure of one side.
const FROM_TOTAL: [&str; 5] = ["compare", "change", "difference", "earlier", "share"];

/// Words in the answer that say the whole is meant, so the app never rewrites its figure.
const WHOLE_WORDS: [&str; 9] = [
    "total",
    "kul",
    "کل",
    "ٹوٹل",
    "دونوں",
    "both",
    "combined",
    "overall",
    "dono",
];

/// The column that is the figure of a side.
fn right_column(side: CommissionSide) -> &'static str {
    match side {
        CommissionSide::Buyer => "buyer_comm",
        CommissionSide::Seller => "seller_comm",
    }
}

/// The word the `side` filter of a view takes for a side.
fn right_side_word(side: CommissionSide) -> &'static str {
    match side {
        CommissionSide::Buyer => "buyer",
        CommissionSide::Seller => "seller",
    }
}

/// The `measure` of the estimator that is a side's commission.
fn right_estimate_measure(side: CommissionSide) -> &'static str {
    match side {
        CommissionSide::Buyer => "commission_buyer",
        CommissionSide::Seller => "commission_seller",
    }
}

/// What the guard decided about an answer's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Measure {
    /// Nothing to change: no commission figure of the wrong column is cited.
    Fine,
    /// Cited figures of the wrong column, each with the reference of the right one in its row: the
    /// references are rewritten (wrong path, right path).
    Repair(Vec<(String, String)>),
    /// The answer cannot be put right by the app: write it again.
    Refuse(Vec<Failure>),
}

/// A reference split into the result id, the path to the row (or `totals`) and the column.
fn split(path: &str) -> Option<(&str, &str, &str)> {
    let (id, rest) = path.split_once('.')?;
    let (row, column) = rest.rsplit_once('.')?;
    Some((id, row, column))
}

/// True when the result is a view or a report of this question's reads: the commission columns are in
/// the analytics views and in report R7 (money review).
fn is_read(result: &crate::results::ToolResult, turn: u32) -> bool {
    result.turn == turn && matches!(result.tool, "analytics" | "report")
}

/// True when the node at `row.column` of the result `id` is a figure of this question's view or report.
fn is_figure(state: &State, id: &str, row: &str, column: &str) -> bool {
    let Some(result) = state.find(id).filter(|r| is_read(r, state.turn)) else {
        return false;
    };
    let mut path: Vec<&str> = row.split('.').collect();
    path.push(column);
    matches!(result.node.get(&path), Some(Node::Val(Val::Money(_))))
}

/// A ranking by commission or bill (plan 107): each ranked row the answer cites in a column that
/// looks like another must come from the app's ranking, in the column asked, or in its second
/// column beside it. The total where a part was asked ("beopari se commission" answered with the
/// commission on his goods), a part where the total was asked, and another read (whose order may be
/// another) are refused with the cell to cite.
pub fn ranking_failures(ranking: &RankTurn, state: &State, answer: &ModelAnswer) -> Vec<Failure> {
    let cited: Vec<String> = pieces(&answer.text)
        .into_iter()
        .filter_map(|p| match p {
            Piece::Ref(r) => Some(r.path),
            Piece::Words(_) => None,
        })
        .collect();
    let rows_of = |id: &str| match state.find(id).and_then(|r| r.node.get(&["rows"])) {
        Some(Node::Keyed(rows)) => rows.iter().map(|(k, _)| k.clone()).collect(),
        _ => Vec::new(),
    };
    let mut out = Vec::new();
    for path in &cited {
        let Some((id, Some(key), column)) = cell_of(path) else {
            continue;
        };
        if let Some(right) = lot_row_of_a_seller(ranking, state, id, column) {
            out.push(Failure::measure(path, right));
            continue;
        }
        if !LOOKALIKE.contains(&column) || state.find(id).is_none_or(|r| !is_read(r, state.turn)) {
            continue;
        }
        // The rankings of this kind of row: of parties (`a29`) or of items (`i1`).
        let item = key.starts_with('i');
        let of_kind: Vec<&RankResult> = ranking
            .reads
            .iter()
            .filter(|r| (r.side == RankedSide::Items) == item)
            .collect();
        let ranked = of_kind
            .iter()
            .find(|r| rows_of(&r.id).iter().any(|k: &String| k == key));
        // A row of a report that no ranking holds (a buyer's bill beside a ranking of sellers) is
        // no ranked row; a view's row of the kind is, even outside the ten the ranking read.
        let view = state.find(id).is_some_and(|r| r.tool == "analytics");
        let Some(read) = ranked.or_else(|| of_kind.first().filter(|_| view)) else {
            continue;
        };
        let main = format!("{}.rows.{key}.{}", read.id, read.column);
        let allowed = id == read.id
            && (column == read.column || (read.second == Some(column) && cited.contains(&main)));
        if allowed {
            continue;
        }
        let keys: Vec<String> = rows_of(&read.id);
        let right = if keys.iter().any(|k| k == key) {
            Some(main)
        } else {
            keys.first()
                .map(|first| format!("{}.rows.{first}.{}", read.id, read.column))
        };
        out.push(Failure::measure(path, right));
    }
    out
}

/// A question about one seller's commission whose words say which one (plan 107 section 2c).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyHold {
    /// The seller's key, `a29`.
    pub key: String,
    /// The column the words ask.
    pub column: &'static str,
    /// The other column, allowed only beside it.
    pub second: &'static str,
}

impl PartyHold {
    /// The hold of a seller's commission taken from him, or of all of it on his goods.
    pub fn new(key: &str, on_goods: bool) -> Self {
        let (column, second) = if on_goods {
            ("total_comm", "seller_comm")
        } else {
            ("seller_comm", "total_comm")
        };
        Self {
            key: key.to_owned(),
            column,
            second,
        }
    }
}

/// A figure of the seller (his row, or the totals of a read of him alone) in a commission column
/// the words did not ask is refused with the cell to cite, unless the cell asked stands beside it.
pub fn party_failures(hold: &PartyHold, state: &State, answer: &ModelAnswer) -> Vec<Failure> {
    let cited: Vec<String> = pieces(&answer.text)
        .into_iter()
        .filter_map(|p| match p {
            Piece::Ref(r) => Some(r.path),
            Piece::Words(_) => None,
        })
        .collect();
    let mut out = Vec::new();
    for path in &cited {
        let Some((id, row, column)) = cell_of(path) else {
            continue;
        };
        if !matches!(column, "seller_comm" | "buyer_comm" | "total_comm" | "laga")
            || column == hold.column
        {
            continue;
        }
        let Some(read) = state
            .find(id)
            .filter(|r| r.turn == state.turn && r.tool == "analytics")
        else {
            continue;
        };
        let of_him = match row {
            Some(key) => key == hold.key,
            None => {
                read.input.get("seller").and_then(serde_json::Value::as_str)
                    == Some(hold.key.as_str())
            }
        };
        if !of_him {
            continue;
        }
        let asked = match row {
            Some(key) => format!("{id}.rows.{key}.{}", hold.column),
            None => format!("{id}.totals.{}", hold.column),
        };
        if column == hold.second && cited.contains(&asked) {
            continue;
        }
        out.push(Failure::measure(path, Some(asked)));
    }
    out
}

/// What is still out as an advance is the advance report's `uncovered`: its `open` also counts an
/// advance the shop's own credit to the seller already covers, which is not پیشگی باقی anywhere
/// (PRD FR-9.6; live gate of 30-11-2026). An `open` that differs from `uncovered` is refused unless
/// `uncovered` stands beside it.
pub fn advance_failures(state: &State, answer: &ModelAnswer) -> Vec<Failure> {
    let cited: Vec<String> = pieces(&answer.text)
        .into_iter()
        .filter_map(|p| match p {
            Piece::Ref(r) => Some(r.path),
            Piece::Words(_) => None,
        })
        .collect();
    let mut out = Vec::new();
    for path in &cited {
        if let Some(right) = payable_before_advance(state, &cited, path) {
            out.push(Failure::measure(path, Some(right)));
            continue;
        }
        let Some((id, row, "open")) = cell_of(path) else {
            continue;
        };
        let Some(read) = state.find(id).filter(|r| {
            r.turn == state.turn
                && r.tool == "report"
                && r.input.get("id").and_then(serde_json::Value::as_str) == Some("R26")
        }) else {
            continue;
        };
        let value = |column: &str| match row {
            Some(key) => read.node.get(&["rows", key, column]),
            None => read.node.get(&["totals", column]),
        };
        let uncovered = match row {
            Some(key) => format!("{id}.rows.{key}.uncovered"),
            None => format!("{id}.totals.uncovered"),
        };
        if value("uncovered").is_some()
            && value("open") != value("uncovered")
            && !cited.contains(&uncovered)
        {
            out.push(Failure::measure(path, Some(uncovered)));
        }
    }
    out
}

/// The columns of R10 that name the goods of a row: its lot name, or its item.
const GOODS_COLUMNS: [&str; 3] = ["lot", "item", "name"];

/// A question about the unsold stock is answered by naming its goods: at least one row of R10
/// with its goods and its نگ, when the stock holds any. A count of rows is never the answer, of
/// R10 or of any other read (live gate, 30-11-2026: the two rows of the trip report shown as
/// "باقی مال میں 2 اندراج").
pub fn unsold_failures(state: &State, answer: &ModelAnswer) -> Vec<Failure> {
    if !answer.kind.has_text() {
        return Vec::new();
    }
    let cited: Vec<String> = pieces(&answer.text)
        .into_iter()
        .filter_map(|p| match p {
            Piece::Ref(r) => Some(r.path),
            Piece::Words(_) => None,
        })
        .collect();
    let stock = state.results.iter().rev().find_map(|r| {
        let mine = r.turn == state.turn
            && r.tool == "report"
            && r.input.get("id").and_then(serde_json::Value::as_str) == Some("R10");
        match (mine, r.node.get(&["rows"])) {
            (true, Some(Node::Keyed(rows))) if !rows.is_empty() => Some((r.id.clone(), rows)),
            _ => None,
        }
    });
    let counts = cited
        .iter()
        .filter(|path| path.split('.').nth(1) == Some("count"));
    let Some((id, rows)) = stock else {
        return counts.map(|path| Failure::measure(path, None)).collect();
    };
    let named = rows.iter().any(|(key, _)| {
        let cell = |column: &str| cited.contains(&format!("{id}.rows.{key}.{column}"));
        cell("balance") && GOODS_COLUMNS.iter().any(|column| cell(column))
    });
    if named {
        return Vec::new();
    }
    let right = rows.first().map(|(key, row)| {
        let column = GOODS_COLUMNS
            .iter()
            .find(|column| row.get(&[*column]).is_some_and(is_value))
            .unwrap_or(&"item");
        format!("{{{{{id}.rows.{key}.{column}}}}} {{{{{id}.rows.{key}.balance}}}}")
    });
    let at = counts
        .chain(cited.iter())
        .next()
        .map_or("text", String::as_str);
    vec![Failure::measure(at, right)]
}

/// View A narrowed to a buyer holds `gross`, the SELLERS' amount of the goods he bought; what he
/// bought is view C's purchase value, or the value in R2 or R5 (live gate, 30-11-2026: view A's
/// figure shown as what مانی bought, right only because the two rates were equal). `Some` cell of
/// the buyer's side already read, to cite instead.
pub fn buyer_side_failures(state: &State, answer: &ModelAnswer) -> Vec<Failure> {
    let text = |result: &ToolResult, field: &str| {
        result
            .input
            .get(field)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    let right = state.results.iter().rev().find_map(|r| {
        if r.turn != state.turn {
            return None;
        }
        let column = match (r.tool, text(r, "view"), text(r, "id")) {
            ("analytics", Some(view), _) if view == "C" && text(r, "buyer").is_some() => {
                "purchase_value"
            }
            ("report", _, Some(id))
                if matches!(id.as_str(), "R2" | "R5") && text(r, "party").is_some() =>
            {
                "value"
            }
            _ => return None,
        };
        r.node
            .get(&["totals", column])
            .filter(|n| is_value(n))
            .map(|_| format!("{}.totals.{column}", r.id))
    });
    pieces(&answer.text)
        .into_iter()
        .filter_map(|p| match p {
            Piece::Ref(r) => Some(r.path),
            Piece::Words(_) => None,
        })
        .filter(|path| {
            cell_of(path).is_some_and(|(id, _, column)| {
                column == "gross"
                    && state.find(id).is_some_and(|r| {
                        r.turn == state.turn
                            && r.tool == "analytics"
                            && text(r, "view").as_deref() == Some("A")
                            && text(r, "buyer").is_some()
                    })
            })
        })
        .map(|path| Failure::measure(&path, right.clone()))
        .collect()
}

/// The line of the day summary (R34) that adds the money paid on the spot and the receipts.
const CASH_RECEIVED_LINE: &str = "report-r34-buyers-received";

/// For a question about money paid on the spot: the day summary's "cash received" line also holds
/// the وصولی, so it is never shown for it, however equal on a day with none (live gate,
/// 30-11-2026). `Some` paid total already read (R5, R3 or the register with money paid).
pub fn paid_on_spot_failures(words: &Words, state: &State, answer: &ModelAnswer) -> Vec<Failure> {
    let lines = [Language::Ur, Language::En].map(|l| words.text(l, CASH_RECEIVED_LINE));
    let paid = state.results.iter().rev().find_map(|r| {
        (r.turn == state.turn && r.tool == "report")
            .then(|| r.node.get(&["totals", "paid"]).filter(|n| is_value(n)))
            .flatten()
            .map(|_| format!("{}.totals.paid", r.id))
    });
    pieces(&answer.text)
        .into_iter()
        .filter_map(|p| match p {
            Piece::Ref(r) => Some(r.path),
            Piece::Words(_) => None,
        })
        .filter(|path| {
            cell_of(path).is_some_and(|(id, key, _)| {
                key.is_some_and(|key| {
                    state
                        .find(id)
                        .filter(|r| r.turn == state.turn && r.tool == "report")
                        .is_some_and(|r| {
                            matches!(
                                r.node.get(&["rows", key, "item"]),
                                Some(Node::Str(line)) if lines.contains(line)
                            )
                        })
                })
            })
        })
        .map(|path| Failure::measure(&path, paid.clone()))
        .collect()
}

/// For a question about one بکری that asks no quantity: the نگ of the seller bill or the seller
/// summary (R1, R6) are shown only beside its value, خام بکری.
pub fn bikri_value_failures(state: &State, answer: &ModelAnswer) -> Vec<Failure> {
    let cited: Vec<String> = pieces(&answer.text)
        .into_iter()
        .filter_map(|p| match p {
            Piece::Ref(r) => Some(r.path),
            Piece::Words(_) => None,
        })
        .collect();
    cited
        .iter()
        .filter_map(|path| {
            let (id, None, "qty") = cell_of(path)? else {
                return None;
            };
            let read = state.find(id).filter(|r| {
                r.turn == state.turn
                    && r.tool == "report"
                    && matches!(
                        r.input.get("id").and_then(serde_json::Value::as_str),
                        Some("R1" | "R6")
                    )
            })?;
            read.node
                .get(&["totals", "gross"])
                .filter(|n| is_value(n))?;
            let value = format!("{id}.totals.gross");
            (!cited.contains(&value)).then(|| Failure::measure(path, Some(value)))
        })
        .collect()
}

/// In a ranking of sellers, a row of the seller bill or the seller summary (R1, R6) is one lot,
/// only a part of its seller's figure: `Some` with the ranking's cell to cite (live gate,
/// 30-11-2026: one lot's 2,280 shown as the day's top seller, whose figure was 3,780).
fn lot_row_of_a_seller(
    ranking: &RankTurn,
    state: &State,
    id: &str,
    column: &str,
) -> Option<Option<String>> {
    let sellers_only = ranking.reads.iter().all(|r| r.side == RankedSide::Sellers);
    if !sellers_only || !matches!(column, "commission" | "seller_comm") {
        return None;
    }
    state.find(id).filter(|r| {
        r.turn == state.turn
            && r.tool == "report"
            && matches!(
                r.input.get("id").and_then(serde_json::Value::as_str),
                Some("R1" | "R6")
            )
    })?;
    Some(ranking.reads.first().and_then(|read| {
        let rows = state.find(&read.id)?.node.get(&["rows"]);
        let Some(Node::Keyed(rows)) = rows else {
            return None;
        };
        let (first, _) = rows.first()?;
        Some(format!("{}.rows.{first}.{}", read.id, read.column))
    }))
}

/// What the shop still has to pay is net of the advances (PRD FR-9.6). R24's `payable` is before
/// them, so where there is an advance it is shown only beside it, or when it equals the tile
/// `sellers_payable` (live gate, 30-11-2026: "ادائیگی باقی 440,840" where the tile said 340,840).
/// `Some` with the cell to cite instead. The cells are only compared, never worked out.
fn payable_before_advance(state: &State, cited: &[String], path: &str) -> Option<String> {
    let (id, row, "payable") = cell_of(path)? else {
        return None;
    };
    let read = state.find(id).filter(|r| {
        r.turn == state.turn
            && r.tool == "report"
            && r.input.get("id").and_then(serde_json::Value::as_str) == Some("R24")
    })?;
    let money = |node: Option<&Node>| match node {
        Some(Node::Val(Val::Money(m))) => Some(m.paisa),
        _ => None,
    };
    let cell = |column: &str| match row {
        Some(key) => money(read.node.get(&["rows", key, column])),
        None => money(read.node.get(&["totals", column])),
    };
    let at = |column: &str| match row {
        Some(key) => format!("{id}.rows.{key}.{column}"),
        None => format!("{id}.totals.{column}"),
    };
    let advance = cell("advance_open")?;
    if advance == Paisa::ZERO || cited.contains(&at("advance_open")) {
        return None;
    }
    // A seller's row has its balance; the totals and a section's heading row have none to cite.
    let has_balance = row.is_some_and(|key| {
        read.node
            .get(&["rows", key, "balance"])
            .is_some_and(is_value)
    });
    if has_balance {
        return Some(at("balance"));
    }
    let tile = state.results.iter().find_map(|r| {
        (r.turn == state.turn && r.tool == "tiles")
            .then(|| money(r.node.get(&["sellers_payable", "amount"])))
            .flatten()
            .map(|amount| (r.id.clone(), amount))
    });
    match tile {
        Some((_, amount)) if cell("payable") == Some(amount) => None,
        Some((tiles, _)) => Some(format!("{tiles}.sellers_payable.amount")),
        None => Some(at("advance_open")),
    }
}

fn is_value(node: &Node) -> bool {
    matches!(node, Node::Val(_))
}

/// The failures that stand for repairs the app did not (or could not) make: each wrong reference, with
/// the right one to cite.
pub fn repair_failures(repairs: &[(String, String)]) -> Vec<Failure> {
    repairs
        .iter()
        .map(|(wrong, right)| Failure::measure(wrong, Some(right.clone())))
        .collect()
}

/// True when a `calculate` result (`c1`) was made from commission cells of a column that is not the
/// side's: its figure is made of the wrong thing, whatever its own name.
fn calc_of_wrong_column(
    state: &State,
    id: &str,
    right: &str,
    side: CommissionSide,
    laga_asked: bool,
    depth: u8,
) -> bool {
    let Some(result) = state
        .find(id)
        .filter(|r| r.turn == state.turn && r.tool == "calculate")
    else {
        return false;
    };
    let Some(inputs) = result.input.get("inputs").and_then(|v| v.as_array()) else {
        return false;
    };
    inputs.iter().filter_map(|v| v.as_str()).any(|path| {
        // A calculation inside this one (`c1.result`), a few levels deep.
        if let Some((inner, _)) = path.split_once('.')
            && depth < 3
            && calc_of_wrong_column(
                state,
                inner,
                right,
                side,
                laga_asked,
                depth.saturating_add(1),
            )
        {
            return true;
        }
        // A Laga added to a commission when no Laga was asked (`buyer_comm` + `laga`) is no figure of one
        // side's commission, though neither input is the wrong column (money review 8).
        if !laga_asked
            && path.rsplit('.').next() == Some("laga")
            && path
                .split_once('.')
                .is_some_and(|(rid, _)| state.find(rid).is_some_and(|r| is_read(r, state.turn)))
        {
            return true;
        }
        // A wildcard input (`r4.rows.*.total_comm`) names every row: its column is the figure.
        if path.contains(".*")
            && let Some((rid, _)) = path.split_once('.')
            && state.find(rid).is_some_and(|r| is_read(r, state.turn))
            && path
                .rsplit('.')
                .next()
                .is_some_and(|column| COLUMNS.contains(&column) && column != right)
        {
            return true;
        }
        not_a_side_source(state, path, side, laga_asked)
            || split(path).is_some_and(|(rid, row, column)| {
                COLUMNS.contains(&column) && column != right && is_figure(state, rid, row, column)
            })
    })
}

/// True when the reference points into a source that has no figure of ONE side's commission, so a
/// commission figure taken from it is the total of both sides and Laga under another name (money
/// review, 4th and 5th). It is the other way round from a list of names: only the views and reports that
/// do hold a side are allowed for a question that asks a side (the views A, B and C, and the reports R1,
/// R6 and R7 by their columns, checked in `plan`); every other source is refused as a whole, so a new
/// total (a tile, the series, a matrix cell, a top list, the day total sheet) can never slip through:
/// - the tiles (`today_commission`);
/// - the views D, E, G, H, I and J (matrix cells, series, peak and lowest, top lists, gardens, trips);
/// - the reports R33, R34 and R36 (trips, the day total sheet, gardens);
/// - for a buyer-side question, the seller's `commission` column of R1 and R6;
/// - an `estimate` of another commission than the side's (`commission_all`, `laga`, the other side).
///
/// The model re-reads what it needs (view A with the party and item) and writes again, once.
fn not_a_side_source(state: &State, path: &str, side: CommissionSide, laga_asked: bool) -> bool {
    let Some((id, rest)) = path.split_once('.') else {
        return false;
    };
    let Some(result) = state.find(id).filter(|r| r.turn == state.turn) else {
        return false;
    };
    let input = |field: &str| result.input.get(field).and_then(|v| v.as_str());
    match result.tool {
        "tiles" => true,
        // An estimate of the commission of both sides, of Laga, or of the other side is not this side's.
        "estimate" => {
            let measure = input("measure");
            // The Laga of the buyers is asked too: its estimate is the figure of that part.
            if measure == Some("laga") && laga_asked && side == CommissionSide::Buyer {
                return false;
            }
            matches!(
                measure,
                Some("commission_all" | "commission_seller" | "commission_buyer" | "laga")
            ) && measure != Some(right_estimate_measure(side))
        }
        // These views take a side filter: for a seller side, read with it, their cells ARE the seller
        // commission (the estimator reads view G that way); read with no side or the other, they hold the
        // total.
        // For a BUYER side the side filter gives the buyer commission PLUS Laga in these views (their
        // figure is `total_comm` of the side), so they stay refused whatever the filter: the model cites
        // the `buyer_comm` column of view A or C or of R7 (money review, 7th). For a seller side the
        // filter leaves the seller commission alone.
        "analytics" => {
            matches!(input("view"), Some("D" | "E" | "G" | "H" | "I" | "J"))
                && (side == CommissionSide::Buyer || input("side") != Some(right_side_word(side)))
        }
        "report" => match input("id") {
            Some("R33" | "R34" | "R36") => true,
            Some("R1" | "R6") => {
                side == CommissionSide::Buyer && rest.rsplit('.').next() == Some("commission")
            }
            _ => false,
        },
        _ => false,
    }
}

/// What to do with the commission figures `text` cites, for a question that asks `side`. `laga_asked` is
/// true when the question asks a Laga too: the total of the row then stands for the commission and the
/// Laga together, which is no figure of one side, so it is refused and never rewritten.
pub fn plan(text: &str, state: &State, side: CommissionSide, laga_asked: bool) -> Measure {
    let right = right_column(side);
    let says_whole = pieces(text).iter().any(|p| match p {
        Piece::Words(w) => w
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| WHOLE_WORDS.contains(&word)),
        Piece::Ref(_) => false,
    });
    // A Laga cited beside the commission: `total_comm` then stands for the commission and the Laga
    // together, which is not the figure of one side either (it holds the seller's commission), so it is
    // refused and never rewritten.
    let cites_laga = laga_asked
        || pieces(text).iter().any(|p| match p {
            Piece::Ref(r) => r.path.ends_with(".laga"),
            Piece::Words(_) => false,
        });
    let mut wrong: Vec<(String, String)> = Vec::new();
    let mut rows_with_right: Vec<String> = Vec::new();
    let mut refused: Vec<Failure> = Vec::new();
    let mut columns_by_row: Vec<(String, Vec<&str>)> = Vec::new();
    for piece in pieces(text) {
        let Piece::Ref(r) = piece else { continue };
        if not_a_side_source(state, &r.path, side, laga_asked) {
            refused.push(Failure::measure(&r.path, None));
            continue;
        }
        let Some((id, row, column)) = split(&r.path) else {
            // `c1.result`: a calculation made from the other column.
            if let Some((id, _)) = r.path.split_once('.')
                && calc_of_wrong_column(state, id, right, side, laga_asked, 0)
            {
                refused.push(Failure::measure(&r.path, None));
            }
            continue;
        };
        // A figure worked out from the total of both sides is no figure of one side.
        if FROM_TOTAL.contains(&column) && state.find(id).is_some_and(|x| is_read(x, state.turn)) {
            refused.push(Failure::measure(&r.path, None));
            continue;
        }
        let Some(column) = COLUMNS.iter().find(|c| **c == column) else {
            continue;
        };
        if !is_figure(state, id, row, column) {
            continue;
        }
        let key = format!("{id}.{row}");
        match columns_by_row.iter_mut().find(|(k, _)| *k == key) {
            Some((_, cols)) => {
                if !cols.contains(column) {
                    cols.push(column);
                }
            }
            None => columns_by_row.push((key.clone(), vec![column])),
        }
        if *column == right {
            rows_with_right.push(key);
            continue;
        }
        let fixed = format!("{id}.{row}.{right}");
        if !is_figure(state, id, row, right) {
            refused.push(Failure::measure(&r.path, None));
        } else if *column == "total_comm" && !says_whole && !cites_laga {
            wrong.push((r.path.clone(), fixed));
        } else {
            // The other side's column, or a word that asks for the whole: the model decides.
            refused.push(Failure::measure(&r.path, Some(fixed)));
        }
    }
    // A row cited by two commission columns is a breakdown, or a mix: the app does not choose.
    for (key, cols) in &columns_by_row {
        if cols.len() > 1 && wrong.iter().any(|(w, _)| w.starts_with(key.as_str())) {
            for (path, fixed) in std::mem::take(&mut wrong) {
                if path.starts_with(key.as_str()) {
                    refused.push(Failure::measure(&path, Some(fixed)));
                } else {
                    wrong.push((path, fixed));
                }
            }
        }
    }
    if !refused.is_empty() {
        return Measure::Refuse(refused);
    }
    if wrong.is_empty() {
        Measure::Fine
    } else {
        Measure::Repair(wrong)
    }
}

/// The text with each wrong reference written as the right one. `None` when nothing changed.
pub fn rewrite(text: &str, repairs: &[(String, String)]) -> Option<String> {
    let mut changed = false;
    let mut out = String::new();
    for piece in pieces(text) {
        match piece {
            Piece::Words(w) => out.push_str(&w),
            Piece::Ref(r) => match repairs.iter().find(|(wrong, _)| *wrong == r.path) {
                Some((_, right)) => {
                    out.push_str(&format!("{{{{{right}}}}}"));
                    changed = true;
                }
                None => out.push_str(text.get(r.start..r.end).unwrap_or("")),
            },
        }
    }
    changed.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reference_is_split_into_result_row_and_column() {
        assert_eq!(
            split("r4.rows.i1.total_comm"),
            Some(("r4", "rows.i1", "total_comm"))
        );
        assert_eq!(
            split("r4.totals.buyer_comm"),
            Some(("r4", "totals", "buyer_comm"))
        );
        assert_eq!(split("r4"), None);
        assert_eq!(split("r4.total_comm"), None);
    }

    #[test]
    fn only_the_cited_reference_is_rewritten_and_nothing_else_changes() {
        let repairs = vec![(
            "r4.totals.total_comm".to_owned(),
            "r4.totals.buyer_comm".to_owned(),
        )];
        assert_eq!(
            rewrite(
                "اس سے {{r4.totals.total_comm}} اور {{r4.totals.laga}}",
                &repairs
            )
            .as_deref(),
            Some("اس سے {{r4.totals.buyer_comm}} اور {{r4.totals.laga}}")
        );
        assert_eq!(rewrite("{{r4.totals.laga}}", &repairs), None);
        assert_eq!(rewrite("no references", &repairs), None);
    }

    #[test]
    fn the_right_column_of_a_side_is_its_own() {
        assert_eq!(right_column(CommissionSide::Buyer), "buyer_comm");
        assert_eq!(right_column(CommissionSide::Seller), "seller_comm");
    }
}
