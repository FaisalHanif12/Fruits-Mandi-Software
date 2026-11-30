//! The preview of a voucher (PRD FR-7.58, FR-7.59, FR-6.7, FR-7.68, FR-15.7, plan 15): what saving
//! the entry would do, shown while it is typed. Nothing is written.
//!
//! The preview calls the same checks as the save (`Planned::plan`, the seller limit) and the same
//! canonical workings as the matching after a save (`matching::key_view`, `matching::seller_view`),
//! so the screen and the books never differ (Code Standards B5). With `replacing_voucher_id` the
//! old posting is taken out of the workings first, which is what an edit does.

use mandi_db::ledger as ledger_repo;
use mandi_db::rusqlite::Connection;
use mandi_db::vouchers as repo;
use mandi_domain::capital::capital_excess;
use mandi_domain::cash;
use mandi_domain::core::accounts::{Balance, BalanceSide};
use mandi_domain::core::dates::BusinessDate;
use mandi_domain::core::error::{ErrorCode, ErrorValue, FieldError};
use mandi_domain::core::money::Paisa;
use mandi_domain::core::vouchers::{
    AdvanceEffect, BillEffect, LinkedPart, OpenAdvance, OpenBill, VoucherEntry, VoucherPreview,
    VoucherPreviewInput, VoucherRow, VoucherType,
};

use super::common::{Role, balance_of_net, cash_change, stored_cash_change};
use super::kinds::Planned;
use super::reads::line_source;
use super::receipt::seller_receipt;
use crate::cash::cash_in_hand;
use crate::context::Context;
use crate::day;
use crate::error::{ServiceError, money_error};
use crate::floor::preview_refusal;
use crate::ledger;
use crate::matching::{self, KeyChange, WHAT_IF_LINE, WhatIfLine};

/// The voucher an edit would replace, with its posting.
struct Replacing {
    row: VoucherRow,
    entry: ledger_repo::StoredEntry,
}

/// What the old posting did to the signed balance of its party (debit positive): a receipt put a
/// credit on it, a payment and an advance a debit.
fn old_effect(old: &VoucherRow) -> Result<Paisa, ServiceError> {
    if credits_party(old.voucher_type) {
        old.amount_paisa.checked_neg().map_err(money_error)
    } else {
        Ok(old.amount_paisa)
    }
}

/// What is payable to a seller before this voucher (PRD FR-7.59). For an edit of a voucher of his,
/// as if the old posting were not there: the working the edit makes after its reversal, with the
/// advances matched again (an old unticked پیشگی may have been adjusted against a credit). A new
/// voucher reads the totals from sums, which costs a few milliseconds on years of postings.
fn payable_before(
    conn: &Connection,
    account_id: i64,
    replacing: Option<&Replacing>,
) -> Result<Paisa, ServiceError> {
    match replacing {
        Some(old) if old.row.account.as_ref().map(|a| a.id) == Some(account_id) => {
            let inputs = matching::load_adv(conn, account_id)?;
            let change = matching::AdvChange {
                remove_entry: Some(old.entry.id),
                ..matching::AdvChange::default()
            };
            Ok(matching::seller_view(&inputs, None, &change)?.work.open)
        }
        _ => Ok(super::reads::seller_totals(conn, account_id, None, Paisa::ZERO)?.open),
    }
}

/// The amber warning of a payment, or a ticked پیشگی, above what is payable (PRD FR-15.7,
/// FR-16.15). It never stops the save.
fn above_payable(amount: Paisa, payable: Paisa) -> Result<Option<FieldError>, ServiceError> {
    if amount <= payable {
        return Ok(None);
    }
    let over = amount.checked_sub(payable).map_err(money_error)?;
    Ok(Some(
        FieldError::new(ErrorCode::ErrPaymentAbovePayable, "amount")
            .with("payable_paisa", ErrorValue::Number(payable.as_paisa()))
            .with("over_paisa", ErrorValue::Number(over.as_paisa())),
    ))
}

/// True for the kinds that put a credit on their account: a receipt, a return of money taken or
/// lent, capital invested and money received for a khata. The others put a debit on it.
fn credits_party(kind: VoucherType) -> bool {
    matches!(
        kind,
        VoucherType::Receipt
            | VoucherType::PersonalReturn
            | VoucherType::MoneyLentReturn
            | VoucherType::CapitalIn
            | VoucherType::KhataIn
    )
}

fn find_replacing(
    conn: &Connection,
    input: &VoucherPreviewInput,
    errors: &mut Vec<FieldError>,
) -> Result<Option<Replacing>, ServiceError> {
    let Some(id) = input.replacing_voucher_id else {
        return Ok(None);
    };
    let field = "replacing_voucher_id";
    let Some(row) = repo::get(conn, id)? else {
        errors.push(FieldError::new(ErrorCode::ErrNotFound, field));
        return Ok(None);
    };
    if row.status != "saved" {
        errors.push(FieldError::new(ErrorCode::ErrVoucherCancelled, field));
        return Ok(None);
    }
    if row.voucher_type != input.entry.voucher_type() {
        errors.push(FieldError::new(ErrorCode::ErrFormatInvalid, "entry.type"));
        return Ok(None);
    }
    let entry = match row.entry_id {
        Some(entry_id) => ledger_repo::get_entry(conn, entry_id)?,
        None => None,
    };
    Ok(entry.map(|entry| Replacing { row, entry }))
}

/// The open bill detail of a line, with what is open on it now.
fn open_bill(
    row: &repo::BillRow,
    open: Paisa,
    today: BusinessDate,
) -> Result<OpenBill, ServiceError> {
    let day = BusinessDate::parse_iso(&row.entry_date)
        .ok_or_else(|| ServiceError::Data(format!("entry date {}", row.entry_date)))?;
    Ok(OpenBill {
        line_id: row.line_id,
        entry_date: row.entry_date.clone(),
        source: line_source(&row.posting_type, &row.source_type),
        number: row.number,
        amount_paisa: Paisa::try_from_paisa(row.amount_paisa).map_err(money_error)?,
        open_paisa: open,
        days: today.days_after(day),
    })
}

/// Works out what a voucher would do, without saving it.
///
/// # Errors
/// `ServiceError::Db`, `ServiceError::Data`, `ERR_OVERFLOW`. A mistake of the user is in the
/// answer's `errors`, not an error of the call.
#[allow(clippy::too_many_lines)]
pub fn preview(ctx: &Context, input: &VoucherPreviewInput) -> Result<VoucherPreview, ServiceError> {
    preview_with_link(ctx, input, None)
}

/// As [`preview`], and for a new loan (ادھار رقم) it works as if the link typed on the loan form
/// were already the person's (plan 76 point 10, PRD FR-16.13): `link` null uses the stored link. The
/// save sets that link first, so the parts shown for each partner are the ones it will post. A
/// different link while he owes is refused here as it is in the save (`ERR_LINK_FIXED_WHILE_OWED`).
/// The link is ignored for an edit and for any other kind of entry.
///
/// Example: نواز owes nothing and الف is typed as the link of a loan of 20,000: the parts are
/// الف −20,000.
///
/// # Errors
/// As [`preview`].
#[allow(clippy::too_many_lines)]
pub fn preview_with_link(
    ctx: &Context,
    input: &VoucherPreviewInput,
    link: Option<&mandi_domain::core::links::Link>,
) -> Result<VoucherPreview, ServiceError> {
    let window = day::window(ctx)?;
    let today = window.1;
    ctx.db.read(|conn| {
        // PRD FR-15.11 (v1.51): a پیشگی typed for a buyer is previewed as the payment to him that
        // the save will post. Only a new entry: an edit of a saved advance keeps its type.
        let routed = match input.replacing_voucher_id {
            None => super::advance::route_buyer_entry(conn, &input.entry)?,
            Some(_) => None,
        };
        let buyer_advance = routed.is_some();
        // The tick is for a seller only: a buyer's پیشگی with it is refused, as the save does.
        let tick_refusal = match (&input.entry, buyer_advance) {
            (VoucherEntry::Advance(typed), true) => super::advance::buyer_tick_refusal(typed),
            _ => None,
        };
        let routed_input = routed.map(|entry| VoucherPreviewInput {
            entry,
            replacing_voucher_id: None,
        });
        let input = routed_input.as_ref().unwrap_or(input);
        // The voucher an edit replaces is found first, so a return is judged on the books without
        // it, as the edit does (it posts the reversal before it plans; Code Standards B5).
        let mut replacing_errors: Vec<FieldError> = Vec::new();
        let replacing = find_replacing(conn, input, &mut replacing_errors)?;
        let planned = Planned::plan(
            conn,
            window,
            &input.entry,
            replacing.as_ref().map(|r| &r.entry),
        )?;
        let mut errors: Vec<FieldError> = planned.errors().to_vec();
        errors.extend(replacing_errors);
        errors.extend(tick_refusal);
        let mut warnings: Vec<FieldError> = Vec::new();
        // A take or a loan that an edit would leave with returns above it says so now, like the
        // edit does; the old account is checked too (money agent, plan 17).
        if errors.is_empty()
            && let (Some(account), Some(date), Some(amount)) =
                (planned.account(), planned.date(), planned.amount())
        {
            let old = replacing
                .as_ref()
                .and_then(|r| r.row.account.as_ref().map(|a| (a.id, &r.entry)));
            if let Some(refusal) = preview_refusal(
                conn,
                planned.voucher_type(),
                old,
                Some((account.id, &date.to_iso(), amount)),
            )? {
                errors.push(refusal);
            }
        }
        let remove_entry = replacing.as_ref().map(|r| r.entry.id);
        // The link typed on a new loan: checked like the save checks it, then used by the mirror.
        let typed = match (link, replacing.is_none(), planned.account()) {
            (Some(link), true, Some(person))
                if planned.voucher_type() == VoucherType::MoneyLent && errors.is_empty() =>
            {
                match crate::lent::check_person_link(conn, link, &today.to_iso()) {
                    Ok(checked) => {
                        let stored = mandi_db::links::link_of(conn, person.id)?;
                        let changes = stored
                            .as_ref()
                            .is_none_or(|s| crate::linked::link_would_change(s, &checked, true));
                        if changes && crate::linked::has_balance(conn, person.id)? {
                            errors.push(FieldError::new(ErrorCode::ErrLinkFixedWhileOwed, "link"));
                            None
                        } else {
                            Some(crate::linked::TypedLink {
                                account_id: person.id,
                                checked,
                            })
                        }
                    }
                    Err(ServiceError::Rejected(items)) => {
                        for item in items {
                            errors.push(FieldError::new(
                                item.code,
                                item.field.as_deref().unwrap_or("link"),
                            ));
                        }
                        None
                    }
                    Err(other) => return Err(other),
                }
            }
            _ => None,
        };
        let clean = errors.is_empty();

        let account = planned.account().cloned();
        let amount = planned.amount().unwrap_or(Paisa::ZERO);
        let date = planned.date();

        // The balance of the account without the voucher being replaced, then with the new one.
        let (current_balance, new_balance) = match &account {
            Some(account) => {
                let now = ledger::signed(ledger::balance_in(conn, account.id, None, None)?)?;
                let base = match &replacing {
                    Some(old) if old.row.account.as_ref().map(|a| a.id) == Some(account.id) => now
                        .checked_sub(old_effect(&old.row)?)
                        .map_err(money_error)?,
                    _ => now,
                };
                let after = if clean && amount != Paisa::ZERO {
                    if credits_party(planned.voucher_type()) {
                        base.checked_sub(amount).map_err(money_error)?
                    } else {
                        base.checked_add(amount).map_err(money_error)?
                    }
                } else {
                    base
                };
                (balance_of_net(base)?, balance_of_net(after)?)
            }
            None => (Balance::ZERO, Balance::ZERO),
        };

        let mut bill_effects = Vec::new();
        let mut extra_credit = Paisa::ZERO;
        let mut advance_effects = Vec::new();
        let mut owes_settled = Paisa::ZERO;
        let mut return_limit = None;
        let mut payable_open = None;
        let mut payable_is_zero = false;

        if let (true, Some(account), Some(date)) = (clean, account.as_ref(), date) {
            let day = date.to_iso();
            match (&planned, planned.role()) {
                // PRD FR-7.58: the bills the amount settles, from the canonical working.
                (Planned::Receipt(_), Some(Role::Buyer)) => {
                    let credit = [matching::NewLine {
                        line_id: matching::WHAT_IF_LINE,
                        amount,
                    }];
                    // The usual case reads only the open bills, like the save; a receipt dated
                    // before a later entry, and an edit, are worked from the whole key.
                    let fast = if replacing.is_none() {
                        matching::plan_new_credits(
                            conn,
                            account.id,
                            None,
                            &day,
                            &credit,
                            planned.hint(conn)?.open_bills,
                        )?
                    } else {
                        None
                    };
                    let changed: Vec<(i64, Paisa, Paisa)> = match fast {
                        Some(plan) => {
                            let mut settled = Paisa::ZERO;
                            let mut changed = Vec::new();
                            for bill in &plan.bills {
                                let mut taken = Paisa::ZERO;
                                for row in
                                    plan.rows.iter().filter(|r| r.bill_line_id == bill.line_id)
                                {
                                    taken = taken.checked_add(row.amount).map_err(money_error)?;
                                }
                                settled = settled.checked_add(taken).map_err(money_error)?;
                                if taken != Paisa::ZERO {
                                    changed.push((
                                        bill.line_id,
                                        bill.open,
                                        bill.open.checked_sub(taken).map_err(money_error)?,
                                    ));
                                }
                            }
                            extra_credit = amount.checked_sub(settled).map_err(money_error)?;
                            changed
                        }
                        None => {
                            let inputs = matching::load_key(conn, account.id, None)?;
                            let before = matching::key_view(
                                &inputs,
                                &KeyChange {
                                    remove_entry,
                                    add: None,
                                },
                            )?;
                            let after = matching::key_view(
                                &inputs,
                                &KeyChange {
                                    remove_entry,
                                    add: Some(WhatIfLine {
                                        date: &day,
                                        dr: Paisa::ZERO,
                                        cr: amount,
                                        // An edit keeps the place of the voucher it replaces.
                                        order_key: remove_entry
                                            .map(|id| ledger::order_key_of(conn, id))
                                            .transpose()?,
                                    }),
                                },
                            )?;
                            extra_credit = after
                                .unmatched_credit
                                .checked_sub(before.unmatched_credit)
                                .map_err(money_error)?;
                            after
                                .bills
                                .iter()
                                .filter(|b| b.line_id != WHAT_IF_LINE)
                                .filter_map(|b| {
                                    let was =
                                        before.bills.iter().find(|x| x.line_id == b.line_id)?;
                                    (was.open != b.open).then_some((b.line_id, was.open, b.open))
                                })
                                .collect()
                        }
                    };
                    let ids: Vec<i64> = changed.iter().map(|c| c.0).collect();
                    let rows = repo::bill_rows_by_ids(conn, &ids)?;
                    for row in &rows {
                        let Some((_, was, now)) = changed.iter().find(|c| c.0 == row.line_id)
                        else {
                            continue;
                        };
                        bill_effects.push(BillEffect {
                            bill: open_bill(row, *was, today)?,
                            settled_paisa: was.checked_sub(*now).map_err(money_error)?,
                            still_open_paisa: *now,
                        });
                    }
                }
                // PRD FR-15.12: the advances before the credit, then what he owes.
                (Planned::Receipt(_), Some(Role::Seller)) => {
                    let check = seller_receipt(
                        conn,
                        &seller_party(&planned)?,
                        date,
                        amount,
                        remove_entry,
                        remove_entry,
                    )?;
                    return_limit = Some(check.limit);
                    owes_settled = amount
                        .checked_sub(check.after.receipt_adjusted)
                        .map_err(money_error)?;
                    let touched: Vec<&matching::AdvanceState> = check
                        .after
                        .advances
                        .iter()
                        .filter(|a| a.adjusted_by_new > Paisa::ZERO)
                        .collect();
                    let entry_ids: Vec<i64> = touched.iter().map(|a| a.entry_id).collect();
                    let numbers = repo::voucher_numbers_of_entries(conn, &entry_ids)?;
                    for after in touched {
                        let before = check
                            .before
                            .advances
                            .iter()
                            .find(|b| b.line_id == after.line_id);
                        let open_before = before.map_or(after.given, |b| b.open);
                        let number = numbers.get(&after.entry_id).copied();
                        advance_effects.push(AdvanceEffect {
                            advance: OpenAdvance {
                                source: (if number.is_some() {
                                    "voucher"
                                } else {
                                    "opening"
                                })
                                .to_owned(),
                                voucher_number: number,
                                entry_date: after.entry_date.clone(),
                                given_paisa: after.given,
                                adjusted_paisa: after
                                    .given
                                    .checked_sub(open_before)
                                    .map_err(money_error)?,
                                open_paisa: open_before,
                            },
                            adjusted_paisa: after.adjusted_by_new,
                            still_open_paisa: after.open,
                        });
                    }
                    if check.exceeds() {
                        errors.push(
                            FieldError::new(ErrorCode::ErrReturnExceedsOpen, "amount")
                                .with("open_paisa", ErrorValue::Number(check.limit.as_paisa())),
                        );
                    }
                }
                // PRD FR-7.59, FR-15.7, FR-7.68: what is payable, and the warning above it.
                (Planned::Payment(_), Some(Role::Seller)) => {
                    // In full: an open advance is not taken off it (plan 110).
                    let open = payable_before(conn, account.id, replacing.as_ref())?;
                    payable_open = Some(open);
                    payable_is_zero = open == Paisa::ZERO;
                    warnings.extend(above_payable(amount, open)?);
                }
                // Plan 110: a ticked پیشگی comes off what is payable like a payment, so it shows
                // the same figure and the same warning. What is above it the seller owes the shop.
                (Planned::Advance(p), Some(Role::Seller)) if p.take_off_balance => {
                    let open = payable_before(conn, account.id, replacing.as_ref())?;
                    payable_open = Some(open);
                    warnings.extend(above_payable(amount, open)?);
                }
                // PRD FR-16.15: a payable khata (کرایہ, مزدوری ...) shows what it owes before this
                // voucher, never below 0, and warns above it. `current_balance` already leaves out
                // the voucher an edit replaces, so that is taken back before the floor at 0. There
                // is no پیشگی note: it is not a seller.
                (Planned::Payment(_), Some(Role::Payable)) => {
                    let owes = match current_balance.side {
                        BalanceSide::Cr => current_balance.amount_paisa,
                        BalanceSide::Dr | BalanceSide::Zero => Paisa::ZERO,
                    };
                    payable_open = Some(owes);
                    warnings.extend(above_payable(amount, owes)?);
                }
                // PRD FR-17.8: taking back more than his capital balance warns and still saves.
                (Planned::CapitalOut(_), _) => {
                    let balance = capital_credit(current_balance)?;
                    if let Some(over) = capital_excess(balance, amount).map_err(money_error)? {
                        warnings.push(
                            FieldError::new(ErrorCode::ErrCapitalExceedsBalance, "amount")
                                .with("balance_paisa", ErrorValue::Number(balance.as_paisa()))
                                .with("over_paisa", ErrorValue::Number(over.as_paisa())),
                        );
                    }
                }
                _ => {}
            }
        }

        // PRD FR-6.7: cash after this voucher. An edit also gives back what the old one took.
        let new_cash = if clean {
            cash_change(conn, &planned.entry()?)?
        } else {
            Paisa::ZERO
        };
        let old_cash = match &replacing {
            Some(old) => stored_cash_change(conn, &old.entry)?,
            None => Paisa::ZERO,
        };
        let change = new_cash.checked_sub(old_cash).map_err(money_error)?;
        // An entry that cannot lower cash never asks, so its balance is not read (the sum over the
        // cash account is the slowest part of a preview). One that can lower it reads the balance.
        let cash = if change.is_negative() {
            cash::check(cash_in_hand(conn)?, change)
        } else {
            cash::check_unread(change)
        }
        .map_err(money_error)?;

        // Plan 76 points 5 and 10: what a linked khata or loan does to each partner's total.
        let linked_parts = match (clean, date) {
            (true, Some(day)) => {
                // An edit is judged like its save: against the entry it replaces (Code Standards B5).
                let replaced_lines = match &replacing {
                    Some(old) => {
                        let key =
                            ledger_repo::order_key_of(conn, old.entry.id)?.unwrap_or(old.entry.id);
                        Some((key, ledger_repo::lines_with_order_key(conn, key)?))
                    }
                    None => None,
                };
                let replaced = replaced_lines
                    .as_ref()
                    .map(|(key, lines)| (*key, lines.as_slice()));
                match crate::linked::preview_parts(
                    conn,
                    day,
                    &planned.entry()?,
                    replaced,
                    typed.as_ref(),
                ) {
                    Ok(parts) => parts
                        .into_iter()
                        .map(|(partner_id, amount_paisa)| LinkedPart {
                            partner_id,
                            amount_paisa,
                        })
                        .collect(),
                    // A refusal the save would give is shown now.
                    Err(ServiceError::Rejected(items)) => {
                        for item in items {
                            errors.push(FieldError::new(
                                item.code,
                                item.field.as_deref().unwrap_or("amount"),
                            ));
                        }
                        Vec::new()
                    }
                    Err(other) => return Err(other),
                }
            }
            _ => Vec::new(),
        };

        // The screen sent a پیشگی, so a mistake of the account is at its field, not the payment's.
        if buyer_advance {
            for item in errors.iter_mut().chain(warnings.iter_mut()) {
                if item.field == "account_id" {
                    item.field = "seller_account_id".to_owned();
                }
            }
        }

        Ok(VoucherPreview {
            account,
            amount_paisa: amount,
            current_balance,
            new_balance,
            bill_effects,
            extra_credit_paisa: extra_credit,
            advance_effects,
            owes_settled_paisa: owes_settled,
            return_limit_paisa: return_limit,
            payable_open_paisa: payable_open,
            payable_is_zero_for_seller: payable_is_zero,
            cash,
            linked_parts,
            errors,
            warnings,
        })
    })
}

/// The credit balance of a capital account from its balance with a side: plus when it stands on
/// the credit side (the partner has capital in the shop), minus on the debit side.
fn capital_credit(balance: Balance) -> Result<Paisa, ServiceError> {
    match balance.side {
        BalanceSide::Cr => Ok(balance.amount_paisa),
        BalanceSide::Dr => balance.amount_paisa.checked_neg().map_err(money_error),
        BalanceSide::Zero => Ok(Paisa::ZERO),
    }
}

/// The party of a planned receipt.
fn seller_party(planned: &Planned) -> Result<super::common::Party, ServiceError> {
    match planned {
        Planned::Receipt(p) => p
            .party
            .clone()
            .ok_or_else(|| ServiceError::Data("a planned receipt has no party".to_owned())),
        _ => Err(ServiceError::Data("not a receipt".to_owned())),
    }
}
