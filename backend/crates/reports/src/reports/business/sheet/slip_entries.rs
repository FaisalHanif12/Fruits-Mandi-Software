//! The named entries of a party's day slip (plan 112, PRD FR-19.12, FR-12.43).
//!
//! No figure of the slip is worked out here: the figures are the day's (`figures`). This file
//! lists the journal entries behind two of them, each under its own name and number, and holds
//! their sum to the figure printed. A list that does not add up is an error, never a printed wrong
//! slip (plan 42, money agent rule 3). The lines are the ones the figures count: posted, dated the
//! day, the two halves of a same-day cancel or edit left out.
//!
//! * **Other entries**: every entry on the party that day that is not the sale, not a buyer's
//!   وصولی or a seller's ادائیگی (they are "paid today"), not the opening balance (its own line)
//!   and not the پیشگی of a lot (its own line).
//! * **Paid today**: the money paid on the spot (a buyer) or the نقد given with the lots (a
//!   seller), and each وصولی or ادائیگی. Listed only when there is such a voucher.
//! * A slip of one بکری has the sale of that بکری only, so everything else of the day, the other
//!   بکری and the vouchers, is in "other entries".
//!
//! Example: buyer مانی's day holds only a پیشگی of 200,000: other entries = "پیشگی 4: 200,000
//! بنام".

use super::activity::{SAME_DAY_PAIR, net_cell};
use super::*;
use crate::reports::model::SlipEntry;

/// One journal entry on the party on the day.
#[derive(Debug, Clone)]
pub(super) struct DayEntry {
    posting_type: String,
    source_type: String,
    source_id: i64,
    /// The number of its voucher, بکری or پھل entry.
    number: Option<i64>,
    /// A payment typed as a پیشگی to a buyer (PRD FR-15.11).
    peshgi: bool,
    dr: Paisa,
    cr: Paisa,
}

/// The entries on one party on one day, oldest first. The entries of the day are read first and
/// their lines after: one day has few entries, while a busy party has years of lines.
pub(super) fn day_entries(
    conn: &Connection,
    account: i64,
    person: &str,
    day: &str,
) -> Result<Vec<DayEntry>, ReportsError> {
    let sql = format!(
        "SELECT e.posting_type, e.source_type, e.source_id,
                COALESCE(b.number, v.number, f.number), v.entered_as IS 'advance',
                SUM(l.dr_paisa), SUM(l.cr_paisa)
         FROM journal_entries e INDEXED BY idx_journal_entries_entry_date
         CROSS JOIN journal_lines l ON l.entry_id = e.id
         LEFT JOIN bikri_entries b ON e.source_type = 'bikri' AND b.id = e.source_id
         LEFT JOIN vouchers v ON e.source_type = 'voucher' AND v.id = e.source_id
         LEFT JOIN fruit_takes f ON e.source_type = 'fruit' AND f.id = e.source_id
         WHERE e.entry_date = ?3 AND e.status = 'posted' AND l.account_id = ?1
           AND COALESCE(l.chukta_person_key, '') = ?2 AND NOT ({SAME_DAY_PAIR})
         GROUP BY e.id
         ORDER BY e.id"
    );
    let mut statement = conn.prepare_cached(&sql)?;
    let rows = statement
        .query_map(params![account, person, day], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, bool>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(
            |(posting_type, source_type, source_id, number, peshgi, dr, cr)| {
                Ok(DayEntry {
                    posting_type,
                    source_type,
                    source_id,
                    number,
                    peshgi,
                    dr: paisa(dr)?,
                    cr: paisa(cr)?,
                })
            },
        )
        .collect()
}

/// Which slip the entries are listed for, and the figures their lists must add up to.
pub(super) struct Wanted<'a> {
    pub(super) buyer: bool,
    /// The بکری of a "this بکری" slip; empty for the day's slip.
    pub(super) only_bikri: &'a [i64],
    /// Paid on the spot on the lines of the slip, or the نقد given with its lots.
    pub(super) on_spot: Paisa,
    /// The "paid today" figure of the slip.
    pub(super) paid: Paisa,
    /// The "other entries" figure of the slip, debit positive, without the opening balance and the
    /// پیشگی of the lots, which are lines of their own.
    pub(super) other: Paisa,
}

/// The two lists of a slip.
#[derive(Debug, Default)]
pub(super) struct Named {
    pub(super) paid: Vec<SlipEntry>,
    pub(super) other: Vec<SlipEntry>,
}

/// Where an entry of the day is shown.
#[derive(Debug, PartialEq, Eq)]
enum Place {
    /// Already on the slip: the sale, the opening balance, the پیشگی of a lot.
    Shown,
    Paid,
    Other,
}

fn place(entry: &DayEntry, wanted: &Wanted<'_>) -> Place {
    let posting = entry.posting_type.as_str();
    if posting == "opening" {
        return Place::Shown;
    }
    let whole_day = wanted.only_bikri.is_empty();
    if entry.source_type == "bikri" {
        let sale = matches!(posting, "bikri_first" | "bikri_later");
        let lot_advance = !wanted.buyer && posting == "advance";
        if (sale || lot_advance) && (whole_day || wanted.only_bikri.contains(&entry.source_id)) {
            return Place::Shown;
        }
    }
    let paid_type = if wanted.buyer { "receipt" } else { "payment" };
    if whole_day && posting == paid_type {
        Place::Paid
    } else {
        Place::Other
    }
}

/// The word of an entry: its document label, with a buyer's payment named for what it is.
fn type_id(entry: &DayEntry, buyer: bool) -> String {
    match entry.posting_type.as_str() {
        "payment" if buyer && entry.peshgi => ids::doc_id("advance"),
        "payment" if buyer => ids::SLIP_CASH_LENT.to_owned(),
        // A later sale of another بکری is that بکری, as the statements write it.
        "bikri_later" => ids::doc_id("bikri_first"),
        posting => ids::doc_id_of(posting, &entry.source_type),
    }
}

/// The postings of one بکری (its first and its later sales) as one entry; the پیشگی of its lots
/// stays apart. Only a slip of one بکری meets them, for the other بکری of the day.
fn joined(entries: Vec<&DayEntry>) -> Result<Vec<DayEntry>, ReportsError> {
    let mut out: Vec<DayEntry> = Vec::with_capacity(entries.len());
    for entry in entries {
        let advance = entry.posting_type == "advance";
        let same = out.iter_mut().find(|j| {
            entry.source_type == "bikri"
                && j.source_type == "bikri"
                && j.source_id == entry.source_id
                && (j.posting_type == "advance") == advance
        });
        match same {
            Some(one) => {
                add(&mut one.dr, entry.dr)?;
                add(&mut one.cr, entry.cr)?;
            }
            None => out.push(entry.clone()),
        }
    }
    // A بکری paid in full on the spot changes nothing on him.
    out.retain(|j| j.source_type != "bikri" || j.dr != j.cr);
    Ok(out)
}

/// The named lists of a slip.
///
/// # Errors
/// `ReportsError::Data` when a list does not add up to the figure of the slip;
/// `ReportsError::Money` if a sum does not fit.
pub(super) fn named(entries: &[DayEntry], wanted: &Wanted<'_>) -> Result<Named, ReportsError> {
    let of = |place_wanted: Place| -> Vec<&DayEntry> {
        entries
            .iter()
            .filter(|e| place(e, wanted) == place_wanted)
            .collect()
    };

    let mut paid = Vec::new();
    let mut paid_sum = wanted.on_spot;
    for entry in of(Place::Paid) {
        // A وصولی is a credit on a buyer; an ادائیگی is a debit on a seller.
        let amount = if wanted.buyer {
            entry.cr.checked_sub(entry.dr)?
        } else {
            entry.dr.checked_sub(entry.cr)?
        };
        add(&mut paid_sum, amount)?;
        paid.push(SlipEntry {
            type_id: type_id(entry, wanted.buyer),
            number: entry.number,
            cell: Cell::Money { paisa: amount },
        });
    }
    if !paid.is_empty() && wanted.on_spot != Paisa::ZERO {
        let label = if wanted.buyer {
            ids::SLIP_PAID_ON_SPOT
        } else {
            ids::SLIP_CASH_WITH_LOTS
        };
        paid.insert(
            0,
            SlipEntry {
                type_id: label.to_owned(),
                number: None,
                cell: Cell::Money {
                    paisa: wanted.on_spot,
                },
            },
        );
    }

    let mut other = Vec::new();
    let mut other_sum = Paisa::ZERO;
    for entry in joined(of(Place::Other))? {
        let net = entry.dr.checked_sub(entry.cr)?;
        add(&mut other_sum, net)?;
        other.push(SlipEntry {
            type_id: type_id(&entry, wanted.buyer),
            number: entry.number,
            cell: net_cell(net)?,
        });
    }

    if paid_sum != wanted.paid || other_sum != wanted.other {
        return Err(ReportsError::Data(
            "the entries of a slip do not add up to its figures".to_owned(),
        ));
    }
    Ok(Named { paid, other })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rupees(n: i64) -> Paisa {
        Paisa::from_rupees(n).unwrap()
    }

    fn entry(posting: &str, source: &str, id: i64, dr: i64, cr: i64) -> DayEntry {
        DayEntry {
            posting_type: posting.to_owned(),
            source_type: source.to_owned(),
            source_id: id,
            number: Some(id),
            peshgi: false,
            dr: rupees(dr),
            cr: rupees(cr),
        }
    }

    fn names(list: &[SlipEntry]) -> Vec<(&str, Option<i64>)> {
        list.iter()
            .map(|e| (e.type_id.as_str(), e.number))
            .collect()
    }

    fn wanted<'a>(buyer: bool, only: &'a [i64], spot: i64, paid: i64, other: i64) -> Wanted<'a> {
        Wanted {
            buyer,
            only_bikri: only,
            on_spot: rupees(spot),
            paid: rupees(paid),
            other: Paisa::ZERO.checked_add(rupees(other)).unwrap(),
        }
    }

    #[test]
    fn a_buyers_day_names_each_voucher() {
        let mut peshgi = entry("payment", "voucher", 4, 200_000, 0);
        peshgi.peshgi = true;
        let entries = [
            entry("bikri_first", "bikri", 1, 12_880, 2_000),
            entry("receipt", "voucher", 3, 0, 10_000),
            entry("payment", "voucher", 2, 3_000, 0),
            peshgi,
            entry("opening", "account", 9, 500, 0),
        ];
        let named = named(&entries, &wanted(true, &[], 2_000, 12_000, 203_000)).unwrap();
        // Paid on the spot first, then the وصولی: they add up to the 12,000 paid.
        assert_eq!(
            names(&named.paid),
            vec![
                (ids::SLIP_PAID_ON_SPOT, None),
                ("report-doc-receipt", Some(3))
            ]
        );
        // The sale and the opening are on the slip already; cash lent and a پیشگی have their names.
        assert_eq!(
            names(&named.other),
            vec![
                (ids::SLIP_CASH_LENT, Some(2)),
                ("report-doc-advance", Some(4))
            ]
        );
    }

    #[test]
    fn a_sellers_lot_advance_has_its_own_line_and_a_payment_is_paid() {
        let entries = [
            entry("bikri_first", "bikri", 5, 1_000, 24_000),
            entry("advance", "bikri", 5, 700, 0),
            entry("payment", "voucher", 2, 4_000, 0),
            entry("advance", "voucher", 4, 17_000, 0),
            entry("receipt", "voucher", 6, 0, 300),
        ];
        let named = named(&entries, &wanted(false, &[], 1_000, 5_000, 16_700)).unwrap();
        assert_eq!(
            names(&named.paid),
            vec![
                (ids::SLIP_CASH_WITH_LOTS, None),
                ("report-doc-payment", Some(2))
            ]
        );
        assert_eq!(
            names(&named.other),
            vec![
                ("report-doc-advance", Some(4)),
                ("report-doc-receipt", Some(6))
            ]
        );
    }

    #[test]
    fn the_slip_of_one_bikri_lists_the_rest_of_the_day() {
        let entries = [
            entry("bikri_first", "bikri", 1, 12_880, 0),
            entry("bikri_first", "bikri", 2, 3_000, 0),
            entry("bikri_later", "bikri", 2, 500, 0),
            // Paid in full on the spot: it changes nothing.
            entry("bikri_first", "bikri", 3, 800, 800),
            entry("receipt", "voucher", 7, 0, 10_000),
        ];
        let named = named(&entries, &wanted(true, &[1], 0, 0, -6_500)).unwrap();
        assert!(named.paid.is_empty());
        assert_eq!(
            names(&named.other),
            vec![
                ("report-doc-bikri-first", Some(2)),
                ("report-doc-receipt", Some(7))
            ]
        );
    }

    #[test]
    fn a_list_that_does_not_add_up_is_refused() {
        let entries = [entry("receipt", "voucher", 3, 0, 10_000)];
        assert!(named(&entries, &wanted(true, &[], 0, 9_999, 0)).is_err());
        assert!(named(&entries, &wanted(true, &[], 0, 10_000, 1)).is_err());
    }
}
