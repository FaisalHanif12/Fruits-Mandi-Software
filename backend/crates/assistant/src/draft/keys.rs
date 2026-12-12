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
//! Phase A (plan 113 Section 19, T2): `account`, `receipt`, `payment`, `advance`, `shop_expense`,
//! `personal_expense`, `personal_return`, `capital_in`, `capital_out`. Phase B (T4): the rest of
//! روکڑ (`payable_khata_payment`, `money_lent`, `money_lent_return`, `khata_out`, `khata_in`,
//! `general`, `fruit`) and the انڈکس (`money_lent_person`, `khata`, `item`, `packing`, `city`,
//! `store`, `expense_head`, `adda`, `marka`, `narration`, `staff`, `commission_rule`,
//! `agent_shop`). Phase C (T5): the six cards of باغات and the five of مارکیٹ سفر.
//!
//! **Record keys of Phase C.** `g` a garden, `r` a market trip, `v` a garden's goods line (the
//! `arrival_id`), `u` a trip purchase (the `purchase_id`). **Partners' rows** `p1_` to `p10_`: the
//! card keeps only as many as the partners it needs. **Lines** `l1_` to `l10_`, as a جنرل.
//! A condition `books` holds only when the books say so (`state::CardState::needs`).
//!
//! **Record keys of Phase B.** `a` is any account (a person of ادھار رقم, a الگ کھاتہ, a payable
//! khata, an آڑھتی دکان, any account of a جنرل line), `i` an item, `p` a packing, `l` a lot.
//! **Conditions.** `required_when` is read by `state::required_now`: `key is word [or word]`, or
//! `line filled` (the lines 3 to 10 of a جنرل are compulsory only once a box of that line is
//! filled).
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
    /// An item picker. The text is `i<id>`.
    Item,
    /// A packing picker. The text is `p<id>`.
    Packing,
    /// A lot picker: the lots with goods left (PRD FR-16.11). The text is `l<id>`.
    Lot,
    /// A picker of the people of ادھار رقم. The text is `a<id>`.
    LentPerson,
    /// A picker of the الگ کھاتے. The text is `a<id>`.
    Khata,
    /// A picker of the payable khatas (PRD FR-16.15). The text is `a<id>`.
    PayableKhata,
    /// A picker of the آڑھتی دکان accounts (PRD FR-16.11). The text is `a<id>`.
    Agent,
    /// A picker of any account of the chart, for a جنرل line. The text is `a<id>`.
    AnyAccount,
    /// A `MoneyInput`, whole rupees as text, with its amount in words.
    Money,
    /// A whole number that is not money: a quantity (`QtyInput`). Text as typed.
    Number,
    /// A `DateInput`, `YYYY-MM-DD`.
    Date,
    /// A text box (`RomanUrduInput` for an Urdu field).
    Text,
    /// A box with a few fixed words, listed in `choices`.
    Choice,
    /// A tick box, `true` or `false`.
    Flag,
    /// A picker of the open gardens. The text is `g<id>`.
    Garden,
    /// A picker of the open market trips. The text is `r<id>`.
    Trip,
    /// A picker of a garden's goods (مال آیا lines). The text is `v<id>`.
    GardenGoods,
    /// A picker of the trip purchases. The text is `u<id>`.
    TripGoods,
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

/// A choice box with fixed words.
const fn choice(
    key: &'static str,
    required: bool,
    input: &'static str,
    choices: &'static [&'static str],
) -> FieldSpec {
    FieldSpec {
        key,
        required,
        required_when: None,
        kind: FieldKind::Choice,
        input,
        default: None,
        choices,
    }
}

/// A box that is compulsory only when its condition holds (read by `state::required_now`).
const fn when(mut spec: FieldSpec, condition: &'static str) -> FieldSpec {
    spec.required = true;
    spec.required_when = Some(condition);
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
    choices: &["shop", "partner", "partner_return", "payable_khata"],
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

/// The kind box of the three new-account cards (PRD FR-7.67: one screen, a type list).
/// The question id of a box that has words of its own (plan 114 W4). `None` is `assistant-ask-box`:
/// the panel's words for that box, which it has for every compulsory one.
#[must_use]
pub fn ask_id_of(key: &str) -> Option<&'static str> {
    Some(match key {
        "amount" => "assistant-ask-amount",
        "party" => "assistant-ask-party",
        "date" => "assistant-ask-date",
        "type" | "kind" => "assistant-ask-type",
        "head" => "assistant-ask-head",
        "name_ur" | "name_en" | "text_ur" | "text_en" => "assistant-ask-name",
        "opening_side" => "assistant-ask-opening-side",
        "opening_amount" => "assistant-ask-opening-dr",
        _ => return None,
    })
}

/// A new account is a بیوپاری, a گاہک or a الگ کھاتہ. ادھار رقم is its own entry, not a type of
/// account (plan 114 W6, PRD FR-7.67).
const ACCOUNT_KIND: FieldSpec = choice("kind", true, "account_type", &["seller", "buyer", "khata"]);

const ACCOUNT: &[FieldSpec] = &[
    // The kind picks the action too: `money_lent_person` and `khata` are the cards of those two.
    ACCOUNT_KIND,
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

// ---- Phase B: روکڑ ----------------------------------------------------------------------------

/// Paying a payable khata (PRD FR-16.15) is a type of the خرچہ card: saved as an ادائیگی on it.
const PAYABLE_KHATA_PAYMENT: &[FieldSpec] = &[
    EXPENSE_KIND,
    field("khata", true, FieldKind::PayableKhata, "account_id"),
    AMOUNT,
    DATE,
    NARRATION,
];

const MONEY_LENT: &[FieldSpec] = &[
    field("person", true, FieldKind::LentPerson, "person_account_id"),
    AMOUNT,
    field("reason", true, FieldKind::Text, "reason"),
    DATE,
    field("return_by", false, FieldKind::Date, "return_by"),
    NARRATION,
];

const MONEY_LENT_RETURN: &[FieldSpec] = &[
    field("person", true, FieldKind::LentPerson, "person_account_id"),
    AMOUNT,
    when(
        field(
            "salary_head",
            false,
            FieldKind::ExpenseHead,
            "salary_head_id",
        ),
        "mode is salary",
    ),
    with_default(choice("mode", false, "mode", &["cash", "salary"]), "cash"),
    DATE,
    NARRATION,
];

/// الگ کھاتہ رقم دی and رقم آئی take the same input.
const KHATA_MONEY: &[FieldSpec] = &[
    field("khata", true, FieldKind::Khata, "khata_account_id"),
    AMOUNT,
    field("reason", true, FieldKind::Text, "reason"),
    DATE,
    NARRATION,
];

/// The lines of a جنرل (PRD 16.4): 10 are always there; the first two are compulsory, a later one
/// only once a box of it is filled. A line's amount goes to `dr` or `cr` by its side.
macro_rules! general_lines {
    ($(($n:literal, $when:expr)),* $(,)?) => {
        &[
            $(
                FieldSpec {
                    key: concat!("l", $n, "_account"),
                    required: true,
                    required_when: $when,
                    kind: FieldKind::AnyAccount,
                    input: "lines[].account_id",
                    default: None,
                    choices: &[],
                },
                FieldSpec {
                    key: concat!("l", $n, "_side"),
                    required: true,
                    required_when: $when,
                    kind: FieldKind::Choice,
                    input: "lines[].dr or lines[].cr",
                    default: None,
                    choices: &["dr", "cr"],
                },
                FieldSpec {
                    key: concat!("l", $n, "_amount"),
                    required: true,
                    required_when: $when,
                    kind: FieldKind::Money,
                    input: "lines[].dr or lines[].cr",
                    default: None,
                    choices: &[],
                },
            )*
            DATE,
            NARRATION,
            $(
                field(concat!("l", $n, "_narration"), false, FieldKind::Text, "lines[].narration"),
            )*
        ]
    };
}

const GENERAL: &[FieldSpec] = general_lines!(
    (1, None),
    (2, None),
    (3, Some("line filled")),
    (4, Some("line filled")),
    (5, Some("line filled")),
    (6, Some("line filled")),
    (7, Some("line filled")),
    (8, Some("line filled")),
    (9, Some("line filled")),
    (10, Some("line filled")),
);

/// The most lines of a جنرل card (plan 113 Section 13.2, A103).
pub const GENERAL_MAX_LINES: usize = 10;

const FRUIT: &[FieldSpec] = &[
    choice(
        "for",
        true,
        "for_guests or partner_id",
        &["partner", "guests"],
    ),
    when(
        field("partner", false, FieldKind::Partner, "partner_id"),
        "for is partner",
    ),
    choice("source", true, "source", &["shop", "other_shop"]),
    when(
        field("lot", false, FieldKind::Lot, "lot_id"),
        "source is shop",
    ),
    when(
        field("agent", false, FieldKind::Agent, "agent_account_id"),
        "source is other_shop",
    ),
    // Filled by the app from the lot (shown, changeable); typed or picked for another shop.
    field("item", true, FieldKind::Item, "item_id"),
    field("packing", true, FieldKind::Packing, "packing_id"),
    field("qty", true, FieldKind::Number, "qty"),
    // The rate is always typed by the Owner and never filled (PRD FR-16.7, W7).
    field("rate", true, FieldKind::Money, "rate"),
    DATE,
    field("weight", false, FieldKind::Text, "weight"),
    field("deduction", false, FieldKind::Money, "deduction"),
    field("note", false, FieldKind::Text, "note"),
];

// ---- Phase B: انڈکس -----------------------------------------------------------------------------

const NAME_UR: FieldSpec = field("name_ur", true, FieldKind::Text, "name_ur");
const NAME_EN: FieldSpec = field("name_en", true, FieldKind::Text, "name_en");
/// The next free code of a list (`masters_next_code`), shown and changeable.
const MASTER_CODE: FieldSpec = with_default(
    field("code", false, FieldKind::Text, "code"),
    "next_free_code",
);

const PERSON_TYPES: &[&str] = &["staff", "garden_owner", "trip_person", "other"];

const MONEY_LENT_PERSON: &[FieldSpec] = &[
    ACCOUNT_KIND,
    NAME_UR,
    NAME_EN,
    choice("person_type", true, "person_type", PERSON_TYPES),
    when(
        field("link_partner", false, FieldKind::Partner, "link.partner_id"),
        "link is partner",
    ),
    with_default(
        choice("link", false, "link.kind", &["shop", "partner"]),
        "shop",
    ),
    field("phone", false, FieldKind::Text, "phone"),
    field("staff", false, FieldKind::Staff, "staff_id"),
];

const KHATA: &[FieldSpec] = &[
    ACCOUNT_KIND,
    NAME_UR,
    NAME_EN,
    when(
        field("link_partner", false, FieldKind::Partner, "link.partner_id"),
        "link is partner",
    ),
    with_default(
        choice("link", false, "link.kind", &["none", "shop", "partner"]),
        "none",
    ),
    field("note", false, FieldKind::Text, "note"),
];

const ITEM: &[FieldSpec] = &[
    NAME_UR,
    NAME_EN,
    choice("item_group", true, "item_group", &["fruit", "vegetable"]),
    field(
        "default_packing",
        false,
        FieldKind::Packing,
        "default_packing_id",
    ),
    with_default(
        choice("sold_by", false, "sold_by", &["unit", "weight"]),
        "unit",
    ),
    MASTER_CODE,
];

const PACKING: &[FieldSpec] = &[
    NAME_UR,
    NAME_EN,
    field("approx_kg", false, FieldKind::Text, "approx_kg"),
    MASTER_CODE,
];

/// A city, a store or an expense head: a name and a code.
const NAMED_LIST: &[FieldSpec] = &[NAME_UR, NAME_EN, MASTER_CODE];

const ADDA: &[FieldSpec] = &[
    NAME_UR,
    NAME_EN,
    field("city", false, FieldKind::City, "city_id"),
    MASTER_CODE,
];

const MARKA: &[FieldSpec] = &[
    field("mark_text", true, FieldKind::Text, "mark_text"),
    field("owner", false, FieldKind::Account, "owner_account_id"),
    MASTER_CODE,
];

const NARRATION_TEXT: &[FieldSpec] = &[
    field("text_ur", true, FieldKind::Text, "text_ur"),
    field("text_en", true, FieldKind::Text, "text_en"),
    field("used_in", false, FieldKind::Text, "used_in"),
];

const STAFF: &[FieldSpec] = &[
    NAME_UR,
    NAME_EN,
    choice("job", true, "job", &["munshi", "collector", "labour"]),
    field("phone", false, FieldKind::Text, "phone"),
    MASTER_CODE,
];

const AGENT_SHOP: &[FieldSpec] = &[
    NAME_UR,
    NAME_EN,
    field("phone", false, FieldKind::Text, "phone"),
];

/// The compulsory words of a rule (PRD 11.2): only the allowed combinations are saved.
const COMMISSION_RULE: &[FieldSpec] = &[
    choice("side", true, "side", &["seller", "buyer"]),
    choice(
        "charge",
        true,
        "charge_type",
        &["commission", "laga", "labour", "munshiana", "phone"],
    ),
    choice(
        "method",
        true,
        "method",
        &["percent", "per_unit", "per_lot"],
    ),
    // A percent with up to 2 decimals, or whole rupees: as the Owner said it (W7).
    field("value", true, FieldKind::Number, "value"),
    with_default(
        field("from_date", true, FieldKind::Date, "from_date"),
        TODAY,
    ),
    field("party", false, FieldKind::Account, "account_id"),
    field("item", false, FieldKind::Item, "item_id"),
    choice("group", false, "item_group", &["fruit", "vegetable"]),
    field("to_date", false, FieldKind::Date, "to_date"),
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

/// The actions of Phase B (plan 113 T4), in catalogue order.
pub const PHASE_B: [ActionSpec; 20] = [
    spec(
        DraftAction::MoneyLentPerson,
        "lent_person_create",
        None,
        None,
        MONEY_LENT_PERSON,
    ),
    spec(DraftAction::Khata, "khata_create", None, None, KHATA),
    spec(DraftAction::Item, "masters_save", None, None, ITEM),
    spec(DraftAction::Packing, "masters_save", None, None, PACKING),
    spec(DraftAction::City, "masters_save", None, None, NAMED_LIST),
    spec(DraftAction::Store, "masters_save", None, None, NAMED_LIST),
    spec(
        DraftAction::ExpenseHead,
        "masters_save",
        None,
        None,
        NAMED_LIST,
    ),
    spec(DraftAction::Adda, "masters_save", None, None, ADDA),
    spec(DraftAction::Marka, "masters_save", None, None, MARKA),
    spec(
        DraftAction::Narration,
        "masters_save",
        None,
        None,
        NARRATION_TEXT,
    ),
    spec(DraftAction::Staff, "masters_save", None, None, STAFF),
    spec(
        DraftAction::CommissionRule,
        "rules_save",
        None,
        None,
        COMMISSION_RULE,
    ),
    spec(
        DraftAction::AgentShop,
        "fruit_agent_shop_add",
        None,
        None,
        AGENT_SHOP,
    ),
    spec(
        DraftAction::PayableKhataPayment,
        "vouchers_save_payment",
        Some("vouchers_preview"),
        Some("payment"),
        PAYABLE_KHATA_PAYMENT,
    ),
    spec(
        DraftAction::MoneyLent,
        "vouchers_save_money_lent",
        Some("vouchers_preview"),
        Some("money_lent"),
        MONEY_LENT,
    ),
    spec(
        DraftAction::MoneyLentReturn,
        "vouchers_save_money_lent_return",
        Some("vouchers_preview"),
        Some("money_lent_return"),
        MONEY_LENT_RETURN,
    ),
    spec(
        DraftAction::KhataOut,
        "vouchers_save_khata_out",
        Some("vouchers_preview"),
        Some("khata_out"),
        KHATA_MONEY,
    ),
    spec(
        DraftAction::KhataIn,
        "vouchers_save_khata_in",
        Some("vouchers_preview"),
        Some("khata_in"),
        KHATA_MONEY,
    ),
    spec(
        DraftAction::General,
        "general_save",
        Some("general_preview"),
        None,
        GENERAL,
    ),
    spec(
        DraftAction::Fruit,
        "fruit_save",
        Some("fruit_preview"),
        None,
        FRUIT,
    ),
];

// ---- Phase C: باغات and مارکیٹ سفر (plan 113 T5) ------------------------------------------------

/// A plain box with its own condition, for the tables built by the macros below.
macro_rules! boxed {
    ($key:expr, $required:expr, $when:expr, $kind:ident, $input:expr, $default:expr, $choices:expr) => {
        FieldSpec {
            key: $key,
            required: $required,
            required_when: $when,
            kind: FieldKind::$kind,
            input: $input,
            default: $default,
            choices: $choices,
        }
    };
}

/// The words of a partner's money source (PRD FR-12.29).
const SOURCES: &[&str] = &["shop", "pocket"];

/// The boxes of a new garden or trip: the compulsory ones, each partner's share (compulsory when
/// the shares are custom), the optional ones, then who each row is and his source. The app keeps
/// only as many rows as there are partners.
macro_rules! new_venture {
    ([$($head:expr),*], [$($rest:expr),*], [$($n:literal),*]) => {
        &[
            $($head,)*
            $(boxed!(concat!("p", $n, "_share"), true, Some("shares is custom"), Number,
                "partners[].share", None, &[]),)*
            $($rest,)*
            $(
                boxed!(concat!("p", $n, "_partner"), false, None, Partner,
                    "partners[].partner_id", None, &[]),
                boxed!(concat!("p", $n, "_source"), false, None, Choice,
                    "partners[].source", Some("shop"), SOURCES),
            )*
        ]
    };
}

/// The boxes of a payment: its own, then the source of each partner of the garden or trip.
macro_rules! with_parts {
    ([$($head:expr),*], [$($n:literal),*]) => {
        &[
            $($head,)*
            $(
                boxed!(concat!("p", $n, "_partner"), false, None, Partner,
                    "parts[].partner_id", None, &[]),
                boxed!(concat!("p", $n, "_source"), false, None, Choice,
                    "parts[].source", Some("shop"), SOURCES),
            )*
        ]
    };
}

const SHARES: FieldSpec = choice("shares", true, "partners[].share", &["default", "custom"]);
const GARDEN: FieldSpec = field("garden", true, FieldKind::Garden, "garden_id");
const TRIP: FieldSpec = field("trip", true, FieldKind::Trip, "trip_id");
const REASON: FieldSpec = field("reason", true, FieldKind::Text, "reason");
const QTY: FieldSpec = field("qty", true, FieldKind::Number, "qty");
const NOTE: FieldSpec = field("note", false, FieldKind::Text, "note");
const SHOP_NAME: FieldSpec = field("shop", false, FieldKind::Text, "shop");
const SELL_DATE: FieldSpec = with_default(
    field("sell_date", false, FieldKind::Date, "sell_date"),
    TODAY,
);

const GARDEN_NEW: &[FieldSpec] = new_venture!(
    [
        NAME_UR,
        NAME_EN,
        field("rent", true, FieldKind::Money, "rent"),
        SHARES
    ],
    [
        field("paid_now", false, FieldKind::Money, "paid_now"),
        DATE,
        field("season_end", false, FieldKind::Date, "season_end"),
        NOTE,
        field("item1", false, FieldKind::Item, "item_ids[]"),
        field("item2", false, FieldKind::Item, "item_ids[]"),
        field("item3", false, FieldKind::Item, "item_ids[]"),
        field("item4", false, FieldKind::Item, "item_ids[]"),
        field("item5", false, FieldKind::Item, "item_ids[]")
    ],
    ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]
);

const TRIP_NEW: &[FieldSpec] = new_venture!(
    [SHARES],
    [
        field("market", false, FieldKind::Text, "market"),
        DATE,
        NOTE
    ],
    ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]
);

/// قسط and باغ خرچ take the same input. The screen requires the reason of both.
const GARDEN_PAYMENT: &[FieldSpec] = with_parts!(
    [GARDEN, AMOUNT, REASON, DATE],
    ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]
);

const TRIP_COST: &[FieldSpec] = with_parts!(
    [TRIP, AMOUNT, REASON, DATE],
    ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]
);

const GARDEN_OTHER_SALE: &[FieldSpec] = &[
    GARDEN,
    // Compulsory when the garden's goods were entered as مال آیا (PRD FR-12.41).
    when(
        field("arrival", false, FieldKind::GardenGoods, "arrival_id"),
        "books",
    ),
    QTY,
    AMOUNT,
    SHOP_NAME,
    DATE,
    NOTE,
];

const TRIP_OTHER_SALE: &[FieldSpec] = &[
    TRIP,
    field("purchase", true, FieldKind::TripGoods, "purchase_id"),
    QTY,
    AMOUNT,
    SHOP_NAME,
    DATE,
    NOTE,
];

const TRIP_WRITE_OFF: &[FieldSpec] = &[
    field("purchase", true, FieldKind::TripGoods, "purchase_id"),
    QTY,
    REASON,
];

const GARDEN_CLOSE: &[FieldSpec] = &[GARDEN, DATE];

/// The lines of مال آیا: line 1 is compulsory, a later one once a box of it is filled. The weight
/// is compulsory for an item sold by weight.
macro_rules! arrival_lines {
    ($(($n:literal, $when:expr)),* $(,)?) => {
        &[
            GARDEN,
            $(
                boxed!(concat!("l", $n, "_item"), true, $when, Item, "lines[].item_id", None, &[]),
                boxed!(concat!("l", $n, "_packing"), true, $when, Packing, "lines[].packing_id",
                    None, &[]),
                boxed!(concat!("l", $n, "_qty"), true, $when, Number, "lines[].qty", None, &[]),
                boxed!(concat!("l", $n, "_weight"), true, Some("books"), Number,
                    "lines[].weight", None, &[]),
            )*
            DATE,
            SELL_DATE,
            $(
                boxed!(concat!("l", $n, "_other_qty"), false, None, Number, "lines[].other_qty",
                    None, &[]),
                boxed!(concat!("l", $n, "_shop_name"), false, None, Text, "lines[].shop_name",
                    None, &[]),
            )*
        ]
    };
}

const GARDEN_ARRIVAL: &[FieldSpec] = arrival_lines!(
    ("1", None),
    ("2", Some("line filled")),
    ("3", Some("line filled")),
    ("4", Some("line filled")),
    ("5", Some("line filled")),
    ("6", Some("line filled")),
    ("7", Some("line filled")),
    ("8", Some("line filled")),
    ("9", Some("line filled")),
    ("10", Some("line filled")),
);

/// The lines of a خریداری, as مال آیا with the rate and the line's own costs, then each partner's
/// source.
macro_rules! purchase_lines {
    ([$(($n:literal, $when:expr)),*], [$($p:literal),*]) => {
        &[
            TRIP,
            $(
                boxed!(concat!("l", $n, "_item"), true, $when, Item, "lines[].item_id", None, &[]),
                boxed!(concat!("l", $n, "_packing"), true, $when, Packing, "lines[].packing_id",
                    None, &[]),
                boxed!(concat!("l", $n, "_qty"), true, $when, Number, "lines[].qty", None, &[]),
                boxed!(concat!("l", $n, "_weight"), true, Some("books"), Number,
                    "lines[].weight", None, &[]),
                boxed!(concat!("l", $n, "_rate"), true, $when, Money, "lines[].rate", None, &[]),
            )*
            DATE,
            SELL_DATE,
            $(
                boxed!(concat!("l", $n, "_freight"), false, None, Money, "lines[].freight", None,
                    &[]),
                boxed!(concat!("l", $n, "_labour"), false, None, Money, "lines[].labour", None,
                    &[]),
                boxed!(concat!("l", $n, "_other_cost"), false, None, Money, "lines[].other_cost",
                    None, &[]),
                boxed!(concat!("l", $n, "_other_qty"), false, None, Number, "lines[].other_qty",
                    None, &[]),
                boxed!(concat!("l", $n, "_shop_name"), false, None, Text, "lines[].shop_name",
                    None, &[]),
            )*
            $(
                boxed!(concat!("p", $p, "_partner"), false, None, Partner,
                    "parts[].partner_id", None, &[]),
                boxed!(concat!("p", $p, "_source"), false, None, Choice,
                    "parts[].source", Some("shop"), SOURCES),
            )*
        ]
    };
}

const TRIP_PURCHASE: &[FieldSpec] = purchase_lines!(
    [
        ("1", None),
        ("2", Some("line filled")),
        ("3", Some("line filled")),
        ("4", Some("line filled")),
        ("5", Some("line filled")),
        ("6", Some("line filled")),
        ("7", Some("line filled")),
        ("8", Some("line filled")),
        ("9", Some("line filled")),
        ("10", Some("line filled"))
    ],
    ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]
);

/// The actions of Phase C (plan 113 T5), in catalogue order.
pub const PHASE_C: [ActionSpec; 11] = [
    spec(
        DraftAction::GardenNew,
        "gardens_create",
        Some("gardens_create_preview"),
        None,
        GARDEN_NEW,
    ),
    spec(
        DraftAction::GardenInstallment,
        "gardens_entry_save",
        Some("gardens_entry_preview"),
        Some("installment"),
        GARDEN_PAYMENT,
    ),
    spec(
        DraftAction::GardenCost,
        "gardens_entry_save",
        Some("gardens_entry_preview"),
        Some("cost"),
        GARDEN_PAYMENT,
    ),
    spec(
        DraftAction::GardenOtherSale,
        "gardens_entry_save",
        Some("gardens_entry_preview"),
        Some("other_sale"),
        GARDEN_OTHER_SALE,
    ),
    spec(
        DraftAction::GardenArrival,
        "gardens_arrival_entry_save",
        Some("gardens_arrival_entry_preview"),
        None,
        GARDEN_ARRIVAL,
    ),
    spec(
        DraftAction::GardenClose,
        "gardens_close",
        Some("gardens_close_preview"),
        None,
        GARDEN_CLOSE,
    ),
    spec(DraftAction::TripNew, "trips_create", None, None, TRIP_NEW),
    spec(
        DraftAction::TripPurchase,
        "purchases_entry_save",
        Some("purchases_entry_preview"),
        None,
        TRIP_PURCHASE,
    ),
    spec(
        DraftAction::TripCost,
        "trips_cost_save",
        Some("trips_cost_preview"),
        None,
        TRIP_COST,
    ),
    spec(
        DraftAction::TripOtherSale,
        "trips_other_sale_save",
        Some("trips_other_sale_preview"),
        None,
        TRIP_OTHER_SALE,
    ),
    spec(
        DraftAction::TripWriteOff,
        "purchases_write_off",
        None,
        None,
        TRIP_WRITE_OFF,
    ),
];

/// The spec of an action. Every action of the catalogue has one.
#[must_use]
pub fn spec_of(action: DraftAction) -> Option<&'static ActionSpec> {
    if action == DraftAction::Entry {
        return Some(&ENTRY_SPEC);
    }
    PHASE_A
        .iter()
        .chain(PHASE_B.iter())
        .chain(PHASE_C.iter())
        .find(|spec| spec.action == action)
}

/// The boxes of an entry whose type is asked (plan 114 S11, S12): the type first, then the party, the
/// amount and the day. The types that fit a party and an amount.
const ENTRY: &[FieldSpec] = &[
    // Only the types that fit who the name is are offered (`decide::types_for`).
    choice(
        "type",
        true,
        "type",
        &[
            "receipt",
            "payment",
            "advance",
            "money_lent",
            "money_lent_return",
            "khata_out",
            "khata_in",
            "capital_in",
            "personal_expense",
        ],
    ),
    field("party", true, FieldKind::Account, "account_id"),
    AMOUNT,
    DATE,
];

/// The spec of [`DraftAction::Entry`]: it saves nothing, so it names no command.
const ENTRY_SPEC: ActionSpec = spec(DraftAction::Entry, "", None, None, ENTRY);

/// The boxes of an action, compulsory ones first.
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
        for spec in PHASE_A.iter().chain(PHASE_B.iter()).chain(PHASE_C.iter()) {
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
        assert_eq!(PHASE_B.len(), 20);
        assert_eq!(PHASE_C.len(), 11);
    }

    #[test]
    fn the_tables_are_in_catalogue_order_and_have_no_action_twice() {
        let mut all: Vec<DraftAction> = Vec::new();
        for table in [&PHASE_A[..], &PHASE_B[..], &PHASE_C[..]] {
            let actions: Vec<DraftAction> = table.iter().map(|s| s.action).collect();
            let places: Vec<usize> = actions
                .iter()
                .map(|a| DraftAction::ALL.iter().position(|b| b == a).unwrap())
                .collect();
            let mut sorted = places.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(places, sorted, "{actions:?}");
            all.extend(actions);
        }
        // The three phases together hold every action of the catalogue.
        let mut seen = std::collections::BTreeSet::new();
        for action in &all {
            assert!(seen.insert(action.word()), "{action:?} twice");
        }
        assert_eq!(all.len(), DraftAction::ALL.len());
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
        // Every action of the catalogue has its boxes.
        for action in DraftAction::ALL {
            assert!(spec_of(action).is_some(), "{action:?}");
        }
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
            assert_eq!(
                first.choices,
                ["shop", "partner", "partner_return", "payable_khata"]
            );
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
        for spec in PHASE_A.iter().chain(PHASE_B.iter()) {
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
