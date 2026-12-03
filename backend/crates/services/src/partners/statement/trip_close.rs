//! A trip that closes with the sale of its last goods is said once (plan 111 point I7, PRD
//! FR-17.10, FR-17.12, FR-12.33). When one sale line of the closing day carries exactly the note's
//! figures (sales money, cost, result and the partner's part of it, which is his net on the note),
//! the note is left out and that sale is marked as the one that closed the trip. The note stays
//! when it says more than one line does: two or more sales that day (it is the trip total), a
//! write-off, sales over several days, or a rupee of rounding between his part and his net. A sale
//! that was reversed the same day and its reversal cancel each other and are not counted.
//!
//! Only a note, which has no amount, is ever left out. No amount and no running total changes.
//!
//! The figures compared are the ones the lines show: they come from the same drafts as the page
//! (Code Standards B5).
//!
//! Example (partner عدنان, 50%): the sale line says sales 43,240, cost 28,500, result 14,740, his
//! part 7,370, and the closing note says the same four figures with his net 7,370. One line stays,
//! marked closed.

use std::collections::{HashMap, HashSet};

use super::*;

/// The figures a sale line and a closing note both say. `part` is his part of the result on a sale
/// line and his net on a closing note.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Figures {
    sales: Paisa,
    cost: Paisa,
    result: Paisa,
    part: Paisa,
}

impl Figures {
    /// The figures of a draft, or `None` when it does not carry all four. `part` names the value of
    /// the fourth figure: `part_paisa` on a sale line, `net_paisa` on a note.
    fn of(draft: &Draft, part: &str) -> Result<Option<Figures>, ServiceError> {
        let read = |name: &str| -> Result<Option<Paisa>, ServiceError> {
            match draft.values.get(name) {
                Some(ErrorValue::Number(value)) => paisa(*value).map(Some),
                _ => Ok(None),
            }
        };
        let (Some(sales), Some(cost), Some(result), Some(part)) = (
            read("sales_paisa")?,
            read("cost_paisa")?,
            read("result_paisa")?,
            read(part)?,
        ) else {
            return Ok(None);
        };
        Ok(Some(Figures {
            sales,
            cost,
            result,
            part,
        }))
    }

    fn add(self, other: Figures) -> Result<Figures, ServiceError> {
        let sum = |a: Paisa, b: Paisa| a.checked_add(b).map_err(money_error);
        Ok(Figures {
            sales: sum(self.sales, other.sales)?,
            cost: sum(self.cost, other.cost)?,
            result: sum(self.result, other.result)?,
            part: sum(self.part, other.part)?,
        })
    }
}

/// The sales of one trip on one day.
#[derive(Default)]
struct DaySales {
    /// All of them added up, a reversal with its sign.
    sum: Figures,
    /// The last sale that is not a reversal, and its own figures.
    last: Option<(usize, Figures)>,
}

/// Leaves out each closing note that only repeats one sale of its day, and marks that sale. `events` are one partner's, in the order of the statement. Run it before counting,
/// sorting or paging, so every page agrees.
///
/// # Errors
/// `ServiceError::Db`; a money error; data that cannot be worded.
pub(super) fn fold(
    conn: &Connection,
    partner_id: i64,
    events: &mut Vec<Event>,
) -> Result<(), ServiceError> {
    let close_days: HashSet<String> = events
        .iter()
        .filter(|e| matches!(e.kind, Kind::TripClosed { .. }))
        .map(|e| e.date.clone())
        .collect();
    if close_days.is_empty() {
        return Ok(());
    }
    // The notes and what may be sales on their days, with the facts of all of them read at once.
    let picked: Vec<&Event> = events
        .iter()
        .filter(|e| close_days.contains(&e.date))
        .filter(|e| {
            matches!(
                e.kind,
                Kind::LotCredit { .. } | Kind::Venture { .. } | Kind::TripClosed { .. }
            )
        })
        .collect();
    let facts = facts_for(conn, partner_id, &picked)?;

    // By day and trip number.
    let mut sales: HashMap<(&str, i64), DaySales> = HashMap::new();
    for (index, event) in events.iter().enumerate() {
        if !close_days.contains(&event.date)
            || !matches!(event.kind, Kind::LotCredit { .. } | Kind::Venture { .. })
        {
            continue;
        }
        let draft = draft_of(partner_id, &facts, event)?;
        if draft.heading != StatementHeading::Trip || draft.detail != StatementDetail::TripCredit {
            continue;
        }
        let (Some(number), Some(figures)) = (draft.number, Figures::of(&draft, "part_paisa")?)
        else {
            continue;
        };
        let reversal = facts
            .entries
            .get(&event.entry_id)
            .is_some_and(|i| i.reverses_entry_id.is_some());
        let day = sales.entry((event.date.as_str(), number)).or_default();
        day.sum = day.sum.add(figures)?;
        if !reversal {
            day.last = Some((index, figures));
        }
    }

    let mut notes: HashSet<usize> = HashSet::new();
    let mut closing: Vec<usize> = Vec::new();
    for (index, event) in events.iter().enumerate() {
        if !matches!(event.kind, Kind::TripClosed { .. }) {
            continue;
        }
        let draft = draft_of(partner_id, &facts, event)?;
        let (Some(number), Some(figures)) = (draft.number, Figures::of(&draft, "net_paisa")?)
        else {
            continue;
        };
        let Some(day) = sales.get(&(event.date.as_str(), number)) else {
            continue;
        };
        // One line says it all: it carries the figures itself, and so does the whole day, so any
        // other line of the day is a sale and its reversal.
        if let Some((last, own)) = day.last
            && own == figures
            && day.sum == figures
        {
            notes.insert(index);
            closing.push(last);
        }
    }

    for index in closing {
        match events.get_mut(index).map(|e| &mut e.kind) {
            Some(Kind::LotCredit { closes_trip, .. } | Kind::Venture { closes_trip }) => {
                *closes_trip = true;
            }
            _ => return Err(data("a closing sale of a trip is not a sale line")),
        }
    }
    let mut index = 0_usize;
    events.retain(|_| {
        let keep = !notes.contains(&index);
        index = index.saturating_add(1);
        keep
    });
    Ok(())
}
