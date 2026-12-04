//! Vouchers (PRD 15, plan 10): the shapes the voucher screens send and read back, and the day
//! close. Only shapes and the rules that need no database; the posting is in `services`.
//!
//! Plan 10 builds the framework and the پیشگی voucher (giving an advance, PRD 15.4). Plan 15 adds
//! the وصولی and the ادائیگی ([`entry`]); the other voucher types come in later plans and use the
//! same table, numbering and list.

mod entry;

pub use entry::{
    AdvanceEffect, AdvancesReport, AdvancesReportInput, AdvancesReportPrintInput,
    AdvancesReportRow, BillEffect, CollectionBuyer, CollectionGroup, CollectionGroupTotal,
    CollectionList, CollectionListInput, LineSource, LinkedPart, MAX_OPEN_ROWS, OpenBill,
    OpenBills, OpenBillsInput, OpenPayables, OpenPayablesInput, PayablePosting, PaymentInput,
    ReceiptInput, ReceiptRowResult, ReceiptsInput, ReceiptsSaved, VoucherCancelInput,
    VoucherCancelled, VoucherEditInput, VoucherEditable, VoucherEntry, VoucherGetInput, VoucherHit,
    VoucherPreview, VoucherPreviewInput,
};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::accounts::{AccountType, Balance, LineError, RecordRef};
use crate::money::Paisa;
use crate::paging::{MonthSubtotal, SortInput};

/// The kind of a voucher (`vouchers.type`, Architecture 15.7). Each kind has its own number
/// series, shown as و-1, ا-1, پ-1 in Urdu and R-1, P-1, A-1 in English (letters from Fluent).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum VoucherType {
    /// وصولی: money from a buyer.
    Receipt,
    /// ادائیگی: money out.
    Payment,
    /// پیشگی: an advance to a seller.
    Advance,
    /// دکان خرچہ.
    ShopExpense,
    /// ذاتی خرچہ: money a partner takes.
    PersonalExpense,
    /// A partner gives money back.
    PersonalReturn,
    /// ادھار رقم given.
    MoneyLent,
    /// ادھار رقم returned.
    MoneyLentReturn,
    /// جنرل.
    General,
    /// سرمایہ جمع: a partner invests (PRD FR-17.7, plan 17).
    CapitalIn,
    /// سرمایہ واپسی: a partner takes his investment back.
    CapitalOut,
    /// الگ کھاتہ رقم دی: money paid out for a separate khata (PRD FR-16.6).
    KhataOut,
    /// الگ کھاتہ رقم آئی: money received for a separate khata.
    KhataIn,
}

impl VoucherType {
    /// The stored form.
    pub const fn as_str(self) -> &'static str {
        match self {
            VoucherType::Receipt => "receipt",
            VoucherType::Payment => "payment",
            VoucherType::Advance => "advance",
            VoucherType::ShopExpense => "shop_expense",
            VoucherType::PersonalExpense => "personal_expense",
            VoucherType::PersonalReturn => "personal_return",
            VoucherType::MoneyLent => "money_lent",
            VoucherType::MoneyLentReturn => "money_lent_return",
            VoucherType::General => "general",
            VoucherType::CapitalIn => "capital_in",
            VoucherType::CapitalOut => "capital_out",
            VoucherType::KhataOut => "khata_out",
            VoucherType::KhataIn => "khata_in",
        }
    }

    /// Reads the stored form.
    pub fn parse(text: &str) -> Option<VoucherType> {
        [
            VoucherType::Receipt,
            VoucherType::Payment,
            VoucherType::Advance,
            VoucherType::ShopExpense,
            VoucherType::PersonalExpense,
            VoucherType::PersonalReturn,
            VoucherType::MoneyLent,
            VoucherType::MoneyLentReturn,
            VoucherType::General,
            VoucherType::CapitalIn,
            VoucherType::CapitalOut,
            VoucherType::KhataOut,
            VoucherType::KhataIn,
        ]
        .into_iter()
        .find(|t| t.as_str() == text)
    }
}

/// How the money moves (PRD 15.1 "ذریعہ").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum VoucherMode {
    /// نقد: cash in hand (روکڑ).
    Cash,
    /// بینک: a bank account.
    Bank,
    /// چیک: a cheque on a bank account, posted to the bank at once (PRD A30).
    Cheque,
}

impl VoucherMode {
    /// The stored form.
    pub const fn as_str(self) -> &'static str {
        match self {
            VoucherMode::Cash => "cash",
            VoucherMode::Bank => "bank",
            VoucherMode::Cheque => "cheque",
        }
    }

    /// Reads the stored form (`salary` is not a mode of an advance).
    pub fn parse(text: &str) -> Option<VoucherMode> {
        match text {
            "cash" => Some(VoucherMode::Cash),
            "bank" => Some(VoucherMode::Bank),
            "cheque" => Some(VoucherMode::Cheque),
            _ => None,
        }
    }
}

/// The payment fields that no longer exist (PRD 15.1, v1.6: all money is روکڑ, one cash account,
/// no bank and no cheque). A voucher input still has a place for them only so an old client that
/// sends one is told, with a field error at the name it sent, instead of being posted to the bank:
/// `ERR_FIELD_NOT_ALLOWED`. They are not in the generated TypeScript.
///
/// ```
/// use mandi_core::vouchers::RemovedPaymentFields;
/// let sent: RemovedPaymentFields =
///     serde_json::from_str(r#"{"mode":"cash","cheque_no":"","bank_account_id":null}"#).unwrap();
/// assert_eq!(sent.names_sent(), vec!["mode"]);
/// ```
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RemovedPaymentFields {
    /// The old mode (`cash`, `bank` or `cheque`). Any value is refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<serde_json::Value>,
    /// The old bank account. Any value but null is refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank_account_id: Option<serde_json::Value>,
    /// The old cheque number. Refused unless it is null or empty text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cheque_no: Option<serde_json::Value>,
    /// The old cheque date. Refused unless it is null or empty text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cheque_date: Option<serde_json::Value>,
}

impl RemovedPaymentFields {
    /// The names of the removed fields that carry a value, in the order `mode`, `bank_account_id`,
    /// `cheque_no`, `cheque_date`. An empty text for a cheque number or date names no cheque
    /// (the old screens always sent them), so it is not counted.
    pub fn names_sent(&self) -> Vec<&'static str> {
        let blank = |v: &Option<serde_json::Value>| match v {
            None | Some(serde_json::Value::Null) => true,
            Some(serde_json::Value::String(text)) => text.trim().is_empty(),
            Some(_) => false,
        };
        let mut names = Vec::new();
        if !matches!(self.mode, None | Some(serde_json::Value::Null)) {
            names.push("mode");
        }
        if !matches!(self.bank_account_id, None | Some(serde_json::Value::Null)) {
            names.push("bank_account_id");
        }
        if !blank(&self.cheque_no) {
            names.push("cheque_no");
        }
        if !blank(&self.cheque_date) {
            names.push("cheque_date");
        }
        names
    }
}

/// A پیشگی voucher as typed (PRD 15.1, 15.4): money given to a seller before his goods are sold.
/// All values are text; the backend checks every one.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct AdvanceInput {
    /// The day, `DD-MM-YYYY` or a shortcut. Must be an open day, not after today (PRD FR-6.6).
    pub date: String,
    /// The account that is given the advance: a seller, or a buyer (PRD 15.4, FR-15.11, v1.51: a
    /// buyer's advance is saved as cash lent to him, a payment voucher). The name is kept so the
    /// contract of the seller advance does not change.
    #[ts(type = "number")]
    pub seller_account_id: i64,
    /// Whole rupees, more than 0.
    pub amount: String,
    /// The payment mode, bank and cheque fields were taken out in v1.6: all money is روکڑ
    /// (PRD 15.1). An old client that still sends one gets `ERR_FIELD_NOT_ALLOWED` at its name
    /// and nothing is posted. Not in the generated TypeScript.
    #[serde(flatten)]
    #[ts(skip)]
    pub removed: RemovedPaymentFields,
    /// The goods or season he is expected to send (PRD 15.4). Empty if none.
    pub expected_goods: String,
    /// A note, up to 500 characters. Empty if none.
    pub narration: String,
    /// True after the user said yes to "کیا یہ اندراج درست ہے؟". Needed only when the advance
    /// takes روکڑ below 0 (PRD FR-6.7); without it the save is refused with
    /// `ERR_CASH_BELOW_ZERO_NOT_CONFIRMED` and nothing is written.
    #[serde(default)]
    pub confirm_cash_below_zero: bool,
    /// The tick "پچھلے بقایا سے کاٹیں" (take it off what we owe him), for a seller only (plan 110,
    /// PRD FR-15.4). False (the default): an open advance, shown on its own; what the shop owes him
    /// does not change. True: it is taken off what the shop owes him, exactly like an ادائیگی, and
    /// it is not an open advance. A پیشگی to a buyer always takes off what the shop owes him first,
    /// so the tick is refused on a buyer (`ERR_FORMAT_INVALID` at `take_off_balance`).
    #[serde(default)]
    pub take_off_balance: bool,
    /// Why, when the account is a buyer: a پیشگی to a buyer is cash lent to him and is saved as a
    /// payment to him (PRD 15.4, FR-15.11, v1.51) marked `entered_as` `advance`. Optional (v1.60).
    /// Ignored for a seller. Missing or empty means none.
    #[serde(default)]
    #[ts(optional)]
    pub reason: Option<String>,
}

/// A voucher saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct VoucherSaved {
    /// Row id.
    #[ts(type = "number")]
    pub voucher_id: i64,
    /// The kind.
    pub voucher_type: VoucherType,
    /// The number in its series, given at save and never used again.
    #[ts(type = "number")]
    pub number: i64,
    /// The journal entry of the posting.
    #[ts(type = "number")]
    pub entry_id: i64,
    /// The seller's balance after this voucher.
    pub new_balance: Balance,
}

/// Several پیشگی vouchers in the running list (PRD FR-15.1).
#[derive(Debug, Clone, Deserialize, TS)]
pub struct AdvancesInput {
    /// The lines, in the order of the list.
    pub lines: Vec<AdvanceInput>,
}

/// One line of the running list, checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct AdvancePreviewRow {
    /// The seller, or null if the id is wrong.
    pub account: Option<RecordRef>,
    /// What is wrong with the line (field paths `lines[i].<field>`). Empty if nothing.
    pub errors: Vec<LineError>,
    /// The amount, 0 if it could not be read.
    #[ts(type = "Paisa")]
    pub amount_paisa: Paisa,
    /// The seller's balance before this line, counting the lines above it for the same seller.
    pub current_balance: Balance,
    /// The seller's balance after this line.
    pub new_balance: Balance,
}

/// The running list checked, nothing saved (the same function as the save, Code Standards B5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct AdvancesPreview {
    /// One row per line.
    pub rows: Vec<AdvancePreviewRow>,
    /// The total of the lines that have no error.
    #[ts(type = "Paisa")]
    pub total_paisa: Paisa,
}

/// The result of one line when the list is saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct AdvanceRowResult {
    /// The voucher, if the line was saved.
    pub saved: Option<VoucherSaved>,
    /// Why it was not saved (field paths `lines[i].<field>`). Empty if it was.
    pub errors: Vec<LineError>,
}

/// The list saved. Each voucher is its own posting event and its own transaction (PRD FR-15.1),
/// so a line that fails does not stop the others.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct AdvancesSaved {
    /// One result per line, in the order sent.
    pub rows: Vec<AdvanceRowResult>,
    /// The total of the lines that were saved.
    #[ts(type = "Paisa")]
    pub saved_paisa: Paisa,
}

/// The vouchers of a kind in a date range.
#[derive(Debug, Clone, Deserialize, Serialize, TS)]
pub struct VouchersListInput {
    /// The kind, or null for all.
    #[serde(default)]
    pub voucher_type: Option<VoucherType>,
    /// Several kinds in one list, for example `money_lent` and `money_lent_return` (plan 100 F).
    /// When given and not empty it is used instead of `voucher_type`.
    #[serde(default)]
    #[ts(optional)]
    pub voucher_types: Option<Vec<VoucherType>>,
    /// From this day, `DD-MM-YYYY`, or empty for the start.
    pub from: String,
    /// To this day, `DD-MM-YYYY`, or empty for no end.
    pub to: String,
    /// Only this account.
    #[serde(default)]
    #[ts(type = "number | null")]
    pub account_id: Option<i64>,
    /// How many rows to skip. 0 for the first page (PRD FR-19.11).
    #[serde(default)]
    pub offset: u32,
    /// How many rows to return. 0 gives a page of 100 (Code Standards B31).
    #[serde(default)]
    pub limit: u32,
    /// True to list the cancelled vouchers too. False (the default) leaves them out of the rows,
    /// the count and the total (plan 38 R5).
    #[serde(default)]
    pub show_finished: bool,
    /// Only vouchers whose number, narration or account (code or name) holds this text.
    #[serde(default)]
    pub search: Option<String>,
    /// The column to sort the whole filter by: `number`, `entry_date`, `voucher_type`,
    /// `amount_paisa`, `status` or `account`. Null is by day and number (plan 38 R4).
    #[serde(default)]
    pub sort: Option<SortInput>,
    /// True to give the subtotal of each month in `months`. Used only in date order.
    #[serde(default)]
    pub group_by_month: bool,
    /// True for the پیشگی list (PRD FR-15.11, v1.51): with `voucher_type` `advance`, the rows are
    /// the advances and also the payments to a buyer (cash lent), because a buyer's advance is saved
    /// as that payment. Missing or false lists exactly the vouchers of the type. Ignored for any
    /// other type.
    #[serde(default)]
    #[ts(optional)]
    pub advance_view: Option<bool>,
    /// True for the دکان خرچہ list of the خرچہ screen (PRD FR-16.15, v1.62): with `voucher_type`
    /// `shop_expense`, the rows also hold the payments on a payable khata (control 0201), marked by
    /// their `voucher_type` `payment`. `totals.total_paisa` and the month subtotals stay the shop
    /// expenses only; `totals.khata_payments_paisa` is the sum of those payments. Ignored for any
    /// other type.
    #[serde(default)]
    #[ts(optional)]
    pub khata_payments: Option<bool>,
}

/// Input of `vouchers_list_print_data` (plan 112, PRD FR-19.10): the list on screen, with the days
/// to print, and the print language. Every voucher of the filter is printed: `list.offset`,
/// `list.limit` and `list.group_by_month` are not used.
#[derive(Debug, Clone, Deserialize, Serialize, TS)]
pub struct VouchersListPrintInput {
    /// The filter and the order of the list.
    pub list: VouchersListInput,
    /// The print language (PRD FR-7.36).
    pub language: crate::auth::Language,
    /// The paper; A4 when missing.
    #[serde(default)]
    pub paper: Option<crate::printing::Paper>,
}

/// One page of vouchers with the totals over the whole filter (PRD FR-15.1, FR-19.11, B31).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct VouchersList {
    /// This page, by day and number unless a sort was asked. Cancelled ones are left out unless
    /// `show_finished` is true; then they are in the list, marked by `status`.
    pub rows: Vec<VoucherRow>,
    /// How many vouchers match the filter (cancelled ones only when `show_finished` is true).
    #[ts(type = "number")]
    pub total_count: i64,
    /// The totals over every matching voucher, never over the page.
    pub totals: VouchersTotals,
    /// The count and subtotals of each month of the whole filter, oldest first, when asked with
    /// `group_by_month` and the list is in date order. Figures: `count` is the vouchers,
    /// `cancelled_count` and `total_paisa` as in `totals` (money only for one type).
    pub months: Vec<MonthSubtotal>,
}

/// Input of `vouchers_payable_khatas` (PRD FR-16.15).
#[derive(Debug, Clone, Default, Deserialize, TS)]
pub struct PayableKhatasInput {
    /// What is typed in the خرچہ مد box, matched like a master search (FR-7.40). Empty gives all.
    #[serde(default)]
    pub text: String,
}

/// One payable khata the خرچہ screen can pay (PRD FR-16.15): an account of the payables control
/// 0201 (کرایہ, مزدوری, منشیانہ, کرایہ سٹور).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct PayableKhata {
    /// The account, to send as `account_id` of the payment (`vouchers_save_payment`).
    #[ts(type = "number")]
    pub account_id: i64,
    /// Its code, for example `02010002`.
    pub code: String,
    /// Urdu name.
    pub name_ur: String,
    /// English name.
    pub name_en: String,
    /// What it owes: its جمع balance. A بنام side means it was paid above what it owed.
    pub owes: crate::accounts::Balance,
}

/// The payable khatas that match, in code order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct PayableKhatas {
    /// The khatas. The screen shows them under the expense heads, each marked ادائیگی.
    pub rows: Vec<PayableKhata>,
}

/// The totals of the voucher list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct VouchersTotals {
    /// How many of the vouchers that match the other filters are cancelled, shown or hidden, so
    /// the screen can say "3 cancelled hidden".
    #[ts(type = "number")]
    pub cancelled_count: i64,
    /// The total of the saved vouchers, cancelled ones left out. Null when the list is of all
    /// types: receipts bring money in and payments and advances send it out, so one sum of them
    /// means nothing.
    #[ts(type = "Paisa | null")]
    pub total_paisa: Option<Paisa>,
    /// The saved payments on payable khatas in the list (`khata_payments`, PRD FR-16.15). Not part
    /// of `total_paisa`, because they are not a shop expense. Null for every other list.
    #[ts(type = "Paisa | null")]
    pub khata_payments_paisa: Option<Paisa>,
}

/// How a voucher was typed, when that differs from what it posts as (PRD FR-15.11 v1.60).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum VoucherEnteredAs {
    /// A پیشگی to a buyer, saved as cash lent (a payment).
    Advance,
}

impl VoucherEnteredAs {
    /// The stored form in `vouchers.entered_as`.
    pub const fn as_str(self) -> &'static str {
        match self {
            VoucherEnteredAs::Advance => "advance",
        }
    }

    /// Reads [`VoucherEnteredAs::as_str`] back.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "advance" => Some(VoucherEnteredAs::Advance),
            _ => None,
        }
    }
}

/// A voucher in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct VoucherRow {
    /// Row id.
    #[ts(type = "number")]
    pub id: i64,
    /// The kind.
    pub voucher_type: VoucherType,
    /// `advance` for a payment to a buyer that was typed as a پیشگی (PRD FR-15.11 v1.60): the
    /// screens and the پیشگی list name it پیشگی; its number is still in the ادائیگی series and its
    /// posting is the payment's. Null for every other voucher.
    pub entered_as: Option<VoucherEnteredAs>,
    /// The number in its series.
    #[ts(type = "number")]
    pub number: i64,
    /// The day, `YYYY-MM-DD`.
    pub entry_date: String,
    /// The account, if any.
    pub account: Option<RecordRef>,
    /// What kind of account it is: `seller` or `buyer` when it is a party of that side, `other` for
    /// any other account, absent when the voucher has no account. The پیشگی list shows a buyer's
    /// cash lent (a payment voucher) next to the advances and tells them apart by this (PRD
    /// FR-15.11, v1.51).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub account_type: Option<AccountType>,
    /// The amount.
    #[ts(type = "Paisa")]
    pub amount_paisa: Paisa,
    /// How the money moved.
    pub mode: VoucherMode,
    /// The bank account, if any (its bank name and number are in the masters).
    #[ts(type = "number | null")]
    pub bank_account_id: Option<i64>,
    /// The cheque number. Empty if none.
    pub cheque_no: String,
    /// The cheque date, `YYYY-MM-DD`, or null.
    pub cheque_date: Option<String>,
    /// A seller's پیشگی only: its tick "پچھلے بقایا سے کاٹیں" (plan 110). True: it was taken off what
    /// the shop owes him; false: it is an open advance. Absent for every other voucher.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub take_off_balance: Option<bool>,
    /// The expected goods of an advance. Empty if none.
    pub expected_goods: String,
    /// The note. Empty if none.
    pub narration: String,
    /// `saved` or `cancelled`.
    pub status: String,
    /// The `version` of the row, to send back with an edit or a cancel.
    #[ts(type = "number")]
    pub version: i64,
    /// The collector of a وصولی (a staff member), if any.
    #[ts(type = "number | null")]
    pub collector_staff_id: Option<i64>,
    /// Why, for a payment to a buyer. Empty if none.
    pub reason: String,
    /// Why it was cancelled. Empty if it was not.
    pub cancel_reason: String,
    /// The journal entry of the live posting. For a cancelled voucher, its last posting.
    #[ts(type = "number | null")]
    pub entry_id: Option<i64>,
    /// What the Edit and Cancel buttons may do, why not, whether a reopen is needed and the edit
    /// stamp (PRD FR-7.70, FR-7.71). Flattened: the row has `can_edit`, `can_cancel`,
    /// `locked_reason`, `needs_reopen` and `edited` as its own fields.
    #[serde(flatten)]
    #[ts(flatten)]
    pub flags: crate::edit::EntryFlags,
}

/// Ask for a seller's advances (PRD FR-7.60).
#[derive(Debug, Clone, Deserialize, TS)]
pub struct AssistAdvancesInput {
    /// The seller.
    #[ts(type = "number")]
    pub seller_id: i64,
}

/// One advance that is not yet fully adjusted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct OpenAdvance {
    /// `voucher` for a پیشگی voucher, `opening` for an opening debit marked as an advance, `bikri`
    /// for the پیشگی typed on a lot of a بکری (PRD FR-12.52 v1.57).
    pub source: String,
    /// The voucher number, for source `voucher`.
    #[ts(type = "number | null")]
    pub voucher_number: Option<i64>,
    /// The day, `YYYY-MM-DD`.
    pub entry_date: String,
    /// What was given.
    #[ts(type = "Paisa")]
    pub given_paisa: Paisa,
    /// What has been adjusted against it so far.
    #[ts(type = "Paisa")]
    pub adjusted_paisa: Paisa,
    /// Given less adjusted. More than 0.
    #[ts(type = "Paisa")]
    pub open_paisa: Paisa,
}

/// The last advance given to a seller: a پیشگی voucher or the پیشگی typed on a lot (PRD FR-7.60,
/// FR-12.52 v1.57).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct LastAdvance {
    /// The day, `YYYY-MM-DD`.
    pub entry_date: String,
    /// The amount.
    #[ts(type = "Paisa")]
    pub amount_paisa: Paisa,
    /// The voucher number; null for the پیشگی typed on a lot (then `bikri_number` is set).
    #[ts(type = "number | null")]
    pub voucher_number: Option<i64>,
    /// The بکری number of a پیشگی typed on a lot (PRD FR-12.52 v1.57); null for a voucher.
    #[ts(type = "number | null")]
    pub bikri_number: Option<i64>,
}

/// A seller's advances for the card in the پیشگی screen (PRD FR-7.60). Read only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct AdvancesInfo {
    /// One page of the open advances, oldest first (plan 76 point 8: the page is chosen with
    /// `offset` and `limit`; the first page holds the oldest).
    pub open: Vec<OpenAdvance>,
    /// How many open advances he has in all.
    #[ts(type = "number")]
    pub total_count: i64,
    /// True if there are more open advances after this page.
    pub truncated: bool,
    /// Their total over all of them, not only the page: given less adjusted. It is the working of
    /// the listed rows, not what the card shows as پیشگی باقی.
    #[ts(type = "Paisa")]
    pub open_paisa: Paisa,
    /// Equal to `open_paisa` since plan 110 (nothing is netted), and to the party card's
    /// `advance_open`.
    #[ts(type = "Paisa")]
    pub uncovered_paisa: Paisa,
    /// Always null since plan 110.
    #[ts(type = "Paisa | null")]
    pub advance_covered: Option<Paisa>,
    /// The last پیشگی voucher, or null if there is none.
    pub last: Option<LastAdvance>,
}

// ---- Day close and reopen (PRD FR-21.1, FR-21.2) ----

/// What closing the days up to a day would do.
#[derive(Debug, Clone, Deserialize, TS)]
pub struct DayClosePreviewInput {
    /// The last day to close, `DD-MM-YYYY`, or empty for the oldest open day.
    pub up_to: String,
}

/// The summary shown before a day is closed (PRD FR-21.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct DayClosePreview {
    /// The first day that would be closed, `YYYY-MM-DD`.
    pub from_date: String,
    /// The last day that would be closed, `YYYY-MM-DD`.
    pub up_to: String,
    /// How many days that is.
    pub days: u32,
    /// The debit total of the trial balance up to the last day.
    #[ts(type = "Paisa")]
    pub trial_dr_paisa: Paisa,
    /// The credit total of the trial balance up to the last day.
    #[ts(type = "Paisa")]
    pub trial_cr_paisa: Paisa,
    /// Debit less credit. It must be zero for the day to close.
    pub trial_difference: Balance,
    /// Cash in hand (روکڑ) at the end of the last day.
    pub cash_in_hand: Balance,
    /// How many journal entries are dated in these days.
    #[ts(type = "number")]
    pub entries: i64,
    /// The full summary of the days that would be closed (PRD FR-21.1, 4.9).
    pub summary: DayCloseSummary,
}

/// One partner's share of the days that would be closed (PRD FR-21.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct DayClosePartner {
    /// The partner. `code` is empty.
    pub partner: RecordRef,
    /// His income share (commission, لاگا, فون, ریٹ فرق).
    #[ts(type = "Paisa")]
    pub income_paisa: Paisa,
    /// His expense share as a positive number.
    #[ts(type = "Paisa")]
    pub expense_paisa: Paisa,
    /// Income less expense (PRD C12).
    #[ts(type = "Paisa")]
    pub profit_paisa: Paisa,
}

/// What the days to close came to (PRD FR-21.1, the values of PRD 4.9). Every number comes from
/// stored records. For the worked day 10-10-26: 2 بکری, خام 41,400, commission 5,448, shared
/// income 5,488, shares 996 / 746 / 746, no lots left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct DayCloseSummary {
    /// How many بکری were saved in these days (cancelled ones left out).
    #[ts(type = "number")]
    pub bikri_count: i64,
    /// Σ خام بکری.
    #[ts(type = "Paisa")]
    pub gross_paisa: Paisa,
    /// Seller commission + buyer commission + لاگا.
    #[ts(type = "Paisa")]
    pub commission_paisa: Paisa,
    /// Shared income: commission + لاگا + فون + ریٹ فرق.
    #[ts(type = "Paisa")]
    pub shared_income_paisa: Paisa,
    /// Each active partner's share, in the order the partners were created.
    pub partners: Vec<DayClosePartner>,
    /// Lots with a balance left in باقی مال at the end of the last day.
    #[ts(type = "number")]
    pub open_lots: i64,
    /// Their نگ.
    #[ts(type = "number")]
    pub open_qty: i64,
    /// True while the partner section is locked (PRD FR-17.11): the partner figures of this answer
    /// are left out (empty lists, zero amounts) and the screen shows "کوڈ درج کریں" in their place.
    pub partners_locked: bool,
}

impl DayCloseSummary {
    /// Leaves out what is behind the partner code (PRD FR-17.11): each partner's share of the days.
    pub fn hide_partners(&mut self) {
        self.partners.clear();
        self.partners_locked = true;
    }
}

impl DayCloseSummary {
    /// The summary of no days at all: every number 0 and no partners.
    pub fn empty() -> DayCloseSummary {
        DayCloseSummary {
            bikri_count: 0,
            gross_paisa: Paisa::ZERO,
            commission_paisa: Paisa::ZERO,
            shared_income_paisa: Paisa::ZERO,
            partners: Vec::new(),
            open_lots: 0,
            open_qty: 0,
            partners_locked: false,
        }
    }
}

/// Close the days up to a day.
#[derive(Debug, Clone, Deserialize, TS)]
pub struct DayCloseInput {
    /// The last day to close, `DD-MM-YYYY`, or empty for the oldest open day.
    pub up_to: String,
}

/// Reopen a day and every later day (PRD FR-21.2).
#[derive(Debug, Clone, Deserialize, TS)]
pub struct DayReopenInput {
    /// The first day to reopen, `DD-MM-YYYY`. It and every later day become open.
    pub date: String,
    /// Why. Required.
    pub reason: String,
    /// The Owner's sign (دستخط): only his sign opens the day (PRD FR-21.2, FR-21.4, plan 80 Q-R2-2).
    /// Required; compared after trimming, ignoring case. Left out of a request, it is empty and
    /// refused.
    #[serde(default)]
    pub sign: String,
}
