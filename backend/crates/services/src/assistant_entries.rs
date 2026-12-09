//! The saved entries an edit through the question panel can name (PRD FR-7.95, FR-7.87
//! `find_entry`, plan 113 Section 11, rule W7). Read only.
//!
//! Money: the amount filter is a number the Owner typed, in whole rupees, turned into paisa by
//! `Paisa::from_rupees`; a number too big to be money fits nothing. A found amount goes back as
//! the digits of whole rupees, the form a card's money box holds. Nothing is added or rounded.
//!
//! Example (after Events 1 to 5): a filter of type `receipt` and number 1 gives one entry: وصولی 1
//! of اکرم, 10-10-2026, `10000`.

use mandi_db::assistant_entries as repo;
use mandi_domain::core::dates::BusinessDate;
use mandi_domain::core::money::Paisa;
use mandi_domain::core::vouchers::VoucherType;

use crate::context::Context;
use crate::error::{ServiceError, money_error};

/// What an entry must fit. A part left empty is not looked at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntryFilter {
    /// The voucher types. Empty is every type.
    pub types: Vec<VoucherType>,
    /// True to take also a buyer's پیشگی, which is stored as a payment (PRD FR-15.11).
    pub with_buyer_advance: bool,
    /// The number in its series.
    pub number: Option<i64>,
    /// The account of a voucher; the credited account of a پھل.
    pub account_id: Option<i64>,
    /// The partner.
    pub partner_id: Option<i64>,
    /// The head of a دکان خرچہ.
    pub expense_head_id: Option<i64>,
    /// The day of the entry.
    pub date: Option<BusinessDate>,
    /// The amount in whole rupees, as the Owner typed it.
    pub rupees: Option<i64>,
}

/// One entry found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundEntry {
    /// The voucher or the پھل entry.
    pub id: i64,
    /// The type of a voucher. `None` for a پھل.
    pub voucher_type: Option<VoucherType>,
    /// Its number.
    pub number: i64,
    /// Its day, `YYYY-MM-DD`.
    pub date: String,
    /// Its amount (a voucher's amount, a پھل's value).
    pub amount_paisa: Paisa,
    /// The same amount as the digits of whole rupees, as a card's money box holds it.
    pub amount: String,
    /// The Urdu name of the party, partner or head. Empty for none.
    pub name_ur: String,
    /// The English name.
    pub name_en: String,
    /// The account code, when the name is an account's.
    pub code: Option<String>,
    /// The account's tag.
    pub tag: Option<String>,
}

/// Which table to look in.
#[derive(Debug, Clone, Copy)]
enum Table {
    Vouchers,
    Fruit,
}

fn search(
    ctx: &Context,
    table: Table,
    filter: &EntryFilter,
    limit: u32,
) -> Result<Vec<FoundEntry>, ServiceError> {
    let amount_paisa = match filter.rupees {
        None => None,
        Some(rupees) => match Paisa::from_rupees(rupees) {
            Ok(paisa) => Some(paisa.as_paisa()),
            Err(_) => return Ok(Vec::new()),
        },
    };
    let types: Vec<&str> = filter.types.iter().map(|t| t.as_str()).collect();
    let date = filter.date.map(|d| d.to_iso());
    let wanted = repo::EntryFilter {
        types: &types,
        with_buyer_advance: filter.with_buyer_advance,
        number: filter.number,
        account_id: filter.account_id,
        partner_id: filter.partner_id,
        expense_head_id: filter.expense_head_id,
        entry_date: date.as_deref(),
        amount_paisa,
    };
    let hits = ctx.db.read(|conn| {
        Ok::<_, ServiceError>(match table {
            Table::Vouchers => repo::find(conn, &wanted, limit)?,
            Table::Fruit => repo::find_fruit(conn, &wanted, limit)?,
        })
    })?;
    hits.into_iter()
        .map(|hit| {
            let voucher_type = match table {
                Table::Vouchers => {
                    Some(VoucherType::parse(&hit.voucher_type).ok_or_else(|| {
                        ServiceError::Data(format!("voucher {} has an unknown type", hit.id))
                    })?)
                }
                Table::Fruit => None,
            };
            let amount_paisa = Paisa::try_from_paisa(hit.amount_paisa).map_err(money_error)?;
            Ok(FoundEntry {
                id: hit.id,
                voucher_type,
                number: hit.number,
                date: hit.entry_date,
                amount_paisa,
                amount: amount_paisa.rupees().to_string(),
                name_ur: hit.name_ur,
                name_en: hit.name_en,
                code: Some(hit.account_code).filter(|c| !c.is_empty()),
                tag: hit.tag.filter(|t| !t.is_empty()),
            })
        })
        .collect()
}

/// The vouchers in force that fit, newest first, at most `limit`. A cancelled voucher is never
/// given.
///
/// # Errors
/// `ServiceError::Db`; `ServiceError::Data` for a stored value that is not money or a type.
pub fn vouchers(
    ctx: &Context,
    filter: &EntryFilter,
    limit: u32,
) -> Result<Vec<FoundEntry>, ServiceError> {
    search(ctx, Table::Vouchers, filter, limit)
}

/// The پھل entries in force that fit, newest first, at most `limit`.
///
/// # Errors
/// As [`vouchers`].
pub fn fruit(
    ctx: &Context,
    filter: &EntryFilter,
    limit: u32,
) -> Result<Vec<FoundEntry>, ServiceError> {
    search(ctx, Table::Fruit, filter, limit)
}

/// How many saved sale lines and lots took their rate from a commission rule (PRD FR-11.6): the
/// number `ERR_RULE_USED` shows.
///
/// # Errors
/// `ServiceError::Db`.
pub fn lines_using_rule(ctx: &Context, rule_id: i64) -> Result<i64, ServiceError> {
    ctx.db
        .read(|conn| Ok::<_, ServiceError>(mandi_db::rules::saved_lines_using(conn, rule_id)?))
}
