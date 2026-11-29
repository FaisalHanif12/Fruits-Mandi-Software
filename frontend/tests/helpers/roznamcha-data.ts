// The day book of the worked day (PRD Section 4, FR-19.18, plan 103 Section 4): 10-10-2026, after
// Events 1 to 5. Cash at the start 50,000, in 22,800, out 14,316, at the end 58,484; بکری 2,
// وصولی 1, ادائیگی 1, خرچہ 2 (دکان 1, ذاتی 1); Σ بنام = Σ جمع = 81,480; the block of بکری 1
// totals 36,564 = 36,564. Every figure is written out by hand from the PRD: nothing here (and nothing
// in the screen) adds up money. The shapes are the generated ones.

import type { CashRefs } from '../../src/bindings/CashRefs';
import type { LotName } from '../../src/bindings/LotName';
import type { RecordRef } from '../../src/bindings/RecordRef';
import type { RoznamchaDay } from '../../src/bindings/RoznamchaDay';
import type { RoznamchaEntry } from '../../src/bindings/RoznamchaEntry';
import type { RoznamchaKindTotal } from '../../src/bindings/RoznamchaKindTotal';
import type { RoznamchaLine } from '../../src/bindings/RoznamchaLine';
import type { RoznamchaSummary } from '../../src/bindings/RoznamchaSummary';
import type { RoznamchaTypeTotal } from '../../src/bindings/RoznamchaTypeTotal';
import { paisaForTest } from './paisa';

export const rupees = (value: number) => paisaForTest(value * 100);

export const account = (id: number, code: string, name_ur: string, name_en: string): RecordRef => ({
  id,
  code,
  name_ur,
  name_en,
});

export const CASH = account(1, '01010001', 'روکڑ', 'Cash');
export const AKRAM = account(21, '0020', 'اکرم ٹول ٹیکس', 'Akram Toll Tax');
export const ARSHAD = account(22, '0021', 'ارشد ملتانی', 'Arshad Multani');
export const RAHIM = account(19, '0010', 'رحیم', 'Rahim');
export const KARIM = account(20, '0011', 'کریم', 'Karim');
export const SHAHID = account(30, '0030', 'شاہد', 'Shahid');
export const COMMISSION_SELLER = account(
  41,
  '04010001',
  'کمیشن آمدن (بیوپاری)',
  'Commission Income (Seller)',
);
export const COMMISSION_BUYER = account(
  42,
  '04010002',
  'کمیشن آمدن (گاہک)',
  'Commission Income (Buyer)',
);
export const LAGA = account(43, '04010003', 'لاگا آمدن', 'Laga Income');
export const PHONE = account(44, '04010004', 'فون آمدن', 'Phone Charge Income');
export const LABOUR = account(51, '02010001', 'مزدوری کھاتہ', 'Labour Payable');
export const FREIGHT = account(52, '02010002', 'کرایہ کھاتہ', 'Freight Payable');
export const MUNSHIANA = account(54, '02010004', 'منشیانہ کھاتہ', 'Munshiana Payable');
export const ELECTRICITY = account(61, '05010001', 'بجلی', 'Electricity');
export const DRAWINGS_A = account(63, '06030001', 'ذاتی خرچہ، الف', 'Drawings, Partner A');

const ref = (id: number, ur: string, en: string): RecordRef => ({
  id,
  code: '',
  name_ur: ur,
  name_en: en,
});
const BANANA = ref(4, 'کیلا', 'Banana');
const APPLE = ref(5, 'سیب', 'Apple');
export const PARTNER_A = ref(1, 'الف', 'Partner A');

const lot = (id: number, seller: RecordRef, item: RecordRef): LotName => ({
  lot_id: id,
  seller,
  item,
  counter: 1,
});

const NO_REFS: CashRefs = {
  parties: [],
  party_count: 0,
  partner: null,
  garden: null,
  trip: null,
  expense_head: null,
};

export const refsOf = (part: Partial<CashRefs>): CashRefs => ({
  ...NO_REFS,
  party_count: part.parties?.length ?? 0,
  ...part,
});

/** One journal line: the amount is on the debit side or the credit side. */
export function line(lineNo: number, who: RecordRef, debit: number, credit: number): RoznamchaLine {
  return {
    line_no: lineNo,
    account: who,
    narration: null,
    dr_paisa: rupees(debit),
    cr_paisa: rupees(credit),
  };
}

type EntryParts = Partial<RoznamchaEntry> &
  Pick<RoznamchaEntry, 'entry_id' | 'entry_type' | 'kind' | 'number' | 'lines'> & { total: number };

/** One block, with the usual values for what is not given. */
export function entry({ total, ...parts }: EntryParts): RoznamchaEntry {
  return {
    saved_at: '2026-10-10T04:40:00.000Z',
    status: 'live',
    is_cancelled: false,
    edited: null,
    refs: NO_REFS,
    lots: [],
    narration: null,
    source: { kind: 'voucher', id: parts.entry_id },
    dr_total_paisa: rupees(total),
    cr_total_paisa: rupees(total),
    ...parts,
  };
}

export const BIKRI_1 = entry({
  entry_id: 3,
  entry_type: 'bikri',
  kind: 'bikri',
  number: 1,
  saved_at: '2026-10-10T04:40:00.000Z',
  lots: [lot(7, RAHIM, BANANA)],
  source: { kind: 'bikri', id: 41 },
  total: 36_564,
  lines: [
    line(1, AKRAM, 12_880, 0),
    line(2, ARSHAD, 18_684, 0),
    line(3, RAHIM, 0, 24_316),
    line(4, COMMISSION_SELLER, 0, 1_764),
    line(5, COMMISSION_BUYER, 0, 1_764),
    line(6, LAGA, 0, 400),
    line(7, PHONE, 0, 20),
    line(8, LABOUR, 0, 250),
    line(9, FREIGHT, 0, 3_000),
    line(10, MUNSHIANA, 0, 50),
    line(11, RAHIM, 5_000, 0),
    line(12, CASH, 0, 5_000),
  ],
});

export const BIKRI_2 = entry({
  entry_id: 4,
  entry_type: 'bikri',
  kind: 'bikri',
  number: 2,
  saved_at: '2026-10-10T06:05:00.000Z',
  lots: [lot(8, KARIM, APPLE)],
  source: { kind: 'bikri', id: 42 },
  total: 25_600,
  lines: [
    line(1, SHAHID, 12_800, 0),
    line(2, KARIM, 0, 10_160),
    line(3, COMMISSION_SELLER, 0, 720),
    line(4, COMMISSION_BUYER, 0, 720),
    line(5, LAGA, 0, 80),
    line(6, PHONE, 0, 20),
    line(7, LABOUR, 0, 50),
    line(8, FREIGHT, 0, 1_000),
    line(9, MUNSHIANA, 0, 50),
    line(10, CASH, 12_800, 0),
    line(11, SHAHID, 0, 12_800),
  ],
});

export const RECEIPT_1 = entry({
  entry_id: 5,
  entry_type: 'receipt',
  kind: 'receipt',
  number: 1,
  saved_at: '2026-10-10T08:20:00.000Z',
  refs: refsOf({ parties: [AKRAM] }),
  source: { kind: 'voucher', id: 101 },
  total: 10_000,
  lines: [line(1, CASH, 10_000, 0), line(2, AKRAM, 0, 10_000)],
});

export const PAYMENT_1 = entry({
  entry_id: 6,
  entry_type: 'payment',
  kind: 'payment',
  number: 1,
  saved_at: '2026-10-10T11:05:00.000Z',
  refs: refsOf({ parties: [RAHIM] }),
  source: { kind: 'voucher', id: 102 },
  total: 4_316,
  lines: [line(1, RAHIM, 4_316, 0), line(2, CASH, 0, 4_316)],
});

export const SHOP_EXPENSE_1 = entry({
  entry_id: 7,
  entry_type: 'expense',
  kind: 'shop_expense',
  number: 1,
  saved_at: '2026-10-10T13:10:00.000Z',
  refs: refsOf({ expense_head: ELECTRICITY }),
  source: { kind: 'voucher', id: 103 },
  total: 3_000,
  lines: [line(1, ELECTRICITY, 3_000, 0), line(2, CASH, 0, 3_000)],
});

export const DRAWING_1 = entry({
  entry_id: 8,
  entry_type: 'expense',
  kind: 'personal_expense',
  number: 1,
  saved_at: '2026-10-10T16:30:00.000Z',
  refs: refsOf({ partner: PARTNER_A }),
  narration: 'گھر کا خرچ',
  source: { kind: 'voucher', id: 104 },
  total: 2_000,
  lines: [line(1, DRAWINGS_A, 2_000, 0), line(2, CASH, 0, 2_000)],
});

export const WORKED_ENTRIES: readonly RoznamchaEntry[] = [
  BIKRI_1,
  BIKRI_2,
  RECEIPT_1,
  PAYMENT_1,
  SHOP_EXPENSE_1,
  DRAWING_1,
];

const kindTotal = (
  kind: RoznamchaKindTotal['kind'],
  count: number,
  total: number,
): RoznamchaKindTotal => ({ kind, count, total_paisa: rupees(total) });

const typeTotal = (
  entry_type: RoznamchaTypeTotal['entry_type'],
  count: number,
  total: number,
  kinds: RoznamchaKindTotal[],
): RoznamchaTypeTotal => ({ entry_type, count, total_paisa: rupees(total), kinds });

export const WORKED_TYPES: RoznamchaTypeTotal[] = [
  typeTotal('bikri', 2, 62_164, [kindTotal('bikri', 2, 62_164)]),
  typeTotal('receipt', 1, 10_000, [kindTotal('receipt', 1, 10_000)]),
  typeTotal('payment', 1, 4_316, [kindTotal('payment', 1, 4_316)]),
  typeTotal('expense', 2, 5_000, [
    kindTotal('shop_expense', 1, 3_000),
    kindTotal('personal_expense', 1, 2_000),
  ]),
];

export const WORKED_SUMMARY: RoznamchaSummary = {
  cash_start_paisa: rupees(50_000),
  cash_in_paisa: rupees(22_800),
  cash_out_paisa: rupees(14_316),
  cash_end_paisa: rupees(58_484),
  entry_count: 6,
  // 36,564 + 25,600 + 10,000 + 4,316 + 3,000 + 2,000 = 81,480.
  dr_total_paisa: rupees(81_480),
  cr_total_paisa: rupees(81_480),
  balanced: true,
  by_type: WORKED_TYPES,
};

/** The day as the backend gives it, with any part changed. */
export function roznamchaDayOf(part: Partial<RoznamchaDay> = {}): RoznamchaDay {
  const entries = part.entries ?? [...WORKED_ENTRIES];
  return {
    date: '2026-10-10',
    today: '2026-10-10',
    previous_date: '2026-10-09',
    next_date: null,
    first_entry_date: '2026-08-31',
    party: null,
    day_state: 'open',
    summary: WORKED_SUMMARY,
    total_count: entries.length,
    offset: 0,
    limit: 25,
    ...part,
    entries,
  };
}

/** A day with no entry: cash carries over and nothing moved. */
export function emptyDay(date: string, part: Partial<RoznamchaDay> = {}): RoznamchaDay {
  return roznamchaDayOf({
    date,
    entries: [],
    total_count: 0,
    summary: {
      cash_start_paisa: rupees(50_000),
      cash_in_paisa: rupees(0),
      cash_out_paisa: rupees(0),
      cash_end_paisa: rupees(50_000),
      entry_count: 0,
      dr_total_paisa: rupees(0),
      cr_total_paisa: rupees(0),
      balanced: true,
      by_type: [],
    },
    ...part,
  });
}
