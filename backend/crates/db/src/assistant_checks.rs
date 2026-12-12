//! The reads behind the warnings of the entry cards (PRD FR-7.99, plan 113 X5 and X6): what the
//! earlier vouchers of the same type for the same party were, and whether the same entry was
//! already saved today. Read only; every statement uses parameters (Code Standards B14).
//!
//! Example: electricity was saved at 3,000 in each of three months: `earlier_amounts` for the head
//! gives `(3, 300_000)`, the count and the largest in paisa.

use rusqlite::{Connection, OptionalExtension, params};

use crate::clock::PAKISTAN_OFFSET_HOURS;

/// Which column of `vouchers` names the party or head of a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyColumn {
    /// The account: a receipt, a payment, an advance.
    Account,
    /// The expense head: a shop expense.
    ExpenseHead,
    /// The partner: a personal expense and its return, capital in and out.
    Partner,
}

impl PartyColumn {
    /// The column, a fixed word (never typed text).
    const fn column(self) -> &'static str {
        match self {
            PartyColumn::Account => "account_id",
            PartyColumn::ExpenseHead => "expense_head_id",
            PartyColumn::Partner => "partner_id",
        }
    }
}

/// The saved vouchers of a type for a party or head from `from` to `to` (both `YYYY-MM-DD`): how
/// many there are and the largest amount in paisa. Cancelled vouchers are left out. The voucher
/// being edited (`exclude_id`) is left out too, so an edit never counts as its own earlier entry.
///
/// # Errors
/// Any SQLite error.
pub fn earlier_amounts(
    conn: &Connection,
    voucher_type: &str,
    party: PartyColumn,
    party_id: i64,
    window: (&str, &str),
    exclude_id: Option<i64>,
) -> rusqlite::Result<(i64, i64)> {
    let (from, to) = window;
    conn.query_row(
        &format!(
            "SELECT COUNT(*), COALESCE(MAX(amount_paisa), 0) FROM vouchers
             WHERE type = ?1 AND status = 'saved' AND {} = ?2 AND entry_date >= ?3 AND entry_date <= ?4
               AND (?5 IS NULL OR id <> ?5)",
            party.column()
        ),
        params![voucher_type, party_id, from, to, exclude_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
}

/// The newest saved voucher of the same type, party and amount that was SAVED on the shop day
/// `today` (`YYYY-MM-DD`, Pakistan time): its number and the shop time `HH:MM`. Saved today is the
/// day it was made, whatever its entry date. The voucher being edited (`exclude_id`) is left out, so
/// an edit never reports itself.
///
/// # Errors
/// Any SQLite error.
pub fn same_saved_today(
    conn: &Connection,
    voucher_type: &str,
    party: PartyColumn,
    party_id: i64,
    amount_paisa: i64,
    today: &str,
    exclude_id: Option<i64>,
) -> rusqlite::Result<Option<(i64, String)>> {
    let shift = format!("+{PAKISTAN_OFFSET_HOURS} hours");
    conn.query_row(
        &format!(
            "SELECT number, strftime('%H:%M', created_at, ?5) FROM vouchers
             WHERE type = ?1 AND status = 'saved' AND {} = ?2 AND amount_paisa = ?3
               AND date(created_at, ?5) = ?4 AND (?6 IS NULL OR id <> ?6)
             ORDER BY id DESC LIMIT 1",
            party.column()
        ),
        params![
            voucher_type,
            party_id,
            amount_paisa,
            today,
            shift,
            exclude_id
        ],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

/// The count and the largest amount of the saved entries of one kind (`installment`, `cost`,
/// `other_sale`) of a garden or a market trip in a window of days. `exclude_id` is the entry an
/// edit changes: it is not an earlier one.
///
/// # Errors
/// Any database error.
pub fn earlier_venture_amounts(
    conn: &Connection,
    venture_id: i64,
    kind: &str,
    window: (&str, &str),
    exclude_id: Option<i64>,
) -> rusqlite::Result<(i64, i64)> {
    let (from, to) = window;
    conn.query_row(
        "SELECT COUNT(*), COALESCE(MAX(amount_paisa), 0) FROM venture_entries
         WHERE venture_id = ?1 AND kind = ?2 AND status = 'saved'
           AND entry_date >= ?3 AND entry_date <= ?4 AND (?5 IS NULL OR id <> ?5)",
        params![venture_id, kind, from, to, exclude_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
}

/// The number and the time of an entry of the same kind and amount of a garden or a trip that was
/// saved today (Pakistan time).
///
/// # Errors
/// Any database error.
pub fn same_venture_entry_today(
    conn: &Connection,
    venture_id: i64,
    kind: &str,
    amount_paisa: i64,
    today: &str,
    exclude_id: Option<i64>,
) -> rusqlite::Result<Option<(i64, String)>> {
    let shift = format!("+{PAKISTAN_OFFSET_HOURS} hours");
    conn.query_row(
        "SELECT number, strftime('%H:%M', created_at, ?5) FROM venture_entries
         WHERE venture_id = ?1 AND kind = ?2 AND status = 'saved' AND amount_paisa = ?3
           AND date(created_at, ?5) = ?4 AND (?6 IS NULL OR id <> ?6)
         ORDER BY id DESC LIMIT 1",
        params![venture_id, kind, amount_paisa, today, shift, exclude_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

/// The largest amount ever posted on either of two accounts (give one account twice), 0 with none.
/// A reversed entry, its reversal and a month close are no entry of the party (plan 114 17.6).
pub fn largest_on_accounts(conn: &Connection, first: i64, second: i64) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COALESCE(MAX(l.dr_paisa + l.cr_paisa), 0)
           FROM journal_lines l JOIN journal_entries e ON e.id = l.entry_id
          WHERE l.account_id IN (?1, ?2) AND e.status = 'posted'
            AND e.reverses_entry_id IS NULL AND e.posting_type <> 'month_close'
            AND NOT EXISTS (SELECT 1 FROM journal_entries r WHERE r.reverses_entry_id = e.id)",
        params![first, second],
        |r| r.get(0),
    )
}

/// The largest amount of a saved voucher of an expense head, 0 with none.
pub fn largest_on_head(conn: &Connection, head_id: i64) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COALESCE(MAX(amount_paisa), 0) FROM vouchers
          WHERE expense_head_id = ?1 AND status = 'saved'",
        [head_id],
        |r| r.get(0),
    )
}

/// The capital and drawings accounts of a partner.
pub fn partner_accounts(
    conn: &Connection,
    partner_id: i64,
) -> rusqlite::Result<Option<(i64, i64)>> {
    conn.query_row(
        "SELECT capital_account_id, drawings_account_id FROM partners WHERE id = ?1",
        [partner_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

/// The id of the newest journal entry, 0 with none.
pub fn last_journal_entry(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COALESCE(MAX(id), 0) FROM journal_entries",
        [],
        |r| r.get(0),
    )
}

/// The largest total of the entries made after `after`, reversals left out, 0 with none.
pub fn largest_total_after(conn: &Connection, after: i64) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COALESCE(MAX(total_paisa), 0) FROM journal_entries
          WHERE id > ?1 AND reverses_entry_id IS NULL",
        [after],
        |r| r.get(0),
    )
}
