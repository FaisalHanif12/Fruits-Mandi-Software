//! The پیشگی voucher (PRD 15.4, plans 10 and 15): giving an advance to a seller, and the running
//! list of FR-15.1.
//!
//! One voucher is one posting event in one transaction: the voucher row, its journal entry and
//! its audit row are written together or not at all (Code Standards B3). The running list
//! checks and saves through one plan function, so what the preview showed is what is saved
//! (Code Standards B5). An advance takes cash out, so the save asks the cash question of PRD
//! FR-6.7.

use std::collections::HashMap;

use mandi_db::accounts as account_repo;
use mandi_db::rusqlite::Connection;
use mandi_db::vouchers::{self as repo, NewVoucher, VoucherExtra};
use mandi_domain::core::accounts::{
    BUYER_CONTROL, LineError, NAQDI_MANDI_CODE, RecordRef, SELLER_CONTROL,
};
use mandi_domain::core::dates::BusinessDate;
use mandi_domain::core::error::{ErrorCode, FieldError};
use mandi_domain::core::ids::AccountId;
use mandi_domain::core::money::Paisa;
use mandi_domain::core::validate;
use mandi_domain::core::vouchers::{
    AdvanceInput, AdvancePreviewRow, AdvanceRowResult, AdvancesInput, AdvancesPreview,
    AdvancesSaved, PaymentInput, VoucherEnteredAs, VoucherEntry, VoucherMode, VoucherSaved,
    VoucherType,
};
use mandi_domain::ledger::{BalancedEntry, LedgerLine, PostingType, Side, build_entry};

use super::MAX_LIST_LINES;
use super::common::{
    MoneyText, PostingSpec, balance_of_net, cash_change, cash_check, insert_and_post,
    optional_text, plan_money, voucher_json,
};
use crate::audit::Event;
use crate::auth::Actor;
use crate::cash::require_confirmed;
use crate::context::Context;
use crate::day;
use crate::error::{ServiceError, money_error};
use crate::ledger;

/// A پیشگی voucher that passed every check, with the balances around it.
#[derive(Debug, Clone)]
pub(super) struct PlannedAdvance {
    /// The seller, if the id was right.
    pub(super) account: Option<RecordRef>,
    /// What is wrong, with the field names as sent (no list prefix yet).
    pub(super) errors: Vec<FieldError>,
    pub(super) amount: Paisa,
    /// The tick "پچھلے بقایا سے کاٹیں" (plan 110): true takes the money off what the shop owes the
    /// seller, like a payment; false is an open advance.
    pub(super) take_off_balance: bool,
    pub(super) date: Option<BusinessDate>,
    /// The ledger account the money comes from: always روکڑ.
    pub(super) pay_account: Option<i64>,
    pub(super) expected_goods: Option<String>,
    pub(super) narration: Option<String>,
    /// The seller's balance before and after, as signed amounts (debit positive).
    pub(super) before: Paisa,
    pub(super) after: Paisa,
}

/// Checks one پیشگی voucher against the database and works out the seller's balance before and
/// after. `running` holds the signed balance of sellers already seen in this list, so a second
/// line for the same seller starts where the first one ended. Used by the preview and the save.
pub(super) fn plan_advance(
    conn: &Connection,
    window: (Option<BusinessDate>, BusinessDate),
    input: &AdvanceInput,
    running: &mut HashMap<i64, Paisa>,
) -> Result<PlannedAdvance, ServiceError> {
    let mut errors = validate::FieldErrors::default();
    let money = plan_money(
        conn,
        window,
        &mut errors,
        &MoneyText {
            date: &input.date,
            amount: &input.amount,
            narration: &input.narration,
            removed: &input.removed,
        },
    )?;
    let expected_goods = optional_text(&mut errors, "expected_goods", &input.expected_goods);

    // The seller: a seller account that is not the چکتا کھاتہ one, and active.
    let mut account = None;
    let mut seller = None;
    match account_repo::facts(conn, input.seller_account_id)? {
        None => errors.push(FieldError::new(ErrorCode::ErrNotFound, "seller_account_id")),
        Some(facts) => {
            account = account_repo::get(conn, facts.id)?.map(|row| RecordRef {
                id: row.id,
                code: row.code,
                name_ur: row.name_ur,
                name_en: row.name_en,
                tag: row.tag,
            });
            if facts.code == mandi_domain::core::accounts::OWN_GOODS_CODE {
                errors.push(FieldError::new(
                    ErrorCode::ErrOwnGoodsAccountRestricted,
                    "seller_account_id",
                ));
            } else if facts.control_code != SELLER_CONTROL || facts.is_chukta_khata {
                errors.push(FieldError::new(
                    ErrorCode::ErrNotASeller,
                    "seller_account_id",
                ));
            } else if !facts.is_active {
                errors.push(FieldError::new(
                    ErrorCode::ErrAccountInactive,
                    "seller_account_id",
                ));
            } else {
                seller = Some(facts.id);
            }
        }
    }

    // An advance is split between the partners by their shares (PRD FR-17.13). With partners but no
    // share set at all it would have no partner parts, and the check of FR-17.9 would miss it: it
    // is refused until the shares are set (plan 80 gate Q-R1-3, R1-3). Before any partner exists
    // it is allowed (PRD 4.3: the opening position of the worked day).
    if mandi_db::partners::partners_without_shares(conn)? {
        errors.push(FieldError::new(ErrorCode::ErrSharesNot100, "date"));
    }
    // The balance before and after, counting the lines above for the same seller. A line with a
    // mistake will not be saved, so it moves nothing: its "after" is its "before".
    let errors = errors.finish().err().unwrap_or_default();
    let (before, after) = match account.as_ref().map(|a| a.id) {
        Some(id) => {
            let before = match running.get(&id) {
                Some(net) => *net,
                None => ledger::signed(ledger::balance_in(conn, id, None, None)?)?,
            };
            let after = match money.amount {
                Some(a) if seller.is_some() && errors.is_empty() => {
                    before.checked_add(a).map_err(money_error)?
                }
                _ => before,
            };
            (before, after)
        }
        None => (Paisa::ZERO, Paisa::ZERO),
    };
    let planned = PlannedAdvance {
        account,
        errors,
        amount: money.amount.unwrap_or(Paisa::ZERO),
        take_off_balance: input.take_off_balance,
        date: money.date,
        pay_account: money.pay_account,
        expected_goods,
        narration: money.narration,
        before,
        after,
    };
    // Only a line without a mistake moves the running balance.
    if planned.errors.is_empty()
        && let Some(account) = &planned.account
    {
        running.insert(account.id, planned.after);
    }
    Ok(planned)
}

/// Gives an advance to a seller (PRD 15.4): the seller is debited (an advance line, PRD FR-15.8,
/// unless the tick of [`advance_entry`] is on) and روکڑ is credited. One transaction: the voucher, its journal entry and its
/// audit row. The number is given here and never used again.
///
/// # Errors
/// The field errors of the date, amount, bank and cheque fields; `ERR_NOT_FOUND`,
/// `ERR_NOT_A_SELLER` and `ERR_ACCOUNT_INACTIVE` on `seller_account_id`; `ERR_FORMAT_INVALID` on
/// `take_off_balance` when it is ticked for a buyer; `ERR_DATE_CLOSED` and
/// `ERR_DATE_IN_FUTURE` on `date`. Nothing is written when any of them is returned.
pub fn save_advance(
    ctx: &Context,
    actor: &Actor,
    input: &AdvanceInput,
) -> Result<VoucherSaved, ServiceError> {
    let window = day::window(ctx)?;
    ctx.db.write(|tx| {
        crate::hours::gate(ctx, tx)?;
        // PRD FR-15.11 (v1.51): an advance to a buyer is cash lent to him. It is saved by the
        // function of a payment to a buyer, in this transaction: same checks, same posting, same
        // voucher type and number series.
        if let Some(payment) = buyer_payment(tx, input)? {
            if let Some(refusal) = buyer_tick_refusal(input) {
                return Err(vec![refusal].into());
            }
            return super::payment::save_payment_in(
                ctx,
                actor,
                tx,
                window,
                &payment,
                Some(VoucherEnteredAs::Advance),
            )
            .map_err(buyer_errors);
        }
        let planned = plan_advance(tx, window, input, &mut HashMap::new())?;
        if !planned.errors.is_empty() {
            return Err(planned.errors.into());
        }
        post_advance(ctx, tx, actor, planned, input.confirm_cash_below_zero)
    })
}

/// The payment an advance to a buyer is saved as (PRD 15.4, FR-15.11, v1.51), or `None` when the
/// account is not a buyer (a seller advance, or an account that is not found, which the advance
/// checks report as before). Only a real buyer is routed: the چکتا کھاتہ and نقدی منڈی accounts have
/// no ledger and keep the refusal of an advance to a non-seller (PRD FR-13.6). An inactive or dead
/// buyer is routed too, so the payment checks refuse him with `ERR_ACCOUNT_INACTIVE` (PRD
/// FR-10.10). `expected_goods` has no meaning for a buyer and is left out.
///
/// Example: a پیشگی of 3,000 to اکرم with the reason "نقد ادھار" is the payment of E2E-32.
///
/// # Errors
/// `ServiceError::Db` only.
pub(super) fn buyer_payment(
    conn: &Connection,
    input: &AdvanceInput,
) -> Result<Option<PaymentInput>, ServiceError> {
    let Some(facts) = account_repo::facts(conn, input.seller_account_id)? else {
        return Ok(None);
    };
    if facts.control_code != BUYER_CONTROL
        || facts.is_chukta_khata
        || facts.code == NAQDI_MANDI_CODE
    {
        return Ok(None);
    }
    Ok(Some(PaymentInput {
        date: input.date.clone(),
        account_id: input.seller_account_id,
        amount: input.amount.clone(),
        removed: input.removed.clone(),
        reason: input.reason.clone().unwrap_or_default(),
        narration: input.narration.clone(),
        confirm_cash_below_zero: input.confirm_cash_below_zero,
    }))
}

/// The tick is for a seller's پیشگی only (plan 110, Umar: sellers only). A buyer's پیشگی is his
/// bill and takes off what the shop owes him first, so there is nothing to tick: a tick sent for
/// him is refused.
pub(super) fn buyer_tick_refusal(input: &AdvanceInput) -> Option<FieldError> {
    input
        .take_off_balance
        .then(|| FieldError::new(ErrorCode::ErrFormatInvalid, "take_off_balance"))
}

/// A typed entry that the screen sent as a پیشگی, as the payment it is saved as when the account is
/// a buyer (PRD FR-15.11, v1.51). Used by the preview of a new entry, so the screen shows what the
/// save will post. An entry that is not a پیشگی, or whose account is a seller, comes back as `None`.
///
/// # Errors
/// `ServiceError::Db` only.
pub(super) fn route_buyer_entry(
    conn: &Connection,
    entry: &VoucherEntry,
) -> Result<Option<VoucherEntry>, ServiceError> {
    let VoucherEntry::Advance(input) = entry else {
        return Ok(None);
    };
    Ok(buyer_payment(conn, input)?.map(VoucherEntry::Payment))
}

/// The field a payment names its account in, and the field an advance names it in.
const PAYMENT_ACCOUNT_FIELD: &str = "account_id";
const ADVANCE_ACCOUNT_FIELD: &str = "seller_account_id";

/// A mistake of the payment checks, at the field names of an advance: the account of a payment is
/// `account_id`, the account of an advance is `seller_account_id`.
fn buyer_field(field: &str) -> &str {
    if field == PAYMENT_ACCOUNT_FIELD {
        ADVANCE_ACCOUNT_FIELD
    } else {
        field
    }
}

fn buyer_errors(error: ServiceError) -> ServiceError {
    match error {
        ServiceError::Rejected(items) => ServiceError::Rejected(
            items
                .into_iter()
                .map(|mut item| {
                    if let Some(field) = item.field.as_deref() {
                        item.field = Some(buyer_field(field).to_owned());
                    }
                    item
                })
                .collect(),
        ),
        other => other,
    }
}

/// Checks one line of the running list whose account is a buyer, with the checks of the payment it
/// is saved as, and works out his balance before and after (cash lent adds to what he owes, PRD
/// FR-15.11). The same shape as [`plan_advance`] gives for a seller, so the list preview treats
/// both alike. It is never posted: the save goes through [`buyer_payment`].
fn plan_buyer_line(
    conn: &Connection,
    window: (Option<BusinessDate>, BusinessDate),
    payment: &PaymentInput,
    refusal: Option<FieldError>,
    running: &mut HashMap<i64, Paisa>,
) -> Result<PlannedAdvance, ServiceError> {
    let planned = super::payment::plan_payment(conn, window, payment)?;
    let mut errors: Vec<FieldError> = planned
        .errors
        .iter()
        .map(|e| {
            let mut mapped = e.clone();
            mapped.field = buyer_field(&e.field).to_owned();
            mapped
        })
        .collect();
    // The same refusal as the save of the line (Code Standards B5).
    errors.extend(refusal);
    let account = planned.party.as_ref().map(|p| p.record.clone());
    let (before, after) = match account.as_ref().map(|a| a.id) {
        Some(id) => {
            let before = match running.get(&id) {
                Some(net) => *net,
                None => ledger::signed(ledger::balance_in(conn, id, None, None)?)?,
            };
            let after = match planned.money.amount {
                Some(a) if errors.is_empty() => before.checked_add(a).map_err(money_error)?,
                _ => before,
            };
            (before, after)
        }
        None => (Paisa::ZERO, Paisa::ZERO),
    };
    let line = PlannedAdvance {
        account,
        errors,
        amount: planned.money.amount.unwrap_or(Paisa::ZERO),
        take_off_balance: false,
        date: planned.money.date,
        pay_account: planned.money.pay_account,
        expected_goods: None,
        narration: planned.money.narration.clone(),
        before,
        after,
    };
    if line.errors.is_empty()
        && let Some(account) = &line.account
    {
        running.insert(account.id, line.after);
    }
    Ok(line)
}

/// The journal entry of an advance (PRD 15.4): the seller بنام, cash جمع. The seller line is an
/// advance line (PRD FR-15.8) unless the tick "پچھلے بقایا سے کاٹیں" is on (plan 110): then it is a
/// plain debit, which settles his oldest credits like a payment (FR-7.59) and is never an open
/// advance.
///
/// Example (plan 110): the shop owes احسان 100,000 and gives him 50,000. Unticked: still owed
/// 100,000 and an open advance of 50,000. Ticked: owed 50,000 and no open advance. His balance is
/// 50,000 جمع either way.
///
/// # Errors
/// `ServiceError::Data` if the plan is not complete; the ledger errors of the entry.
pub(super) fn advance_entry(planned: &PlannedAdvance) -> Result<BalancedEntry, ServiceError> {
    let (Some(account), Some(pay_account)) = (planned.account.as_ref(), planned.pay_account) else {
        return Err(ServiceError::Data(
            "a planned advance is not complete".to_owned(),
        ));
    };
    let mut seller_line = LedgerLine::new(AccountId::new(account.id), Side::Dr, planned.amount);
    seller_line.is_advance = !planned.take_off_balance;
    build_entry(vec![
        seller_line,
        LedgerLine::new(AccountId::new(pay_account), Side::Cr, planned.amount),
    ])
    .map_err(ledger::ledger_error)
}

/// Writes a planned, error-free advance inside the caller's transaction.
fn post_advance(
    ctx: &Context,
    tx: &Connection,
    actor: &Actor,
    planned: PlannedAdvance,
    confirm_cash_below_zero: bool,
) -> Result<VoucherSaved, ServiceError> {
    let (Some(account), Some(date)) = (planned.account.as_ref(), planned.date) else {
        return Err(ServiceError::Data(
            "a planned advance is not complete".to_owned(),
        ));
    };
    // PRD FR-6.7: an advance takes cash out. If cash would end below 0 the user must confirm.
    let entry = advance_entry(&planned)?;
    require_confirmed(
        &cash_check(tx, cash_change(tx, &entry)?)?,
        confirm_cash_below_zero,
    )?;
    let now = ctx.now_text();
    let number = repo::next_number(tx, VoucherType::Advance)?;
    let voucher = advance_row(&planned, number)?;
    let (voucher_id, posted) = insert_and_post(
        ctx,
        tx,
        actor.user_id,
        PostingSpec {
            posting_type: PostingType::Advance,
            date,
            narration: voucher.narration.clone(),
        },
        &voucher,
        entry,
    )?;
    advance_match(tx, actor.user_id, &now, &planned)?;
    let mut value = voucher_json(number, "advance", &voucher);
    add_tick_json(&mut value, planned.take_off_balance);
    ctx.db.auditor().write(
        tx,
        &Event::new(Some(actor.user_id), "create", "voucher")
            .entity_id(voucher_id)
            .new_value(value)
            .into_entry(),
    )?;
    Ok(VoucherSaved {
        voucher_id,
        voucher_type: VoucherType::Advance,
        number,
        entry_id: posted.entry_id,
        new_balance: ledger::balance_in(tx, account.id, None, None)?,
    })
}

/// Adds the tick of a seller's پیشگی to its audit JSON (plan 110, NFR-SEC-5).
pub(super) fn add_tick_json(value: &mut serde_json::Value, take_off_balance: bool) {
    if let Some(map) = value.as_object_mut() {
        map.insert(
            "take_off_balance".to_owned(),
            serde_json::Value::Bool(take_off_balance),
        );
    }
}

/// The voucher row of an advance.
///
/// # Errors
/// `ServiceError::Data` if the plan is not complete.
pub(super) fn advance_row(
    planned: &PlannedAdvance,
    number: i64,
) -> Result<NewVoucher, ServiceError> {
    let (Some(account), Some(date)) = (planned.account.as_ref(), planned.date) else {
        return Err(ServiceError::Data(
            "a planned advance is not complete".to_owned(),
        ));
    };
    Ok(NewVoucher {
        voucher_type: VoucherType::Advance,
        number,
        entry_date: date.to_iso(),
        account_id: Some(account.id),
        amount_paisa: planned.amount.as_paisa(),
        // Every voucher moves روکڑ (PRD 15.1, v1.6); the columns stay for the old rows.
        mode: VoucherMode::Cash,
        bank_account_id: None,
        cheque_no: None,
        cheque_date: None,
        expected_goods: planned.expected_goods.clone(),
        narration: planned.narration.clone(),
        collector_staff_id: None,
        reason: None,
        extra: VoucherExtra::default(),
    })
}

/// Matches a posted advance. A credit adjusts only the advances before it (PRD FR-15.8). An
/// advance dated before a credit that is already saved (a day entered late) is one that credit
/// must now adjust, so the seller is worked out again; an advance of the newest day is after
/// every credit and needs nothing.
///
/// # Errors
/// As [`crate::matching::rematch_advances`].
pub(super) fn advance_match(
    tx: &Connection,
    user_id: i64,
    now: &str,
    planned: &PlannedAdvance,
) -> Result<(), ServiceError> {
    let (Some(account), Some(date)) = (planned.account.as_ref(), planned.date) else {
        return Err(ServiceError::Data(
            "a planned advance is not complete".to_owned(),
        ));
    };
    if mandi_db::matching::has_later_entry(tx, account.id, None, &date.to_iso())? {
        crate::matching::rematch_advances(tx, user_id, now, account.id)?;
    }
    Ok(())
}

/// Turns the errors of line `index` into `lines[index].<field>` paths.
fn line_errors(index: usize, errors: &[FieldError]) -> Vec<LineError> {
    errors
        .iter()
        .map(|e| LineError {
            code: e.code,
            field: format!("lines[{index}].{}", e.field),
            values: e.values.clone(),
        })
        .collect()
}

fn check_list_size(input: &AdvancesInput) -> Result<(), ServiceError> {
    if input.lines.len() > MAX_LIST_LINES {
        return Err(ServiceError::reject_field(
            ErrorCode::ErrOutOfRange,
            "lines",
        ));
    }
    Ok(())
}

/// Checks the running list (PRD FR-15.1) and works out each line's balance before and after, and
/// the total. Nothing is saved. A second line for the same seller starts from the balance the
/// first one leaves.
///
/// # Errors
/// `ERR_OUT_OF_RANGE` on `lines` for more than [`MAX_LIST_LINES`] lines; `ServiceError::Db`.
pub fn preview_advances(
    ctx: &Context,
    input: &AdvancesInput,
) -> Result<AdvancesPreview, ServiceError> {
    check_list_size(input)?;
    let window = day::window(ctx)?;
    ctx.db.read(|conn| {
        let mut running = HashMap::new();
        let mut rows = Vec::with_capacity(input.lines.len());
        let mut total = Paisa::ZERO;
        for (index, line) in input.lines.iter().enumerate() {
            let planned = match buyer_payment(conn, line)? {
                Some(payment) => {
                    let refusal = buyer_tick_refusal(line);
                    plan_buyer_line(conn, window, &payment, refusal, &mut running)?
                }
                None => plan_advance(conn, window, line, &mut running)?,
            };
            if planned.errors.is_empty() {
                total = total.checked_add(planned.amount).map_err(money_error)?;
            }
            rows.push(AdvancePreviewRow {
                errors: line_errors(index, &planned.errors),
                account: planned.account,
                amount_paisa: planned.amount,
                current_balance: balance_of_net(planned.before)?,
                new_balance: balance_of_net(planned.after)?,
            });
        }
        Ok(AdvancesPreview {
            rows,
            total_paisa: total,
        })
    })
}

/// Saves the running list (PRD FR-15.1): each voucher is its own posting event in its own
/// transaction, so a line that fails does not stop the others. The answer has one result per
/// line, in the order sent.
///
/// # Errors
/// `ERR_OUT_OF_RANGE` on `lines` for more than [`MAX_LIST_LINES`] lines. A mistake on a line is
/// in that line's result, not an error of the call.
pub fn save_advances(
    ctx: &Context,
    actor: &Actor,
    input: &AdvancesInput,
) -> Result<AdvancesSaved, ServiceError> {
    check_list_size(input)?;
    let _batch = crate::hours::batch(ctx)?;
    let mut rows = Vec::with_capacity(input.lines.len());
    let mut saved_total = Paisa::ZERO;
    for (index, line) in input.lines.iter().enumerate() {
        match save_advance(ctx, actor, line) {
            Ok(saved) => {
                saved_total = saved_total
                    .checked_add(
                        Paisa::try_from_paisa(line_amount(ctx, saved.voucher_id)?)
                            .map_err(money_error)?,
                    )
                    .map_err(money_error)?;
                rows.push(AdvanceRowResult {
                    saved: Some(saved),
                    errors: Vec::new(),
                });
            }
            Err(ServiceError::Rejected(items)) => {
                // Each line is its own save: one refused on a closed day is audited.
                let refused = ServiceError::Rejected(items);
                crate::audit::note_refused_save(ctx, "vouchers_save_advances", &refused);
                let ServiceError::Rejected(items) = refused else {
                    return Err(refused);
                };
                let errors = items
                    .into_iter()
                    .map(|item| LineError {
                        code: item.code,
                        field: format!("lines[{index}].{}", item.field.unwrap_or_default()),
                        values: item.values,
                    })
                    .collect();
                rows.push(AdvanceRowResult {
                    saved: None,
                    errors,
                });
            }
            Err(other) => {
                // A failure that is not the user's mistake (the disk, the database). The lines
                // before this one are already saved, so their results must not be lost: this
                // line gets the error and the list goes on, each line being its own voucher.
                tracing::error!(index, error = %other, "a voucher of the list was not saved");
                rows.push(AdvanceRowResult {
                    saved: None,
                    errors: vec![LineError {
                        code: other.code(),
                        field: format!("lines[{index}]"),
                        values: std::collections::BTreeMap::new(),
                    }],
                });
            }
        }
    }
    Ok(AdvancesSaved {
        rows,
        saved_paisa: saved_total,
    })
}

/// The amount of a saved voucher, read back (the total of the list is the sum of what was
/// written, never of what was typed).
fn line_amount(ctx: &Context, voucher_id: i64) -> Result<i64, ServiceError> {
    ctx.db.read(|conn| {
        conn.query_row(
            "SELECT amount_paisa FROM vouchers WHERE id = ?1",
            [voucher_id],
            |r| r.get(0),
        )
        .map_err(ServiceError::from)
    })
}
