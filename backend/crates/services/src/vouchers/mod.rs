//! The vouchers of PRD 15 (plans 10 and 15): پیشگی, وصولی and ادائیگی on one screen with a type
//! list (PRD FR-7.67). Each type keeps its own service function, its own number series and its
//! own posting; the checks they share are in `common`.
//!
//! One voucher is one posting event in one transaction: the voucher row, its journal entry, the
//! matching rows and its audit row are written together or not at all (Code Standards B3). The
//! preview and the save call the same checks (Code Standards B5). A voucher is edited or
//! cancelled by a reversal, never by changing a posted row (PRD FR-6.3, FR-15.3).

mod advance;
mod capital_kinds;
mod cash_kinds;
mod common;
pub(crate) mod edit;
mod expense_reads;
mod general_kind;
mod khata_kinds;
mod khatas;
mod kinds;
mod open_edit;
mod payment;
mod posting_type;
mod preview;
mod reads;
mod receipt;

use mandi_db::vouchers as repo;
use mandi_domain::core::dates::BusinessDate;
use mandi_domain::core::edit::EntryFlags;
use mandi_domain::core::error::ErrorCode;
use mandi_domain::core::money::Paisa;
use mandi_domain::core::paging::SortDirection;
use mandi_domain::core::validate;
use mandi_domain::core::vouchers::{
    VoucherRow, VoucherType, VouchersList, VouchersListInput, VouchersTotals,
};

pub use advance::{preview_advances, save_advance, save_advances};
pub use capital_kinds::{save_capital_in, save_capital_out};
pub use cash_kinds::{
    save_money_lent, save_money_lent_linked, save_money_lent_return, save_personal_expense,
    save_personal_return, save_shop_expense,
};
pub(crate) use common::{rematch_party, role_of_account, stored_cash_change};
pub use edit::{cancel, edit, get};
pub use expense_reads::{preview_expense, repeat_last_month_preview};
pub use general_kind::{general_preview, general_save};
pub use khata_kinds::{save_khata_in, save_khata_out};
pub use khatas::payable_khatas;
pub use open_edit::open_for_edit;
pub use payment::save_payment;
pub use preview::{preview, preview_with_link};
pub(crate) use reads::seller_payable;
pub use reads::{
    advances_report, collection_list, open_bills, open_bills_page, open_payables,
    open_payables_page,
};
pub use receipt::{save_receipt, save_receipts_batch};

use crate::context::Context;
use crate::day;
use crate::error::{ServiceError, money_error};

/// The most lines in one running list.
pub const MAX_LIST_LINES: usize = 500;

/// The vouchers of a kind in a date range, by day and number. `editable` is true for a saved
/// voucher whose day is still open (PRD FR-15.3, FR-6.6).
///
/// # Errors
/// The date codes on `from` and `to`; `ServiceError::Db`.
pub fn list(ctx: &Context, input: &VouchersListInput) -> Result<VouchersList, ServiceError> {
    let window = (i64::from(input.offset), crate::page::limit_of(input.limit));
    list_of(ctx, input, window)
}

/// What the print of a list reads.
pub struct ListForPrint {
    /// Every voucher of the filter in the order asked, with the flags and totals of [`list`].
    pub list: VouchersList,
    /// For a list that holds two kinds (money lent and returned, a khata paid out and received):
    /// the total of each kind over the same filter. Empty for any other list.
    pub per_kind: Vec<(VoucherType, Paisa)>,
}

/// Every row of a list, for its print (plan 112, PRD FR-19.10, B31): the same filter as [`list`]
/// with no page. Read only.
///
/// # Errors
/// As [`list`].
pub fn list_for_print(
    ctx: &Context,
    input: &VouchersListInput,
) -> Result<ListForPrint, ServiceError> {
    let mut whole = input.clone();
    whole.group_by_month = false;
    let list = list_of(ctx, &whole, (0, i64::MAX))?;
    let mut kinds = input.voucher_types.clone().unwrap_or_default();
    kinds.sort_by_key(|kind| kind.as_str());
    kinds.dedup();
    let mut per_kind = Vec::new();
    if kinds.len() > 1 {
        for kind in kinds {
            let of_one = VouchersListInput {
                voucher_type: Some(kind),
                voucher_types: None,
                ..whole.clone()
            };
            // No row is needed, only the total of the filter.
            let totals = list_of(ctx, &of_one, (0, 0))?.totals;
            per_kind.push((kind, totals.total_paisa.unwrap_or(Paisa::ZERO)));
        }
    }
    Ok(ListForPrint { list, per_kind })
}

/// [`list`] for one window of rows: (rows to skip, rows to take).
fn list_of(
    ctx: &Context,
    input: &VouchersListInput,
    (offset, limit): (i64, i64),
) -> Result<VouchersList, ServiceError> {
    // A partner's own money is behind the partner code (PRD FR-17.11, NFR-SEC-14, Code Standards
    // S8): while locked, a list of ذاتی خرچہ, its واپسی, سرمایہ جمع or سرمایہ واپسی is refused, and
    // the list of every type leaves those vouchers out of its rows, count and total.
    let locked = crate::partner_code::is_locked(ctx)?;
    // Several kinds at once take the place of `voucher_type` (plan 100 F). The same kind twice is
    // one kind.
    let mut kinds: Vec<VoucherType> = input.voucher_types.clone().unwrap_or_default();
    kinds.sort_by_key(|kind| kind.as_str());
    kinds.dedup();
    let asked: &[VoucherType] = if kinds.is_empty() {
        input.voucher_type.as_slice()
    } else {
        &kinds
    };
    // The one kind of the list, when there is only one: its money total means something.
    let single = match asked {
        [only] => Some(*only),
        _ => None,
    };
    if locked
        && asked
            .iter()
            .any(|kind| repo::PARTNER_MONEY_TYPES.contains(kind))
    {
        return Err(ServiceError::reject(ErrorCode::ErrPartnerLocked));
    }
    let (_, today) = day::window(ctx)?;
    let mut errors = validate::FieldErrors::default();
    let bound = |errors: &mut validate::FieldErrors, field: &str, text: &str| {
        if text.trim().is_empty() {
            None
        } else {
            errors
                .take(validate::date(field, text, today))
                .map(BusinessDate::to_iso)
        }
    };
    let from = bound(&mut errors, "from", &input.from);
    let to = bound(&mut errors, "to", &input.to);
    errors.finish()?;
    // The sort is checked first: an unknown column is refused (plan 38 R4).
    let order_by = input
        .sort
        .as_ref()
        .map(|sort| sort.order_by(&repo::SORT_COLUMNS))
        .transpose()
        .map_err(|e| ServiceError::reject_field(e.code, &e.field))?;
    let in_date_order = input.sort.as_ref().is_none_or(|s| s.column == "entry_date");
    let newest_first = input
        .sort
        .as_ref()
        .is_some_and(|s| s.column == "entry_date" && s.direction == SortDirection::Desc);
    let filter = repo::ListFilter {
        voucher_type: single,
        voucher_types: if single.is_some() { &[] } else { &kinds },
        from: from.as_deref(),
        to: to.as_deref(),
        account_id: input.account_id,
        search: input.search.as_deref(),
        order_by: order_by.as_deref(),
        hide_cancelled: !input.show_finished,
        hide_partner_money: locked,
        advance_view: input.advance_view.unwrap_or(false),
        khata_payments: input.khata_payments.unwrap_or(false),
    };
    // One page and the totals over the whole filter, each from one query (PRD FR-19.11, B31).
    let (mut rows, totals, months) = ctx.db.read(|conn| {
        let totals = repo::list_totals(conn, &filter)?;
        let rows = repo::list_page(conn, &filter, offset, limit)?;
        // Month headings with their subtotals, over the whole filter (plan 38 R4).
        let months = if input.group_by_month && in_date_order {
            repo::list_months(conn, &filter)?
        } else {
            Vec::new()
        };
        Ok::<_, ServiceError>((rows, totals, months))
    })?;
    mark_flags(ctx, &mut rows)?;
    // The total is of what is saved: a cancelled voucher no longer moves money. It is given only
    // for one type (PRD FR-15.1).
    let saved = Paisa::try_from_paisa(totals.saved_paisa).map_err(money_error)?;
    // PRD FR-16.15: the khata payments of the دکان خرچہ list have a total of their own.
    let khata_payments_paisa = if filter.khata_payments && single == Some(VoucherType::ShopExpense)
    {
        Some(Paisa::try_from_paisa(totals.khata_paisa).map_err(money_error)?)
    } else {
        None
    };
    // The money total of a month is given only for one type, like the list's own total.
    let figures: &[(&str, bool)] = if single.is_some() {
        &[("cancelled_count", false), ("total_paisa", true)]
    } else {
        &[("cancelled_count", false)]
    };
    let month_rows = crate::page::month_subtotals(months, figures, newest_first);
    Ok(VouchersList {
        rows,
        total_count: totals.count,
        totals: VouchersTotals {
            cancelled_count: totals.cancelled,
            total_paisa: single.map(|_| saved),
            khata_payments_paisa,
        },
        months: month_rows,
    })
}

/// Sets the flags of rows read from the repository (PRD FR-7.70, FR-7.71, FR-21.4): both buttons
/// work on a saved voucher; on a closed day the row asks for a reopen; a month-closed month and a
/// cancelled voucher are locked; the stamp of the last edit is added.
pub(crate) fn mark_flags(ctx: &Context, rows: &mut [VoucherRow]) -> Result<(), ServiceError> {
    let ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
    let marker = ctx.db.read(|conn| {
        crate::flags::Marker::load(conn, mandi_domain::core::edit::EditEntity::Voucher, &ids)
    })?;
    for row in rows {
        let mut flags = EntryFlags::open();
        marker.mark(row.id, &row.entry_date, row.status == "saved", &mut flags);
        row.flags = flags;
    }
    Ok(())
}
