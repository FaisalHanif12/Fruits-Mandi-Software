//! The items behind a ledger line (PRD FR-19.8, E2E-33).
//!
//! A buyer's debit line of a بکری shows the sale line it came from: item, packing, quantity and
//! rate, then the stored commission and لاگا. A seller's credit line shows its lot: item,
//! quantity, خام بکری and the deductions. Money a buyer paid on the spot shows after its sale line as
//! his credit line, marked "موقع پر جمع" (FR-12.44, FR-19.8). Cash lent to a buyer shows its reason
//! (FR-15.11).
//!
//! The journal line does not store which sale line it was built from. The entry builder writes
//! one buyer debit for each sale line, in the order of `(lot, line)`, and one seller credit for
//! each lot (`domain::ledger::bikri`). So the n-th debit line of an account in the entry is the
//! n-th sale line of that buyer. The cash part writes one buyer credit for each sale line with money
//! paid on the spot, in the same order, so the n-th credit of a buyer is the n-th paid line of his.
//! The pairing is checked against the stored amount: a line whose
//! stored buyer total or lot counts do not match is shown without items, never with wrong ones.
//! A reversal mirrors line for line, so a reversal line is paired through the line of the entry
//! it reverses.

use std::collections::HashMap;

use mandi_core::money::Paisa;
use mandi_db::rusqlite::{Connection, params_from_iter};

use crate::error::ReportsError;
use crate::reports::common::{IN_CHUNK, grade_of, paisa, placeholders};
use crate::reports::model::{DetailPart, Names};
use crate::reports::statement_figures::StatementGoodsLine;

/// The voucher behind a ledger line.
#[derive(Debug, Clone)]
pub(crate) struct LineVoucher {
    /// The voucher type.
    pub(crate) kind: String,
    /// The reason, as typed.
    pub(crate) reason: Option<String>,
    /// True for a payment typed as a پیشگی to a buyer (PRD FR-15.11).
    pub(crate) peshgi: bool,
}

/// A ledger line that may have items.
#[derive(Debug, Clone)]
pub(crate) struct DetailQuery {
    pub(crate) entry_id: i64,
    pub(crate) line_no: i64,
    /// For a line of a بکری entry: that entry, or the entry it reverses.
    pub(crate) bikri_base_entry: Option<i64>,
    /// For a line of a voucher entry: the voucher.
    pub(crate) voucher: Option<LineVoucher>,
}

struct BaseLine {
    line_no: i64,
    account_id: i64,
    person_key: Option<String>,
    dr: i64,
    cr: i64,
}

struct SaleRow {
    lot_id: i64,
    buyer_account_id: i64,
    person_key: Option<String>,
    qty: i64,
    buyer_rate: i64,
    buyer_value: i64,
    buyer_comm: i64,
    laga: i64,
    buyer_total: i64,
    seller_amount: i64,
    lot_seller_account_id: i64,
    lot_person_key: Option<String>,
    item: Names,
    packing: Names,
    bikri_number: i64,
    /// The stored quality of the line, as text (PRD FR-12.42).
    grade: Option<String>,
    /// Money paid on the spot, paisa (PRD FR-12.44).
    paid: i64,
    /// The counter of the lot's name (PRD FR-12.45).
    lot_counter: i64,
    seller_rate: i64,
    weight_grams: Option<i64>,
}

/// The items of the lines asked for, by `(entry id, line no)`. A line with nothing to show has
/// no entry in the map.
///
/// # Errors
/// A database error; `ReportsError::Money` for a stored amount that is not whole rupees.
pub(crate) fn load(
    conn: &Connection,
    queries: &[DetailQuery],
    ledger_is_buyer: bool,
) -> Result<HashMap<(i64, i64), Vec<DetailPart>>, ReportsError> {
    let mut found: HashMap<(i64, i64), Vec<DetailPart>> = HashMap::new();

    // Vouchers: cash lent, or the reason as typed.
    for q in queries {
        if let Some(voucher) = &q.voucher {
            let reason = voucher
                .reason
                .as_deref()
                .map(str::trim)
                .filter(|r| !r.is_empty());
            if voucher.kind == "payment" && ledger_is_buyer {
                found.insert(
                    (q.entry_id, q.line_no),
                    vec![DetailPart::CashLent {
                        reason: reason.unwrap_or_default().to_owned(),
                        advance: voucher.peshgi,
                    }],
                );
            } else if let Some(reason) = reason {
                found.insert(
                    (q.entry_id, q.line_no),
                    vec![DetailPart::Text {
                        text: reason.to_owned(),
                    }],
                );
            }
        }
    }

    // A بکری: pair the lines with sale lines and lots.
    let mut base_ids: Vec<i64> = queries.iter().filter_map(|q| q.bikri_base_entry).collect();
    base_ids.sort_unstable();
    base_ids.dedup();
    if base_ids.is_empty() {
        return Ok(found);
    }
    let base_lines = load_base_lines(conn, &base_ids)?;
    let sales = load_sales(conn, &base_ids)?;
    for q in queries {
        let Some(base_id) = q.bikri_base_entry else {
            continue;
        };
        let (Some(lines), Some(sales)) = (base_lines.get(&base_id), sales.get(&base_id)) else {
            continue;
        };
        if let Some(part) = detail_of_line(lines, sales, q.line_no)? {
            found.insert((q.entry_id, q.line_no), vec![part]);
        }
    }
    Ok(found)
}

fn load_base_lines(
    conn: &Connection,
    base_ids: &[i64],
) -> Result<HashMap<i64, Vec<BaseLine>>, ReportsError> {
    let mut by_entry: HashMap<i64, Vec<BaseLine>> = HashMap::new();
    for chunk in base_ids.chunks(IN_CHUNK) {
        let sql = format!(
            "SELECT entry_id, line_no, account_id, chukta_person_key, dr_paisa, cr_paisa
             FROM journal_lines WHERE entry_id IN ({}) ORDER BY entry_id, line_no",
            placeholders(chunk.len())
        );
        let mut statement = conn.prepare(&sql)?;
        let rows = statement.query_map(params_from_iter(chunk.iter()), |r| {
            Ok((
                r.get::<_, i64>(0)?,
                BaseLine {
                    line_no: r.get(1)?,
                    account_id: r.get(2)?,
                    person_key: r.get(3)?,
                    dr: r.get(4)?,
                    cr: r.get(5)?,
                },
            ))
        })?;
        for row in rows {
            let (entry_id, line) = row?;
            by_entry.entry(entry_id).or_default().push(line);
        }
    }
    Ok(by_entry)
}

fn load_sales(
    conn: &Connection,
    base_ids: &[i64],
) -> Result<HashMap<i64, Vec<SaleRow>>, ReportsError> {
    let mut by_entry: HashMap<i64, Vec<SaleRow>> = HashMap::new();
    for chunk in base_ids.chunks(IN_CHUNK) {
        // Rows replaced by an edit still belong to the entry they were posted in, so the old
        // entry and its reversal keep their items (the order is the one of the entry builder).
        let sql = format!(
            "SELECT s.journal_entry_id, s.lot_id, s.buyer_account_id, s.chukta_person_key, s.qty,
                    s.buyer_rate_paisa, s.buyer_value_paisa, s.buyer_comm_paisa, s.laga_paisa,
                    s.buyer_total_paisa, s.seller_amount_paisa, l.seller_account_id,
                    l.chukta_person_key, i.name_ur, i.name_en, p.name_ur, p.name_en, b.number,
                    s.grade, s.paid_paisa, l.lot_counter, s.seller_rate_paisa, s.weight_grams
             FROM bikri_sales s
             JOIN bikri_lots l ON l.id = s.lot_id
             JOIN items i ON i.id = l.item_id
             JOIN packings p ON p.id = l.packing_id
             JOIN bikri_entries b ON b.id = s.bikri_id
             WHERE s.journal_entry_id IN ({})
             ORDER BY s.journal_entry_id, s.lot_id, s.line_no, s.id",
            placeholders(chunk.len())
        );
        let mut statement = conn.prepare(&sql)?;
        let rows = statement.query_map(params_from_iter(chunk.iter()), |r| {
            Ok((
                r.get::<_, i64>(0)?,
                SaleRow {
                    lot_id: r.get(1)?,
                    buyer_account_id: r.get(2)?,
                    person_key: r.get(3)?,
                    qty: r.get(4)?,
                    buyer_rate: r.get(5)?,
                    buyer_value: r.get(6)?,
                    buyer_comm: r.get(7)?,
                    laga: r.get(8)?,
                    buyer_total: r.get(9)?,
                    seller_amount: r.get(10)?,
                    lot_seller_account_id: r.get(11)?,
                    lot_person_key: r.get(12)?,
                    item: Names {
                        ur: r.get(13)?,
                        en: r.get(14)?,
                    },
                    packing: Names {
                        ur: r.get(15)?,
                        en: r.get(16)?,
                    },
                    bikri_number: r.get(17)?,
                    grade: r.get(18)?,
                    paid: r.get(19)?,
                    lot_counter: r.get(20)?,
                    seller_rate: r.get(21)?,
                    weight_grams: r.get(22)?,
                },
            ))
        })?;
        for row in rows {
            let (entry_id, sale) = row?;
            by_entry.entry(entry_id).or_default().push(sale);
        }
    }
    Ok(by_entry)
}

/// The goods lines of a party in some بکری postings, by posting, in the order of lot and line
/// (plan 109): a buyer's own sale lines at the buyer rate, or the sale lines of a seller's lots
/// at the seller rate, each under the lot's name (PRD FR-12.45).
///
/// # Errors
/// As [`load`].
pub(crate) fn goods_lines(
    conn: &Connection,
    base_ids: &[i64],
    account_id: i64,
    ledger_is_buyer: bool,
) -> Result<HashMap<i64, Vec<StatementGoodsLine>>, ReportsError> {
    let mut out = HashMap::new();
    if base_ids.is_empty() {
        return Ok(out);
    }
    for (entry_id, sales) in load_sales(conn, base_ids)? {
        let mut lines = Vec::new();
        for sale in sales {
            let (of_party, item, rate) = if ledger_is_buyer {
                (
                    sale.buyer_account_id == account_id && sale.person_key.is_none(),
                    sale.item.clone(),
                    sale.buyer_rate,
                )
            } else {
                (
                    sale.lot_seller_account_id == account_id && sale.lot_person_key.is_none(),
                    Names {
                        ur: mandi_core::bikri::lot_label(&sale.item.ur, sale.lot_counter),
                        en: mandi_core::bikri::lot_label(&sale.item.en, sale.lot_counter),
                    },
                    sale.seller_rate,
                )
            };
            if of_party {
                lines.push(StatementGoodsLine {
                    item,
                    grade: grade_of(sale.grade.as_deref())?,
                    qty: sale.qty,
                    rate_paisa: paisa(rate)?,
                    weight_grams: sale.weight_grams,
                });
            }
        }
        if !lines.is_empty() {
            out.insert(entry_id, lines);
        }
    }
    Ok(out)
}

/// The part for one line of the base entry, or `None` if the pairing does not hold.
fn detail_of_line(
    lines: &[BaseLine],
    sales: &[SaleRow],
    line_no: i64,
) -> Result<Option<DetailPart>, ReportsError> {
    let Some(line) = lines.iter().find(|l| l.line_no == line_no) else {
        return Ok(None);
    };
    let same_party = |other: &BaseLine| {
        other.account_id == line.account_id && other.person_key == line.person_key
    };
    if line.dr > 0 {
        // The n-th debit of this buyer is his n-th sale line.
        let n = lines
            .iter()
            .filter(|l| l.line_no < line.line_no && l.dr > 0 && same_party(l))
            .count();
        let candidates: Vec<&SaleRow> = sales
            .iter()
            .filter(|s| s.buyer_account_id == line.account_id && s.person_key == line.person_key)
            .collect();
        let Some(sale) = candidates.get(n) else {
            return Ok(None);
        };
        if sale.buyer_total != line.dr {
            return Ok(None);
        }
        return Ok(Some(DetailPart::Sale {
            bikri_number: sale.bikri_number,
            item: sale.item.clone(),
            packing: sale.packing.clone(),
            grade: grade_of(sale.grade.as_deref())?,
            qty: sale.qty,
            rate_paisa: paisa(sale.buyer_rate)?,
            value_paisa: paisa(sale.buyer_value)?,
            commission_paisa: paisa(sale.buyer_comm)?,
            laga_paisa: paisa(sale.laga)?,
        }));
    }
    // A buyer's credit in a بکری entry is the money he paid on the spot: the n-th credit of this
    // buyer is the credit of his n-th sale line with something paid (PRD FR-12.44, FR-19.8). It
    // counts only when every credit of the buyer has such a line and the amount is the stored one.
    let paid_sales: Vec<&SaleRow> = sales
        .iter()
        .filter(|s| {
            s.buyer_account_id == line.account_id && s.person_key == line.person_key && s.paid > 0
        })
        .collect();
    if !paid_sales.is_empty() {
        let credits = lines.iter().filter(|l| l.cr > 0 && same_party(l));
        let n = credits.clone().filter(|l| l.line_no < line.line_no).count();
        if credits.count() != paid_sales.len() {
            return Ok(None);
        }
        return Ok(paid_sales
            .get(n)
            .filter(|sale| sale.paid == line.cr)
            .map(|sale| DetailPart::PaidOnSpot {
                bikri_number: sale.bikri_number,
            }));
    }
    // A credit: the n-th credit of this seller is the credit of his n-th lot, if every credit
    // of the seller has a lot.
    let credits: Vec<&BaseLine> = lines.iter().filter(|l| l.cr > 0 && same_party(l)).collect();
    let n = credits.iter().filter(|l| l.line_no < line.line_no).count();
    let mut lot_ids: Vec<i64> = Vec::new();
    for sale in sales {
        if sale.lot_seller_account_id == line.account_id
            && sale.lot_person_key == line.person_key
            && !lot_ids.contains(&sale.lot_id)
        {
            lot_ids.push(sale.lot_id);
        }
    }
    if lot_ids.len() != credits.len() {
        return Ok(None);
    }
    let Some(lot_id) = lot_ids.get(n).copied() else {
        return Ok(None);
    };
    let of_lot: Vec<&SaleRow> = sales.iter().filter(|s| s.lot_id == lot_id).collect();
    let Some(first) = of_lot.first() else {
        return Ok(None);
    };
    let mut qty: i64 = 0;
    let mut gross = Paisa::ZERO;
    for sale in &of_lot {
        qty = qty
            .checked_add(sale.qty)
            .ok_or_else(|| ReportsError::Data("the lot quantity does not fit".to_owned()))?;
        gross = gross.checked_add(paisa(sale.seller_amount)?)?;
    }
    let credit = paisa(line.cr)?;
    let deductions = gross.checked_sub(credit)?;
    if deductions.is_negative() {
        return Ok(None);
    }
    Ok(Some(DetailPart::Lot {
        bikri_number: first.bikri_number,
        // The lot's name on the seller's ledger: its item with the counter (PRD FR-12.45).
        item: Names {
            ur: mandi_core::bikri::lot_label(&first.item.ur, first.lot_counter),
            en: mandi_core::bikri::lot_label(&first.item.en, first.lot_counter),
        },
        packing: first.packing.clone(),
        qty,
        gross_paisa: gross,
        deductions_paisa: deductions,
    }))
}
