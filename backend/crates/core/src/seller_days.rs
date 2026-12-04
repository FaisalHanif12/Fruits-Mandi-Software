//! How old a seller's payable is (PRD FR-7.44): which of his credits is the oldest one still
//! needed to hold it. Used by the bell's list of payments to sellers.
//!
//! Money is `Paisa`, whole rupees, all maths checked.

use crate::money::{MoneyError, Paisa};

/// Which credit is the oldest one still needed to hold `target`, counting from the NEWEST credit
/// (payments settle the oldest first, PRD FR-7.59): the index, in the newest-first list given, of
/// the credit where the running sum reaches `target`. `None` for a target of 0, or when the
/// credits together hold less than it.
///
/// ```
/// use mandi_core::money::Paisa;
/// use mandi_core::seller_days::oldest_holding;
/// let p = |rupees| Paisa::from_rupees(rupees).unwrap();
/// // Newest first 30, 50, 100: 70 is held by the first two.
/// assert_eq!(oldest_holding([p(30), p(50), p(100)], p(70)).unwrap(), Some(1));
/// assert_eq!(oldest_holding([p(30)], Paisa::ZERO).unwrap(), None);
/// ```
///
/// # Errors
/// `MoneyError::Overflow`.
pub fn oldest_holding(
    newest_first: impl IntoIterator<Item = Paisa>,
    target: Paisa,
) -> Result<Option<usize>, MoneyError> {
    if target <= Paisa::ZERO {
        return Ok(None);
    }
    let mut held = Paisa::ZERO;
    for (index, amount) in newest_first.into_iter().enumerate() {
        held = held.checked_add(amount.max(Paisa::ZERO))?;
        if held >= target {
            return Ok(Some(index));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(rupees: i64) -> Paisa {
        Paisa::from_rupees(rupees).unwrap()
    }

    #[test]
    fn the_oldest_credit_needed_is_found_from_the_newest() {
        // Newest first 30, 50, 100.
        let credits = [p(30), p(50), p(100)];
        assert_eq!(oldest_holding(credits, p(30)).unwrap(), Some(0));
        assert_eq!(oldest_holding(credits, p(81)).unwrap(), Some(2));
        assert_eq!(oldest_holding(credits, p(181)).unwrap(), None);
        assert_eq!(oldest_holding(credits, Paisa::ZERO).unwrap(), None);
    }
}
