//! The saved vouchers an edit through the question panel can name (PRD FR-7.95, FR-7.87
//! `find_entry`, plan 113 Section 11). Read only: one query, newest first, of the vouchers in
//! force that fit every part the question gave.
//!
//! The amount filter is an exact match on the stored `amount_paisa`: no sum and no rounding.
//!
//! Example: "wasooli 14" asks for type `receipt`, number 14; "bijli wala kharcha" for type
//! `shop_expense` and the head بجلی.

use rusqlite::{Connection, params};

/// What a voucher must fit. A part left `None` (or an empty list of types) is not looked at.
#[derive(Debug, Clone, Default)]
pub struct EntryFilter<'a> {
    /// The stored type words (`receipt`, `shop_expense` ...). Empty is every type.
    pub types: &'a [&'a str],
    /// True to take also a buyer's پیشگی, which is stored as a payment marked `advance`
    /// (PRD FR-15.11).
    pub with_buyer_advance: bool,
    /// The number in its series.
    pub number: Option<i64>,
    /// The account of the voucher.
    pub account_id: Option<i64>,
    /// The partner of a ذاتی خرچہ, its return, or سرمایہ.
    pub partner_id: Option<i64>,
    /// The head of a دکان خرچہ.
    pub expense_head_id: Option<i64>,
    /// The day, `YYYY-MM-DD`.
    pub entry_date: Option<&'a str>,
    /// The amount in paisa, exactly.
    pub amount_paisa: Option<i64>,
}

/// One voucher found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryHit {
    /// The voucher.
    pub id: i64,
    /// Its stored type word.
    pub voucher_type: String,
    /// Its number.
    pub number: i64,
    /// Its day, `YYYY-MM-DD`.
    pub entry_date: String,
    /// Its amount in paisa.
    pub amount_paisa: i64,
    /// The account's code, empty when the name is not an account's.
    pub account_code: String,
    /// The Urdu name the row carries: the head of a دکان خرچہ, else the partner, else the
    /// account. Empty for none (a جنرل).
    pub name_ur: String,
    /// The English name, the same way.
    pub name_en: String,
    /// The account's tag, if any.
    pub tag: Option<String>,
}

/// The vouchers in force that fit, newest day first and, on one day, the last made first, at most
/// `limit`.
///
/// # Errors
/// Any SQLite error.
pub fn find(
    conn: &Connection,
    filter: &EntryFilter<'_>,
    limit: u32,
) -> rusqlite::Result<Vec<EntryHit>> {
    // ",receipt,payment," so that one parameter holds the list; empty means every type.
    let types = if filter.types.is_empty() {
        String::new()
    } else {
        format!(",{},", filter.types.join(","))
    };
    // Whose name a row carries: the head of a دکان خرچہ, else the partner, else the account.
    let mut statement = conn.prepare(
        "SELECT v.id, v.type, v.number, v.entry_date, v.amount_paisa,
                CASE WHEN v.type = 'shop_expense' OR p.id IS NOT NULL THEN ''
                     ELSE COALESCE(a.code, '') END,
                CASE WHEN v.type = 'shop_expense' THEN COALESCE(h.name_ur, '')
                     ELSE COALESCE(p.name_ur, a.name_ur, '') END,
                CASE WHEN v.type = 'shop_expense' THEN COALESCE(h.name_en, '')
                     ELSE COALESCE(p.name_en, a.name_en, '') END,
                CASE WHEN v.type = 'shop_expense' OR p.id IS NOT NULL THEN NULL ELSE a.tag END
         FROM vouchers v
         LEFT JOIN accounts a ON a.id = v.account_id
         LEFT JOIN partners p ON p.id = v.partner_id
         LEFT JOIN expense_heads h ON h.id = v.expense_head_id
         WHERE v.status = 'saved'
           AND (?1 = '' OR instr(?1, ',' || v.type || ',') > 0
                OR (?2 AND v.type = 'payment' AND v.entered_as = 'advance'))
           AND (?3 IS NULL OR v.number = ?3)
           AND (?4 IS NULL OR v.account_id = ?4)
           AND (?5 IS NULL OR v.partner_id = ?5)
           AND (?6 IS NULL OR v.expense_head_id = ?6)
           AND (?7 IS NULL OR v.entry_date = ?7)
           AND (?8 IS NULL OR v.amount_paisa = ?8)
         ORDER BY v.entry_date DESC, v.id DESC
         LIMIT ?9",
    )?;
    let rows = statement.query_map(
        params![
            types,
            filter.with_buyer_advance,
            filter.number,
            filter.account_id,
            filter.partner_id,
            filter.expense_head_id,
            filter.entry_date,
            filter.amount_paisa,
            limit,
        ],
        hit,
    )?;
    rows.collect()
}

/// The پھل entries in force that fit, newest first, at most `limit`. `types`,
/// `with_buyer_advance` and `expense_head_id` of the filter are not looked at; `account_id` is the
/// account that was credited, and `amount_paisa` the value as posted.
///
/// # Errors
/// Any SQLite error.
pub fn find_fruit(
    conn: &Connection,
    filter: &EntryFilter<'_>,
    limit: u32,
) -> rusqlite::Result<Vec<EntryHit>> {
    let mut statement = conn.prepare(
        "SELECT f.id, 'fruit', f.number, f.entry_date, f.value_paisa,
                CASE WHEN p.id IS NOT NULL THEN '' ELSE COALESCE(a.code, '') END,
                COALESCE(p.name_ur, a.name_ur, ''),
                COALESCE(p.name_en, a.name_en, ''),
                CASE WHEN p.id IS NOT NULL THEN NULL ELSE a.tag END
         FROM fruit_takes f
         LEFT JOIN accounts a ON a.id = f.credit_account_id
         LEFT JOIN partners p ON p.id = f.partner_id
         WHERE f.status = 'saved'
           AND (?1 IS NULL OR f.number = ?1)
           AND (?2 IS NULL OR f.credit_account_id = ?2)
           AND (?3 IS NULL OR f.partner_id = ?3)
           AND (?4 IS NULL OR f.entry_date = ?4)
           AND (?5 IS NULL OR f.value_paisa = ?5)
         ORDER BY f.entry_date DESC, f.id DESC
         LIMIT ?6",
    )?;
    let rows = statement.query_map(
        params![
            filter.number,
            filter.account_id,
            filter.partner_id,
            filter.entry_date,
            filter.amount_paisa,
            limit,
        ],
        hit,
    )?;
    rows.collect()
}

fn hit(r: &rusqlite::Row<'_>) -> rusqlite::Result<EntryHit> {
    Ok(EntryHit {
        id: r.get(0)?,
        voucher_type: r.get(1)?,
        number: r.get(2)?,
        entry_date: r.get(3)?,
        amount_paisa: r.get(4)?,
        account_code: r.get(5)?,
        name_ur: r.get(6)?,
        name_en: r.get(7)?,
        tag: r.get(8)?,
    })
}

/// What one voucher did to one account: the sum of its debits and the sum of its credits, in paisa,
/// over every posted entry it made (an edit's reversal and its old posting cancel each other).
///
/// Example: وصولی 1 of 10,000 from اکرم is `(0, 1_000_000)` on his account.
///
/// # Errors
/// Any SQLite error.
pub fn voucher_effect(
    conn: &Connection,
    voucher_id: i64,
    account_id: i64,
) -> rusqlite::Result<(i64, i64)> {
    conn.query_row(
        "SELECT COALESCE(SUM(l.dr_paisa), 0), COALESCE(SUM(l.cr_paisa), 0)
         FROM journal_lines l
         JOIN journal_entries e ON e.id = l.entry_id
         WHERE e.source_type = 'voucher' AND e.source_id = ?1 AND e.status = 'posted'
           AND l.account_id = ?2",
        params![voucher_id, account_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
}
