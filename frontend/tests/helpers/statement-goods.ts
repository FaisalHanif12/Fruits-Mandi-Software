// Test doubles of plan 109 (PRD FR-12.47): a party's statement that shows what makes up each sale. مانی's
// numbers are the plan's worked example (01-12-2026): four بکری (goods + commission + لاگا = his بنام), cash
// lent 50,000, 21,360 paid on the spot, 30,000 brought forward, 193,000 بنام at the end. رحیم is the seller of
// the worked day (E2E-1): خام بکری 29,400, commission 1,764, other deductions 3,320, credit 24,316, with نقد
// 5,000 in the same row. A double adds no money (Code Standards F3): every figure is written out.

import type { Balance } from '../../src/bindings/Balance';
import type { BalanceSide } from '../../src/bindings/BalanceSide';
import type { Language } from '../../src/bindings/Language';
import type { PartyLedgerHead } from '../../src/bindings/PartyLedgerHead';
import type { ReportPrintCell } from '../../src/bindings/ReportPrintCell';
import type { ReportPrintDetailPart } from '../../src/bindings/ReportPrintDetailPart';
import type { StatementGoodsLine } from '../../src/bindings/StatementGoodsLine';
import type { StatementRows } from '../../src/bindings/StatementRows';
import type { StatementRowsRow } from '../../src/bindings/StatementRowsRow';
import type { TablePrintData } from '../../src/bindings/TablePrintData';
import { paisaForTest } from './paisa';
import { printFrameFor } from './print-frame-real';

const rupees = (value: number) => paisaForTest(value * 100);
const balance = (value: number, side: BalanceSide): Balance => ({
  amount_paisa: rupees(value),
  side,
});

type Goods = readonly [ur: string, en: string, qty: number, rate: number];

const goodsLine = ([ur, en, qty, rate]: Goods): StatementGoodsLine => ({
  item: { ur, en },
  qty,
  rate_paisa: rupees(rate),
});

interface RowSpec {
  date: string;
  id: number;
  type: string;
  number: number;
  goods?: readonly Goods[];
  /** goods value or خام بکری, commission, لاگا, other deductions. */
  figures?: [number, number, number, number];
  dr: number;
  cr: number;
  spot?: number;
  balance: [number, BalanceSide];
}

function row(spec: RowSpec): StatementRowsRow {
  const [goods, commission, laga, other] = spec.figures ?? [0, 0, 0, 0];
  return {
    date: spec.date,
    entry_id: spec.id,
    type_id: spec.type,
    number: spec.number,
    source: { kind: spec.goods === undefined ? 'voucher' : 'bikri', id: spec.number },
    dr_paisa: rupees(spec.dr),
    cr_paisa: rupees(spec.cr),
    on_spot_paisa: rupees(spec.spot ?? 0),
    balance: balance(spec.balance[0], spec.balance[1]),
    short: [],
    goods: (spec.goods ?? []).map(goodsLine),
    goods_paisa: rupees(goods),
    commission_paisa: rupees(commission),
    laga_paisa: rupees(laga),
    other_deductions_paisa: rupees(other),
    parts: [],
    narration: null,
    edited: null,
    is_reversal: false,
    is_replaced: false,
  };
}

export const HEAD_MANI: PartyLedgerHead = {
  account_id: 40,
  code: '0023',
  name_ur: 'مانی',
  name_en: 'Mani',
  kind: 'buyer',
  is_active: true,
  is_dead: false,
};

const MANI_ROWS: readonly StatementRowsRow[] = [
  row({
    date: '2026-10-02',
    id: 401,
    type: 'report-doc-bikri-first',
    number: 1,
    goods: [['آم', 'Mango', 20, 1_000]],
    figures: [20_000, 1_200, 160, 0],
    dr: 21_360,
    cr: 21_360,
    spot: 21_360,
    balance: [30_000, 'dr'],
  }),
  row({
    date: '2026-10-04',
    id: 402,
    type: 'report-doc-bikri-first',
    number: 2,
    goods: [['کیلا', 'Banana', 40, 400]],
    figures: [16_000, 960, 320, 0],
    dr: 17_280,
    cr: 0,
    balance: [47_280, 'dr'],
  }),
  row({
    date: '2026-10-06',
    id: 403,
    type: 'report-doc-bikri-first',
    number: 3,
    goods: [['مالٹا', 'Orange', 30, 2_000]],
    figures: [60_000, 3_600, 240, 0],
    dr: 63_840,
    cr: 0,
    balance: [111_120, 'dr'],
  }),
  row({
    date: '2026-10-08',
    id: 404,
    type: 'report-doc-bikri-first',
    number: 4,
    goods: [['آم', 'Mango', 10, 3_000]],
    figures: [30_000, 1_800, 80, 0],
    dr: 31_880,
    cr: 0,
    balance: [143_000, 'dr'],
  }),
  row({
    date: '2026-10-09',
    id: 405,
    type: 'report-doc-payment',
    number: 2,
    dr: 50_000,
    cr: 0,
    balance: [193_000, 'dr'],
  }),
];

/** مانی's 30 days that end on 10-10-2026: 30,000 owed before them, 193,000 بنام at their end. */
export const MANI_STATEMENT: StatementRows = {
  head: HEAD_MANI,
  from: '2026-09-11',
  to: '2026-10-10',
  brought_forward: balance(30_000, 'dr'),
  rows: [...MANI_ROWS],
  count: MANI_ROWS.length,
  goods_total_paisa: rupees(126_000),
  commission_total_paisa: rupees(7_560),
  laga_total_paisa: rupees(800),
  other_deductions_total_paisa: rupees(0),
  dr_total_paisa: rupees(184_360),
  cr_total_paisa: rupees(21_360),
  on_spot_total_paisa: rupees(21_360),
  closing: balance(193_000, 'dr'),
};

export const HEAD_RAHIM: PartyLedgerHead = {
  account_id: 41,
  code: '0010',
  name_ur: 'رحیم',
  name_en: 'Rahim',
  kind: 'seller',
  is_active: true,
  is_dead: false,
};

const RAHIM_ROWS: readonly StatementRowsRow[] = [
  row({
    date: '2026-10-10',
    id: 501,
    type: 'report-doc-bikri-first',
    number: 1,
    goods: [
      ['کیلا-1', 'Banana-1', 20, 600],
      ['کیلا-1', 'Banana-1', 30, 580],
    ],
    figures: [29_400, 1_764, 0, 3_320],
    dr: 5_000,
    cr: 24_316,
    balance: [4_316, 'cr'],
  }),
  row({
    date: '2026-10-10',
    id: 502,
    type: 'report-doc-payment',
    number: 1,
    dr: 4_316,
    cr: 0,
    balance: [0, 'zero'],
  }),
];

/** رحیم's 30 days that end on 10-10-2026: 15,000 بنام (his advance) before them, 0 at their end. */
export const RAHIM_STATEMENT: StatementRows = {
  head: HEAD_RAHIM,
  from: '2026-09-11',
  to: '2026-10-10',
  brought_forward: balance(15_000, 'dr'),
  rows: [...RAHIM_ROWS],
  count: RAHIM_ROWS.length,
  goods_total_paisa: rupees(29_400),
  commission_total_paisa: rupees(1_764),
  laga_total_paisa: rupees(0),
  other_deductions_total_paisa: rupees(3_320),
  dr_total_paisa: rupees(9_316),
  cr_total_paisa: rupees(24_316),
  on_spot_total_paisa: rupees(0),
  closing: balance(0, 'zero'),
};

// The same two statements as the backend writes them for print (plan 109): the columns of each side, a goods
// part for each goods line, and a 0 left empty. Written out, as the backend would send them.

const money = (text: string): ReportPrintCell =>
  text === '' ? { type: 'empty' } : { type: 'money', text };
const side = (text: string, sideId: 'dr' | 'cr' | 'zero'): ReportPrintCell => ({
  type: 'balance',
  text,
  side_id: sideId === 'zero' ? 'report-side-zero' : `common-side-${sideId}`,
});

type PrintGoods = readonly [ur: string, en: string, qty: string, rate: string];

function goodsParts(language: Language, lines: readonly PrintGoods[]): ReportPrintCell {
  const parts: ReportPrintDetailPart[] = lines.map(([ur, en, qty, rate]) => ({
    kind: 'goods',
    item: language === 'ur' ? ur : en,
    qty,
    rate,
  }));
  return { type: 'detail', parts };
}

function printRow(
  date: string,
  typeId: string,
  number: string,
  detail: ReportPrintCell,
  figures: readonly [string, string, string, string, string],
  after: ReportPrintCell,
): TablePrintData['rows'][number] {
  return {
    kind: 'normal',
    cells: [
      { type: 'date', text: date },
      { type: 'doc', type_id: typeId, number },
      detail,
      ...figures.map(money),
      after,
    ],
  };
}

const COLUMN_KEYS = {
  buyer: ['goods', 'commission', 'laga', 'debit', 'credit'],
  seller: ['gross', 'commission', 'deductions', 'credit', 'debit'],
} as const;

function columnsOf(kind: 'buyer' | 'seller'): TablePrintData['columns'] {
  return [
    { key: 'date', title_id: 'print-statement-rows-col-date', kind: 'date' },
    { key: 'entry', title_id: 'print-statement-rows-col-entry', kind: 'doc' },
    { key: 'detail', title_id: 'print-statement-rows-col-detail', kind: 'detail' },
    ...COLUMN_KEYS[kind].map((key) => ({
      key,
      title_id: `print-statement-rows-col-${key}`,
      kind: 'money' as const,
    })),
    { key: 'balance', title_id: 'print-statement-rows-col-balance', kind: 'balance' },
  ];
}

function broughtForward(amount: string): TablePrintData['rows'][number] {
  return {
    kind: 'normal',
    cells: [
      { type: 'date', text: '11-09-2026' },
      { type: 'label', id: 'print-statement-rows-brought-forward' },
      { type: 'empty' },
      { type: 'empty' },
      { type: 'empty' },
      { type: 'empty' },
      { type: 'empty' },
      { type: 'empty' },
      side(amount, 'dr'),
    ],
  };
}

function tablePrint(
  language: Language,
  kind: 'buyer' | 'seller',
  rows: TablePrintData['rows'],
  totals: readonly [string, string, string, string, string],
  closing: ReportPrintCell,
  party: string,
  words: string | null,
): TablePrintData {
  const columns = columnsOf(kind);
  return {
    frame: printFrameFor({
      language,
      title_id: 'print-statement-rows-title',
      facts: [
        { label_id: 'report-filter-from', value: '11-09-2026' },
        { label_id: 'report-filter-to', value: '10-10-2026' },
        { label_id: 'report-filter-party', value: party },
      ],
    }),
    paper: 'a4',
    columns,
    column_labels: columns.map(() => null),
    rows,
    row_count: String(rows.length - 1),
    totals_label_id: 'print-statement-rows-total',
    totals: [
      { type: 'empty' },
      { type: 'empty' },
      { type: 'empty' },
      ...totals.map((text): ReportPrintCell => ({ type: 'money', text })),
      closing,
    ],
    words: words === null ? null : { label_id: 'print-in-words', text: words },
    extra_totals: [],
  };
}

export function maniPrint(language: Language): TablePrintData {
  const sale = (
    date: string,
    number: string,
    line: PrintGoods,
    figures: readonly [string, string, string, string, string],
    after: string,
  ) =>
    printRow(
      date,
      'report-doc-bikri-first',
      number,
      goodsParts(language, [line]),
      figures,
      side(after, 'dr'),
    );
  return tablePrint(
    language,
    'buyer',
    [
      broughtForward('30,000'),
      sale(
        '02-10-2026',
        '1',
        ['آم', 'Mango', '20', '1,000'],
        ['20,000', '1,200', '160', '21,360', '21,360'],
        '30,000',
      ),
      sale(
        '04-10-2026',
        '2',
        ['کیلا', 'Banana', '40', '400'],
        ['16,000', '960', '320', '17,280', ''],
        '47,280',
      ),
      sale(
        '06-10-2026',
        '3',
        ['مالٹا', 'Orange', '30', '2,000'],
        ['60,000', '3,600', '240', '63,840', ''],
        '111,120',
      ),
      sale(
        '08-10-2026',
        '4',
        ['آم', 'Mango', '10', '3,000'],
        ['30,000', '1,800', '80', '31,880', ''],
        '143,000',
      ),
      printRow(
        '09-10-2026',
        'report-doc-payment',
        '2',
        { type: 'text', text: language === 'ur' ? 'گھر کا خرچ' : 'House expense' },
        ['', '', '', '50,000', ''],
        side('193,000', 'dr'),
      ),
    ],
    ['126,000', '7,560', '800', '184,360', '21,360'],
    side('193,000', 'dr'),
    language === 'ur' ? '0023 مانی' : '0023 Mani',
    language === 'ur'
      ? 'ایک لاکھ ترانوے ہزار روپے'
      : 'One hundred ninety-three thousand rupees only',
  );
}

export function rahimPrint(language: Language): TablePrintData {
  return tablePrint(
    language,
    'seller',
    [
      broughtForward('15,000'),
      printRow(
        '10-10-2026',
        'report-doc-bikri-first',
        '1',
        goodsParts(language, [
          ['کیلا-1', 'Banana-1', '20', '600'],
          ['کیلا-1', 'Banana-1', '30', '580'],
        ]),
        ['29,400', '1,764', '3,320', '24,316', '5,000'],
        side('4,316', 'cr'),
      ),
      printRow(
        '10-10-2026',
        'report-doc-payment',
        '1',
        { type: 'empty' },
        ['', '', '', '', '4,316'],
        side('0', 'zero'),
      ),
    ],
    ['29,400', '1,764', '3,320', '24,316', '9,316'],
    side('0', 'zero'),
    language === 'ur' ? '0010 رحیم' : '0010 Rahim',
    null,
  );
}
