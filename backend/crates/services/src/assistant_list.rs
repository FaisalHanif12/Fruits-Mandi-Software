//! The money of a list card (PRD FR-7.101, plan 113 Section 5.3, code standard M14): which way each
//! row moves cash, and the totals over the rows. The assistant crate adds no money itself; it hands the
//! action and the amount the Owner typed here.
//!
//! An amount is read as the screen reads it (`validate::money`). A row with no readable amount, or whose
//! action moves no cash (a salary return of money lent), is not counted. Every sum is checked.
//!
//! Example (E2E-82): cash 58,484 and two receipts of 1,000 and 2,000: in 3,000, out 0, cash after
//! 61,484.

use mandi_domain::core::money::Paisa;
use mandi_domain::core::validate;

use crate::{Context, ServiceError, cash};

/// Which way a row moves cash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Money comes into روکڑ.
    In,
    /// Money leaves روکڑ.
    Out,
}

/// The way an action moves cash, or `None` for an action that is no row of a list or moves no cash.
/// `mode` is the box `mode` of a return of money lent: `salary` is taken off a salary, not cash.
///
/// Example: `way_of("receipt", None)` is `In`; `way_of("money_lent_return", Some("salary"))` is `None`.
#[must_use]
pub fn way_of(action: &str, mode: Option<&str>) -> Option<Way> {
    Some(match action {
        "receipt" | "personal_return" | "khata_in" => Way::In,
        "payment"
        | "advance"
        | "shop_expense"
        | "personal_expense"
        | "payable_khata_payment"
        | "money_lent"
        | "khata_out" => Way::Out,
        "money_lent_return" if mode == Some("salary") => return None,
        "money_lent_return" => Way::In,
        _ => return None,
    })
}

/// One row of a list as the totals need it.
#[derive(Debug, Clone, Copy)]
pub struct RowMoney<'a> {
    /// The action word of the row (`receipt` ...).
    pub action: &'a str,
    /// The amount box as typed.
    pub amount: &'a str,
    /// The box `mode` of a return of money lent, if the row has one.
    pub mode: Option<&'a str>,
}

/// The totals of the rows still to save.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    /// How many rows are counted.
    pub count: u32,
    /// What comes into روکڑ.
    pub money_in: Paisa,
    /// What leaves روکڑ.
    pub money_out: Paisa,
    /// Cash in hand after every counted row.
    pub cash_after: Paisa,
}

/// The whole rupees of an amount box, or `None` when it is empty, wrong or not above zero.
#[must_use]
pub fn amount_of(text: &str) -> Option<Paisa> {
    validate::money("amount", text)
        .ok()
        .filter(|amount| *amount > Paisa::ZERO)
}

/// The totals over the rows, on top of the cash in hand now.
///
/// # Errors
/// `ServiceError::Db` or `ServiceError::Data` when the cash account cannot be read, or a total is
/// too big.
pub fn totals(ctx: &Context, rows: &[RowMoney<'_>]) -> Result<Totals, ServiceError> {
    let cash_now = ctx.db.read(cash::cash_in_hand)?;
    sum(cash_now, rows)
}

fn too_big<T>(_: T) -> ServiceError {
    ServiceError::Data("a total of the list is too big".to_owned())
}

/// The totals over the rows when cash in hand is `cash_now`.
///
/// # Errors
/// `ServiceError::Data` when a total is too big.
pub fn sum(cash_now: Paisa, rows: &[RowMoney<'_>]) -> Result<Totals, ServiceError> {
    let mut count = 0_u32;
    let mut money_in = Paisa::ZERO;
    let mut money_out = Paisa::ZERO;
    for row in rows {
        let (Some(way), Some(amount)) = (way_of(row.action, row.mode), amount_of(row.amount))
        else {
            continue;
        };
        count = count.checked_add(1).ok_or_else(|| too_big(()))?;
        match way {
            Way::In => money_in = money_in.checked_add(amount).map_err(too_big)?,
            Way::Out => money_out = money_out.checked_add(amount).map_err(too_big)?,
        }
    }
    let cash_after = cash_now
        .checked_add(money_in)
        .and_then(|after| after.checked_sub(money_out))
        .map_err(too_big)?;
    Ok(Totals {
        count,
        money_in,
        money_out,
        cash_after,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rupees(n: i64) -> Paisa {
        Paisa::from_rupees(n).unwrap()
    }

    fn row<'a>(action: &'a str, amount: &'a str) -> RowMoney<'a> {
        RowMoney {
            action,
            amount,
            mode: None,
        }
    }

    #[test]
    fn two_receipts_add_to_cash_as_in_the_worked_day() {
        // E2E-82: cash 58,484, receipts of 1,000 and 2,000.
        let totals = sum(
            rupees(58_484),
            &[row("receipt", "1000"), row("receipt", "2,000")],
        )
        .unwrap();
        assert_eq!(totals.count, 2);
        assert_eq!(totals.money_in, rupees(3_000));
        assert_eq!(totals.money_out, Paisa::ZERO);
        assert_eq!(totals.cash_after, rupees(61_484));
    }

    #[test]
    fn money_in_and_out_of_mixed_rows_are_told_apart() {
        let totals = sum(
            rupees(10_000),
            &[
                row("receipt", "5000"),
                row("shop_expense", "3000"),
                row("khata_out", "1000"),
                row("khata_in", "250"),
            ],
        )
        .unwrap();
        assert_eq!(totals.count, 4);
        assert_eq!(totals.money_in, rupees(5_250));
        assert_eq!(totals.money_out, rupees(4_000));
        assert_eq!(totals.cash_after, rupees(11_250));
    }

    #[test]
    fn a_row_with_no_amount_or_no_cash_is_not_counted() {
        let salary = RowMoney {
            action: "money_lent_return",
            amount: "2000",
            mode: Some("salary"),
        };
        let cash_return = RowMoney {
            action: "money_lent_return",
            amount: "2000",
            mode: Some("cash"),
        };
        let totals = sum(
            rupees(1_000),
            &[
                salary,
                cash_return,
                row("receipt", ""),
                row("receipt", "0"),
                row("receipt", "12.5"),
                row("capital_in", "5000"),
            ],
        )
        .unwrap();
        assert_eq!(totals.count, 1);
        assert_eq!(totals.cash_after, rupees(3_000));
    }

    #[test]
    fn cash_may_go_below_zero_in_the_total_and_a_huge_amount_is_not_counted() {
        let totals = sum(rupees(100), &[row("payment", "500")]).unwrap();
        assert_eq!(totals.cash_after, rupees(-400));
        // An amount the screen would refuse as too large is no amount here.
        let huge = "99999999999999999999";
        let totals = sum(rupees(100), &[row("receipt", huge)]).unwrap();
        assert_eq!((totals.count, totals.cash_after), (0, rupees(100)));
    }

    #[test]
    fn every_way_of_a_row_is_stated() {
        for action in [
            "receipt",
            "personal_return",
            "khata_in",
            "money_lent_return",
        ] {
            assert_eq!(way_of(action, None), Some(Way::In), "{action}");
        }
        for action in [
            "payment",
            "advance",
            "shop_expense",
            "personal_expense",
            "payable_khata_payment",
            "money_lent",
            "khata_out",
        ] {
            assert_eq!(way_of(action, None), Some(Way::Out), "{action}");
        }
        for action in ["capital_in", "capital_out", "general", "account", "fruit"] {
            assert_eq!(way_of(action, None), None, "{action}");
        }
    }
}
