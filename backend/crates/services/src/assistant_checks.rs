//! The warnings of an entry card that need the books (PRD FR-7.99, plan 113 Section 9, rule W10).
//! One read-only service the question panel's draft engine calls for a card: it never saves and
//! never blocks. The screen's own preview still gives the rest (cash below zero, payment above
//! what is payable, capital taken back above the balance, the errors); these are the checks the
//! screens do not have.
//!
//! | Code | Plan | When |
//! |---|---|---|
//! | `ERR_DATE_NOT_TODAY` | X8 | The date typed is not today. |
//! | `ERR_SAME_ENTRY_TODAY` | X6 | The same type, party and amount was already saved today. |
//! | `ERR_AMOUNT_FAR_ABOVE_USUAL` | X5, A102 | 10 times or more the largest entry of the same type that party or head ever had, even one. |
//! | `ERR_RECEIPT_ABOVE_DUES` | X3 | A وصولی from a buyer above what he owes. |
//! | `ERR_CREDIT_LIMIT_EXCEEDED` | X10 | Cash lent to a buyer (an ادائیگی or a پیشگی to him) takes him above his credit limit. |
//! | `ERR_SIMILAR_NAME` | X12 | A new seller or buyer with a like name or the same phone. |
//! | `ERR_RULE_OVERLAP` | X15 | A commission rule whose side, charge, party, item and group match an active rule whose dates meet its dates (PRD FR-11.5). |
//!
//! Phase B (plan 113 T4) adds the cards of the rest of روکڑ: the payment of a payable khata (type
//! `payment`), money lent and its return, and the الگ کھاتہ money out and in. They get X5 and X6 by
//! their own voucher type and the account they name. X11 (a return above what is open) is an error of
//! the screen's own preview (`ERR_RETURN_EXCEEDS_OPEN`), not a warning, so it is not repeated here.
//!
//! Phase C (T5) adds the cards of باغات and مارکیٹ سفر: every one gets X8, and a قسط, a cost and a
//! sale in another shop get X5 and X6 against the earlier entries of the same kind of that garden
//! or trip.
//!
//! Every amount is read from the text the Owner typed, by the same parser as the save; an amount or
//! a date that does not parse gives no warning (the preview reports it as an error). The maths are
//! in `domain::amount_checks`, with checked operations on `Paisa` and no rounding.
//!
//! Example (E2E-80): the electricity bill was saved at 3,000 in each of three months. A card for
//! 30,000 gets `ERR_AMOUNT_FAR_ABOVE_USUAL` with `usual_paisa` 300,000 and `count` 3; a card for
//! 2,900 gets nothing.

use mandi_db::accounts as account_repo;
use mandi_db::assistant_checks::{self as repo, PartyColumn};
use mandi_db::rules::{self as rule_repo, NewRule};
use mandi_db::rusqlite::Connection;
use mandi_domain::amount_checks::{amount_over, is_far_above_usual};
use mandi_domain::core::accounts::{
    AccountsSimilarInput, BUYER_CONTROL, BalanceSide, NAQDI_MANDI_CODE,
};
use mandi_domain::core::dates::{self, BusinessDate};
use mandi_domain::core::error::{ErrorCode, ErrorValue, FieldError};
use mandi_domain::core::money::Paisa;
use mandi_domain::core::rules::{ChargeMethod, ChargeSide, ChargeType, ItemGroup};
use mandi_domain::core::validate;
use serde::Deserialize;

use crate::context::Context;
use crate::day;
use crate::error::{ServiceError, money_error};
use crate::ledger;

/// The most similar names reported for a new account.
const MAX_SIMILAR_WARNINGS: usize = 3;

/// What a card asks to check: the action word and the values as typed (text, never worked out).
/// Every field is optional: a card that has not got a value yet is checked on what it has.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct WarningsInput {
    /// The action word of the draft: `receipt`, `payment`, `advance`, `shop_expense`,
    /// `personal_expense`, `personal_return`, `capital_in`, `capital_out`, `account` (a new seller
    /// or buyer), `payable_khata_payment`, `money_lent`, `money_lent_return`, `khata_out`, `khata_in`
    /// or `commission_rule`. Anything else is `ERR_FORMAT_INVALID` on `action`.
    pub action: String,
    /// The date as typed (`DD-MM-YYYY` or a shortcut). Empty or missing is today.
    #[serde(default)]
    pub date: Option<String>,
    /// The party of a receipt, a payment or an advance.
    #[serde(default)]
    pub account_id: Option<i64>,
    /// The head of a shop expense.
    #[serde(default)]
    pub expense_head_id: Option<i64>,
    /// The partner of a personal expense and its return, and of capital in and out.
    #[serde(default)]
    pub partner_id: Option<i64>,
    /// The voucher being edited, when the card is an edit: it is left out of "earlier entries" and
    /// of "already saved today", so an edit never counts itself.
    #[serde(default)]
    pub exclude_voucher_id: Option<i64>,
    /// The amount as typed, whole rupees.
    #[serde(default)]
    pub amount: Option<String>,
    /// The Urdu name of a new account, as typed.
    #[serde(default)]
    pub name_ur: Option<String>,
    /// The English name of a new account, as typed.
    #[serde(default)]
    pub name_en: Option<String>,
    /// The phone of a new account, as typed.
    #[serde(default)]
    pub phone: Option<String>,
    /// The tag (نشان) of a new account, as typed.
    #[serde(default)]
    pub tag: Option<String>,
    /// The side of a commission rule (`seller` or `buyer`).
    #[serde(default)]
    pub side: Option<String>,
    /// The charge of a commission rule (`commission`, `laga`, `labour`, `munshiana`, `phone`).
    #[serde(default)]
    pub charge: Option<String>,
    /// The item of a commission rule.
    #[serde(default)]
    pub item_id: Option<i64>,
    /// The garden or the market trip of an entry of Phase C.
    #[serde(default)]
    pub venture_id: Option<i64>,
    /// The garden or trip entry an edit changes, so it never warns against itself.
    #[serde(default)]
    pub exclude_venture_entry_id: Option<i64>,
    /// The item group of a commission rule (`fruit` or `vegetable`).
    #[serde(default)]
    pub item_group: Option<String>,
    /// The first day of a commission rule, `YYYY-MM-DD`. Empty is today.
    #[serde(default)]
    pub from_date: Option<String>,
    /// The last day of a commission rule, `YYYY-MM-DD`. Empty is no end.
    #[serde(default)]
    pub to_date: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Receipt,
    Payment,
    Advance,
    ShopExpense,
    PersonalExpense,
    PersonalReturn,
    CapitalIn,
    CapitalOut,
    Account,
    PayableKhataPayment,
    MoneyLent,
    MoneyLentReturn,
    KhataOut,
    KhataIn,
    CommissionRule,
    /// A card of باغات or مارکیٹ سفر, with the kind of its entry in `venture_entries` when X5 and
    /// X6 look at the earlier ones.
    Venture(Option<&'static str>),
}

impl Kind {
    fn parse(word: &str) -> Option<Kind> {
        Some(match word {
            "receipt" => Kind::Receipt,
            "payment" => Kind::Payment,
            "advance" => Kind::Advance,
            "shop_expense" => Kind::ShopExpense,
            "personal_expense" => Kind::PersonalExpense,
            "personal_return" => Kind::PersonalReturn,
            "capital_in" => Kind::CapitalIn,
            "capital_out" => Kind::CapitalOut,
            "account" => Kind::Account,
            "payable_khata_payment" => Kind::PayableKhataPayment,
            "money_lent" => Kind::MoneyLent,
            "money_lent_return" => Kind::MoneyLentReturn,
            "khata_out" => Kind::KhataOut,
            "khata_in" => Kind::KhataIn,
            "commission_rule" => Kind::CommissionRule,
            "garden_installment" => Kind::Venture(Some("installment")),
            "garden_cost" | "trip_cost" => Kind::Venture(Some("cost")),
            "garden_other_sale" | "trip_other_sale" => Kind::Venture(Some("other_sale")),
            "garden_new" | "garden_arrival" | "garden_close" | "trip_new" | "trip_purchase"
            | "trip_write_off" => Kind::Venture(None),
            _ => return None,
        })
    }

    /// The type word in `vouchers.type`, and the column that names its party or head.
    fn voucher(self) -> Option<(&'static str, PartyColumn)> {
        Some(match self {
            Kind::Receipt => ("receipt", PartyColumn::Account),
            Kind::Payment => ("payment", PartyColumn::Account),
            Kind::Advance => ("advance", PartyColumn::Account),
            Kind::ShopExpense => ("shop_expense", PartyColumn::ExpenseHead),
            Kind::PersonalExpense => ("personal_expense", PartyColumn::Partner),
            Kind::PersonalReturn => ("personal_return", PartyColumn::Partner),
            Kind::CapitalIn => ("capital_in", PartyColumn::Partner),
            Kind::CapitalOut => ("capital_out", PartyColumn::Partner),
            // Paying a payable khata is saved as an ordinary ادائیگی on it (PRD FR-16.15).
            Kind::PayableKhataPayment => ("payment", PartyColumn::Account),
            Kind::MoneyLent => ("money_lent", PartyColumn::Account),
            Kind::MoneyLentReturn => ("money_lent_return", PartyColumn::Account),
            Kind::KhataOut => ("khata_out", PartyColumn::Account),
            Kind::KhataIn => ("khata_in", PartyColumn::Account),
            Kind::Account | Kind::CommissionRule | Kind::Venture(_) => return None,
        })
    }
}

fn text(value: &Option<String>) -> &str {
    value.as_deref().map_or("", str::trim)
}

/// The warnings of a card, in a fixed order (date, same entry today, far above usual, above dues,
/// credit limit; or the similar names). Read only, one read snapshot for the books.
///
/// # Errors
/// `ERR_FORMAT_INVALID` on `action` for a word that is not listed; `ServiceError::Db`.
pub fn warnings(ctx: &Context, input: &WarningsInput) -> Result<Vec<FieldError>, ServiceError> {
    let kind = Kind::parse(input.action.trim())
        .ok_or_else(|| ServiceError::reject_field(ErrorCode::ErrFormatInvalid, "action"))?;
    if kind == Kind::Account {
        return similar_names(ctx, input);
    }
    if kind == Kind::CommissionRule {
        return rule_overlap(ctx, input);
    }
    let (_, today) = day::window(ctx)?;
    let mut out = Vec::new();
    if let Ok(date) = typed_date(input, today)
        && date != today
    {
        out.push(
            FieldError::new(ErrorCode::ErrDateNotToday, "date")
                .with("date", ErrorValue::Text(dates::format_ddmmyyyy(date))),
        );
    }
    // An amount that does not parse, or is 0, is the preview's error, not a warning.
    let Some(amount) = validate::money("amount", text(&input.amount))
        .ok()
        .filter(|amount| *amount > Paisa::ZERO)
    else {
        return Ok(out);
    };
    ctx.db.read_snapshot(|conn| match kind {
        Kind::Venture(entry) => venture_checks(conn, entry, input, today, amount, &mut out),
        _ => books_checks(conn, kind, input, today, amount, &mut out),
    })?;
    Ok(out)
}

fn typed_date(input: &WarningsInput, today: BusinessDate) -> Result<BusinessDate, FieldError> {
    let typed = text(&input.date);
    if typed.is_empty() {
        return Ok(today);
    }
    validate::date("date", typed, today)
}

/// The first day a history is read from: all of it.
const EVER: &str = "0000-01-01";

/// Whose history the "is this amount right?" check reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckedParty {
    /// An account: a buyer, a seller, a staff member, a person of ادھار رقم or a الگ کھاتہ.
    Account(i64),
    /// A partner: his capital and drawings accounts together.
    Partner(i64),
    /// An expense head.
    Head(i64),
}

/// True when the amount is ten times the largest entry that party or head ever had, or more, so the
/// card asks once before it is ready (plan 114 17.6, PRD FR-7.99).
///
/// # Errors
/// `ServiceError::Db`.
pub fn asks_if_right(
    ctx: &Context,
    party: CheckedParty,
    amount: Paisa,
) -> Result<bool, ServiceError> {
    let largest = ctx.db.read(|conn| {
        let accounts = match party {
            CheckedParty::Account(id) => Some((id, id)),
            CheckedParty::Partner(id) => repo::partner_accounts(conn, id)?,
            CheckedParty::Head(id) => return Ok(repo::largest_on_head(conn, id)?),
        };
        let Some((first, second)) = accounts else {
            return Ok::<_, ServiceError>(0);
        };
        Ok(repo::largest_on_accounts(conn, first, second)?)
    })?;
    Ok(is_far_above_usual(amount, money(largest)?))
}

fn money(paisa: i64) -> Result<Paisa, ServiceError> {
    Paisa::try_from_paisa(paisa).map_err(money_error)
}

/// The checks that read the earlier entries and the balances.
fn books_checks(
    conn: &Connection,
    kind: Kind,
    input: &WarningsInput,
    today: BusinessDate,
    amount: Paisa,
    out: &mut Vec<FieldError>,
) -> Result<(), ServiceError> {
    let Some((mut voucher_type, column)) = kind.voucher() else {
        return Ok(());
    };
    let party_id = match column {
        PartyColumn::Account => input.account_id,
        PartyColumn::ExpenseHead => input.expense_head_id,
        PartyColumn::Partner => input.partner_id,
    };
    let Some(party_id) = party_id else {
        return Ok(());
    };
    let today_iso = today.to_iso();

    // A real buyer, as the save routes him: not the چکتا کھاتہ and not نقدی منڈی (they have no
    // ledger, PRD FR-13.6; the same test as the بکری credit check).
    let is_buyer = column == PartyColumn::Account
        && account_repo::facts(conn, party_id)?.is_some_and(|facts| {
            facts.control_code == BUYER_CONTROL
                && !facts.is_chukta_khata
                && facts.code != NAQDI_MANDI_CODE
        });
    // PRD FR-15.11 (v1.51): a پیشگی to a buyer is saved as cash lent to him, voucher type
    // `payment` (same posting, same number series). Its history is the payments to him.
    if kind == Kind::Advance && is_buyer {
        voucher_type = "payment";
    }

    // X6: the same entry already saved today.
    if let Some((number, time)) = repo::same_saved_today(
        conn,
        voucher_type,
        column,
        party_id,
        amount.as_paisa(),
        &today_iso,
        input.exclude_voucher_id,
    )? {
        out.push(
            FieldError::new(ErrorCode::ErrSameEntryToday, "amount")
                .with("number", ErrorValue::Number(number))
                .with("time", ErrorValue::Text(time)),
        );
    }

    // X5: ten times the largest earlier entry, however old and even if it is the only one.
    let (count, largest) = repo::earlier_amounts(
        conn,
        voucher_type,
        column,
        party_id,
        (EVER, &today_iso),
        input.exclude_voucher_id,
    )?;
    let largest = money(largest)?;
    if is_far_above_usual(amount, largest) {
        out.push(
            FieldError::new(ErrorCode::ErrAmountFarAboveUsual, "amount")
                .with("usual_paisa", ErrorValue::Number(largest.as_paisa()))
                .with("count", ErrorValue::Number(count)),
        );
    }

    // X3 and X10 look at a buyer's balance.
    if !is_buyer {
        return Ok(());
    }
    let Some(row) = account_repo::get(conn, party_id)? else {
        return Ok(());
    };
    let owed = owed_without(conn, party_id, input.exclude_voucher_id)?;
    match kind {
        // X3: the extra of a وصولی stays as the buyer's credit.
        Kind::Receipt => {
            let dues = owed.max(Paisa::ZERO);
            if let Some(extra) = amount_over(amount, dues).map_err(money_error)? {
                out.push(
                    FieldError::new(ErrorCode::ErrReceiptAboveDues, "amount")
                        .with("dues_paisa", ErrorValue::Number(dues.as_paisa()))
                        .with("extra_paisa", ErrorValue::Number(extra.as_paisa())),
                );
            }
        }
        // X10: cash lent to a buyer takes him above his credit limit (PRD FR-12.4 words).
        Kind::Payment | Kind::Advance => {
            if let Some(limit) = row.credit_limit_paisa {
                let would_owe = owed.checked_add(amount).map_err(money_error)?;
                if would_owe > limit {
                    out.push(
                        FieldError::new(ErrorCode::ErrCreditLimitExceeded, "amount")
                            .with("limit_paisa", ErrorValue::Number(limit.as_paisa()))
                            .with("would_owe_paisa", ErrorValue::Number(would_owe.as_paisa())),
                    );
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// What the buyer owes now, below zero when we owe him. On an edit the saved voucher's own effect
/// is taken out first, because the new amount replaces it (PRD FR-7.99).
///
/// Example: اکرم owes 2,880 after وصولی 1 of 10,000; editing that وصولی, he owes 12,880.
fn owed_without(
    conn: &Connection,
    account_id: i64,
    voucher_id: Option<i64>,
) -> Result<Paisa, ServiceError> {
    let balance = ledger::balance_in(conn, account_id, None, None)?;
    let owed = match balance.side {
        BalanceSide::Dr => balance.amount_paisa,
        BalanceSide::Cr => balance.amount_paisa.checked_neg().map_err(money_error)?,
        BalanceSide::Zero => Paisa::ZERO,
    };
    let Some(voucher_id) = voucher_id else {
        return Ok(owed);
    };
    let (dr, cr) = mandi_db::assistant_entries::voucher_effect(conn, voucher_id, account_id)?;
    owed.checked_sub(money(dr)?)
        .and_then(|left| left.checked_add(Paisa::try_from_paisa(cr)?))
        .map_err(money_error)
}

/// X6 and X5 for an entry of a garden or a trip: against the entries of the same kind of that one.
fn venture_checks(
    conn: &Connection,
    entry: Option<&'static str>,
    input: &WarningsInput,
    today: BusinessDate,
    amount: Paisa,
    out: &mut Vec<FieldError>,
) -> Result<(), ServiceError> {
    let (Some(entry), Some(venture_id)) = (entry, input.venture_id) else {
        return Ok(());
    };
    let today_iso = today.to_iso();
    let own = input.exclude_venture_entry_id;
    if let Some((number, time)) =
        repo::same_venture_entry_today(conn, venture_id, entry, amount.as_paisa(), &today_iso, own)?
    {
        out.push(
            FieldError::new(ErrorCode::ErrSameEntryToday, "amount")
                .with("number", ErrorValue::Number(number))
                .with("time", ErrorValue::Text(time)),
        );
    }
    let (count, largest) =
        repo::earlier_venture_amounts(conn, venture_id, entry, (EVER, &today_iso), own)?;
    let largest = money(largest)?;
    if is_far_above_usual(amount, largest) {
        out.push(
            FieldError::new(ErrorCode::ErrAmountFarAboveUsual, "amount")
                .with("usual_paisa", ErrorValue::Number(largest.as_paisa()))
                .with("count", ErrorValue::Number(count)),
        );
    }
    Ok(())
}

/// X12: accounts with a like name or the same phone, the same check the account form uses.
fn similar_names(ctx: &Context, input: &WarningsInput) -> Result<Vec<FieldError>, ServiceError> {
    let typed = AccountsSimilarInput {
        name_ur: text(&input.name_ur).to_owned(),
        name_en: text(&input.name_en).to_owned(),
        phone: text(&input.phone).to_owned(),
        tag: text(&input.tag).to_owned(),
        exclude_id: None,
    };
    if typed.name_ur.is_empty() && typed.name_en.is_empty() && typed.phone.is_empty() {
        return Ok(Vec::new());
    }
    Ok(crate::accounts::similar(ctx, &typed)?
        .into_iter()
        .take(MAX_SIMILAR_WARNINGS)
        .map(|found| {
            FieldError::new(ErrorCode::ErrSimilarName, "name_ur")
                .with("account_id", ErrorValue::Number(found.id))
                .with("code", ErrorValue::Text(found.code))
                .with(
                    "is_duplicate",
                    ErrorValue::Number(i64::from(found.is_duplicate)),
                )
        })
        .collect())
}

/// X15: the active rules with the same scope whose dates meet this rule's dates (PRD FR-11.5), the
/// same `overlaps` read the rule screen answers a save with. The newer rule wins, so this only warns.
/// A rule that is not complete yet (no side or no charge) or whose dates do not read gives none.
fn rule_overlap(ctx: &Context, input: &WarningsInput) -> Result<Vec<FieldError>, ServiceError> {
    let (_, today) = day::window(ctx)?;
    let (Some(side), Some(charge)) = (
        ChargeSide::parse(text(&input.side)),
        ChargeType::parse(text(&input.charge)),
    ) else {
        return Ok(Vec::new());
    };
    let from = match text(&input.from_date) {
        "" => today.to_iso(),
        typed => match dates::BusinessDate::parse_iso(typed) {
            Some(date) => date.to_iso(),
            None => return Ok(Vec::new()),
        },
    };
    let to = match text(&input.to_date) {
        "" => None,
        typed => match dates::BusinessDate::parse_iso(typed) {
            Some(date) => Some(date.to_iso()),
            None => return Ok(Vec::new()),
        },
    };
    let group = match text(&input.item_group) {
        "" => None,
        word => match ItemGroup::parse(word) {
            Some(group) => Some(group),
            None => return Ok(Vec::new()),
        },
    };
    // Only the scope and the dates decide an overlap; the method and the value do not.
    let rule = NewRule {
        side,
        charge,
        account_id: input.account_id,
        item_id: input.item_id,
        item_group: group,
        method: ChargeMethod::Percent,
        value_bps: Some(0),
        value_paisa: None,
        from_date: from,
        to_date: to,
        is_active: true,
        note: None,
    };
    let found = ctx.db.read(|conn| rule_repo::overlaps(conn, &rule, None))?;
    let Some(newest) = found.first() else {
        return Ok(Vec::new());
    };
    Ok(vec![
        FieldError::new(ErrorCode::ErrRuleOverlap, "from_date")
            .with("rule_id", ErrorValue::Number(newest.id))
            .with("from_date", ErrorValue::Text(newest.from_date.clone()))
            .with(
                "count",
                ErrorValue::Number(i64::try_from(found.len()).unwrap_or(i64::MAX)),
            ),
    ])
}
