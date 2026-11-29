// The names of the changed fields of an audit entry (PRD FR-21.3, plan 101 T6). The backend names a
// field by its path (`lots[0].sales[1].buyer_comm.amount_paisa`). Where the app already has words for
// that field, the detail shows them, with the lot and line it is in ("Lot 1 · Line 2 · Buyer
// commission"). A path with any part the app has no words for is shown as the backend names it, so
// nothing is guessed and the exact field is never hidden.

/** A field known by its whole path. */
const PATH_LABELS: Record<string, string> = {
  opening_time: 'settings-day-opening-time',
  closing_time: 'settings-day-closing-time',
  auto_day_close: 'settings-day-auto-close',
  number_grouping: 'settings-grouping-title',
  'firm.name_ur': 'settings-firm-name-ur',
  'firm.name_en': 'settings-firm-name-en',
  'firm.mandi_ur': 'settings-firm-mandi-ur',
  'firm.mandi_en': 'settings-firm-mandi-en',
  'firm.address': 'settings-firm-address',
  'firm.trade_mark': 'settings-firm-trade-mark',
  'firm.phone': 'audit-field-firm-phone',
  first_run: 'audit-field-first-run',
};

/** A field known by the end of its path, whatever record it belongs to. */
const LEAF_LABELS: Record<string, string> = {
  'buyer_comm.amount_paisa': 'bikri-col-buyer-comm',
  'seller_comm.amount_paisa': 'bikri-col-seller-comm',
  address: 'accounts-field-address',
  amount: 'cashbook-field-amount',
  amount_paisa: 'cashbook-field-amount',
  bill_date: 'cashbook-field-date',
  buyer_rate_paisa: 'audit-field-buyer-rate',
  buyer_total_paisa: 'bikri-col-buyer-total',
  buyer_value_paisa: 'audit-field-buyer-value',
  closed_at: 'audit-field-closed-at',
  closed_up_to_date: 'day-closed-up-to',
  code: 'accounts-col-code',
  collector_staff_id: 'accounts-field-collector',
  credit_allowed: 'accounts-field-credit-allowed',
  credit_limit_paisa: 'accounts-field-credit-limit',
  date: 'cashbook-field-date',
  default_marka_id: 'accounts-field-marka',
  entry_date: 'cashbook-field-date',
  expense_head_id: 'cashbook-field-head',
  linked_account_id: 'accounts-field-linked',
  name_en: 'accounts-field-name-en',
  name_ur: 'accounts-field-name-ur',
  narration: 'cashbook-field-narration',
  note: 'accounts-field-note',
  opening_cr_paisa: 'accounts-field-opening-cr',
  opening_date: 'accounts-field-opening-date',
  opening_dr_paisa: 'accounts-field-opening-dr',
  opening_is_advance: 'accounts-field-opening-advance',
  paid_paisa: 'bikri-col-paid-on-spot',
  paid_to: 'cashbook-field-paid-to',
  partner_id: 'cashbook-field-partner',
  phone1: 'accounts-field-phone1',
  phone2: 'accounts-field-phone2',
  qty: 'bikri-col-qty',
  qty_received: 'bikri-col-qty-received',
  rate_paisa: 'bikri-col-rate',
  reason: 'audit-col-reason',
  return_by: 'cashbook-field-return-by',
  return_by_date: 'cashbook-field-return-by',
  seller_amount_paisa: 'bikri-col-seller-amount',
  seller_rate_paisa: 'audit-field-seller-rate',
  tag: 'accounts-field-tag',
  taken_by: 'cashbook-field-taken-by',
  time: 'audit-field-time',
};

/** A numbered part of a path (`lots[0]`) and the words for it; its number counts from 1. */
const LIST_LABELS: Record<string, string> = {
  lots: 'audit-field-lot',
  sales: 'audit-field-line',
  lines: 'audit-field-line',
  contacts: 'settings-firm-contact-title',
};

type Say = (id: string, vars?: Record<string, string | number>) => string;

const SEGMENT = /^([a-z0-9_]+)\[(\d+)\]$/;

/** The words for a changed field, or its path as the backend names it when a part has no words. */
export function fieldName(path: string, say: Say): string {
  const whole = PATH_LABELS[path];
  if (whole !== undefined) return say(whole);
  const parts = path.split('.');
  const heads: string[] = [];
  let at = 0;
  // The numbered parts at the start name where the field is: the lot, then the line.
  while (at < parts.length - 1) {
    const numbered = SEGMENT.exec(parts[at] ?? '');
    const id = numbered === null ? undefined : LIST_LABELS[numbered[1] ?? ''];
    if (numbered === null || id === undefined) break;
    heads.push(say(id, { number: String(Number(numbered[2]) + 1) }));
    at += 1;
  }
  const leaf = LEAF_LABELS[parts.slice(at).join('.')];
  return leaf === undefined ? path : [...heads, say(leaf)].join(' · ');
}
