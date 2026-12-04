//! The goods figures of a party statement (plan 109): the goods value (a seller: خام بکری), the
//! commission, لاگا and a seller's other deductions of each row, and its goods lines. Every figure
//! is a stored value of the sale lines and lots (PRD FR-11.6), grouped by the posting that wrote
//! it. Nothing is worked out again; stored amounts are only added up, with checked operations.
//!
//! * A buyer: the goods value, buyer commission and لاگا of his own sale lines. Their sum is the
//!   بکری debit (C5).
//! * A seller: the amount and seller commission of the sale lines of his lots, and the charges of
//!   a lot in its first posting (کرایہ paid by the firm, مزدوری, منشیانہ, فون, کرایہ سٹور; نقد is
//!   money paid, not a deduction). خام − commission − other is what the sale credits him (C6, C8).
//!
//! A reversal takes back the figures of the entry it reverses, so a replaced pair nets to 0. The
//! entry of a پیشگی taken with a lot, and every voucher, has none.
//!
//! Example (plan 109, مانی's بکری 1): goods 20,000 + commission 1,200 + لاگا 160 = his debit
//! 21,360.

use std::collections::HashMap;

use mandi_core::bikri::SaleGrade;
use mandi_core::money::Paisa;
use mandi_core::party_ledgers::LedgerSide;
use mandi_db::rusqlite::{Connection, Row};
use serde::Serialize;
use ts_rs::TS;

use super::common::paisa;
use super::model::Names;
use crate::error::ReportsError;

/// One goods line of a statement row (plan 109): "آم 20 . 1,000".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct StatementGoodsLine {
    /// The item; on a seller's statement the lot's name (PRD FR-12.45).
    pub item: Names,
    /// The quality of the goods of the line (PRD FR-12.42). Left out when none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub grade: Option<SaleGrade>,
    /// The quantity in نگ.
    #[ts(type = "number")]
    pub qty: i64,
    /// The buyer rate on a buyer's statement, the seller rate on a seller's.
    #[ts(type = "Paisa")]
    pub rate_paisa: Paisa,
    /// The weight, for goods sold by weight (the rate is then per kg).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub weight_grams: Option<i64>,
}

/// The goods figures of a row, or their sum over rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Figures {
    /// A buyer's goods value; a seller's خام بکری.
    pub(crate) goods: Paisa,
    /// The buyer commission, or the seller commission.
    pub(crate) commission: Paisa,
    /// لاگا (a buyer only).
    pub(crate) laga: Paisa,
    /// The other deductions (a seller only).
    pub(crate) other: Paisa,
}

impl Figures {
    /// Adds the figures of another row.
    ///
    /// # Errors
    /// The sum does not fit.
    pub(crate) fn add(&mut self, row: Figures) -> Result<(), ReportsError> {
        self.goods = self.goods.checked_add(row.goods)?;
        self.commission = self.commission.checked_add(row.commission)?;
        self.laga = self.laga.checked_add(row.laga)?;
        self.other = self.other.checked_add(row.other)?;
        Ok(())
    }

    /// Every amount the other way round: what a reversal takes back.
    fn reversed(self) -> Result<Figures, ReportsError> {
        Ok(Figures {
            goods: self.goods.checked_neg()?,
            commission: self.commission.checked_neg()?,
            laga: self.laga.checked_neg()?,
            other: self.other.checked_neg()?,
        })
    }
}

/// The figures of one entry: those of its own posting, or for a reversal those of the entry it
/// reverses, taken back.
///
/// # Errors
/// An amount cannot be taken back.
pub(crate) fn of_entry(
    by_posting: &HashMap<i64, Figures>,
    entry_id: i64,
    reverses: Option<i64>,
) -> Result<Figures, ReportsError> {
    match reverses {
        Some(original) => by_posting
            .get(&original)
            .copied()
            .unwrap_or_default()
            .reversed(),
        None => Ok(by_posting.get(&entry_id).copied().unwrap_or_default()),
    }
}

/// Reads rows of `(posting, amounts ...)` and adds each into the figures of its posting.
fn read_into(
    conn: &Connection,
    sql: &str,
    account_id: i64,
    out: &mut HashMap<i64, Figures>,
    figures_of: impl Fn(&Row<'_>) -> Result<Figures, ReportsError>,
) -> Result<(), ReportsError> {
    let mut statement = conn.prepare(sql)?;
    let mut rows = statement.query([account_id])?;
    while let Some(row) = rows.next()? {
        let posting: i64 = row.get(0)?;
        out.entry(posting).or_default().add(figures_of(row)?)?;
    }
    Ok(())
}

/// The figures of every posting of the party, one grouped read (a buyer) or two (a seller).
///
/// # Errors
/// A database error; a stored amount that is not whole rupees; a sum that does not fit.
pub(crate) fn by_posting(
    conn: &Connection,
    account_id: i64,
    side: LedgerSide,
) -> Result<HashMap<i64, Figures>, ReportsError> {
    let mut out = HashMap::new();
    let amount = |row: &Row<'_>, at: usize| -> Result<Paisa, ReportsError> { paisa(row.get(at)?) };
    if side == LedgerSide::Buyer {
        read_into(
            conn,
            "SELECT journal_entry_id, SUM(buyer_value_paisa), SUM(buyer_comm_paisa),
                    SUM(laga_paisa)
             FROM bikri_sales
             WHERE buyer_account_id = ?1 AND chukta_person_key IS NULL
             GROUP BY journal_entry_id",
            account_id,
            &mut out,
            |row| {
                Ok(Figures {
                    goods: amount(row, 1)?,
                    commission: amount(row, 2)?,
                    laga: amount(row, 3)?,
                    other: Paisa::ZERO,
                })
            },
        )?;
        return Ok(out);
    }
    read_into(
        conn,
        "SELECT s.journal_entry_id, SUM(s.seller_amount_paisa), SUM(s.seller_comm_paisa)
         FROM bikri_lots l
         JOIN bikri_sales s ON s.lot_id = l.id
         WHERE l.seller_account_id = ?1 AND l.chukta_person_key IS NULL
         GROUP BY s.journal_entry_id",
        account_id,
        &mut out,
        |row| {
            Ok(Figures {
                goods: amount(row, 1)?,
                commission: amount(row, 2)?,
                ..Figures::default()
            })
        },
    )?;
    // A lot's charges are charged once, in its first posting (PRD FR-12.17, A28).
    read_into(
        conn,
        "SELECT first_entry_id,
                SUM(CASE WHEN freight_paid_by = 'firm' THEN freight_paisa ELSE 0 END),
                SUM(labour_paisa), SUM(munshiana_paisa), SUM(phone_paisa), SUM(store_rent_paisa)
         FROM bikri_lots
         WHERE seller_account_id = ?1 AND chukta_person_key IS NULL
           AND first_entry_id IS NOT NULL
         GROUP BY first_entry_id",
        account_id,
        &mut out,
        |row| {
            let mut other = Paisa::ZERO;
            for at in 1..=5 {
                other = other.checked_add(amount(row, at)?)?;
            }
            Ok(Figures {
                other,
                ..Figures::default()
            })
        },
    )?;
    Ok(out)
}
