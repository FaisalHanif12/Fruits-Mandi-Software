//! The payable khatas of the خرچہ screen (PRD FR-16.15, plan 101): کرایہ, مزدوری, منشیانہ and کرایہ
//! سٹور, and any other account of the payables control 0201. Read only (Code Standards B29).
//!
//! Paying one is an ordinary ادائیگی on the khata (`save_payment`): the khata بنام, روکڑ جمع, with
//! the ادائیگی number series and no partner share rows. It is not a shop expense: the money was
//! already taken from the sellers on each بکری (PRD FR-12.9).

use std::collections::{HashMap, HashSet};

use mandi_db::ledger::account_totals_in_controls;
use mandi_domain::core::accounts::{Balance, PAYABLE_CONTROL_CODE};
use mandi_domain::core::money::Paisa;
use mandi_domain::core::search::SearchScope;
use mandi_domain::core::vouchers::{PayableKhata, PayableKhatas, PayableKhatasInput};

use crate::context::Context;
use crate::error::{ServiceError, money_error};
use crate::search::{Index, MAX_HITS, Usage};

/// The payable khatas that match what is typed in the خرچہ مد box, in code order, each with what it
/// owes (its جمع balance, PRD FR-16.15). Empty text gives them all. The text is matched like a
/// master search (both names, code, near spelling, PRD FR-7.40).
///
/// Example: کرایہ کھاتہ with 31,000 of freight owed to the transporters gives `owes` 31,000 جمع.
///
/// # Errors
/// `ERR_TEXT_TOO_LONG` on `text`; a database or money error.
pub fn payable_khatas(
    ctx: &Context,
    input: &PayableKhatasInput,
) -> Result<PayableKhatas, ServiceError> {
    crate::search::check_text(&input.text)?;
    // The balances are the same read the bell and کل مالیت use, from one snapshot with the names.
    let (accounts, totals) = ctx.db.read(|conn| {
        let accounts = mandi_db::masters::control_account_sources(conn, PAYABLE_CONTROL_CODE)?;
        let totals = account_totals_in_controls(conn, &[PAYABLE_CONTROL_CODE], None)?;
        Ok::<_, ServiceError>((accounts, totals))
    })?;
    let matched: Option<HashSet<i64>> = if input.text.trim().is_empty() {
        None
    } else {
        let mut index = Index::empty();
        index.set_ventures(SearchScope::ExpenseHead, accounts.clone());
        let hits = index.search_page(
            SearchScope::ExpenseHead,
            &input.text,
            0,
            MAX_HITS,
            &Usage::default(),
        );
        Some(hits.into_iter().map(|h| h.id).collect())
    };
    let mut balances: HashMap<i64, Paisa> = HashMap::new();
    for (account_id, t) in totals {
        let dr = Paisa::try_from_paisa(t.dr_paisa).map_err(money_error)?;
        let cr = Paisa::try_from_paisa(t.cr_paisa).map_err(money_error)?;
        balances.insert(account_id, dr.checked_sub(cr).map_err(money_error)?);
    }
    let rows = accounts
        .into_iter()
        .filter(|a| matched.as_ref().is_none_or(|ids| ids.contains(&a.id)))
        .map(|a| {
            let net = balances.get(&a.id).copied().unwrap_or(Paisa::ZERO);
            Ok(PayableKhata {
                account_id: a.id,
                code: a.code,
                name_ur: a.name_ur,
                name_en: a.name_en,
                owes: Balance::from_net(net).map_err(money_error)?,
            })
        })
        .collect::<Result<Vec<_>, ServiceError>>()?;
    Ok(PayableKhatas { rows })
}
