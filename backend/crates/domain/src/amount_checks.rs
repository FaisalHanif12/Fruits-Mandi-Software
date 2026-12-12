//! Warnings on a typed amount that need the earlier entries (PRD FR-7.99, plan 113 X3 and X5, A102):
//! an amount far above what is usual, and a receipt above what the buyer owes. Both only warn: they
//! never stop a save. Every step is a checked operation on `Paisa`; nothing rounds.
//!
//! ```
//! use mandi_domain::amount_checks::{amount_over, is_far_above_usual};
//! use mandi_domain::core::money::Paisa;
//! let p = |rupees| Paisa::from_rupees(rupees).unwrap();
//! // PRD E2E-80: electricity was 3,000 at most; 30,000 is ten times the largest.
//! assert!(is_far_above_usual(p(30_000), p(3_000)));
//! assert!(!is_far_above_usual(p(29_900), p(3_000)));
//! // E2E-71: a receipt of 5,000 from a buyer who owes 2,880: 2,120 of it is over.
//! assert_eq!(amount_over(p(5_000), p(2_880)).unwrap(), Some(p(2_120)));
//! ```

use mandi_core::money::{MoneyError, Paisa};

/// The factor of the "extra zero" warning: an amount this many times the largest earlier one, or
/// more (PRD FR-7.99 v1.76, A102).
pub const FAR_ABOVE_FACTOR: u32 = 10;

/// `largest` times [`FAR_ABOVE_FACTOR`], or `None` when that is more than a `Paisa` can hold (then
/// no typed amount can reach it).
///
/// ```
/// use mandi_domain::amount_checks::far_above_limit;
/// use mandi_domain::core::money::Paisa;
/// let p = |rupees| Paisa::from_rupees(rupees).unwrap();
/// assert_eq!(far_above_limit(p(3_000)), Some(p(30_000)));
/// ```
#[must_use]
pub fn far_above_limit(largest: Paisa) -> Option<Paisa> {
    let mut limit = largest;
    // Ten times is nine more additions of the same amount, each checked (Code Standards M7).
    for _ in 1..FAR_ABOVE_FACTOR {
        limit = limit.checked_add(largest).ok()?;
    }
    Some(limit)
}

/// True when `amount` is at least ten times `largest`, the largest entry that party or head ever
/// had, even one entry (PRD FR-7.99 v1.76: "10 times or more"). With none, nothing warns: the
/// assistant's fixed limit is then the only check.
///
/// Example: electricity was only ever 40,000 once: 4,00,000 warns, 3,99,900 does not.
#[must_use]
pub fn is_far_above_usual(amount: Paisa, largest: Paisa) -> bool {
    largest > Paisa::ZERO && far_above_limit(largest).is_some_and(|limit| amount >= limit)
}

/// How much of `amount` is above `limit`, or `None` when it is not above it.
///
/// # Errors
/// `MoneyError::Overflow` from the checked subtraction.
pub fn amount_over(amount: Paisa, limit: Paisa) -> Result<Option<Paisa>, MoneyError> {
    if amount > limit {
        amount.checked_sub(limit).map(Some)
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn p(rupees: i64) -> Paisa {
        Paisa::from_rupees(rupees).unwrap()
    }

    #[test]
    fn ten_times_the_largest_or_more_warns_even_with_one_entry() {
        // E2E-80: the largest was 3,000.
        assert!(is_far_above_usual(p(30_000), p(3_000)));
        assert!(is_far_above_usual(p(300_000), p(3_000)));
        assert!(!is_far_above_usual(p(29_900), p(3_000)));
        // One electricity bill of 40,000, then 5 lakh.
        assert!(is_far_above_usual(p(500_000), p(40_000)));
        // No earlier entry never warns.
        assert!(!is_far_above_usual(p(9_999_999), Paisa::ZERO));
    }

    #[test]
    fn a_limit_too_big_for_paisa_cannot_be_reached() {
        let huge = Paisa::try_from_paisa(i64::MAX - i64::MAX % 100).unwrap();
        assert_eq!(far_above_limit(huge), None);
        assert!(!is_far_above_usual(huge, huge));
        assert_eq!(far_above_limit(p(1)), Some(p(10)));
    }

    #[test]
    fn a_receipt_above_the_dues() {
        assert_eq!(amount_over(p(5_000), p(2_880)).unwrap(), Some(p(2_120)));
        assert_eq!(amount_over(p(2_880), p(2_880)).unwrap(), None);
        assert_eq!(amount_over(p(100), p(2_880)).unwrap(), None);
        assert_eq!(amount_over(p(5_000), Paisa::ZERO).unwrap(), Some(p(5_000)));
    }

    proptest! {
        #[test]
        fn the_limit_is_ten_times_and_never_wraps(rupees in 1_i64..10_000_000_000) {
            let largest = p(rupees);
            let limit = far_above_limit(largest).unwrap();
            prop_assert_eq!(limit.as_paisa(), largest.as_paisa() * 10);
            prop_assert!(is_far_above_usual(limit, largest));
            let below = Paisa::try_from_paisa(limit.as_paisa() - 100).unwrap();
            prop_assert!(!is_far_above_usual(below, largest));
        }

        #[test]
        fn over_plus_the_limit_is_the_amount(amount in 0_i64..10_000_000_000, limit in 0_i64..10_000_000_000) {
            let (amount, limit) = (p(amount), p(limit));
            match amount_over(amount, limit).unwrap() {
                Some(over) => {
                    prop_assert!(amount > limit);
                    prop_assert_eq!(over.as_paisa() + limit.as_paisa(), amount.as_paisa());
                }
                None => prop_assert!(amount <= limit),
            }
        }
    }
}
