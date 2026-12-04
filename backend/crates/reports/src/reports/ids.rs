//! The Fluent message IDs the report engine sends to the screen and to the print template
//! (CLAUDE.md rule 7). The frontend defines them in `reports.ftl`, in Urdu and in English. Keep
//! this list in step with it. No sentence is built here.

pub(crate) const GROUP_SALES: &str = "report-group-sales";
pub(crate) const GROUP_ACCOUNTS: &str = "report-group-accounts";
pub(crate) const GROUP_COLLECTIONS: &str = "report-group-collections";
pub(crate) const GROUP_BUSINESS: &str = "report-group-business";

// Column headings.
pub(crate) const COL_DATE: &str = "report-col-date";
pub(crate) const COL_DOC: &str = "report-col-doc";
pub(crate) const COL_ACCOUNT: &str = "report-col-account";
pub(crate) const COL_NARRATION: &str = "report-col-narration";
pub(crate) const COL_DEBIT: &str = "report-col-debit";
pub(crate) const COL_CREDIT: &str = "report-col-credit";
pub(crate) const COL_BALANCE: &str = "report-col-balance";
pub(crate) const COL_DETAIL: &str = "report-col-detail";
pub(crate) const COL_CITY: &str = "report-col-city";
pub(crate) const COL_HEAD: &str = "report-col-head";
pub(crate) const COL_OPENING_DATE: &str = "report-col-opening-date";

// Column headings of the Sales, Collections and Business groups (plan 20, step B3).
pub(crate) const COL_BUYER: &str = "report-col-buyer";
pub(crate) const COL_SELLER: &str = "report-col-seller";
pub(crate) const COL_ITEM: &str = "report-col-item";
/// The quality of a sale line (PRD FR-12.42): the column that shows it, only in a report where
/// some line has one. The cell is `GRADE_FIRST`, `GRADE_SECOND` or `GRADE_THIRD`, or empty.
pub(crate) const COL_GRADE: &str = "report-col-grade";
/// اول (First), the word of a cell of the quality column and of a quality on a print.
pub(crate) const GRADE_FIRST: &str = "report-grade-first";
/// دوم (Second).
pub(crate) const GRADE_SECOND: &str = "report-grade-second";
/// سوم (Third).
pub(crate) const GRADE_THIRD: &str = "report-grade-third";
pub(crate) const COL_QTY: &str = "report-col-qty";
pub(crate) const COL_RATE: &str = "report-col-rate";
/// The seller's rate (ریٹ بیوپاری), a column of R2 to R4 only when a line of the filter has a rate
/// difference (D7, plan 59).
pub(crate) const COL_SELLER_RATE: &str = "report-col-seller-rate";
/// The buyer's rate, the title of the `rate` column of R2 to R4 while the seller's rate is shown next to
/// it (D7, plan 59), so the two columns are told apart.
pub(crate) const COL_BUYER_RATE: &str = "report-col-buyer-rate";
pub(crate) const COL_VALUE: &str = "report-col-value";
pub(crate) const COL_BUYER_TOTAL: &str = "report-col-buyer-total";
pub(crate) const COL_GROSS: &str = "report-col-gross";
pub(crate) const COL_FREIGHT: &str = "report-col-freight";
pub(crate) const COL_COMMISSION: &str = "report-col-commission";
pub(crate) const COL_LABOUR: &str = "report-col-labour";
pub(crate) const COL_MUNSHIANA: &str = "report-col-munshiana";
pub(crate) const COL_CASH_PAID: &str = "report-col-cash-paid";
pub(crate) const COL_STORE_RENT: &str = "report-col-store-rent";
pub(crate) const COL_PHONE_CHARGE: &str = "report-col-phone-charge";
pub(crate) const COL_DEDUCTIONS: &str = "report-col-deductions";
pub(crate) const COL_NET: &str = "report-col-net";
pub(crate) const COL_AVG_RATE: &str = "report-col-avg-rate";
pub(crate) const COL_SELLER_COMM: &str = "report-col-seller-comm";
pub(crate) const COL_BUYER_COMM: &str = "report-col-buyer-comm";
pub(crate) const COL_LAGA: &str = "report-col-laga";
pub(crate) const COL_TOTAL_COMM: &str = "report-col-total-comm";
pub(crate) const COL_LOTS: &str = "report-col-lots";
pub(crate) const COL_PERSON: &str = "report-col-person";
pub(crate) const COL_PHONE: &str = "report-col-phone";
pub(crate) const COL_OLDEST_DATE: &str = "report-col-oldest-date";
pub(crate) const COL_DAYS: &str = "report-col-days";
pub(crate) const COL_AGE_0_7: &str = "report-col-age-0-7";
pub(crate) const COL_AGE_8_30: &str = "report-col-age-8-30";
pub(crate) const COL_AGE_31_90: &str = "report-col-age-31-90";
pub(crate) const COL_AGE_91: &str = "report-col-age-91";
pub(crate) const COL_COLLECTOR: &str = "report-col-collector";
pub(crate) const COL_SECTION: &str = "report-col-section";
pub(crate) const COL_PAYABLE: &str = "report-col-payable";
pub(crate) const COL_ADVANCE_OPEN: &str = "report-col-advance-open";
pub(crate) const COL_OWES_FIRM: &str = "report-col-owes-firm";
pub(crate) const COL_LAST_DATE: &str = "report-col-last-date";
pub(crate) const COL_GIVEN: &str = "report-col-given";
pub(crate) const COL_RETURNED: &str = "report-col-returned";
pub(crate) const COL_ADVANCE_COVERED: &str = "report-col-advance-covered";
pub(crate) const COL_ADVANCE_UNCOVERED: &str = "report-col-advance-uncovered";
pub(crate) const COL_ADJUSTED: &str = "report-col-adjusted";
pub(crate) const COL_OPEN: &str = "report-col-open";
pub(crate) const COL_BILL_DATE: &str = "report-col-bill-date";
pub(crate) const COL_PERIOD: &str = "report-col-period";
pub(crate) const COL_AMOUNT: &str = "report-col-amount";
pub(crate) const COL_INCOME_SHARE: &str = "report-col-income-share";
pub(crate) const COL_EXPENSE_SHARE: &str = "report-col-expense-share";
pub(crate) const COL_PROFIT_SHARE: &str = "report-col-profit-share";
pub(crate) const COL_TAKEN: &str = "report-col-taken";
pub(crate) const COL_PARTNER_NET: &str = "report-col-partner-net";
pub(crate) const COL_PARTNER: &str = "report-col-partner";

// Column headings and sections of R12, R29 and R32 (plan d5-late, round 7).
pub(crate) const COL_CASH_IN: &str = "report-col-cash-in";
pub(crate) const COL_CASH_OUT: &str = "report-col-cash-out";
pub(crate) const COL_NAME: &str = "report-col-name";
pub(crate) const COL_EXPENSE: &str = "report-col-expense";
pub(crate) const COL_STAFF: &str = "report-col-staff";
pub(crate) const COL_LENT: &str = "report-col-lent";
pub(crate) const COL_RETURNED_CASH: &str = "report-col-returned-cash";
pub(crate) const COL_RETURNED_SALARY: &str = "report-col-returned-salary";
pub(crate) const COL_RETURN_BY: &str = "report-col-return-by";
pub(crate) const COL_DAYS_PAST: &str = "report-col-days-past";
pub(crate) const STAFF_YES: &str = "report-staff-yes";
pub(crate) const R32_OVERDUE: &str = "report-r32-overdue";
/// R36: the rent the gardens were made with, and the relief the owners gave (PRD FR-12.51).
pub(crate) const R36_RENT_ORIGINAL: &str = "report-r36-rent-original";
pub(crate) const R36_RELIEF: &str = "report-r36-relief";
// Column headings of R10, R33 and R34 (plan d5-late, round 8).
pub(crate) const COL_PACKING: &str = "report-col-packing";
pub(crate) const COL_RECEIVED: &str = "report-col-received";
pub(crate) const COL_SOLD: &str = "report-col-sold";
pub(crate) const COL_WRITTEN_OFF: &str = "report-col-written-off";
pub(crate) const COL_BALANCE_QTY: &str = "report-col-balance-qty";
// Fruit taken (plan d5-late, after D4R 17d): R10, R34 and R37.
pub(crate) const COL_FRUIT_TAKEN: &str = "report-col-fruit-taken";
pub(crate) const R34_FRUIT_TAKEN: &str = "report-r34-fruit-taken";
/// Words the fruit screen already has, used as they are by the register and its header.
pub(crate) const FRUIT_FOR_GUESTS: &str = "fruit-for-guests";
pub(crate) const FRUIT_SOURCE_OWN: &str = "fruit-source-own";
pub(crate) const FRUIT_SOURCE_OTHER: &str = "fruit-source-other";
pub(crate) const COL_FRUIT_FOR: &str = "fruit-filter-for";
pub(crate) const COL_FRUIT_SOURCE: &str = "fruit-col-source";
pub(crate) const COL_FRUIT_WEIGHT: &str = "fruit-col-weight";
/// The کل کٹوتی of fruit from another shop (PRD FR-16.11 v1.59), between the rate and the value.
pub(crate) const COL_FRUIT_DEDUCTION: &str = "fruit-col-deduction";
pub(crate) const COL_DAYS_WAITING: &str = "report-col-days-waiting";
// The two parts of the goods left (plan 35, PRD FR-12.41): R10.
pub(crate) const COL_OUR_LEFT: &str = "report-col-our-left";
pub(crate) const COL_OTHER_LEFT: &str = "report-col-other-left";
pub(crate) const COL_SHOP_NAME: &str = "report-col-shop-name";
pub(crate) const COL_TRIP: &str = "report-col-trip";
pub(crate) const COL_PURCHASE: &str = "report-col-purchase";
pub(crate) const COL_BOUGHT_QTY: &str = "report-col-bought-qty";
pub(crate) const COL_BOUGHT_COST: &str = "report-col-bought-cost";
pub(crate) const COL_SALES_MONEY: &str = "report-col-sales-money";
pub(crate) const COL_COST_SOLD: &str = "report-col-cost-sold";
pub(crate) const COL_WRITTEN_OFF_COST: &str = "report-col-written-off-cost";
pub(crate) const COL_LEFT_QTY: &str = "report-col-left-qty";
pub(crate) const COL_LEFT_COST: &str = "report-col-left-cost";
pub(crate) const COL_RESULT: &str = "report-col-result";
pub(crate) const COL_SHARE: &str = "report-col-share";
pub(crate) const COL_MONEY_IN_SHOP: &str = "report-col-money-in-shop";
pub(crate) const COL_MONEY_IN_POCKET: &str = "report-col-money-in-pocket";
pub(crate) const COL_MONEY_BACK: &str = "report-col-money-back";
pub(crate) const COL_PART_OF_RESULT: &str = "report-col-part-of-result";
// Column headings and labels of R36, the gardens report (plan d5-late, round 11).
pub(crate) const COL_SERIAL: &str = "report-col-serial";
pub(crate) const FILTER_BIKRI: &str = "report-filter-bikri";
pub(crate) const COL_GARDEN: &str = "report-col-garden";
pub(crate) const COL_RENT: &str = "report-col-rent";
pub(crate) const COL_INSTALLMENTS: &str = "report-col-installments";
pub(crate) const COL_GARDEN_COSTS: &str = "report-col-garden-costs";
pub(crate) const COL_SALES_OUR_SHOP: &str = "report-col-sales-our-shop";
pub(crate) const COL_SALES_OTHER_SHOPS: &str = "report-col-sales-other-shops";
pub(crate) const COL_OTHER_IN: &str = "report-col-other-in";
pub(crate) const COL_MONEY_IN: &str = "report-col-money-in";
pub(crate) const COL_RUNNING_BALANCE: &str = "report-col-running-balance";
pub(crate) const COL_RENT_DUE: &str = "report-col-rent-due";
pub(crate) const GARDEN_OPEN: &str = "report-garden-open";
pub(crate) const GARDEN_CLOSED: &str = "report-garden-closed";
pub(crate) const FILTER_GARDEN: &str = "report-filter-garden";
pub(crate) const FILTER_GARDEN_BY_GARDEN: &str = "report-filter-garden-by-garden";
pub(crate) const FILTER_GARDEN_BY_PARTNER: &str = "report-filter-garden-by-partner";
pub(crate) const COL_LINE: &str = "report-col-line";
pub(crate) const COL_COUNT: &str = "report-col-count";
// R35, the party day sheet (PRD FR-19.12): column headings, the two tables and the footer lines.
pub(crate) const COL_CODE: &str = "report-col-code";
pub(crate) const COL_PREVIOUS: &str = "report-col-previous";
pub(crate) const R35_BUYERS: &str = "report-r35-buyers";
pub(crate) const R35_SELLERS: &str = "report-r35-sellers";
pub(crate) const R35_TOTAL_QTY: &str = "report-r35-total-qty";
pub(crate) const R35_PREVIOUS: &str = "report-r35-previous";
/// The opening balance of an account made that day, on a party's day slip (plan 78 A6, PRD FR-10.9):
/// "ابتدائی بقایا". Shown right after the previous balance, only when the party's opening is dated
/// that day.
pub(crate) const R35_OPENING: &str = "report-r35-opening";
/// The titles of a day slip that name the party: "{ $name } کی روزانہ پرچی" for a buyer and for a
/// seller, and "{ $name } کا بل" for the seller bill (plan 78 A2, A3, A6). The template passes the
/// party's name and tag as `$name`.
pub(crate) const SLIP_TITLE_BUYER: &str = "print-buyer-day-slip-title";
pub(crate) const SLIP_TITLE_SELLER: &str = "print-seller-day-slip-title";
pub(crate) const SELLER_BILL_TITLE: &str = "print-seller-bill-named-title";
/// The party column of the all-parties table (PRD FR-19.12 says پارٹی).
pub(crate) const COL_PARTY: &str = "report-col-party";
pub(crate) const R35_COLLECTION: &str = "report-r35-collection";
pub(crate) const R35_SELLERS_CREDIT: &str = "report-r35-sellers-credit";
pub(crate) const R35_SELLERS_DEBIT: &str = "report-r35-sellers-debit";
pub(crate) const R35_SELLERS_REMAINING: &str = "report-r35-sellers-remaining";

// R35, the day slip of one party (plan 42, PRD FR-19.12 v1.12). The buyer's and the seller's slip
// share the lines they have in common. The goods table has the columns item, packing, qty, rate
// and amount (`COL_ITEM`, `COL_PACKING`, `COL_QTY`, `COL_RATE`, `COL_AMOUNT`).
/// The message of an item-total row: "<item> کل" (argument `item`).
/// The weight column of a goods table (kilos); only on a slip that has a weighed line.
pub(crate) const COL_WEIGHT: &str = "report-col-weight";
pub(crate) const R35_ITEM_TOTAL: &str = "report-r35-item-total";
/// مال کی رقم: the goods value of the buyer's lines.
pub(crate) const R35_GOODS: &str = "report-r35-goods";
/// کمیشن: the buyer's commission, or the seller's.
pub(crate) const R35_COMMISSION: &str = "report-r35-commission";
/// لاگا.
pub(crate) const R35_LAGA: &str = "report-r35-laga";
/// آج کا کل: goods value + commission + لاگا.
pub(crate) const R35_TODAY_TOTAL: &str = "report-r35-today-total";
/// دیگر اندراج: the other entries of the day, with a side.
pub(crate) const R35_OTHER: &str = "report-r35-other";
/// The words of the named entries of a day slip that are not the document label of their posting
/// type (plan 112): cash lent to a buyer (نقد ادھار, PRD FR-15.11), what was paid on the spot, and
/// the نقد given to a seller with his lots.
pub(crate) const SLIP_CASH_LENT: &str = "report-detail-cash-lent-plain";
pub(crate) const SLIP_PAID_ON_SPOT: &str = "glossary-mauqa-par-jama";
pub(crate) const SLIP_CASH_WITH_LOTS: &str = "report-r35-entry-lot-cash";
/// آج ادا: paid today.
pub(crate) const R35_PAID_TODAY: &str = "report-r35-paid-today";
/// پیشگی: on a seller's slip, the advance he took with his goods today (PRD FR-12.52 v1.57). Shown
/// only when there is one, after what was paid today; it is part of today's left.
pub(crate) const R35_ADVANCE: &str = "report-r35-advance";
/// آج کا باقی: today's total + other entries − paid, with a side.
pub(crate) const R35_TODAY_LEFT: &str = "report-r35-today-left";
/// بکری کی باقی رقم، کھاتے میں جمع: on a seller's slip, today's net sale less what was paid on the spot
/// (نقد and the day's payments), never below 0: the part of today's sale that goes into his account
/// (Umar, plan 91, PRD FR-12.23 v1.53). Always shown on a seller's slip. It never changes a
/// figure; it is the same number as `carry_paisa` of the بکری screen's seller summary.
pub(crate) const R35_SALE_REST: &str = "report-r35-sale-rest";
/// نیا بقایا: the balance at the end of the day, with a side.
pub(crate) const R35_NEW_BALANCE: &str = "report-r35-new-balance";
/// خام بکری: the seller's gross.
pub(crate) const R35_GROSS: &str = "report-r35-gross";
/// کرایہ.
pub(crate) const R35_FREIGHT: &str = "report-r35-freight";
/// مزدوری.
pub(crate) const R35_LABOUR: &str = "report-r35-labour";
/// منشیانہ.
pub(crate) const R35_MUNSHIANA: &str = "report-r35-munshiana";
/// فون.
pub(crate) const R35_PHONE: &str = "report-r35-phone";
/// کرایہ سٹور.
pub(crate) const R35_STORE_RENT: &str = "report-r35-store-rent";
/// آج کی صافی بکری: the seller's credit of the day (C8).
pub(crate) const R35_NET_SALE: &str = "report-r35-net-sale";

// The rows of R34, the day summary.
pub(crate) const R34_BIKRI: &str = "report-r34-bikri";
// R34 as the day total sheet (plan 42, PRD R34 v1.12): نگ, the commission lines, the buyers' and
// the sellers' lines, and the headings of the two tables. `R34_COMMISSION` is the total.
pub(crate) const R34_QTY: &str = "report-r34-qty";
pub(crate) const R34_COMMISSION_SELLER: &str = "report-r34-commission-seller";
pub(crate) const R34_COMMISSION_BUYER: &str = "report-r34-commission-buyer";
pub(crate) const R34_COMMISSION_LAGA: &str = "report-r34-commission-laga";
pub(crate) const R34_BUYERS_BILLED: &str = "report-r34-buyers-billed";
pub(crate) const R34_BUYERS_OTHER: &str = "report-r34-buyers-other";
pub(crate) const R34_BUYERS_RECEIVED: &str = "report-r34-buyers-received";
pub(crate) const R34_BUYERS_LEFT: &str = "report-r34-buyers-left";
pub(crate) const R34_SELLERS_NET: &str = "report-r34-sellers-net";
pub(crate) const R34_SELLERS_OTHER: &str = "report-r34-sellers-other";
pub(crate) const R34_SELLERS_PAID: &str = "report-r34-sellers-paid";
pub(crate) const R34_TABLE_BUYERS: &str = "report-r34-table-buyers";
pub(crate) const R34_TABLE_SELLERS: &str = "report-r34-table-sellers";
pub(crate) const COL_TODAY_TOTAL: &str = "report-col-today-total";
pub(crate) const COL_NET_SALE: &str = "report-col-net-sale";
pub(crate) const COL_OTHER_ENTRIES: &str = "report-col-other-entries";
pub(crate) const COL_PAID_TODAY: &str = "report-col-paid-today";
/// موقع پر جمع (PRD FR-12.44): R3, R4, R5 and their print.
pub(crate) const COL_PAID_ON_SPOT: &str = "report-col-paid-on-spot";
/// کھاتے میں باقی (PRD FR-12.44): R3, R4, R5 and their print.
pub(crate) const COL_LEFT_ON_ACCOUNT: &str = "report-col-left-on-account";
pub(crate) const COL_NEW_BALANCE: &str = "report-col-new-balance";
pub(crate) const R34_COMMISSION: &str = "report-r34-commission";
pub(crate) const R34_CASH_OPENING: &str = "report-r34-cash-opening";
pub(crate) const R34_CASH_IN: &str = "report-r34-cash-in";
pub(crate) const R34_CASH_OUT: &str = "report-r34-cash-out";
pub(crate) const R34_CASH_CLOSING: &str = "report-r34-cash-closing";
pub(crate) const R34_RECEIPTS: &str = "report-r34-receipts";
pub(crate) const R34_PAYMENTS: &str = "report-r34-payments";
pub(crate) const R34_ADVANCES: &str = "report-r34-advances";
pub(crate) const R34_EXPENSES: &str = "report-r34-expenses";
pub(crate) const R34_PARTNER_TAKEN: &str = "report-r34-partner-taken";
pub(crate) const R34_PARTNER_RETURNED: &str = "report-r34-partner-returned";
pub(crate) const R34_CAPITAL: &str = "report-r34-capital";
pub(crate) const R34_MONEY_LENT: &str = "report-r34-money-lent";
pub(crate) const R34_MONEY_LENT_BACK: &str = "report-r34-money-lent-back";
pub(crate) const R34_TRIPS_BOUGHT: &str = "report-r34-trips-bought";
pub(crate) const R34_TRIPS_SOLD: &str = "report-r34-trips-sold";
pub(crate) const R34_GARDENS_PAID: &str = "report-r34-gardens-paid";
pub(crate) const R34_GARDENS_IN: &str = "report-r34-gardens-in";
pub(crate) const R34_PARTNER_SHARES: &str = "report-r34-partner-shares";
pub(crate) const R34_BUYERS_DUES: &str = "report-r34-buyers-dues";
pub(crate) const R34_SELLERS_DUES: &str = "report-r34-sellers-dues";
pub(crate) const R34_DEAD_AMOUNT: &str = "report-r34-dead-amount";
pub(crate) const R34_TOTAL_DUES: &str = "report-r34-total-dues";
pub(crate) const R34_OPEN_LOTS: &str = "report-r34-open-lots";
pub(crate) const R34_OPEN_QTY: &str = "report-r34-open-qty";
pub(crate) const SECTION_SHOP_EXPENSES: &str = "report-section-shop-expenses";
pub(crate) const SECTION_PARTNER_MONEY: &str = "report-section-partner-money";

pub(crate) const COL_STATUS: &str = "report-col-status";

// The state of a line.
pub(crate) const STATUS_CANCELLED: &str = "report-status-cancelled";

// The sections of R24.
pub(crate) const SECTION_PAYABLE: &str = "report-section-payable";
pub(crate) const SECTION_OWES_FIRM: &str = "report-section-owes-firm";

// Summary lines of R30.
pub(crate) const R30_INCOME: &str = "report-r30-income";
pub(crate) const R30_EXPENSES: &str = "report-r30-expenses";
pub(crate) const R30_PROFIT: &str = "report-r30-profit";

// Filters echoed in a print header, shown as the label alone.
pub(crate) const FILTER_PAID: &str = "report-filter-paid";
pub(crate) const FILTER_DUE: &str = "report-filter-due";
pub(crate) const FILTER_BY_DAY: &str = "report-filter-by-day";
pub(crate) const FILTER_BY_MONTH: &str = "report-filter-by-month";

// Labels of summary and total lines.
pub(crate) const TOTAL: &str = "report-total";
pub(crate) const OPENING_BALANCE: &str = "report-opening-balance";
/// The balance of a party at the start of the period of R13 and R14: پچھلا بقایا / Previous Balance.
/// ابتدائی بقایا (`OPENING_BALANCE`) is the account's own opening row (PRD FR-19.16, glossary v1.43;
/// plan 80 R5-4).
pub(crate) const PERIOD_START_BALANCE: &str = "report-period-start-balance";
pub(crate) const CLOSING_BALANCE: &str = "report-closing-balance";
/// The closing balances of two linked accounts added together (PRD E10), on R13 and R14.
pub(crate) const LINKED_COMBINED: &str = "report-linked-combined";
pub(crate) const DIFFERENCE: &str = "report-difference";
pub(crate) const STATEMENT_BOUGHT: &str = "report-statement-bought";
pub(crate) const STATEMENT_SOLD: &str = "report-statement-sold";
pub(crate) const STATEMENT_PAID: &str = "report-statement-paid";
pub(crate) const STATEMENT_DEBIT: &str = "report-statement-debit";
pub(crate) const STATEMENT_CREDIT: &str = "report-statement-credit";

// The side of a balance.
pub(crate) const SIDE_DR: &str = "report-side-dr";
pub(crate) const SIDE_CR: &str = "report-side-cr";
pub(crate) const SIDE_ZERO: &str = "report-side-zero";

// The filters echoed in a print header.
pub(crate) const FILTER_FROM: &str = "report-filter-from";
pub(crate) const FILTER_TO: &str = "report-filter-to";
pub(crate) const FILTER_AS_OF: &str = "report-filter-as-of";
/// The day of the party day sheet (R35): a sheet is for one day, not "as of" a day.
pub(crate) const FILTER_DAY: &str = "report-filter-day";
pub(crate) const FILTER_PARTY: &str = "report-filter-party";
pub(crate) const FILTER_SELLER: &str = "report-filter-seller";
pub(crate) const FILTER_ZAMINDAR: &str = "report-filter-zamindar";
pub(crate) const FILTER_ITEM: &str = "report-filter-item";
/// The group words of the items, پھل and سبزی (PRD v1.29): each is the whole fact of the header.
pub(crate) const FILTER_GROUP_FRUIT: &str = "masters-item-group-fruit";
pub(crate) const FILTER_GROUP_VEGETABLE: &str = "masters-item-group-vegetable";
/// R27 under a group: a bill with lots of both groups shows only this group's lots (PRD v1.31).
/// A whole header fact with no value; the words are in the Fluent files.
pub(crate) const R27_GROUP_NOTE: &str = "report-r27-group-note";
pub(crate) const FILTER_CITY: &str = "report-filter-city";
pub(crate) const FILTER_ADDA: &str = "report-filter-adda";
pub(crate) const FILTER_PARTNER: &str = "report-filter-partner";
// R33 says how it is laid out; the label is the whole fact.
pub(crate) const FILTER_TRIP_BY_TRIP: &str = "report-filter-trip-by-trip";
pub(crate) const FILTER_TRIP_BY_ITEM: &str = "report-filter-trip-by-item";
/// R10 by item: a whole header fact with no value (the words are in the Fluent files).
pub(crate) const FILTER_STOCK_BY_ITEM: &str = "report-filter-stock-by-item";
pub(crate) const FILTER_TRIP_BY_DAY: &str = "report-filter-trip-by-day";
pub(crate) const FILTER_TRIP_BY_MONTH: &str = "report-filter-trip-by-month";
pub(crate) const FILTER_TRIP_BY_PARTNER: &str = "report-filter-trip-by-partner";
pub(crate) const FILTER_DETAIL: &str = "report-filter-detail";
pub(crate) const FILTER_BALANCE_ONLY: &str = "report-filter-balance-only";

/// The ID of the title of a report: `report-r11-title`.
pub(crate) fn title_id(code: &str) -> String {
    // R38 is the dead amount; its title is the one of its own screen (`dead.ftl`, plan 40).
    if code == "R38" {
        return "dead-report-title".to_owned();
    }
    format!("report-{}-title", code.to_ascii_lowercase())
}

/// The posting types the journal can hold (Architecture 15.7, after migration 0006), and the
/// document kinds that have no posting but still print as a document: `garden_arrival` (مال آیا,
/// PRD FR-12.40), which posts nothing.
const POSTING_TYPES: &[&str] = &[
    "bikri_advance",
    "buyer_advance",
    "bikri_first",
    "bikri_later",
    "reversal",
    "receipt",
    "payment",
    "advance",
    "shop_expense",
    "personal_expense",
    "personal_return",
    "money_lent",
    "money_lent_return",
    "capital_in",
    "capital_out",
    "khata_out",
    "khata_in",
    "purchase",
    "trip_cost",
    "garden_payment",
    "venture_receipt",
    "garden_close",
    "garden_arrival",
    "fruit_taken",
    "general",
    "opening",
    "month_close",
];

/// The ID of the document label of a posting type: `report-doc-bikri-first`. A type this list
/// does not know gets `report-doc-other`, so a new type never shows an empty cell.
pub(crate) fn doc_id(posting_type: &str) -> String {
    if POSTING_TYPES.contains(&posting_type) {
        format!("report-doc-{}", posting_type.replace('_', "-"))
    } else {
        "report-doc-other".to_owned()
    }
}

/// The document label of an entry, from its posting type and its source. The پیشگی typed on a lot
/// (posting type `advance`, source a بکری, PRD FR-12.52 v1.57) is `report-doc-bikri-advance`
/// ("Advance with sale 5": the number is the بکری's), so it is never read as the number of a
/// پیشگی voucher.
pub(crate) fn doc_id_of(posting_type: &str, source_type: &str) -> String {
    if posting_type == "advance" && source_type == "bikri" {
        doc_id("bikri_advance")
    } else {
        doc_id(posting_type)
    }
}

/// The document label of a row of the cash book (R12): a پیشگی typed to a buyer, saved as cash
/// lent, is `report-doc-buyer-advance` (PRD FR-15.11 v1.60); every other row is [`doc_id_of`].
pub(crate) fn doc_id_of_cash(row: &mandi_db::cashbook::CashRow) -> String {
    if row.kind == "buyer_advance" {
        doc_id("buyer_advance")
    } else {
        doc_id_of(&row.posting_type, &row.source_type)
    }
}

/// Every posting type with a document label, for the Fluent check.
pub fn posting_types() -> &'static [&'static str] {
    POSTING_TYPES
}

pub(crate) const R35_TOTAL_WITH_DEAD: &str = "report-r35-total-with-dead";
// Column headings and labels of R38, the dead amount (plan 40, PRD FR-10.10). The words are the
// ones of `dead.ftl`, which the screen of the dead amount uses too.
pub(crate) const COL_DEAD_PARTY: &str = "dead-col-party";
pub(crate) const COL_DEAD_TYPE: &str = "dead-col-type";
pub(crate) const COL_DEAD_REASON: &str = "dead-col-reason";
pub(crate) const COL_DEAD_NOTE: &str = "dead-col-note";
pub(crate) const COL_DEAD_DATE: &str = "dead-col-date";
pub(crate) const COL_OWED_THEN: &str = "dead-col-owed-then";
pub(crate) const COL_RECOVERED: &str = "dead-col-recovered";
pub(crate) const COL_CORRECTIONS: &str = "dead-col-corrections";
pub(crate) const COL_STILL_OWED: &str = "dead-col-still-owed";
pub(crate) const COL_LAST_RECOVERY: &str = "dead-col-last-recovery";
pub(crate) const COL_DEAD_STATUS: &str = "dead-col-status";
pub(crate) const R38_TYPE_BUYER: &str = "dead-type-buyer";
pub(crate) const R38_TYPE_SELLER: &str = "dead-type-seller";
pub(crate) const R38_TYPE_MONEY_LENT: &str = "dead-type-money_lent";
pub(crate) const R38_REASON_DIED: &str = "dead-reason-died";
pub(crate) const R38_REASON_LEFT: &str = "dead-reason-left";
pub(crate) const R38_REASON_OTHER: &str = "dead-reason-other";
pub(crate) const R38_STATUS_OWING: &str = "dead-status-owing";
pub(crate) const R38_STATUS_RECOVERED: &str = "dead-status-recovered";
pub(crate) const R38_STATUS_UNDONE: &str = "dead-status-undone";
pub(crate) const R38_STATUS_CREDIT: &str = "dead-status-credit";

/// The Fluent ID of the word of a quality (PRD FR-12.42).
pub(crate) const fn grade_id(grade: mandi_core::bikri::SaleGrade) -> &'static str {
    match grade {
        mandi_core::bikri::SaleGrade::First => GRADE_FIRST,
        mandi_core::bikri::SaleGrade::Second => GRADE_SECOND,
        mandi_core::bikri::SaleGrade::Third => GRADE_THIRD,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_id_is_the_report_code_in_lower_case() {
        assert_eq!(title_id("R11"), "report-r11-title");
    }

    #[test]
    fn every_posting_type_has_a_document_label_and_an_unknown_one_a_fallback() {
        assert_eq!(doc_id("bikri_first"), "report-doc-bikri-first");
        assert_eq!(doc_id("money_lent_return"), "report-doc-money-lent-return");
        assert_eq!(doc_id("something_new"), "report-doc-other");
        for kind in posting_types() {
            assert!(doc_id(kind).starts_with("report-doc-"));
            assert_ne!(doc_id(kind), "report-doc-other");
        }
    }
}

#[cfg(test)]
mod doc_label_tests {
    use super::*;

    /// The label of the entry in the روکڑ بک, R11 and R13 (PRD FR-12.52 v1.57): the پیشگی typed on a
    /// lot is "Advance with sale 5", never read as the number of a پیشگی voucher.
    #[test]
    fn the_advance_of_a_lot_is_labelled_with_the_sale_and_a_voucher_advance_is_not() {
        assert_eq!(doc_id_of("advance", "bikri"), "report-doc-bikri-advance");
        assert_eq!(doc_id_of("advance", "voucher"), "report-doc-advance");
        assert_eq!(doc_id_of("bikri_first", "bikri"), "report-doc-bikri-first");
        assert_eq!(doc_id_of("reversal", "bikri"), "report-doc-reversal");
        assert!(posting_types().contains(&"bikri_advance"));
    }
}
