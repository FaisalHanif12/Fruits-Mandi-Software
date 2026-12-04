//! The Fluent message IDs the print data sends to the template (CLAUDE.md rule 7). The
//! frontend defines them in `print.ftl`, in Urdu and in English. Keep this list in step with it.

pub(super) const TITLE_SELLER_BILL: &str = "print-seller-bill-title";
pub(super) const TITLE_BUYER_SLIP: &str = "print-buyer-slip-title";
pub(super) const FACT_NUMBER: &str = "print-fact-number";
/// The number of a voucher slip. The sale documents use [`FACT_NUMBER`], which reads "Sale No.".
pub(super) const FACT_VOUCHER_NUMBER: &str = "print-fact-voucher-number";
pub(super) const FACT_DATE: &str = "print-fact-date";
pub(super) const FACT_BILL_DATE: &str = "print-fact-bill-date";
pub(super) const FACT_TRUCK: &str = "print-fact-truck";
pub(super) const PARTY_SELLER: &str = "print-party-seller";
pub(super) const PARTY_BUYER: &str = "print-party-buyer";
pub(super) const GROSS_SALE: &str = "print-gross-sale";
pub(super) const FREIGHT: &str = "print-freight";
pub(super) const COMMISSION: &str = "print-commission";
pub(super) const LABOUR: &str = "print-labour";
pub(super) const MUNSHIANA: &str = "print-munshiana";
pub(super) const CASH_PAID: &str = "print-cash-paid";
pub(super) const STORE_RENT: &str = "print-store-rent";
pub(super) const PHONE_CHARGE: &str = "print-phone-charge";
pub(super) const TOTAL_DEDUCTIONS: &str = "print-total-deductions";
pub(super) const NET_SALE: &str = "print-net-sale";
pub(super) const SELLER_OWES: &str = "print-seller-owes";
/// پیشگی: the advance the seller took with his lots (PRD FR-12.52 v1.57). Printed after the net,
/// only when there is one: it is not a deduction.
pub(super) const SELLER_ADVANCE: &str = "print-seller-advance";
pub(super) const ITEMS_VALUE: &str = "print-items-value";
pub(super) const BUYER_COMMISSION: &str = "print-buyer-commission";
pub(super) const LAGA: &str = "print-laga";
pub(super) const BUYER_PAYS: &str = "print-buyer-pays";
pub(super) const IN_WORDS: &str = "print-in-words";
pub(super) const PAYMENT_CASH: &str = "print-payment-cash";
pub(super) const PAYMENT_CREDIT: &str = "print-payment-credit";
/// موقع پر جمع and کھاتے میں باقی on a slip of a buyer who paid part of his bill on the spot (PRD
/// FR-12.44).
pub(super) const PAID_ON_SPOT: &str = "print-paid-on-spot";
pub(super) const LEFT_ON_ACCOUNT: &str = "print-left-on-account";

// The slip of a voucher (plan 15, PRD FR-15.2).
pub(super) const TITLE_RECEIPT_SLIP: &str = "print-receipt-slip-title";
pub(super) const TITLE_PAYMENT_SLIP: &str = "print-payment-slip-title";
pub(super) const TITLE_ADVANCE_SLIP: &str = "print-advance-slip-title";
pub(super) const FACT_REASON: &str = "print-fact-reason";
pub(super) const FACT_COLLECTOR: &str = "print-fact-collector";
pub(super) const FACT_NARRATION: &str = "print-fact-narration";
pub(super) const PARTY_ACCOUNT: &str = "print-party-account";
pub(super) const SLIP_AMOUNT_RECEIVED: &str = "print-slip-amount-received";
pub(super) const SLIP_AMOUNT_PAID: &str = "print-slip-amount-paid";
pub(super) const SLIP_AMOUNT_ADVANCE: &str = "print-slip-amount-advance";
// The slips of the other voucher kinds (plan 112).
pub(super) const TITLE_SHOP_EXPENSE_SLIP: &str = "print-shop-expense-slip-title";
pub(super) const TITLE_PERSONAL_EXPENSE_SLIP: &str = "print-personal-expense-slip-title";
pub(super) const TITLE_PERSONAL_RETURN_SLIP: &str = "print-personal-return-slip-title";
pub(super) const TITLE_MONEY_LENT_SLIP: &str = "print-money-lent-slip-title";
pub(super) const TITLE_MONEY_LENT_RETURN_SLIP: &str = "print-money-lent-return-slip-title";
pub(super) const TITLE_KHATA_OUT_SLIP: &str = "print-khata-out-slip-title";
pub(super) const TITLE_KHATA_IN_SLIP: &str = "print-khata-in-slip-title";
pub(super) const TITLE_GENERAL_SLIP: &str = "print-general-slip-title";
pub(super) const SLIP_AMOUNT_RETURNED: &str = "print-slip-amount-returned";
pub(super) const SLIP_AMOUNT_GENERAL: &str = "print-slip-amount-general";
pub(super) const FACT_PAID_TO: &str = "print-fact-paid-to";
pub(super) const FACT_TAKEN_BY: &str = "print-fact-taken-by";
pub(super) const FACT_RETURN_BY: &str = "print-fact-return-by";
/// The role of the party of a ذاتی خرچہ or its واپسی: the partner.
pub(super) const PARTY_PARTNER: &str = "print-fact-partner";

// The collection list (plan 17e, PRD FR-15.6). The facts reuse FACT_DATE and FACT_COLLECTOR.
pub(super) const TITLE_COLLECTION_LIST: &str = "print-collection-list-title";
pub(super) const FACT_CITY: &str = "print-fact-city";
pub(super) const COLLECTION_TOTAL: &str = "print-collection-total";

// The footer of every print (PRD FR-19.13): the print time and "Page x of y". Defined in
// `print.ftl` of the frontend.
pub(super) const FOOTER_PRINTED: &str = "print-printed-at";
pub(super) const FOOTER_PAGE: &str = "print-page-label";
pub(super) const FOOTER_PAGE_OF: &str = "print-page-of";
