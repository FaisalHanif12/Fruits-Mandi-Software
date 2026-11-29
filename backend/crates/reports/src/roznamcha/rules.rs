//! The rules of the روزنامچہ page, with no database: what each entry is, which pairs are hidden,
//! and the day's totals (PRD FR-19.18, plan 103).
//!
//! **Hidden pairs.** Without "پرانے اور منسوخ بھی دکھائیں", an entry and its reversal dated the
//! SAME day are both left out, so an edited entry shows once, in its latest form, and a cancelled
//! one not at all. A reversal dated another day than its entry (the rule allows for it; a month
//! close is reversed on the day the Owner reverses it) is shown, on both days, or those days'
//! totals and balances would be wrong. One SQL rule decides it (`SAME_DAY_PAIR`), for the blocks,
//! the totals and the cash in and out. The totals are over the entries that are not hidden,
//! whatever the switch says, so they never change with it. Each entry balances (PRD FR-6.2) and a
//! reversal mirrors its entry, so each hidden pair adds the same to بنام and جمع and nets to
//! nothing on every account.
//!
//! Example (10-10-26, the worked day): بکری 1 36,564, بکری 2 25,600, وصولی 10,000, ادائیگی
//! 4,316, دکان خرچہ 3,000 and ذاتی خرچہ 2,000 give Σ بنام = Σ جمع = 81,480.

use std::collections::BTreeMap;

use mandi_core::cashbook::CashRowStatus;
use mandi_core::money::Paisa;

use super::model::{RoznamchaKind, RoznamchaKindTotal, RoznamchaType, RoznamchaTypeTotal};
use super::read::DayEntry;
use crate::error::ReportsError;

/// What an entry is, from its (base) posting type and what it came from. The same words as the
/// روکڑ بک's kinds, where it has one.
pub(super) fn kind_of(entry: &DayEntry) -> RoznamchaKind {
    use RoznamchaKind as K;
    let venture_entry = entry.venture_entry_kind.as_deref();
    match entry.base_type.as_str() {
        "bikri_first" => K::Bikri,
        "bikri_later" => K::BikriLater,
        // The پیشگی typed on a lot is its own entry with a بکری as its source (PRD FR-12.52).
        "advance" if entry.source_type == "bikri" => K::BikriAdvance,
        "advance" => K::Advance,
        // A payment to a buyer is cash lent; typed as پیشگی it keeps that word (PRD FR-15.11).
        "payment" if entry.to_buyer && entry.peshgi => K::BuyerAdvance,
        "payment" if entry.to_buyer => K::CashLent,
        "payment" => K::Payment,
        "receipt" => K::Receipt,
        "shop_expense" => K::ShopExpense,
        "personal_expense" => K::PersonalExpense,
        "personal_return" => K::PersonalReturn,
        "money_lent" => K::MoneyLent,
        "money_lent_return" => K::MoneyLentReturn,
        "khata_out" => K::KhataOut,
        "khata_in" => K::KhataIn,
        "capital_in" => K::CapitalIn,
        "capital_out" => K::CapitalOut,
        "purchase" => K::Purchase,
        "trip_cost" => K::TripCost,
        "garden_payment" if venture_entry == Some("cost") => K::GardenCost,
        "garden_payment" => K::GardenInstallment,
        "venture_receipt" if venture_entry == Some("refund") => K::GardenRefund,
        "venture_receipt" if entry.venture_kind.as_deref() == Some("garden") => K::GardenOtherSale,
        "venture_receipt" => K::TripOtherSale,
        "garden_close" => K::GardenClose,
        "fruit_taken" => K::Fruit,
        "general" => K::General,
        "opening" => K::Opening,
        "month_close" => K::MonthClose,
        _ => K::Other,
    }
}

/// Live, an old version that was reversed, or the الٹا اندراج.
pub(super) fn status_of(entry: &DayEntry) -> CashRowStatus {
    if entry.reverses.is_some() {
        CashRowStatus::Reversal
    } else if entry.reversed {
        CashRowStatus::Reversed
    } else {
        CashRowStatus::Live
    }
}

/// An entry of the day with its kind.
#[derive(Debug, Clone)]
pub(super) struct Classified {
    pub(super) entry: DayEntry,
    pub(super) kind: RoznamchaKind,
}

/// Each entry with its kind.
pub(super) fn classify(entries: Vec<DayEntry>) -> Vec<Classified> {
    entries
        .into_iter()
        .map(|entry| Classified {
            kind: kind_of(&entry),
            entry,
        })
        .collect()
}

/// The totals of the entries in force.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DayTotals {
    pub(super) count: i64,
    pub(super) dr: Paisa,
    pub(super) cr: Paisa,
    /// Every type with an entry, whatever the type filter, in chip order.
    pub(super) by_type: Vec<RoznamchaTypeTotal>,
}

fn overflow() -> ReportsError {
    ReportsError::Data("the day's totals do not fit".to_owned())
}

fn add_one(count: &mut i64) -> Result<(), ReportsError> {
    *count = count.checked_add(1).ok_or_else(overflow)?;
    Ok(())
}

/// The count, Σ بنام and Σ جمع of the entries in force that match `only` (all when `None`), and
/// the count and Σ بنام of every type and kind in force. All sums are checked `Paisa` adds of the
/// `SUM()` of each entry's lines.
///
/// # Errors
/// `ReportsError::Money` for a stored amount that is not whole rupees or a total that does not
/// fit.
pub(super) fn totals(
    entries: &[Classified],
    only: Option<RoznamchaType>,
) -> Result<DayTotals, ReportsError> {
    let (mut count, mut dr, mut cr) = (0_i64, Paisa::ZERO, Paisa::ZERO);
    // Declaration order of the enums is the chip order.
    let mut groups: BTreeMap<RoznamchaType, BTreeMap<RoznamchaKind, (i64, Paisa)>> =
        BTreeMap::new();
    for item in entries.iter().filter(|c| !c.entry.hidden) {
        let entry_dr = Paisa::try_from_paisa(item.entry.dr_paisa)?;
        let entry_cr = Paisa::try_from_paisa(item.entry.cr_paisa)?;
        let slot = groups
            .entry(item.kind.entry_type())
            .or_default()
            .entry(item.kind)
            .or_insert((0, Paisa::ZERO));
        add_one(&mut slot.0)?;
        slot.1 = slot.1.checked_add(entry_dr)?;
        if only.is_none_or(|t| t == item.kind.entry_type()) {
            add_one(&mut count)?;
            dr = dr.checked_add(entry_dr)?;
            cr = cr.checked_add(entry_cr)?;
        }
    }
    let mut by_type = Vec::with_capacity(groups.len());
    for (entry_type, kinds) in groups {
        let (mut type_count, mut type_total) = (0_i64, Paisa::ZERO);
        let mut rows = Vec::with_capacity(kinds.len());
        for (kind, (kind_count, total)) in kinds {
            type_count = type_count.checked_add(kind_count).ok_or_else(overflow)?;
            type_total = type_total.checked_add(total)?;
            rows.push(RoznamchaKindTotal {
                kind,
                count: kind_count,
                total_paisa: total,
            });
        }
        by_type.push(RoznamchaTypeTotal {
            entry_type,
            count: type_count,
            total_paisa: type_total,
            kinds: rows,
        });
    }
    Ok(DayTotals {
        count,
        dr,
        cr,
        by_type,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn entry(id: i64, base_type: &str, rupees: i64) -> DayEntry {
        DayEntry {
            id,
            saved_at: "2026-10-10T05:00:00.000Z".to_owned(),
            saved_by: None,
            base_type: base_type.to_owned(),
            source_type: "voucher".to_owned(),
            source_id: id,
            reverses: None,
            order_key: None,
            hidden: false,
            reversed: false,
            narration: None,
            number: Some(id),
            peshgi: false,
            voucher_reason: None,
            venture_entry_kind: None,
            venture_kind: None,
            venture_id: None,
            cancelled: false,
            to_buyer: false,
            dr_paisa: rupees * 100,
            cr_paisa: rupees * 100,
        }
    }

    /// An entry reversed on its own day: both halves are hidden.
    fn pair(id: i64, base_type: &str, rupees: i64) -> [DayEntry; 2] {
        let original = DayEntry {
            hidden: true,
            reversed: true,
            ..entry(id, base_type, rupees)
        };
        let reversal = DayEntry {
            id: id + 1,
            reverses: Some(id),
            reversed: false,
            ..original.clone()
        };
        [original, reversal]
    }

    fn rupees(n: i64) -> Paisa {
        Paisa::from_rupees(n).unwrap()
    }

    #[test]
    fn the_worked_day_adds_up_to_81_480() {
        // PRD 4.4 to 4.9: بکری 1 and 2, وصولی, ادائیگی, دکان خرچہ, ذاتی خرچہ.
        let entries = classify(vec![
            entry(1, "bikri_first", 36_564),
            entry(2, "bikri_first", 25_600),
            entry(3, "receipt", 10_000),
            entry(4, "payment", 4_316),
            entry(5, "shop_expense", 3_000),
            entry(6, "personal_expense", 2_000),
        ]);
        let day = totals(&entries, None).unwrap();
        assert_eq!(
            (day.count, day.dr, day.cr),
            (6, rupees(81_480), rupees(81_480))
        );
        let chips: Vec<(RoznamchaType, i64, Paisa)> = day
            .by_type
            .iter()
            .map(|t| (t.entry_type, t.count, t.total_paisa))
            .collect();
        assert_eq!(
            chips,
            vec![
                (RoznamchaType::Bikri, 2, rupees(62_164)),
                (RoznamchaType::Receipt, 1, rupees(10_000)),
                (RoznamchaType::Payment, 1, rupees(4_316)),
                (RoznamchaType::Expense, 2, rupees(5_000)),
            ]
        );
        let expense = day.by_type.last().unwrap();
        assert_eq!(
            expense
                .kinds
                .iter()
                .map(|k| (k.kind, k.count, k.total_paisa))
                .collect::<Vec<_>>(),
            vec![
                (RoznamchaKind::ShopExpense, 1, rupees(3_000)),
                (RoznamchaKind::PersonalExpense, 1, rupees(2_000)),
            ]
        );
        // The type filter narrows the totals, never the chips.
        let only = totals(&entries, Some(RoznamchaType::Expense)).unwrap();
        assert_eq!(
            (only.count, only.dr, only.cr),
            (2, rupees(5_000), rupees(5_000))
        );
        assert_eq!(only.by_type, day.by_type);
    }

    #[test]
    fn a_pair_of_one_day_is_not_counted_and_a_reversal_shown_is() {
        let [old, reversal] = pair(1, "receipt", 10_000);
        let entries = classify(vec![old, reversal, entry(3, "receipt", 9_000)]);
        assert_eq!(status_of(&entries[0].entry), CashRowStatus::Reversed);
        assert_eq!(status_of(&entries[1].entry), CashRowStatus::Reversal);
        assert_eq!(status_of(&entries[2].entry), CashRowStatus::Live);
        let day = totals(&entries, None).unwrap();
        assert_eq!((day.count, day.dr), (1, rupees(9_000)));

        // A reversal dated another day than its entry is not hidden: it counts where it shows.
        let [mut original, _] = pair(4, "month_close", 500);
        original.hidden = false;
        let shown = totals(&classify(vec![original]), None).unwrap();
        assert_eq!((shown.count, shown.dr), (1, rupees(500)));
    }

    #[test]
    fn kinds_follow_the_source() {
        let mut lot_advance = entry(1, "advance", 20_000);
        lot_advance.source_type = "bikri".to_owned();
        assert_eq!(kind_of(&lot_advance), RoznamchaKind::BikriAdvance);
        let mut buyer = entry(2, "payment", 3_000);
        buyer.to_buyer = true;
        assert_eq!(kind_of(&buyer), RoznamchaKind::CashLent);
        buyer.peshgi = true;
        assert_eq!(kind_of(&buyer), RoznamchaKind::BuyerAdvance);
        let mut garden = entry(3, "garden_payment", 100);
        garden.venture_entry_kind = Some("cost".to_owned());
        assert_eq!(kind_of(&garden), RoznamchaKind::GardenCost);
        garden.venture_entry_kind = Some("installment".to_owned());
        assert_eq!(kind_of(&garden), RoznamchaKind::GardenInstallment);
        let mut receipt = entry(4, "venture_receipt", 100);
        receipt.venture_kind = Some("trip".to_owned());
        assert_eq!(kind_of(&receipt), RoznamchaKind::TripOtherSale);
        receipt.venture_kind = Some("garden".to_owned());
        assert_eq!(kind_of(&receipt), RoznamchaKind::GardenOtherSale);
        receipt.venture_entry_kind = Some("refund".to_owned());
        assert_eq!(kind_of(&receipt), RoznamchaKind::GardenRefund);
        assert_eq!(kind_of(&entry(5, "something_new", 1)), RoznamchaKind::Other);
    }

    proptest! {
        /// The totals are the same whether the old versions are in the list or not, and the types
        /// add up to the day.
        #[test]
        fn hidden_pairs_never_change_the_totals(
            amounts in proptest::collection::vec(1_i64..10_000_000, 0..30),
            edited in proptest::collection::vec(any::<bool>(), 30),
        ) {
            let mut live = Vec::new();
            let mut all = Vec::new();
            let mut next = 1_i64;
            for (amount, was_edited) in amounts.iter().zip(edited.iter()) {
                if *was_edited {
                    all.extend(pair(next, "receipt", amount + 1));
                    next += 2;
                }
                let new = entry(next, "payment", *amount);
                next += 1;
                live.push(new.clone());
                all.push(new);
            }
            let with = totals(&classify(all), None).unwrap();
            let without = totals(&classify(live), None).unwrap();
            prop_assert_eq!(&with, &without);
            prop_assert_eq!(with.dr, with.cr);
            let sum = with
                .by_type
                .iter()
                .try_fold(Paisa::ZERO, |a, t| a.checked_add(t.total_paisa))
                .unwrap();
            prop_assert_eq!(sum, with.dr);
        }
    }
}
