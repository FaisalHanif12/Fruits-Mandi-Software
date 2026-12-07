//! The boxes of each entry card: which keys it has, which are compulsory, and which input field of
//! the screen's own command each one maps to (plan 113 Section 13, PRD FR-7.94, FR-7.97).
//!
//! The card is built from this table (plan 113 T2) and drawn from it (frontend). A card field
//! with a `key` below is sent to the screen's command as the input field named in `input`. So the
//! card never has a box the screen does not have, and the screen's own checks run on every value.
//!
//! **Values.** Money is text, as the screen sends it (`"5000"`, `"1,200"`). A date is
//! `YYYY-MM-DD`. A record is its key: one letter and the id the input field takes, so `a20` is
//! account 20 and sends `account_id: 20`. The prefixes: `a` account (seller, buyer, person, khata,
//! payable khata), `s` partner, `h` expense head, `t` staff, `c` city, `d` اڈا, `m` مارکہ. A choice
//! is one of the listed words. A flag is `true` or `false`. A text is as typed (the other script of
//! a name is filled by the app, PRD FR-7.24).
//!
//! **The `kind` box (PRD FR-7.67).** Entries that share one screen share one card: the خرچہ types
//! (`shop_expense`, `personal_expense`, `personal_return`) and the new account kinds. The card has a
//! compulsory `kind` box first. It is not a field of the screen's input: its answer picks the
//! action (`shop` is `shop_expense`, `partner` is `personal_expense`, `partner_return` is
//! `personal_return`). When the Owner answers it, `card.action` changes, the draft id stays, the
//! shared boxes (date, amount, narration) keep their text and the others are cleared, as on the
//! screen. A draft's action may therefore change while it is open (see migration 0032).
//!
//! **Never a box.** The partner code (سرمایہ) and the Owner's sign and reason (an edit, a closed
//! day, shop hours) are not card fields. They are typed in the card's masked boxes and go straight
//! to the command, never into a draft, the model, the question log or a log file (PRD FR-7.100).
//! `confirm_cash_below_zero` is not a field either: it is the "ہاں، پھر بھی محفوظ کریں" press
//! (PRD FR-6.7, FR-7.99).
//!
//! Phase A is here (plan 113 Section 19, T2): `account`, `receipt`, `payment`, `advance`,
//! `shop_expense`, `personal_expense`, `personal_return`, `capital_in`, `capital_out`. The other
//! actions give an empty list until their phase (T4 and T5) adds them.
//!
//! Example: `fields_of(DraftAction::Receipt)` is `party` (compulsory, an account, `account_id`),
//! `amount` (compulsory, money, `amount`), then `date`, `collector` and `narration` (optional).

use serde::Serialize;

use super::DraftAction;

/// What kind of box a field is, so the card draws the right shared component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    /// An `AccountPicker`. The text is `a<id>`.
    Account,
    /// A partner picker. The text is `s<id>`.
    Partner,
    /// An expense head picker. The text is `h<id>`.
    ExpenseHead,
    /// A staff picker. The text is `t<id>`.
    Staff,
    /// A city picker. The text is `c<id>`.
    City,
    /// A picker of the trucks' stand (اڈا). The text is `d<id>`.
    Adda,
    /// A مارکہ picker. The text is `m<id>`.
    Marka,
    /// A `MoneyInput`, whole rupees as text, with its amount in words.
    Money,
    /// A `DateInput`, `YYYY-MM-DD`.
    Date,
    /// A text box (`RomanUrduInput` for an Urdu field).
    Text,
    /// A box with a few fixed words, listed in `choices`.
    Choice,
    /// A tick box, `true` or `false`.
    Flag,
}

/// One box of a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FieldSpec {
    /// The `key` of the box in `DraftField`, the same word in every action that has it.
    pub key: &'static str,
    /// True for a compulsory box: when it is empty the card asks for it (plan 113 Section 8).
    pub required: bool,
    /// When a box is compulsory only sometimes, the condition in words, for example
    /// `opening is dr or cr`. Null when `required` says it all.
    pub required_when: Option<&'static str>,
    /// What kind of box it is.
    pub kind: FieldKind,
    /// The field of the screen's input that receives the value. Where one box can fill either of
    /// two input fields, both are named, split by ` or `: the script of a typed name decides
    /// (`name_ur` or `name_en`), and the side of an opening decides (`opening_dr` or `opening_cr`).
    pub input: &'static str,
    /// What the app fills when nothing is said (shown on the card and changeable), or null.
    pub default: Option<&'static str>,
    /// For a `choice`, its words in order. Empty for every other kind.
    pub choices: &'static [&'static str],
}

/// The screen commands that make and check an entry of an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ActionSpec {
    /// The action.
    pub action: DraftAction,
    /// The command that saves a new entry. The card calls it with `origin: assistant`.
    pub save_command: &'static str,
    /// The command that works out the effect before the save, or null when the screen has none (a
    /// new account shows `accounts_next_code` and `accounts_similar` instead).
    pub preview_command: Option<&'static str>,
    /// The `type` of the entry sent to `vouchers_preview` (a `VoucherEntry`), or of
    /// `vouchers_preview_expense`'s entry. Null when the preview takes no such tag.
    pub preview_type: Option<&'static str>,
    /// The boxes, compulsory ones first, in the order of the screen.
    pub fields: &'static [FieldSpec],
}

const fn field(
    key: &'static str,
    required: bool,
    kind: FieldKind,
    input: &'static str,
) -> FieldSpec {
    FieldSpec {
        key,
        required,
        required_when: None,
        kind,
        input,
        default: None,
        choices: &[],
    }
}

const fn with_default(mut spec: FieldSpec, default: &'static str) -> FieldSpec {
    spec.default = Some(default);
    spec
}

/// Today, filled by the app for every `date` box (an open day, PRD FR-6.6).
const TODAY: &str = "today";

/// The kind box of the خرچہ card. Phase B adds `payable_khata` (PRD FR-16.15).
const EXPENSE_KIND: FieldSpec = FieldSpec {
    key: "kind",
    required: true,
    required_when: None,
    kind: FieldKind::Choice,
    input: "(picks the action)",
    default: None,
    choices: &["shop", "partner", "partner_return"],
};

const DATE: FieldSpec = with_default(field("date", false, FieldKind::Date, "date"), TODAY);
const NARRATION: FieldSpec = field("narration", false, FieldKind::Text, "narration");
const AMOUNT: FieldSpec = field("amount", true, FieldKind::Money, "amount");

const RECEIPT: &[FieldSpec] = &[
    field("party", true, FieldKind::Account, "account_id"),
    AMOUNT,
    DATE,
    field("collector", false, FieldKind::Staff, "collector_staff_id"),
    NARRATION,
];

const PAYMENT: &[FieldSpec] = &[
    field("party", true, FieldKind::Account, "account_id"),
    AMOUNT,
    DATE,
    field("reason", false, FieldKind::Text, "reason"),
    NARRATION,
];

/// A seller's پیشگی, or a buyer's (saved as cash lent, PRD FR-15.11): both go through the same
/// input; the account is in `seller_account_id`.
const ADVANCE: &[FieldSpec] = &[
    field("party", true, FieldKind::Account, "seller_account_id"),
    AMOUNT,
    DATE,
    field("expected_goods", false, FieldKind::Text, "expected_goods"),
    // A buyer's advance only, and optional since v1.60 (PRD FR-15.11).
    field("reason", false, FieldKind::Text, "reason"),
    // PRD FR-15.13: a seller's advance is kept apart unless this is ticked. Off by default. A buyer
    // has no tick.
    with_default(
        field(
            "take_off_balance",
            false,
            FieldKind::Flag,
            "take_off_balance",
        ),
        "false",
    ),
    NARRATION,
];

const SHOP_EXPENSE: &[FieldSpec] = &[
    EXPENSE_KIND,
    field("head", true, FieldKind::ExpenseHead, "expense_head_id"),
    AMOUNT,
    DATE,
    field("paid_to", false, FieldKind::Text, "paid_to"),
    NARRATION,
];

const PERSONAL_EXPENSE: &[FieldSpec] = &[
    EXPENSE_KIND,
    field("partner", true, FieldKind::Partner, "partner_id"),
    AMOUNT,
    field("reason", true, FieldKind::Text, "reason"),
    DATE,
    field("return_by", false, FieldKind::Date, "return_by"),
    field("taken_by", false, FieldKind::Text, "taken_by"),
    NARRATION,
];

const PERSONAL_RETURN: &[FieldSpec] = &[
    EXPENSE_KIND,
    field("partner", true, FieldKind::Partner, "partner_id"),
    AMOUNT,
    DATE,
    NARRATION,
];

/// سرمایہ جمع and واپسی take the same input. The partner code is asked first and is not a box.
const CAPITAL: &[FieldSpec] = &[
    field("partner", true, FieldKind::Partner, "partner_id"),
    AMOUNT,
    DATE,
    NARRATION,
];

const ACCOUNT: &[FieldSpec] = &[
    // The kind picks the action too: Phase B adds `money_lent_person` and `khata` here.
    FieldSpec {
        key: "kind",
        required: true,
        required_when: None,
        kind: FieldKind::Choice,
        input: "account_type",
        default: None,
        choices: &["seller", "buyer"],
    },
    // One name is typed; the app fills the other script before the card is shown (PRD FR-7.24), and
    // a spelling made by rules only is marked for the Owner to check (PRD FR-7.66).
    field("name_ur", true, FieldKind::Text, "name_ur"),
    field("name_en", true, FieldKind::Text, "name_en"),
    // "کوئی نہیں / بنام / جمع" is the compulsory opening question; none is a valid answer.
    FieldSpec {
        key: "opening_side",
        required: true,
        required_when: None,
        kind: FieldKind::Choice,
        input: "opening_dr or opening_cr",
        default: None,
        choices: &["none", "dr", "cr"],
    },
    FieldSpec {
        key: "opening_amount",
        required: true,
        required_when: Some("opening_side is dr or cr"),
        kind: FieldKind::Money,
        input: "opening_dr or opening_cr",
        default: None,
        choices: &[],
    },
    // The next free code (PRD FR-10.3), shown and changeable.
    with_default(
        field("code", false, FieldKind::Text, "code"),
        "next_free_code",
    ),
    with_default(
        field("opening_date", false, FieldKind::Date, "opening_date"),
        TODAY,
    ),
    field("tag", false, FieldKind::Text, "tag"),
    field(
        "father_or_firm_ur",
        false,
        FieldKind::Text,
        "father_or_firm_ur",
    ),
    field(
        "father_or_firm_en",
        false,
        FieldKind::Text,
        "father_or_firm_en",
    ),
    field("city", false, FieldKind::City, "city_id"),
    field("adda", false, FieldKind::Adda, "adda_id"),
    field("phone1", false, FieldKind::Text, "phone1"),
    field("phone2", false, FieldKind::Text, "phone2"),
    field("address", false, FieldKind::Text, "address"),
    field(
        "linked_account",
        false,
        FieldKind::Account,
        "linked_account_id",
    ),
    // A seller with an opening debit only (PRD FR-15.8).
    field(
        "opening_is_advance",
        false,
        FieldKind::Flag,
        "opening_is_advance",
    ),
    with_default(
        field("credit_allowed", false, FieldKind::Flag, "credit_allowed"),
        "true",
    ),
    field("credit_limit", false, FieldKind::Money, "credit_limit"),
    field("default_marka", false, FieldKind::Marka, "default_marka_id"),
    field("collector", false, FieldKind::Staff, "collector_staff_id"),
    field("note", false, FieldKind::Text, "note"),
];

const fn spec(
    action: DraftAction,
    save_command: &'static str,
    preview_command: Option<&'static str>,
    preview_type: Option<&'static str>,
    fields: &'static [FieldSpec],
) -> ActionSpec {
    ActionSpec {
        action,
        save_command,
        preview_command,
        preview_type,
        fields,
    }
}

/// The actions of Phase A, in catalogue order.
pub const PHASE_A: [ActionSpec; 9] = [
    spec(DraftAction::Account, "accounts_save", None, None, ACCOUNT),
    spec(
        DraftAction::Receipt,
        "vouchers_save_receipt",
        Some("vouchers_preview"),
        Some("receipt"),
        RECEIPT,
    ),
    spec(
        DraftAction::Payment,
        "vouchers_save_payment",
        Some("vouchers_preview"),
        Some("payment"),
        PAYMENT,
    ),
    spec(
        DraftAction::Advance,
        "vouchers_save_advance",
        Some("vouchers_preview"),
        Some("advance"),
        ADVANCE,
    ),
    spec(
        DraftAction::ShopExpense,
        "vouchers_save_shop_expense",
        Some("vouchers_preview_expense"),
        Some("shop_expense"),
        SHOP_EXPENSE,
    ),
    spec(
        DraftAction::PersonalExpense,
        "vouchers_save_personal_expense",
        Some("vouchers_preview_expense"),
        Some("personal_expense"),
        PERSONAL_EXPENSE,
    ),
    spec(
        DraftAction::PersonalReturn,
        "vouchers_save_personal_return",
        Some("vouchers_preview_expense"),
        Some("personal_return"),
        PERSONAL_RETURN,
    ),
    spec(
        DraftAction::CapitalIn,
        "vouchers_save_capital_in",
        Some("vouchers_preview"),
        Some("capital_in"),
        CAPITAL,
    ),
    spec(
        DraftAction::CapitalOut,
        "vouchers_save_capital_out",
        Some("vouchers_preview"),
        Some("capital_out"),
        CAPITAL,
    ),
];

/// The spec of an action, or `None` for an action of a later phase.
#[must_use]
pub fn spec_of(action: DraftAction) -> Option<&'static ActionSpec> {
    PHASE_A.iter().find(|spec| spec.action == action)
}

/// The boxes of an action, compulsory ones first. Empty for an action of a later phase.
#[must_use]
pub fn fields_of(action: DraftAction) -> &'static [FieldSpec] {
    spec_of(action).map_or(&[], |spec| spec.fields)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn every_action_has_unique_keys_and_compulsory_boxes_first() {
        for spec in &PHASE_A {
            let mut keys = BTreeSet::new();
            let mut optional_seen = false;
            for field in spec.fields {
                assert!(
                    keys.insert(field.key),
                    "{:?}: {} twice",
                    spec.action,
                    field.key
                );
                // The compulsory boxes come first (a conditional one counts as compulsory).
                if field.required {
                    assert!(
                        !optional_seen,
                        "{:?}: {} after an optional",
                        spec.action, field.key
                    );
                } else {
                    optional_seen = true;
                }
                // A choice has words and nothing else has.
                assert_eq!(
                    field.kind == FieldKind::Choice,
                    !field.choices.is_empty(),
                    "{:?}: {}",
                    spec.action,
                    field.key
                );
                // A condition only goes with a compulsory box.
                assert!(field.required_when.is_none() || field.required);
            }
            assert!(spec.fields.iter().any(|f| f.required), "{:?}", spec.action);
        }
        assert_eq!(PHASE_A.len(), 9);
    }

    #[test]
    fn the_table_is_in_catalogue_order_and_has_no_action_twice() {
        let actions: Vec<DraftAction> = PHASE_A.iter().map(|s| s.action).collect();
        let places: Vec<usize> = actions
            .iter()
            .map(|a| DraftAction::ALL.iter().position(|b| b == a).unwrap())
            .collect();
        let mut sorted = places.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(places, sorted, "{actions:?}");
    }

    #[test]
    fn the_worked_receipt_has_the_keys_of_the_plan() {
        let keys: Vec<(&str, bool)> = fields_of(DraftAction::Receipt)
            .iter()
            .map(|f| (f.key, f.required))
            .collect();
        assert_eq!(
            keys,
            vec![
                ("party", true),
                ("amount", true),
                ("date", false),
                ("collector", false),
                ("narration", false)
            ]
        );
        // The date defaults to today and the screen field is `account_id` for the party.
        assert_eq!(fields_of(DraftAction::Receipt)[2].default, Some("today"));
        assert_eq!(fields_of(DraftAction::Receipt)[0].input, "account_id");
        // A later phase has no boxes yet.
        assert!(fields_of(DraftAction::GardenNew).is_empty());
        assert!(spec_of(DraftAction::GardenNew).is_none());
    }

    #[test]
    fn the_expense_types_share_one_card_with_a_kind_box_first() {
        // PRD FR-7.67: the kind picks the action; it is the first box of each of the three.
        for action in [
            DraftAction::ShopExpense,
            DraftAction::PersonalExpense,
            DraftAction::PersonalReturn,
        ] {
            let first = fields_of(action)[0];
            assert_eq!((first.key, first.required), ("kind", true), "{action:?}");
            assert_eq!(first.choices, ["shop", "partner", "partner_return"]);
        }
        // The shared boxes have the same keys in all three, so they keep their text on a switch.
        for key in ["amount", "date", "narration"] {
            for action in [DraftAction::ShopExpense, DraftAction::PersonalReturn] {
                assert!(
                    fields_of(action).iter().any(|f| f.key == key),
                    "{action:?} {key}"
                );
            }
        }
    }

    #[test]
    fn the_opening_of_an_account_is_asked_with_an_amount_when_it_is_not_none() {
        let account = fields_of(DraftAction::Account);
        let opening = account.iter().find(|f| f.key == "opening_side").unwrap();
        assert_eq!(opening.choices, ["none", "dr", "cr"]);
        assert!(opening.required);
        let amount = account.iter().find(|f| f.key == "opening_amount").unwrap();
        assert_eq!(amount.required_when, Some("opening_side is dr or cr"));
        // The credentials of plan 113 W11 are never a box.
        for spec in &PHASE_A {
            for field in spec.fields {
                assert!(
                    !["sign", "partner_code", "confirm_cash_below_zero"].contains(&field.key),
                    "{:?}: {}",
                    spec.action,
                    field.key
                );
            }
        }
    }
}
