//! The types of the روزنامچہ page (PRD FR-19.18, plan 103): one day of the books, a block for
//! each journal entry with its lines, and the top of the day. Money travels as paisa (`Paisa`,
//! whole rupees); the screen shows it and calculates nothing (CLAUDE.md rule 1).

use mandi_core::accounts::RecordRef;
use mandi_core::auth::Language;
use mandi_core::bikri::LotName;
use mandi_core::cashbook::{CashRefs, CashRowStatus};
use mandi_core::edit::EditStamp;
use mandi_core::money::Paisa;
use mandi_core::printing::Paper;
use mandi_core::row_source::RowSource;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::print::PrintFrame;
use crate::reports::PartyFilter;

/// A type chip of the page (PRD FR-19.18): the entries by type, and the type filter. سب is no
/// choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RoznamchaType {
    /// بکری.
    Bikri,
    /// وصولی.
    Receipt,
    /// ادائیگی.
    Payment,
    /// پیشگی (sellers, buyers and the پیشگی typed on a lot).
    Advance,
    /// خرچہ (دکان خرچہ, ذاتی خرچہ and its واپسی).
    Expense,
    /// ادھار رقم, its واپسی and نقد ادھار.
    Lent,
    /// الگ کھاتہ.
    Khata,
    /// سرمایہ جمع and واپسی.
    Capital,
    /// باغ.
    Garden,
    /// مارکیٹ سفر.
    Trip,
    /// پھل.
    Fruit,
    /// جنرل.
    General,
    /// ابتدائی بقایا.
    Opening,
    /// مہینہ بند.
    MonthClose,
    /// دیگر.
    Other,
}

impl RoznamchaType {
    /// Every type, in the order the chips show.
    pub const ALL: [RoznamchaType; 15] = [
        RoznamchaType::Bikri,
        RoznamchaType::Receipt,
        RoznamchaType::Payment,
        RoznamchaType::Advance,
        RoznamchaType::Expense,
        RoznamchaType::Lent,
        RoznamchaType::Khata,
        RoznamchaType::Capital,
        RoznamchaType::Garden,
        RoznamchaType::Trip,
        RoznamchaType::Fruit,
        RoznamchaType::General,
        RoznamchaType::Opening,
        RoznamchaType::MonthClose,
        RoznamchaType::Other,
    ];
}

/// What one entry is. A reversal has the kind of the entry it reverses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RoznamchaKind {
    /// A بکری's first save.
    Bikri,
    /// A later sale of a بکری (a carried lot included).
    BikriLater,
    /// وصولی.
    Receipt,
    /// ادائیگی to a seller or another account that is not a buyer.
    Payment,
    /// پیشگی to a seller.
    Advance,
    /// پیشگی typed on a lot of a بکری (`number` is the بکری's).
    BikriAdvance,
    /// پیشگی to a buyer, saved as cash lent (`number` is its number in the ادائیگی series).
    BuyerAdvance,
    /// دکان خرچہ.
    ShopExpense,
    /// ذاتی خرچہ.
    PersonalExpense,
    /// ذاتی خرچہ واپسی.
    PersonalReturn,
    /// ادھار رقم given.
    MoneyLent,
    /// ادھار رقم returned (cash or from salary).
    MoneyLentReturn,
    /// نقد ادھار to a buyer.
    CashLent,
    /// الگ کھاتہ: رقم دی.
    KhataOut,
    /// الگ کھاتہ: رقم آئی.
    KhataIn,
    /// سرمایہ جمع.
    CapitalIn,
    /// سرمایہ واپسی.
    CapitalOut,
    /// باغ کی قسط.
    GardenInstallment,
    /// باغ خرچ.
    GardenCost,
    /// دوسری دکان میں فروخت of a garden.
    GardenOtherSale,
    /// رعایت واپسی from a garden's owner.
    GardenRefund,
    /// A garden's closing.
    GardenClose,
    /// خریداری of a market trip.
    Purchase,
    /// سفر خرچ.
    TripCost,
    /// دوسری دکان میں فروخت of a market trip.
    TripOtherSale,
    /// پھل.
    Fruit,
    /// جنرل.
    General,
    /// ابتدائی بقایا.
    Opening,
    /// مہینہ بند.
    MonthClose,
    /// Anything else.
    Other,
}

impl RoznamchaKind {
    /// The chip the kind is counted in.
    ///
    /// ```
    /// use mandi_reports::roznamcha::{RoznamchaKind, RoznamchaType};
    /// assert_eq!(RoznamchaKind::BikriAdvance.entry_type(), RoznamchaType::Advance);
    /// assert_eq!(RoznamchaKind::PersonalReturn.entry_type(), RoznamchaType::Expense);
    /// ```
    pub const fn entry_type(self) -> RoznamchaType {
        use RoznamchaKind as K;
        use RoznamchaType as T;
        match self {
            K::Bikri | K::BikriLater => T::Bikri,
            K::Receipt => T::Receipt,
            K::Payment => T::Payment,
            K::Advance | K::BikriAdvance | K::BuyerAdvance => T::Advance,
            K::ShopExpense | K::PersonalExpense | K::PersonalReturn => T::Expense,
            K::MoneyLent | K::MoneyLentReturn | K::CashLent => T::Lent,
            K::KhataOut | K::KhataIn => T::Khata,
            K::CapitalIn | K::CapitalOut => T::Capital,
            K::GardenInstallment
            | K::GardenCost
            | K::GardenOtherSale
            | K::GardenRefund
            | K::GardenClose => T::Garden,
            K::Purchase | K::TripCost | K::TripOtherSale => T::Trip,
            K::Fruit => T::Fruit,
            K::General => T::General,
            K::Opening => T::Opening,
            K::MonthClose => T::MonthClose,
            K::Other => T::Other,
        }
    }
}

/// The filters of the page. Each is optional.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize, TS)]
pub struct RoznamchaFilters {
    /// The type chip. Missing: سب.
    #[serde(default)]
    #[ts(optional)]
    pub entry_type: Option<RoznamchaType>,
    /// Only entries with a line on this account (a party, a partner account, an expense head ...).
    /// With `person_key`, only a چکتا buyer's lines on the account 0030.
    #[serde(default)]
    #[ts(optional)]
    pub party: Option<PartyFilter>,
    /// Only entries with this number, as typed (Urdu digits accepted): a بکری, voucher, purchase,
    /// garden or trip entry or پھل number. Missing or empty: every number.
    #[serde(default)]
    #[ts(optional)]
    pub number: Option<String>,
}

/// Input of `roznamcha_day`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, TS)]
pub struct RoznamchaDayInput {
    /// The day: `DD-MM-YYYY`, a shortcut (PRD FR-7.19) or `YYYY-MM-DD`. Missing or empty: today.
    /// A day after today is refused (`ERR_DATE_IN_FUTURE` on `date`).
    #[serde(default)]
    #[ts(optional)]
    pub date: Option<String>,
    /// The filters.
    #[serde(default)]
    #[ts(optional, as = "Option<RoznamchaFilters>")]
    pub filters: RoznamchaFilters,
    /// "پرانے اور منسوخ بھی دکھائیں": true also shows the old versions that an edit or a cancel
    /// reversed, and their الٹا اندراج. The totals are the same either way.
    #[serde(default)]
    pub show_history: bool,
    /// How many entry blocks to skip.
    #[serde(default)]
    pub offset: u32,
    /// How many entry blocks to give. 0 gives 100; at most 1,000 (`ERR_OUT_OF_RANGE` on `limit`).
    #[serde(default)]
    pub limit: u32,
}

/// Whether the day is still open for entries (PRD FR-6.6, the "closed up to" date).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RoznamchaDayState {
    /// Entries can be dated this day.
    Open,
    /// The day is closed.
    Closed,
}

/// The count and total of one kind inside a type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RoznamchaKindTotal {
    /// The kind.
    pub kind: RoznamchaKind,
    /// How many entries in force.
    #[ts(type = "number")]
    pub count: i64,
    /// Σ بنام of those entries.
    #[ts(type = "Paisa")]
    pub total_paisa: Paisa,
}

/// The count and total of one type (a chip).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RoznamchaTypeTotal {
    /// The type. A click sends it as `filters.entry_type`.
    pub entry_type: RoznamchaType,
    /// How many entries in force.
    #[ts(type = "number")]
    pub count: i64,
    /// Σ بنام of those entries.
    #[ts(type = "Paisa")]
    pub total_paisa: Paisa,
    /// The same by kind, for example خرچہ 2: دکان 1, ذاتی 1. Only kinds with an entry.
    pub kinds: Vec<RoznamchaKindTotal>,
}

/// The top of the day. The cash is the whole day's, never filtered. The entry count and the
/// بنام and جمع totals are over the entries in force that match every filter. `by_type` matches
/// the party and number filters but not the type filter, so every chip stays. None of them changes
/// with `show_history`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RoznamchaSummary {
    /// Cash in hand at the start of the day. Signed: cash can go below 0 (PRD FR-6.7).
    #[ts(type = "Paisa")]
    pub cash_start_paisa: Paisa,
    /// Cash received in the day, the entries in force (as the روکڑ بک).
    #[ts(type = "Paisa")]
    pub cash_in_paisa: Paisa,
    /// Cash paid out in the day.
    #[ts(type = "Paisa")]
    pub cash_out_paisa: Paisa,
    /// Cash at the end of the day: start + in − out. It is the closing of R12 for the day and, for
    /// today, the tile موجود روکڑ.
    #[ts(type = "Paisa")]
    pub cash_end_paisa: Paisa,
    /// How many entries in force match.
    #[ts(type = "number")]
    pub entry_count: i64,
    /// Σ بنام of those entries.
    #[ts(type = "Paisa")]
    pub dr_total_paisa: Paisa,
    /// Σ جمع of those entries.
    #[ts(type = "Paisa")]
    pub cr_total_paisa: Paisa,
    /// True when Σ بنام = Σ جمع (✓). False shows the red warning.
    pub balanced: bool,
    /// The entries by type, only the types with an entry, in the order of [`RoznamchaType::ALL`].
    pub by_type: Vec<RoznamchaTypeTotal>,
}

/// One journal line of a block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RoznamchaLine {
    /// Its number in the entry.
    #[ts(type = "number")]
    pub line_no: i64,
    /// The account: code, both names and tag (`displayName`). A چکتا line has the person's names
    /// with the code of 0030.
    pub account: RecordRef,
    /// The line's own narration (a جنرل line), or null.
    pub narration: Option<String>,
    /// بنام, 0 on a جمع line.
    #[ts(type = "Paisa")]
    pub dr_paisa: Paisa,
    /// جمع, 0 on a بنام line.
    #[ts(type = "Paisa")]
    pub cr_paisa: Paisa,
}

/// One journal entry of the day with its lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RoznamchaEntry {
    /// The journal entry.
    #[ts(type = "number")]
    pub entry_id: i64,
    /// Its type (chip).
    pub entry_type: RoznamchaType,
    /// What it is. The screen turns it into words with Fluent.
    pub kind: RoznamchaKind,
    /// The number of its بکری, voucher, purchase, garden or trip entry or پھل. Null for an
    /// opening or a month close.
    #[ts(type = "number | null")]
    pub number: Option<i64>,
    /// When it was saved, UTC (`YYYY-MM-DDTHH:MM:SS.sssZ`); the screen shows Pakistan time.
    /// Blocks are in the order they were saved.
    pub saved_at: String,
    /// `live`; `reversed` (an old version that an edit or a cancel reversed); or `reversal` (its
    /// الٹا اندراج). Without `show_history`, a pair reversed on the same day is left out.
    pub status: CashRowStatus,
    /// True when the record the entry came from is cancelled now.
    pub is_cancelled: bool,
    /// Set on the latest version of an edited entry (PRD FR-7.71): when (with the Pakistan date
    /// and time), by whom (empty if unknown), how many times and why. Null otherwise.
    pub edited: Option<EditStamp>,
    /// Who it is about: the parties (at most 3, `party_count` says how many), the partner, the
    /// expense head, the garden or the trip. A بکری sale has no parties here: see `lots`.
    pub refs: CashRefs,
    /// The lot names of a بکری entry, in lot order (PRD FR-12.45). Empty on an old version of an
    /// edited بکری.
    pub lots: Vec<LotName>,
    /// The narration of the entry, else its voucher's reason or "paid to". Null if none.
    pub narration: Option<String>,
    /// The record a click on the header opens.
    pub source: RowSource,
    /// Every line, in line order.
    pub lines: Vec<RoznamchaLine>,
    /// Σ بنام of the lines.
    #[ts(type = "Paisa")]
    pub dr_total_paisa: Paisa,
    /// Σ جمع of the lines.
    #[ts(type = "Paisa")]
    pub cr_total_paisa: Paisa,
}

/// One day of the books, one page of its entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RoznamchaDay {
    /// The day shown, `YYYY-MM-DD`.
    pub date: String,
    /// Today, `YYYY-MM-DD`: the page never goes past it.
    pub today: String,
    /// The day before, `YYYY-MM-DD`.
    pub previous_date: String,
    /// The day after, or null when the day shown is today.
    pub next_date: Option<String>,
    /// The first day with any entry, `YYYY-MM-DD`: the previous-day button can stop there. Null
    /// with no entry at all.
    pub first_entry_date: Option<String>,
    /// The account of the party filter, with its names (a چکتا buyer by his own, code 0030). Null
    /// without that filter.
    pub party: Option<RecordRef>,
    /// Open or closed.
    pub day_state: RoznamchaDayState,
    /// The top of the day.
    pub summary: RoznamchaSummary,
    /// One page of entry blocks, in the order they were saved.
    pub entries: Vec<RoznamchaEntry>,
    /// How many blocks the filter shows over all pages (history included when asked).
    #[ts(type = "number")]
    pub total_count: i64,
    /// The offset of this page.
    #[ts(type = "number")]
    pub offset: i64,
    /// The size of a page.
    #[ts(type = "number")]
    pub limit: i64,
}

/// Input of `roznamcha_print_data`.
#[derive(Debug, Clone, Deserialize, Serialize, TS)]
pub struct RoznamchaPrintInput {
    /// The day, as `RoznamchaDayInput.date`.
    #[serde(default)]
    #[ts(optional)]
    pub date: Option<String>,
    /// The filters, as on the screen.
    #[serde(default)]
    #[ts(optional, as = "Option<RoznamchaFilters>")]
    pub filters: RoznamchaFilters,
    /// As on the screen.
    #[serde(default)]
    pub show_history: bool,
    /// The print language (PRD FR-7.36).
    pub language: Language,
    /// The paper; A4 when missing.
    #[serde(default)]
    #[ts(optional)]
    pub paper: Option<Paper>,
}

/// The count and total of one kind, as text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RoznamchaPrintKindTotal {
    /// The kind; the template writes its word.
    pub kind: RoznamchaKind,
    /// The count.
    pub count: String,
    /// Σ بنام.
    pub total: String,
}

/// The count and total of one type, as text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RoznamchaPrintTypeTotal {
    /// The type; the template writes its word.
    pub entry_type: RoznamchaType,
    /// The count.
    pub count: String,
    /// Σ بنام.
    pub total: String,
    /// By kind.
    pub kinds: Vec<RoznamchaPrintKindTotal>,
}

/// The top of the day as text, formatted by the backend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RoznamchaPrintSummary {
    /// Cash at the start of the day (a minus sign when below 0).
    pub cash_start: String,
    /// Cash in.
    pub cash_in: String,
    /// Cash out.
    pub cash_out: String,
    /// Cash at the end.
    pub cash_end: String,
    /// How many entries.
    pub entry_count: String,
    /// Σ بنام.
    pub dr_total: String,
    /// Σ جمع.
    pub cr_total: String,
    /// True when they are equal.
    pub balanced: bool,
    /// The entries by type.
    pub by_type: Vec<RoznamchaPrintTypeTotal>,
}

/// One line as text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RoznamchaPrintLine {
    /// The account code.
    pub code: String,
    /// The name in the print language, with its tag.
    pub name: String,
    /// The line's own narration, or null.
    pub narration: Option<String>,
    /// بنام, empty on a جمع line.
    pub dr: String,
    /// جمع, empty on a بنام line.
    pub cr: String,
}

/// The edit mark of a block, as text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RoznamchaPrintEdited {
    /// Pakistan date, `DD-MM-YYYY`.
    pub date: String,
    /// Pakistan time, `HH:MM`.
    pub time: String,
    /// Who made it.
    pub by: Option<String>,
    /// The reason typed.
    pub reason: Option<String>,
}

/// One entry block as text. Names are in the print language with their tags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RoznamchaPrintEntry {
    /// The type.
    pub entry_type: RoznamchaType,
    /// The kind; the template writes its word.
    pub kind: RoznamchaKind,
    /// Its number, or null.
    pub number: Option<String>,
    /// When it was saved: Pakistan date `DD-MM-YYYY`.
    pub saved_date: String,
    /// When it was saved: Pakistan time `HH:MM`.
    pub saved_time: String,
    /// Live, reversed or reversal.
    pub status: CashRowStatus,
    /// The record is cancelled.
    pub is_cancelled: bool,
    /// The edit mark, or null.
    pub edited: Option<RoznamchaPrintEdited>,
    /// The parties (at most 3).
    pub parties: Vec<String>,
    /// How many more parties there are than shown, as text, or null.
    pub more_parties: Option<String>,
    /// The partner, or null.
    pub partner: Option<String>,
    /// The expense head, or null.
    pub expense_head: Option<String>,
    /// The garden, or null.
    pub garden: Option<String>,
    /// The market trip, or null.
    pub trip: Option<String>,
    /// Lot names, for example "احسان، آم-2".
    pub lots: Vec<String>,
    /// The narration, or null.
    pub narration: Option<String>,
    /// The lines.
    pub lines: Vec<RoznamchaPrintLine>,
    /// Σ بنام of the block.
    pub dr_total: String,
    /// Σ جمع of the block.
    pub cr_total: String,
}

/// Everything the روزنامچہ print needs: every entry of the filter, formatted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct RoznamchaPrintData {
    /// The header and footer (PRD FR-19.13). The title ID is `print-roznamcha-title`; the facts
    /// are the day, then the party and number filters when set.
    pub frame: PrintFrame,
    /// The paper.
    pub paper: Paper,
    /// The day, `DD-MM-YYYY`.
    pub date: String,
    /// The day, `YYYY-MM-DD`.
    pub date_iso: String,
    /// Open or closed.
    pub day_state: RoznamchaDayState,
    /// The type filter, if one was set (the template writes its word).
    pub entry_type: Option<RoznamchaType>,
    /// True when old and cancelled versions are printed too.
    pub show_history: bool,
    /// The top of the day.
    pub summary: RoznamchaPrintSummary,
    /// Every block of the filter, in order.
    pub entries: Vec<RoznamchaPrintEntry>,
}
