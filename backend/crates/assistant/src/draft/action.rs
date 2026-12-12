//! The actions an entry card can make (plan 113 Section 13, PRD FR-7.94).
//!
//! One word for each row of the catalogue. The word is the `action` of a draft in the table
//! `assistant_drafts` and of the card the panel draws, so it never changes once released.
//!
//! Example: `DraftAction::PersonalExpense` is the word `personal_expense` on the wire and in the
//! table, and its screen command is `vouchers_save_personal_expense` (plan 113 Section 13.2).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a draft makes. Grouped as plan 113 Section 13 groups them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DraftAction {
    // ---- 13.1 انڈکس ----
    /// A new seller or buyer account, with its opening balance (`accounts_save`). The type
    /// (seller or buyer) is a compulsory field of the card.
    Account,
    /// A new ادھار رقم person (`lent_person_create`).
    MoneyLentPerson,
    /// A new الگ کھاتہ (`khata_create`).
    Khata,
    /// A new item (`masters_save`).
    Item,
    /// A new packing (`masters_save`).
    Packing,
    /// A new city (`masters_save`).
    City,
    /// A new store (`masters_save`).
    Store,
    /// A new expense head (`masters_save`).
    ExpenseHead,
    /// A new اڈا (`masters_save`).
    Adda,
    /// A new مارکہ (`masters_save`).
    Marka,
    /// A new standard narration (`masters_save`).
    Narration,
    /// A new staff member (`masters_save`).
    Staff,
    /// A new commission rule (`rules_save`).
    CommissionRule,
    /// A new آڑھتی دکان, another agent's shop for پھل (`accounts_save`).
    AgentShop,

    // ---- 13.2 روکڑ ----
    /// وصولی (`vouchers_save_receipt`).
    Receipt,
    /// ادائیگی to a seller, a buyer (cash lent) or a payable khata (`vouchers_save_payment`).
    Payment,
    /// پیشگی to a seller or a buyer (`vouchers_save_advance`).
    Advance,
    /// دکان خرچہ (`vouchers_save_shop_expense`).
    ShopExpense,
    /// ذاتی خرچہ of a partner (`vouchers_save_personal_expense`).
    PersonalExpense,
    /// ذاتی خرچہ واپسی (`vouchers_save_personal_return`).
    PersonalReturn,
    /// Payment of a payable khata from the خرچہ screen (PRD FR-16.15).
    PayableKhataPayment,
    /// ادھار رقم دی (`vouchers_save_money_lent`).
    MoneyLent,
    /// ادھار رقم واپسی (`vouchers_save_money_lent_return`).
    MoneyLentReturn,
    /// الگ کھاتہ رقم دی (`vouchers_save_khata_out`).
    KhataOut,
    /// الگ کھاتہ رقم آئی (`vouchers_save_khata_in`).
    KhataIn,
    /// جنرل, with the Owner's sign (`general_preview` and `general_save`).
    General,
    /// پھل, fruit taken (`fruit` save commands).
    Fruit,

    // ---- 13.3 سرمایہ ----
    /// سرمایہ جمع (`vouchers_save_capital_in`), after the partner code.
    CapitalIn,
    /// سرمایہ واپسی (`vouchers_save_capital_out`), after the partner code.
    CapitalOut,

    // ---- 13.4 باغات ----
    /// A new garden (`gardens_create`).
    GardenNew,
    /// A garden installment, قسط (`gardens_entry_save`).
    GardenInstallment,
    /// A garden running cost, باغ خرچ (`gardens_entry_save`).
    GardenCost,
    /// A garden sale in another shop (`gardens_entry_save`).
    GardenOtherSale,
    /// Garden goods arrived, مال آیا (`gardens_arrival_entry_save`).
    GardenArrival,
    /// The closing of a garden (`gardens_close`).
    GardenClose,

    // ---- 13.5 مارکیٹ سفر ----
    /// A new market trip (`trips_create`).
    TripNew,
    /// A trip purchase, خریداری, one or more item lines (`purchases_entry_save`).
    TripPurchase,
    /// A trip cost, سفر خرچ (`trips_cost_save`).
    TripCost,
    /// A trip sale in another shop (`trips_other_sale_save`).
    TripOtherSale,
    /// A write-off of trip goods (`purchases_write_off`).
    TripWriteOff,

    // ---- plan 114 ----
    /// An entry whose type is asked (S11, S12): the Owner named a party and an amount but no word
    /// that says وصولی, ادائیگی or پیشگی, or his words disagree. It is the card of nothing: never
    /// ready and never saved. Answering `type` makes it the card of that action and keeps the other
    /// boxes. The model never names it, so it is not in [`DraftAction::ALL`].
    Entry,
}

impl DraftAction {
    /// Every action, in the order of the catalogue.
    pub const ALL: [DraftAction; 40] = [
        DraftAction::Account,
        DraftAction::MoneyLentPerson,
        DraftAction::Khata,
        DraftAction::Item,
        DraftAction::Packing,
        DraftAction::City,
        DraftAction::Store,
        DraftAction::ExpenseHead,
        DraftAction::Adda,
        DraftAction::Marka,
        DraftAction::Narration,
        DraftAction::Staff,
        DraftAction::CommissionRule,
        DraftAction::AgentShop,
        DraftAction::Receipt,
        DraftAction::Payment,
        DraftAction::Advance,
        DraftAction::ShopExpense,
        DraftAction::PersonalExpense,
        DraftAction::PersonalReturn,
        DraftAction::PayableKhataPayment,
        DraftAction::MoneyLent,
        DraftAction::MoneyLentReturn,
        DraftAction::KhataOut,
        DraftAction::KhataIn,
        DraftAction::General,
        DraftAction::Fruit,
        DraftAction::CapitalIn,
        DraftAction::CapitalOut,
        DraftAction::GardenNew,
        DraftAction::GardenInstallment,
        DraftAction::GardenCost,
        DraftAction::GardenOtherSale,
        DraftAction::GardenArrival,
        DraftAction::GardenClose,
        DraftAction::TripNew,
        DraftAction::TripPurchase,
        DraftAction::TripCost,
        DraftAction::TripOtherSale,
        DraftAction::TripWriteOff,
    ];

    /// The word of the action: the `action` column of `assistant_drafts` and the JSON word.
    ///
    /// Example: `DraftAction::KhataOut.word()` is `"khata_out"`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            DraftAction::Account => "account",
            DraftAction::MoneyLentPerson => "money_lent_person",
            DraftAction::Khata => "khata",
            DraftAction::Item => "item",
            DraftAction::Packing => "packing",
            DraftAction::City => "city",
            DraftAction::Store => "store",
            DraftAction::ExpenseHead => "expense_head",
            DraftAction::Adda => "adda",
            DraftAction::Marka => "marka",
            DraftAction::Narration => "narration",
            DraftAction::Staff => "staff",
            DraftAction::CommissionRule => "commission_rule",
            DraftAction::AgentShop => "agent_shop",
            DraftAction::Receipt => "receipt",
            DraftAction::Payment => "payment",
            DraftAction::Advance => "advance",
            DraftAction::ShopExpense => "shop_expense",
            DraftAction::PersonalExpense => "personal_expense",
            DraftAction::PersonalReturn => "personal_return",
            DraftAction::PayableKhataPayment => "payable_khata_payment",
            DraftAction::MoneyLent => "money_lent",
            DraftAction::MoneyLentReturn => "money_lent_return",
            DraftAction::KhataOut => "khata_out",
            DraftAction::KhataIn => "khata_in",
            DraftAction::General => "general",
            DraftAction::Fruit => "fruit",
            DraftAction::CapitalIn => "capital_in",
            DraftAction::CapitalOut => "capital_out",
            DraftAction::GardenNew => "garden_new",
            DraftAction::GardenInstallment => "garden_installment",
            DraftAction::GardenCost => "garden_cost",
            DraftAction::GardenOtherSale => "garden_other_sale",
            DraftAction::GardenArrival => "garden_arrival",
            DraftAction::GardenClose => "garden_close",
            DraftAction::TripNew => "trip_new",
            DraftAction::TripPurchase => "trip_purchase",
            DraftAction::TripCost => "trip_cost",
            DraftAction::TripOtherSale => "trip_other_sale",
            DraftAction::TripWriteOff => "trip_write_off",
            DraftAction::Entry => "entry",
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn every_action_is_listed_once_and_its_word_is_the_json_word() {
        let mut words = BTreeSet::new();
        for action in DraftAction::ALL {
            let json = serde_json::to_string(&action).unwrap();
            assert_eq!(json, format!("\"{}\"", action.word()), "{action:?}");
            assert!(words.insert(action.word()), "{} twice", action.word());
            let back: DraftAction = serde_json::from_str(&json).unwrap();
            assert_eq!(back, action);
        }
        assert_eq!(words.len(), DraftAction::ALL.len());
    }

    /// The place of an action in the catalogue. A match with no wildcard, so a new action stops this
    /// from compiling until it is given a place here and in `ALL`.
    fn place(action: DraftAction) -> usize {
        match action {
            DraftAction::Account => 0,
            DraftAction::MoneyLentPerson => 1,
            DraftAction::Khata => 2,
            DraftAction::Item => 3,
            DraftAction::Packing => 4,
            DraftAction::City => 5,
            DraftAction::Store => 6,
            DraftAction::ExpenseHead => 7,
            DraftAction::Adda => 8,
            DraftAction::Marka => 9,
            DraftAction::Narration => 10,
            DraftAction::Staff => 11,
            DraftAction::CommissionRule => 12,
            DraftAction::AgentShop => 13,
            DraftAction::Receipt => 14,
            DraftAction::Payment => 15,
            DraftAction::Advance => 16,
            DraftAction::ShopExpense => 17,
            DraftAction::PersonalExpense => 18,
            DraftAction::PersonalReturn => 19,
            DraftAction::PayableKhataPayment => 20,
            DraftAction::MoneyLent => 21,
            DraftAction::MoneyLentReturn => 22,
            DraftAction::KhataOut => 23,
            DraftAction::KhataIn => 24,
            DraftAction::General => 25,
            DraftAction::Fruit => 26,
            DraftAction::CapitalIn => 27,
            DraftAction::CapitalOut => 28,
            DraftAction::GardenNew => 29,
            DraftAction::GardenInstallment => 30,
            DraftAction::GardenCost => 31,
            DraftAction::GardenOtherSale => 32,
            DraftAction::GardenArrival => 33,
            DraftAction::GardenClose => 34,
            DraftAction::TripNew => 35,
            DraftAction::TripPurchase => 36,
            DraftAction::TripCost => 37,
            DraftAction::TripOtherSale => 38,
            DraftAction::TripWriteOff => 39,
            DraftAction::Entry => 40,
        }
    }

    #[test]
    fn the_list_holds_every_action_once_in_catalogue_order() {
        assert_eq!(DraftAction::ALL.len(), 40);
        for (index, action) in DraftAction::ALL.into_iter().enumerate() {
            assert_eq!(place(action), index, "{action:?}");
        }
    }
}
