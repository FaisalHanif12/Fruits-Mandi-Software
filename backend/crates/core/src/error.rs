//! Error codes and field errors shared by every crate (Code Standards 4.3, plan 02 Section 4.6).
//!
//! The backend sends codes, never text. The frontend turns each code into a message in the
//! app language through `errors.ftl` (CLAUDE.md rule 7). This is the one list of codes:
//! the app re-exports it and ts-rs exports it to `frontend/src/bindings/ErrorCode.ts`.
//!
//! Example: the qty cell of the third sale line holds `"abc"`. The command returns
//! `FieldError { code: ErrNotANumber, field: "lots[0].sales[2].qty", values: {} }`.

use std::collections::BTreeMap;

use serde::Serialize;
use ts_rs::TS;

/// Every error code the backend can send. Serialised as `ERR_` + SCREAMING_SNAKE_CASE.
/// Each code needs a message in `frontend/src/i18n/{ur,en}/errors.ftl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    /// The command exists in the contract but is not built yet (task T1 stubs).
    ErrNotImplemented,
    /// Something failed inside the backend that the user cannot fix by changing input.
    ErrInternal,
    /// Not enough free disk space to save safely. Nothing was written (NFR-REL-10).
    ErrDiskFull,
    /// The data file failed its start-up check, so saving is stopped (NFR-REL-7).
    ErrDataCheckFailed,
    /// A database upgrade failed. The data was put back from the copy taken before it (NFR-REL-13).
    ErrMigrationFailed,
    /// The data file is busy with another write and did not free up in time.
    ErrDbBusy,
    /// First-run setup was asked for, but a user already exists (plan 04).
    ErrAlreadySetUp,
    /// A password shorter than 6 characters (NFR-SEC-1). Values: `min`.
    ErrPasswordTooShort,
    /// The password and its repeat differ.
    ErrPasswordsDiffer,
    /// A user name that is not 3 to 32 of `a-z 0-9 . _ -`.
    ErrUsernameInvalid,
    /// Wrong user name or password (the same code for an unknown name). Values: `tries_left`.
    ErrWrongPassword,
    /// Too many wrong tries; sign-in waits (PRD FR-8.2). Values: `seconds` left.
    ErrLockedWait,
    /// The user was made inactive by the Owner.
    ErrUserInactive,
    /// The recovery code, or the user name it belongs to, is wrong (counts as a wrong try).
    ErrRecoveryCodeWrong,
    /// Someone is already signed in, so a second sign-in is refused (PRD FR-2.3).
    ErrAlreadySignedIn,
    /// The session is not locked, so there is nothing to unlock.
    ErrNotLocked,
    /// A setting outside its allowed range, for example idle lock 0 or 500 minutes.
    ErrOutOfRange,
    /// The command needs a signed-in user.
    ErrNotLoggedIn,
    /// The session is locked (idle lock). Unlock with the password first (PRD FR-8.4).
    ErrSessionLocked,
    /// The record asked for does not exist.
    ErrNotFound,
    /// A required field is empty.
    ErrRequired,
    /// The text is not a number, or not a simple sum such as `20+25` (PRD FR-7.48).
    ErrNotANumber,
    /// Money or a rate was typed with a decimal point (PRD Section 22, E31).
    ErrDecimalsNotAllowed,
    /// A negative value, or a simple sum below 0 (PRD E42).
    ErrNegativeNotAllowed,
    /// Money above 10,00,00,00,000 rupees. Values: `max` (rupees).
    ErrAmountTooLarge,
    /// A rate, quantity or weight of 0 (PRD E24).
    ErrMustBeMoreThanZero,
    /// A percent with more than 2 decimals, or a weight with more than 3. Values: `max` (decimals).
    ErrTooManyDecimals,
    /// A percent above 100.
    #[serde(rename = "ERR_PERCENT_OVER_100")]
    ErrPercentOver100,
    /// A quantity above 1,000,000 نگ. Values: `max`.
    ErrQtyTooLarge,
    /// A quantity (نگ) with decimals, for example `2.5`. Money uses `ErrDecimalsNotAllowed`.
    ErrQtyNotWhole,
    /// A weight above 100,000 kg. Values: `max` (kg).
    ErrWeightTooLarge,
    /// Not a real date, or not in a form the date field takes (PRD FR-7.19).
    ErrDateInvalid,
    /// The date is on or before the "closed up to" date (PRD FR-6.6). Values: `closed_up_to`.
    /// On `opening_date` of an account (PRD FR-10.11, plan 44) the dates are `DD-MM-YYYY` and it
    /// also carries `today` and `today_open` (1 when today is an open day, else 0), so the form can
    /// offer "use today", or "save without the opening", or "reopen the day".
    ErrDateClosed,
    /// The date is after today (PRD FR-6.6). Values: `today`.
    ErrDateInFuture,
    /// An account code that is not 1 to 4 digits (short code) or 8 or 9 digits (full code).
    ErrCodeInvalid,
    /// The Urdu name has a Latin letter or a character that is not allowed (PRD FR-7.28).
    ErrNameUrScript,
    /// The English name has an Urdu letter or a character that is not allowed (PRD FR-7.28).
    ErrNameEnScript,
    /// A name longer than 100 characters. Values: `max`.
    ErrNameTooLong,
    /// A phone number that is not `03XXXXXXXXX` or `03XX-XXXXXXX`.
    ErrPhoneInvalid,
    /// Free text longer than 500 characters. Values: `max`.
    ErrTextTooLong,
    /// Text with control characters (for example a tab or a line break in a name).
    ErrControlChars,
    /// A money total grew past what the app can hold (Code Standards M7).
    ErrOverflow,
    /// A code that is already used by another record of the same list (plan 06).
    ErrCodeTaken,
    /// The record was changed by someone else since the screen read it. Open it again (plan 06).
    ErrVersionChanged,
    /// No free code is left: the 10-digit codes of a master list, or the serials 1 to 8999 of an
    /// account series (PRD FR-10.3, E29). For an account series, `values.control` is the control
    /// code.
    ErrSeriesFull,
    /// A journal entry whose debits do not equal its credits was refused; nothing was saved
    /// (PRD FR-6.2). This is a bug signal, not the user's mistake.
    ErrJournalUnbalanced,
    /// A code in the reserved series: serial 0000 or 9000 to 9999 belong to system accounts
    /// (PRD FR-10.3).
    ErrCodeReserved,
    /// An opening with both a debit and a credit (PRD FR-10.9). Only one side is allowed.
    ErrOpeningBothSides,
    /// "Opening is an advance" on an account that is not a seller, or on an opening without a
    /// debit (PRD FR-15.8).
    ErrAdvanceNotSeller,
    /// This account cannot take an opening balance: an income or shop expense account (it would
    /// need partner share rows, PRD FR-6.5), ابتدائی فرق itself, or a چکتا کھاتہ account (it holds
    /// no balance). Waiting for Umar's decision.
    ErrOpeningNotAllowed,
    /// The account is not a seller (a پیشگی goes to a seller only), or is the old closed account.
    ErrNotASeller,
    /// The account is hidden from pickers, so a new posting cannot use it (PRD FR-10.2).
    ErrAccountInactive,
    /// A reason is required (reopening a day, PRD FR-21.2).
    ErrReasonRequired,
    /// The trial balance does not balance, so the day cannot be closed (NFR-REL-8).
    ErrTrialNotBalanced,
    /// The day is not closed, so there is nothing to reopen.
    ErrDayNotClosed,
    /// Every day up to today is already closed, so there is no open day to close.
    ErrNothingToClose,
    /// The month was closed (PRD FR-17.6); its month close must be reversed first.
    ErrMonthClosed,
    /// A rule that PRD 11.2 or 11.3 does not allow: a method the charge does not have, a charge
    /// the side does not have, a party on the wrong side, or a group together with a party or an
    /// item. The field says which part.
    ErrRuleNotAllowed,
    /// The last day of a rule is before its first day.
    ErrDateRange,
    /// A value that is not in the right form, for example a code with letters or a choice that
    /// is not offered (plan 06).
    ErrFormatInvalid,
    /// A name holds a word that only the spelling rules could have made and the user has not
    /// confirmed it (PRD FR-7.66, E49). Values: `words` (the words, separated by one space).
    ErrSpellingUnconfirmed,
    /// Active partner shares do not total 100% on the posting date (PRD FR-17.1, E9).
    #[serde(rename = "ERR_SHARES_NOT_100")]
    ErrSharesNot100,
    /// One line of a journal entry, or the total of the entry, is above what one entry may hold
    /// (10^12 rupees). A single typed amount is held to a lower limit by `ErrAmountTooLarge`, so
    /// this means the amounts of several lines add up past the limit. Values: `max` (rupees).
    ErrEntryTooLarge,
    /// A system account (روکڑ, ابتدائی فرق, commission income, نقدی منڈی, the چکتا کھاتہ
    /// accounts ...) cannot be made inactive: the app posts to it by itself (PRD FR-10.4).
    /// Field `id`. The Active box of such an account is shown ticked and cannot be changed.
    ErrSystemAccount,
    /// A share change dated before today (PRD FR-17.2, E18, A31). Values: `today`.
    ErrShareBackdated,
    /// A partner who has a share today or later cannot be made inactive (PRD FR-17.1).
    ErrPartnerHasShare,
    /// A set of shares must name every active partner exactly once (PRD FR-17.1). Field `shares`.
    ErrPartnerNotListed,
    /// The firm has the most partners it can have (NFR-SCL-5). Values: `max`.
    ErrTooManyPartners,
    /// Sold quantity of a lot is more than the quantity received (PRD FR-12.6). Field
    /// `lots[i].sales[j].qty`. Values: `available` (نگ left for this line).
    ErrQtyExceedsLot,
    /// A sale in another shop (a garden's or a trip's) is for more نگ than the line has set aside for
    /// another shop (PRD FR-12.41, v1.52, plan 90). The goods are never taken from our shop's part.
    /// Field `qty`. Values: `remaining` (نگ left for another shop on that line).
    ErrQtyExceedsOtherShop,
    /// A commission or لاگا was typed on a line while the Owner has switched typing off
    /// (PRD FR-11.10). Field `lots[i].sales[j].seller_comm`, `buyer_comm` or `laga`.
    ErrOverrideNotAllowed,
    /// A credit sale takes a buyer over his credit limit (PRD FR-12.4). An error when the Owner's
    /// setting is "block", a warning otherwise. Values: `limit_paisa`, `would_owe_paisa`.
    ErrCreditLimitExceeded,
    /// A lot has no seller (PRD FR-12.3). Field `lots[i].seller_account_id`.
    ErrSellerRequired,
    /// A sale line has no buyer (PRD FR-12.4). Field `lots[i].sales[j].buyer_account_id`.
    ErrBuyerRequired,
    /// A چکتا line needs the buyer's name (PRD FR-13.2, FR-12.5). His phone is optional. Field
    /// `lots[i].sales[j].chukta.name_ur` or `...chukta.name_en`; also `name_ur` or `name_en` of
    /// `chukta_add`.
    ErrChuktaNameRequired,
    /// A بکری with no lot (PRD FR-12.8 check 1). Field `lots`.
    ErrNoLots,
    /// A بکری with no sale line (PRD FR-12.8 check 1). Field `lots`.
    ErrNoSaleLines,
    /// An item sold by weight needs a weight (PRD E23). Field `lots[i].weight_received` or
    /// `lots[i].sales[j].weight`.
    ErrWeightRequired,
    /// The entry would take cash in hand below 0 and the user did not confirm (PRD FR-6.7).
    /// Shared by every cash-out save. Values: `cash_after_paisa`.
    ErrCashBelowZeroNotConfirmed,
    /// The account is not a buyer (a sale line goes to a buyer, the نقدی منڈی or the
    /// چکتا کھاتہ account). Field `lots[i].sales[j].buyer_account_id`.
    ErrNotABuyer,
    /// Money paid on the spot is more than the line's buyer total (PRD FR-12.44, v1.32). Field
    /// `lots[i].sales[j].paid`. Values: `max` (whole rupees, the buyer total).
    ErrPaidExceedsTotal,
    /// A seller is paid on the spot more than today's credit of his lots plus what the shop owed
    /// him, and the user did not confirm (PRD FR-12.23 v1.53, plan 91). The save is refused unless
    /// `confirm_cash_below_zero` is true, like the cash question (PRD FR-6.7). Field
    /// `sellers[k].paid` (the place of the seller in `BikriPreview::sellers`). Values:
    /// `credit_paisa`, `limit_paisa`, `paid_paisa`.
    ErrSellerPaidAboveToday,
    /// Warning only: a lot is not fully sold (PRD FR-12.8 check 4). Values: `left` (نگ). Field
    /// `lots[i].qty_received`.
    ErrQtyLeftUnsold,
    /// Warning only: a lot's net is below 0, so the seller owes the firm (PRD FR-12.7). Values:
    /// `net_paisa`. Field `lots[i].seller_account_id`.
    ErrLotNetNegative,
    /// Warning only: a rate is far from the item's average of the last 7 days (PRD FR-7.55, E8).
    /// Values: `average_paisa`, `percent`. Field `lots[i].sales[j].seller_rate`.
    ErrRateFarFromAverage,
    /// A draft payload that is not valid JSON, or is over 1 MB (PRD FR-12.10, NFR-REL-2). Field
    /// `payload_json`. Values: `max_bytes`.
    ErrDraftInvalid,
    /// Printing and saving a PDF need Windows (WebView2). On any other computer the screen
    /// offers the PDF preview in the app instead (plan 14, the Mac phase).
    ErrPrintWindowsOnly,
    /// The printer in Settings, or the default printer, was not found or is offline (plan 14).
    /// Values: `printer` (the name looked for, empty for the default printer).
    ErrPrinterNotFound,
    /// The print or the PDF failed after it started: the page did not get ready, or the print
    /// system refused the job. The cause is in the log with the reference number (plan 14).
    ErrPrintFailed,
    /// A seller's receipt (or a return of money lent) is more than what is open to return: his
    /// open advances plus what he owes the firm beyond them (PRD FR-15.12). Values: `open_paisa`.
    ErrReturnExceedsOpen,
    /// The voucher was cancelled, so it cannot be edited or cancelled again (PRD FR-15.3).
    ErrVoucherCancelled,
    /// Warning only: a payment is more than the seller's open payable, so the extra shows as the
    /// seller owing the firm (PRD FR-15.7). Values: `payable_paisa`, `over_paisa`. Field `amount`.
    ErrPaymentAbovePayable,
    /// The بکری was cancelled, so it cannot be edited, cancelled again, sold from or written off
    /// (PRD FR-12.22). Field `id` or `entry_id` or `lot_id`.
    ErrBikriCancelled,
    /// The lot asked for does not exist, or does not belong to a بکری that can be sold from.
    /// Field `lot_id`.
    ErrLotNotFound,
    /// A later sale of a lot that has nothing left to sell (PRD FR-12.17). Field `lot_id`.
    ErrNothingToSell,
    /// The same carried lot is on the screen twice (plan 76 point 1). Field `carried[i].lot_id`.
    ErrDuplicateLot,
    /// A partner link without a partner (plan 76 points 5 and 10). Field `link.partner_id`.
    ErrLinkPartnerRequired,
    /// The partner a khata or loan is linked to is not an active partner (plan 76 points 5 and 10).
    /// Field `link.partner_id`.
    ErrPartnerInactive,
    /// The link of a khata cannot change while its balance is not 0 (PRD FR-16.6). Field `link`.
    ErrLinkLocked,
    /// An entry that was made under another link of its khata or person cannot be edited: cancel it
    /// and enter it again (plan 76 points 5 and 10, PRD FR-7.70). Field `link`.
    ErrLinkChangedForEntry,
    /// A typed line on the contra account 03070001 or on a partner's 0605 account: the app writes
    /// those lines by itself (plan 76 points 5 and 10, PRD FR-17.9).
    ErrLinkedAccountRestricted,
    /// A partner cannot be made inactive while a khata or loan linked to him has a balance (PRD
    /// FR-16.6, FR-16.13; compare E69). Field `is_active`.
    ErrPartnerHasLinkedBalance,
    /// The link of a person who still owes cannot change (PRD FR-16.4). Field `link`.
    ErrLinkFixedWhileOwed,
    /// A salary deduction on a loan linked to a partner is refused: return it in cash (PRD FR-16.4).
    /// Field `mode`.
    ErrSalaryNotAllowedForLinked,
    /// A write-off of more نگ than the lot has left (PRD FR-12.16). Field `qty`. Values:
    /// `available` (نگ left).
    ErrWriteOffExceedsBalance,
    /// A later sale dated before the goods were received (PRD FR-12.17). Field `date`. Values:
    /// `received_date` (`YYYY-MM-DD`). Also a sale in another shop dated before its purchase
    /// (FR-12.32, field `date`), and a بکری with an own lot dated before its purchase (FR-12.26,
    /// field `lots[i].purchase_id`).
    ErrDateBeforeReceived,
    /// An edit lowers the quantity received of a lot below what a later sale or a write-off has
    /// already taken (PRD FR-12.20). Field `lots[i].qty_received`. Values: `sold` (نگ).
    ErrQtyBelowSold,
    /// An edit of a بکری posting that the rules do not allow (PRD FR-12.18, FR-12.19, FR-12.20,
    /// NFR-USE-13). The field is the path of the lot or line concerned. Values: `rule`, a short
    /// fixed name, one of `lot_removed` (`lots`: a lot cannot be taken out), `lot_not_in_posting` (`lots[i].lot_id`:
    /// not a lot of this بکری, or sent twice), `lot_order_changed` (`lots[i].lot_id`: saved lots
    /// keep their order and new lots come last), `lot_seller_locked` and `lot_item_locked`
    /// (`lots[i].seller_account_id`, `lots[i].item_id`: other postings or write-offs rest on the
    /// lot), `line_not_in_posting` (`lots[i].sales[j].sale_id`: not a line of this posting, or sent
    /// twice), `posting_lots_locked` (`lots`: a later posting has only its own lot) and
    /// `lot_purchase_locked` (`lots[i].purchase_id`: the purchase of an own lot cannot change) and
    /// `goods_moved` (field `id`: a trip purchase, trip cost, sale in another shop or garden entry
    /// or arrival whose goods were sold or written off cannot be edited, PRD FR-7.70; plan 44).
    ErrEditNotAllowed,
    /// A lot of the firm's own goods (seller اپنا مال) was not sold in full in its بکری (PRD
    /// FR-12.26). The goods that are not sold stay in the purchase, so the lot takes from the
    /// purchase only what its lines sell. Field `lots[i].qty_received`. Values: `qty_left` (نگ).
    ErrOwnLotNotFullySold,
    /// The اپنا مال account (030119998) is offered only as the seller of a lot. A voucher, a
    /// جنرل entry, a زمیندار, a purchase supplier or any other posting to it is refused (PRD
    /// FR-12.26, FR-10.4). Field: the account field.
    ErrOwnGoodsAccountRestricted,
    /// A purchase cannot be cancelled once any of it was sold or written off (PRD FR-12.24).
    /// Field `id`. Values: `qty_sold`, `qty_written_off` (نگ).
    ErrPurchaseHasSales,
    /// The purchase is cancelled already (PRD FR-12.24). Field `id`, or `purchase_id`, or the
    /// `lots[i].purchase_id` of a lot that names it.
    ErrPurchaseCancelled,
    /// Warning only: freight typed on a lot of own goods. The purchase freight is already in the
    /// cost, so a freight typed here is a second cost (PRD FR-12.26). Field
    /// `lots[i].freight`.
    ErrOwnLotFreightInCost,
    /// The trip is closed: it takes no new purchase or cost (PRD FR-12.31, FR-12.33, E65). Field
    /// `trip_id`.
    ErrTripClosed,
    /// A trip cost is spread over the purchases that still have goods left, and the trip has none
    /// (PRD FR-12.31, A64). Field `trip_id`.
    ErrTripNoStock,
    /// The shares of a trip or a garden cannot change after its first entry (PRD FR-12.29, E66).
    /// Field `partners`.
    ErrVentureSharesLocked,
    /// A purchase is dated before its trip (PRD FR-12.24 "not before the trip's date"). Field
    /// `date`. Values: `trip_date` (`YYYY-MM-DD`).
    ErrPurchaseBeforeTrip,
    /// A trip cost cannot be cancelled once any of the purchases it was spread over was sold or
    /// written off (PRD FR-12.31). Field `id`. Values: `qty_sold`, `qty_written_off` (نگ, over those
    /// purchases).
    ErrTripCostHasSales,
    /// A partner cannot be made inactive while he is in an open garden or trip (PRD A63, E69).
    /// Field `is_active`.
    ErrPartnerInOpenVenture,
    /// A purchase that carries a part of a trip cost cannot be cancelled until that cost is
    /// cancelled (PRD FR-12.31). Field `id`.
    ErrPurchaseCarriesTripCost,
    /// The trip cost or the sale in another shop is cancelled already. Field `id`.
    ErrTripEntryCancelled,
    /// A return-by day is before the entry's day (PRD FR-16.9). Field `return_by`.
    ErrReturnByBeforeEntry,
    /// A ذاتی خرچہ, its return or a سرمایہ entry has no partner (plan 17). Field `partner_id`.
    ErrPartnerRequired,
    /// A دکان خرچہ has no expense head (PRD 16.2). Field `expense_head_id`.
    ErrExpenseHeadRequired,
    /// An ادھار رقم entry has no person (PRD 16.5). Field `person_account_id`.
    ErrLentPersonRequired,
    /// An الگ کھاتہ entry has no khata (PRD 16.6). Field `khata_account_id`.
    ErrKhataRequired,
    /// A جنرل entry whose بنام total is not its جمع total; nothing is written (PRD FR-6.2, 16.4).
    /// Field `lines`. Values: `dr_paisa`, `cr_paisa`.
    ErrGeneralNotBalanced,
    /// A جنرل entry with fewer than two lines (PRD 16.4). Field `lines`.
    ErrGeneralTooFewLines,
    /// Warning only: capital taken back is more than the partner's capital balance; the save is
    /// still allowed (PRD FR-17.8). Field `amount`. Values: `balance_paisa`, `over_paisa`.
    ErrCapitalExceedsBalance,
    /// A field that no longer exists was sent: the payment mode, the bank account or a cheque of a
    /// voucher (PRD 15.1, v1.6: all money is روکڑ). Nothing is posted. The field is the name sent
    /// (`mode`, `bank_account_id`, `cheque_no` or `cheque_date`).
    ErrFieldNotAllowed,
    /// The garden is closed, so it takes no entry, no lot, no later sale and no fruit (PRD
    /// FR-12.38, E65, A62). Also refused while it is closed: cancelling one of its entries, and
    /// editing or cancelling a بکری posting that has a lot of the garden. Undo the closing first.
    /// Field `garden_id`, or `lots[i].seller_account_id` in a بکری.
    ErrGardenClosed,
    /// The garden is open, so there is no closing to undo (PRD FR-12.38). Field `id`.
    ErrGardenNotClosed,
    /// An entry of a garden is dated before the garden itself (PRD FR-12.34). Field `date`. Value
    /// `garden_date`.
    ErrDateBeforeGarden,
    /// A garden cannot be closed on a day before its latest entry or lot posting (plan 17c Q1).
    /// Field `date`. Value `last_date`.
    ErrCloseBeforeLastEntry,
    /// The entry of the garden was cancelled already (plan 17c). Field `id`.
    ErrGardenEntryCancelled,
    /// The fruit entry was cancelled already (plan 17d). Field `id`.
    ErrFruitCancelled,
    /// The کل کٹوتی of fruit taken from another shop is not less than the value (PRD FR-16.11 v1.59,
    /// plan 97 item 1): the agent would be credited nothing. Field `deduction`. Values: `max` (whole
    /// rupees, the most that can be deducted: the value less one rupee) and `value` (whole rupees,
    /// the value of the fruit, C1).
    ErrDeductionNotBelowValue,
    /// A بکری cannot be cancelled while fruit taken from one of its lots is in force: cancel those
    /// entries first (plan 17d). Field `id`. Values: `qty_taken` (نگ).
    ErrBikriHasFruit,
    /// The tag (نشان) of an account is not 1 to 4 English capital letters and dots with at least
    /// one letter (PRD 10.2, FR-7.28, Code Standards 4.2; plan 17e). Field `tag`.
    ErrTagInvalid,
    /// The date to sell is before the day the goods were bought or arrived (PRD FR-12.39,
    /// FR-12.40). Field `sell_date`. Value `entry_date` (`YYYY-MM-DD`).
    ErrSellDateBeforeEntry,
    /// The garden arrival is cancelled already (PRD FR-12.40). Field `id`, or `arrival_id`, or the
    /// `lots[i].arrival_id` of a lot that names it.
    ErrArrivalCancelled,
    /// A garden arrival cannot be cancelled once any of it was sold or written off (PRD FR-12.40).
    /// Field `id`. Values: `qty_sold`, `qty_written_off` (نگ).
    ErrArrivalHasSales,
    /// A garden lot linked to an arrival was not sold in full in its بکری (PRD FR-12.40). The goods
    /// not sold stay in the arrival, so the lot takes from it only what its lines sell. Field
    /// `lots[i].qty_received`. Values: `qty_left` (نگ).
    ErrArrivalLotNotFullySold,
    /// A garden cannot be closed while its arrivals still have goods left: sell them or write them
    /// off first (PRD FR-12.40). Field `id`. Values: `qty_left` (نگ).
    ErrGardenHasStock,
    /// The part of a line for another shop is more than the line's qty (PRD FR-12.41). Field
    /// `lines[i].other_qty` or `other_qty`. Value: `qty`.
    ErrSplitAboveQty,
    /// The split cannot go below what a part has already sold (PRD FR-12.41). Field `other_qty`.
    /// Values: `min_other` (the most other shops have sold) and `max_other` (the qty less what
    /// our shop has sold): the part for another shop must be between them.
    ErrSplitBelowSold,
    /// An entry has more item lines than it may (PRD FR-12.41). Field `lines`. Value: `max`.
    ErrTooManyLines,
    /// A warning (plan 37, PRD FR-12.40): a per-lot amount is typed on a lot of a goods-arrived
    /// entry that already took that charge on an earlier lot, so the entry would pay it twice. The
    /// save is allowed and the typed amount is kept. Field `lots[i].labour`, `.munshiana` or
    /// `.phone`. Values: `lot_no` (that earlier lot), `bikri_number` (its بکری, 0 when it is in
    /// this same بکری) and `entry` (the number of the goods-arrived entry).
    ErrEntryChargeAlreadyTaken,
    /// The person owes the shop nothing, so he cannot be moved to the dead amount; an account
    /// is simply made inactive (PRD FR-10.10). Field `account_id`.
    ErrNothingOwed,
    /// This kind of account is never moved to the dead amount: a partner, a الگ کھاتہ, a garden or
    /// a system account (PRD FR-10.10). Field `account_id`.
    ErrDeadNotAllowed,
    /// The person is in the dead amount already (PRD FR-10.10). Field `account_id`.
    ErrAlreadyDead,
    /// A note is needed (the reason دیگر of a move to the dead amount, PRD FR-10.10). Field `note`.
    ErrNoteRequired,
    /// The move to the dead amount is dated before the person's last posting (PRD FR-10.10, plan 40
    /// D6). Field `entry_date`. Value `last_posting_date` (`YYYY-MM-DD`).
    ErrDateBeforeLastPosting,
    /// An edit tried to change the date of a saved entry; the date is fixed, so the entry is
    /// cancelled and entered again on the right day (PRD FR-7.70, E76; plan 44). Field: the date
    /// field of the edit (`date`, or `header.entry_date` in a بکری). Value `entry_date`
    /// (`YYYY-MM-DD`): the date the entry keeps.
    ErrEditDateFixed,
    /// A commission rule that saved lines were worked out with can change only its end date and its
    /// active flag; anything else is refused and a newer rule from a date is added instead (PRD
    /// FR-7.70, FR-11.6; plan 44 D5). Field: the first field that was changed. Value `saved_lines`
    /// (how many saved lines used the rule).
    ErrRuleUsed,
    /// The partner section is locked: the 4-digit partner code was not given since the user
    /// entered it (PRD FR-17.11, NFR-SEC-14; plan 44). No field.
    ErrPartnerLocked,
    /// The partner code was asked for but none is set yet (PRD FR-17.11). No field.
    ErrPartnerCodeNotSet,
    /// A partner code is set already, so it is changed or reset, not set again (PRD FR-17.11).
    ErrPartnerCodeAlreadySet,
    /// Wrong partner code (PRD FR-17.11). Field `code` (`old_code_or_password` in a change).
    /// Values: `tries_left`. After 5 wrong tries
    /// `ERR_LOCKED_WAIT` is returned instead, with the seconds to wait (as FR-8.2).
    ErrPartnerCodeWrong,
    /// The partner code is not exactly 4 digits (PRD FR-17.11). Field `code` or `code_again`.
    ErrPartnerCodeInvalid,
    /// The partner code typed twice differs (PRD FR-17.11). Field `code_again`.
    ErrPartnerCodesDiffer,
    /// The token of `day_fix_close` is not the one `day_fix_open` gave, or the days were closed or
    /// opened some other way since (PRD FR-21.4; plan 44). Field `token`.
    ErrFixTokenInvalid,
    /// Ask the app (PRD FR-7.81, plan 48): the assistant is switched off, so a question to the
    /// model and a continuation are refused. The quick questions, reading an answer again and the
    /// connection test still work. No field.
    ErrAssistantOff,
    /// Ask the app (PRD FR-7.81, FR-7.85, plan 48): no OpenRouter key is saved. Refuses a question,
    /// a continuation and the connection test (no field), and switching the assistant on (field
    /// `enabled`). The quick questions and reading an answer again work with no key.
    ErrAssistantKeyMissing,
    /// Ask the app (plan 48): a question is running already, so a second one is refused and only
    /// one is sent when `Enter` is pressed twice. No field.
    ErrAssistantBusy,
    /// Ask the app (plan 48): the question is not waiting for this choice (it was answered, or it
    /// never asked "کون سا؟" or for the partner code). Field `question_id`.
    ErrAssistantNotWaiting,
    /// Ask the app (PRD FR-7.75, money agent 9.1): a percent of 0 or a change from 0 has no base.
    /// Returned to the model by the tool `calculate`; never shown to the Owner. No field.
    ErrNoBase,
    /// Ask the app (PRD FR-7.86): an estimate needs at least 3 full months in the books. Returned
    /// to the model by the tool `estimate` as a "too short" result; never shown to the Owner as an
    /// error. Value `months`.
    ErrTooLittleHistory,
    /// The reopen box was sent with no sign (PRD FR-21.4, plan 73). Field `sign`.
    ErrSignRequired,
    /// The sign is not the Owner's: nothing was opened (PRD FR-21.4, plan 73). Field `sign`.
    ErrSignWrong,
    /// The system key store (the Mac Keychain in development) did not let the app read the audit
    /// chain key: the box was dismissed, closed or its password was wrong. Nothing was saved. Sign
    /// in again and allow the app (plan 75 Section 7.8, NFR-SEC-6). No field.
    ErrKeystoreDenied,
    /// The account is not of the side asked for: a seller was sent as a buyer or the other way
    /// round (the commission page party filter, PRD FR-9.3, plan 77). Field `party.account_id`.
    ErrWrongPartyType,
    /// Closing a garden while the owner still owes (مالک کے ذمے, PRD FR-12.51): the installments paid
    /// are above the rent, so the owner owes money back, and a closed garden takes no refund. The
    /// closing needs the answer "yes" of a confirm box (plan 80 gate Q-R4-2). Field `id`. Value
    /// `owes_paisa`: what he still owes.
    ErrOwnerOwesNotConfirmed,
    /// The link of an account (PRD E10, FR-10.2) joins a seller and a buyer. A link to an account of
    /// the same kind, to a money-lent or other account, or to چکتا کھاتہ or another system account is
    /// refused (gate finding T4-2, plan 80). Field `linked_account_id`.
    ErrLinkNotSellerBuyer,
    /// The link of an account (PRD E10) must be one clean pair: the other account is already linked
    /// to a third account, or a third account already points at it or at this account (so a chain
    /// A to B to C is refused too). Field `linked_account_id`.
    ErrLinkAlreadyLinked,
    /// The one-time fix "پرانے ابتدائی بقایا روکڑ میں درج کریں" (PRD FR-10.9 v1.60, plan 99): every
    /// party opening is already against روکڑ, so there is nothing to move. Nothing was changed.
    ErrOpeningsAlreadyInCash,
    /// The undo of a save (PRD FR-7.47) came too late, or not in the session that saved: it is
    /// only offered straight after the save. To take the entry back, cancel it with the partner
    /// code, the sign and a reason (PRD FR-7.93, plan 100). Field `id`, `new_bikri_id` or
    /// `later_entry_ids`.
    ErrUndoExpired,
    /// A save of an entry outside the shop hours with no reason and sign (PRD FR-21.5, plan 102).
    /// Field `after_hours`. Values `opening` and `closing` (`HH:MM`, shop time).
    ErrOutsideHours,
    /// Ask the app (PRD FR-7.96, plan 113 W1): a cancel, undo, make inactive or active, dead amount
    /// move, day close or reopen was sent with the origin `assistant`. The assistant never does
    /// these; the Owner does them on the screen. Nothing was changed. No field.
    ErrAssistantCannotCancel,
    /// Ask the app (PRD FR-7.96, plan 113 W2): a بکری command (save, later sale, edit or cancel)
    /// was sent with the origin `assistant`. بکری is entered on the بکری screen only. Nothing was
    /// changed. No field.
    ErrAssistantNoBikri,
    /// One entry through the assistant is above the Owner's limit (plan 114 17.6, 1 crore at
    /// first): no card, and nothing is saved. The full form takes it. Field `amount`.
    ErrAssistantAmountAboveLimit,
    /// An entry of a market trip with no open trip (plan 114 17.6): no card. Field `trip`.
    ErrAssistantNoOpenTrip,
    /// An entry of a garden with no open garden (plan 114 17.6): no card. Field `garden`.
    ErrAssistantNoOpenGarden,
    /// A person of ادھار رقم was named, but the name is a staff member (plan 114 17.6): no card.
    /// Field `person`.
    ErrAssistantStaffNotLent,
    /// "baqaye mein se kat jaye" was said on the پیشگی of a buyer (plan 114): the balance cut is a
    /// seller's tick only, and the save refuses it for a buyer (`ERR_FORMAT_INVALID`). No card.
    /// Money given to a buyer is saved as cash lent. Field `take_off_balance`.
    ErrAssistantCutSellerOnly,
    /// The chat cannot make this entry: it is made on its full form (a garden write-off, a trip
    /// close, money coming back on an expense head). Field `type`. The reply carries the screen.
    ErrAssistantFormOnly,
    /// Plan 113 (PRD FR-7.94, rule W13): the draft id of the origin `assistant` was saved already, so
    /// a second press, a repeated message or a crash can never save it twice. Nothing was changed.
    /// Field `origin.draft_id`.
    ErrDraftAlreadySaved,
    /// Plan 113 (PRD FR-7.100, rule W11): the question holds the Owner's sign or the partner code. It
    /// is not sent and not logged; the panel asks the Owner to type them in the card. Field `text`.
    ErrSecretInQuestion,
    /// Plan 113: no draft has this id (or it belongs to another conversation). Field `draft_id`.
    ErrDraftNotFound,
    /// Plan 113 (states S13, S14): the draft is not open any more (it was saved, left, expired or
    /// failed), so it takes no more answers. Field `draft_id`.
    ErrDraftNotOpen,
    /// A WARNING on a card of the question panel (PRD FR-7.99, plan 113 X3): a وصولی is more than the
    /// buyer owes, so the extra stays as his credit. Field `amount`. Values `dues_paisa` (what he
    /// owes, 0 when nothing) and `extra_paisa`.
    ErrReceiptAboveDues,
    /// A WARNING on a card (PRD FR-7.99, plan 113 X5, A102): the amount is 10 times or more the
    /// largest of at least 3 earlier entries of the same type for that party or head in the last 12
    /// months (a possible extra zero). Field `amount`. Values `usual_paisa` (that largest) and
    /// `count` (how many earlier entries).
    ErrAmountFarAboveUsual,
    /// A WARNING on a card (PRD FR-7.99, plan 113 X6): an entry of the same type for the same party
    /// and the same amount was already saved today. Field `amount`. Values `number` (its voucher
    /// number) and `time` (the shop time, `HH:MM`).
    ErrSameEntryToday,
    /// A WARNING on a line of an entry list (PRD FR-7.101, plan 114 L4): an earlier line of the same
    /// message has the same type, the same party and the same amount, and is not saved yet. Field
    /// `amount`. Value `row` (the number of that earlier line).
    ErrSameEntryInList,
    /// A WARNING on a card (PRD FR-11.5, plan 113 X15): an active commission rule with the same side,
    /// charge, party, item and group has dates that meet this rule's dates. The newer rule wins, so
    /// it only warns. Field `from_date`. Values `rule_id` (the newest of them), `from_date` (its first
    /// day, `YYYY-MM-DD`) and `count` (how many).
    ErrRuleOverlap,
    /// A WARNING on a card (PRD FR-7.99, plan 113 X8): the date typed is not today. Field `date`.
    /// Value `date` (`DD-MM-YYYY`).
    ErrDateNotToday,
    /// A WARNING on a card (PRD FR-7.63, FR-10.7, FR-7.99, plan 113 X12): an account with a like name
    /// or the same phone exists. Field `name_ur`. Values `account_id`, `code` and `is_duplicate`
    /// (1 when its name, tag and phone are all the same).
    ErrSimilarName,
    /// A WARNING on a card (plan 114 Section 21 point 25): a number of the Owner's message is on no
    /// box of the card, because the model lost it twice. The card is shown as it is and the note
    /// asks him to look. Field `card`. Value `line` (the part of his message with the number, as he
    /// typed it). It goes when the number stands in a box.
    ErrAssistantNumberLeftOut,
}

impl ErrorCode {
    /// Every code, in the order above. Tests use it to check the exported list.
    pub const ALL: [ErrorCode; 198] = [
        ErrorCode::ErrNotImplemented,
        ErrorCode::ErrInternal,
        ErrorCode::ErrDiskFull,
        ErrorCode::ErrDataCheckFailed,
        ErrorCode::ErrMigrationFailed,
        ErrorCode::ErrDbBusy,
        ErrorCode::ErrAlreadySetUp,
        ErrorCode::ErrPasswordTooShort,
        ErrorCode::ErrPasswordsDiffer,
        ErrorCode::ErrUsernameInvalid,
        ErrorCode::ErrWrongPassword,
        ErrorCode::ErrLockedWait,
        ErrorCode::ErrUserInactive,
        ErrorCode::ErrRecoveryCodeWrong,
        ErrorCode::ErrAlreadySignedIn,
        ErrorCode::ErrNotLocked,
        ErrorCode::ErrOutOfRange,
        ErrorCode::ErrNotLoggedIn,
        ErrorCode::ErrSessionLocked,
        ErrorCode::ErrNotFound,
        ErrorCode::ErrRequired,
        ErrorCode::ErrNotANumber,
        ErrorCode::ErrDecimalsNotAllowed,
        ErrorCode::ErrNegativeNotAllowed,
        ErrorCode::ErrAmountTooLarge,
        ErrorCode::ErrMustBeMoreThanZero,
        ErrorCode::ErrTooManyDecimals,
        ErrorCode::ErrPercentOver100,
        ErrorCode::ErrQtyTooLarge,
        ErrorCode::ErrQtyNotWhole,
        ErrorCode::ErrWeightTooLarge,
        ErrorCode::ErrDateInvalid,
        ErrorCode::ErrDateClosed,
        ErrorCode::ErrDateInFuture,
        ErrorCode::ErrCodeInvalid,
        ErrorCode::ErrNameUrScript,
        ErrorCode::ErrNameEnScript,
        ErrorCode::ErrNameTooLong,
        ErrorCode::ErrPhoneInvalid,
        ErrorCode::ErrTextTooLong,
        ErrorCode::ErrControlChars,
        ErrorCode::ErrCodeTaken,
        ErrorCode::ErrVersionChanged,
        ErrorCode::ErrSeriesFull,
        ErrorCode::ErrJournalUnbalanced,
        ErrorCode::ErrCodeReserved,
        ErrorCode::ErrOpeningBothSides,
        ErrorCode::ErrAdvanceNotSeller,
        ErrorCode::ErrOpeningNotAllowed,
        ErrorCode::ErrNotASeller,
        ErrorCode::ErrAccountInactive,
        ErrorCode::ErrReasonRequired,
        ErrorCode::ErrTrialNotBalanced,
        ErrorCode::ErrDayNotClosed,
        ErrorCode::ErrNothingToClose,
        ErrorCode::ErrMonthClosed,
        ErrorCode::ErrRuleNotAllowed,
        ErrorCode::ErrDateRange,
        ErrorCode::ErrFormatInvalid,
        ErrorCode::ErrSpellingUnconfirmed,
        ErrorCode::ErrOverflow,
        ErrorCode::ErrSharesNot100,
        ErrorCode::ErrEntryTooLarge,
        ErrorCode::ErrSystemAccount,
        ErrorCode::ErrShareBackdated,
        ErrorCode::ErrPartnerHasShare,
        ErrorCode::ErrPartnerNotListed,
        ErrorCode::ErrTooManyPartners,
        ErrorCode::ErrQtyExceedsLot,
        ErrorCode::ErrQtyExceedsOtherShop,
        ErrorCode::ErrOverrideNotAllowed,
        ErrorCode::ErrCreditLimitExceeded,
        ErrorCode::ErrSellerRequired,
        ErrorCode::ErrBuyerRequired,
        ErrorCode::ErrChuktaNameRequired,
        ErrorCode::ErrNoLots,
        ErrorCode::ErrNoSaleLines,
        ErrorCode::ErrWeightRequired,
        ErrorCode::ErrCashBelowZeroNotConfirmed,
        ErrorCode::ErrNotABuyer,
        ErrorCode::ErrPaidExceedsTotal,
        ErrorCode::ErrSellerPaidAboveToday,
        ErrorCode::ErrQtyLeftUnsold,
        ErrorCode::ErrLotNetNegative,
        ErrorCode::ErrRateFarFromAverage,
        ErrorCode::ErrDraftInvalid,
        ErrorCode::ErrPrintWindowsOnly,
        ErrorCode::ErrPrinterNotFound,
        ErrorCode::ErrPrintFailed,
        ErrorCode::ErrReturnExceedsOpen,
        ErrorCode::ErrVoucherCancelled,
        ErrorCode::ErrPaymentAbovePayable,
        ErrorCode::ErrBikriCancelled,
        ErrorCode::ErrLotNotFound,
        ErrorCode::ErrNothingToSell,
        ErrorCode::ErrDuplicateLot,
        ErrorCode::ErrLinkPartnerRequired,
        ErrorCode::ErrPartnerInactive,
        ErrorCode::ErrLinkLocked,
        ErrorCode::ErrLinkChangedForEntry,
        ErrorCode::ErrLinkedAccountRestricted,
        ErrorCode::ErrPartnerHasLinkedBalance,
        ErrorCode::ErrLinkFixedWhileOwed,
        ErrorCode::ErrSalaryNotAllowedForLinked,
        ErrorCode::ErrWriteOffExceedsBalance,
        ErrorCode::ErrDateBeforeReceived,
        ErrorCode::ErrQtyBelowSold,
        ErrorCode::ErrEditNotAllowed,
        ErrorCode::ErrOwnLotNotFullySold,
        ErrorCode::ErrOwnGoodsAccountRestricted,
        ErrorCode::ErrPurchaseHasSales,
        ErrorCode::ErrPurchaseCancelled,
        ErrorCode::ErrOwnLotFreightInCost,
        ErrorCode::ErrTripClosed,
        ErrorCode::ErrTripNoStock,
        ErrorCode::ErrVentureSharesLocked,
        ErrorCode::ErrPurchaseBeforeTrip,
        ErrorCode::ErrTripCostHasSales,
        ErrorCode::ErrPartnerInOpenVenture,
        ErrorCode::ErrPurchaseCarriesTripCost,
        ErrorCode::ErrTripEntryCancelled,
        ErrorCode::ErrReturnByBeforeEntry,
        ErrorCode::ErrPartnerRequired,
        ErrorCode::ErrExpenseHeadRequired,
        ErrorCode::ErrLentPersonRequired,
        ErrorCode::ErrKhataRequired,
        ErrorCode::ErrGeneralNotBalanced,
        ErrorCode::ErrGeneralTooFewLines,
        ErrorCode::ErrCapitalExceedsBalance,
        ErrorCode::ErrFieldNotAllowed,
        ErrorCode::ErrGardenClosed,
        ErrorCode::ErrGardenNotClosed,
        ErrorCode::ErrDateBeforeGarden,
        ErrorCode::ErrCloseBeforeLastEntry,
        ErrorCode::ErrGardenEntryCancelled,
        ErrorCode::ErrFruitCancelled,
        ErrorCode::ErrDeductionNotBelowValue,
        ErrorCode::ErrBikriHasFruit,
        ErrorCode::ErrTagInvalid,
        ErrorCode::ErrSellDateBeforeEntry,
        ErrorCode::ErrArrivalCancelled,
        ErrorCode::ErrArrivalHasSales,
        ErrorCode::ErrArrivalLotNotFullySold,
        ErrorCode::ErrGardenHasStock,
        ErrorCode::ErrSplitAboveQty,
        ErrorCode::ErrSplitBelowSold,
        ErrorCode::ErrTooManyLines,
        ErrorCode::ErrEntryChargeAlreadyTaken,
        ErrorCode::ErrNothingOwed,
        ErrorCode::ErrDeadNotAllowed,
        ErrorCode::ErrAlreadyDead,
        ErrorCode::ErrNoteRequired,
        ErrorCode::ErrDateBeforeLastPosting,
        ErrorCode::ErrEditDateFixed,
        ErrorCode::ErrRuleUsed,
        ErrorCode::ErrPartnerLocked,
        ErrorCode::ErrPartnerCodeNotSet,
        ErrorCode::ErrPartnerCodeAlreadySet,
        ErrorCode::ErrPartnerCodeWrong,
        ErrorCode::ErrPartnerCodeInvalid,
        ErrorCode::ErrPartnerCodesDiffer,
        ErrorCode::ErrFixTokenInvalid,
        ErrorCode::ErrAssistantOff,
        ErrorCode::ErrAssistantKeyMissing,
        ErrorCode::ErrAssistantBusy,
        ErrorCode::ErrAssistantNotWaiting,
        ErrorCode::ErrNoBase,
        ErrorCode::ErrTooLittleHistory,
        ErrorCode::ErrSignRequired,
        ErrorCode::ErrSignWrong,
        ErrorCode::ErrKeystoreDenied,
        ErrorCode::ErrWrongPartyType,
        ErrorCode::ErrOwnerOwesNotConfirmed,
        ErrorCode::ErrLinkNotSellerBuyer,
        ErrorCode::ErrLinkAlreadyLinked,
        ErrorCode::ErrOpeningsAlreadyInCash,
        ErrorCode::ErrUndoExpired,
        ErrorCode::ErrOutsideHours,
        ErrorCode::ErrAssistantCannotCancel,
        ErrorCode::ErrAssistantNoBikri,
        ErrorCode::ErrAssistantAmountAboveLimit,
        ErrorCode::ErrAssistantNoOpenTrip,
        ErrorCode::ErrAssistantNoOpenGarden,
        ErrorCode::ErrAssistantStaffNotLent,
        ErrorCode::ErrAssistantCutSellerOnly,
        ErrorCode::ErrAssistantFormOnly,
        ErrorCode::ErrDraftAlreadySaved,
        ErrorCode::ErrSecretInQuestion,
        ErrorCode::ErrDraftNotFound,
        ErrorCode::ErrDraftNotOpen,
        ErrorCode::ErrReceiptAboveDues,
        ErrorCode::ErrAmountFarAboveUsual,
        ErrorCode::ErrSameEntryToday,
        ErrorCode::ErrSameEntryInList,
        ErrorCode::ErrDateNotToday,
        ErrorCode::ErrSimilarName,
        ErrorCode::ErrRuleOverlap,
        ErrorCode::ErrAssistantNumberLeftOut,
    ];
}

/// One value that goes into an error message, for example `{"available": 5}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum ErrorValue {
    /// A text value, for example a code or a date.
    Text(String),
    /// A whole number, for example a quantity.
    Number(i64),
}

/// One problem with one input field. Same shape as the app's `UiErrorItem` (plan 01 Section 4.2).
/// The preview of a بکری returns its errors and warnings in this shape (plan 12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct FieldError {
    /// The error code.
    pub code: ErrorCode,
    /// Path of the field, for example `lots[0].sales[2].qty`.
    pub field: String,
    /// Values for the message, for example `{"max": 100}`. A value whose name ends in `_paisa`
    /// is money.
    #[ts(type = "Record<string, string | number>")]
    pub values: BTreeMap<String, ErrorValue>,
}

impl FieldError {
    /// A field error with no values.
    pub fn new(code: ErrorCode, field: &str) -> Self {
        Self {
            code,
            field: field.to_owned(),
            values: BTreeMap::new(),
        }
    }

    /// Adds one value for the message and returns the error.
    #[must_use]
    pub fn with(mut self, key: &str, value: ErrorValue) -> Self {
        self.values.insert(key.to_owned(), value);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_serialise_as_err_names() {
        let text = serde_json::to_string(&ErrorCode::ErrNotANumber).unwrap();
        assert_eq!(text, "\"ERR_NOT_A_NUMBER\"");
        let text = serde_json::to_string(&ErrorCode::ErrPercentOver100).unwrap();
        assert_eq!(text, "\"ERR_PERCENT_OVER_100\"");
        let text = serde_json::to_string(&ErrorCode::ErrSharesNot100).unwrap();
        assert_eq!(text, "\"ERR_SHARES_NOT_100\"");
    }

    #[test]
    fn every_code_is_listed_once() {
        let mut seen = std::collections::BTreeSet::new();
        for code in ErrorCode::ALL {
            assert!(seen.insert(code), "{code:?} twice");
        }
        let decl = ErrorCode::decl(&ts_rs::Config::new());
        assert_eq!(
            decl.matches("\"ERR_").count(),
            ErrorCode::ALL.len(),
            "{decl}"
        );
    }

    #[test]
    fn field_error_shape() {
        let error = FieldError::new(ErrorCode::ErrQtyTooLarge, "lots[0].qty")
            .with("max", ErrorValue::Number(1_000_000));
        let value = serde_json::to_value(&error).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "code": "ERR_QTY_TOO_LARGE",
                "field": "lots[0].qty",
                "values": { "max": 1_000_000 },
            })
        );
    }
}
