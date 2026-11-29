// The printed day book of the worked day (plan 103, PRD FR-19.18), in Urdu or English, as the backend
// would send it: every figure, date and name already written. The figures are written out by hand
// from the PRD; nothing here adds up money. Used by the development page and the tests.

import type { RoznamchaPrintData } from '../../src/bindings/RoznamchaPrintData';
import type { RoznamchaPrintEntry } from '../../src/bindings/RoznamchaPrintEntry';
import type { RoznamchaPrintInput } from '../../src/bindings/RoznamchaPrintInput';
import { printFrameFor } from './print-frame-real';

type Language = 'ur' | 'en';

const NAMES: Record<string, readonly [string, string]> = {
  akram: ['اکرم ٹول ٹیکس', 'Akram Toll Tax'],
  arshad: ['ارشد ملتانی', 'Arshad Multani'],
  rahim: ['رحیم', 'Rahim'],
  karim: ['کریم', 'Karim'],
  shahid: ['شاہد', 'Shahid'],
  comm_s: ['کمیشن آمدن (بیوپاری)', 'Commission Income (Seller)'],
  comm_b: ['کمیشن آمدن (گاہک)', 'Commission Income (Buyer)'],
  laga: ['لاگا آمدن', 'Laga Income'],
  phone: ['فون آمدن', 'Phone Charge Income'],
  labour: ['مزدوری کھاتہ', 'Labour Payable'],
  freight: ['کرایہ کھاتہ', 'Freight Payable'],
  munshiana: ['منشیانہ کھاتہ', 'Munshiana Payable'],
  cash: ['روکڑ', 'Cash'],
  electricity: ['بجلی', 'Electricity'],
  drawings: ['ذاتی خرچہ، الف', 'Drawings, Partner A'],
};

const CODES: Record<string, string> = {
  akram: '0020',
  arshad: '0021',
  rahim: '0010',
  karim: '0011',
  shahid: '0030',
  comm_s: '04010001',
  comm_b: '04010002',
  laga: '04010003',
  phone: '04010004',
  labour: '02010001',
  freight: '02010002',
  munshiana: '02010004',
  cash: '01010001',
  electricity: '05010001',
  drawings: '06030001',
};

function name(language: Language, key: string): string {
  const pair = NAMES[key] ?? [key, key];
  return language === 'ur' ? pair[0] : pair[1];
}

type Line = readonly [string, string, string];

function entry(
  language: Language,
  parts: Partial<RoznamchaPrintEntry> &
    Pick<RoznamchaPrintEntry, 'entry_type' | 'kind' | 'number' | 'saved_time'> & {
      total: string;
      lineList: readonly Line[];
    },
): RoznamchaPrintEntry {
  const { total, lineList, ...rest } = parts;
  return {
    saved_date: '10-10-2026',
    status: 'live',
    is_cancelled: false,
    edited: null,
    parties: [],
    more_parties: null,
    partner: null,
    expense_head: null,
    garden: null,
    trip: null,
    lots: [],
    narration: null,
    lines: lineList.map(([key, dr, cr]) => ({
      code: CODES[key] ?? '',
      name: name(language, key),
      narration: null,
      dr,
      cr,
    })),
    dr_total: total,
    cr_total: total,
    ...rest,
  };
}

function entries(language: Language): RoznamchaPrintEntry[] {
  const lotName = (seller: string, itemUr: string, itemEn: string) =>
    language === 'ur'
      ? `${name(language, seller)}، ${itemUr}-1`
      : `${name(language, seller)}, ${itemEn}-1`;
  return [
    entry(language, {
      entry_type: 'bikri',
      kind: 'bikri',
      number: '1',
      saved_time: '09:40',
      lots: [lotName('rahim', 'کیلا', 'Banana')],
      total: '36,564',
      lineList: [
        ['akram', '12,880', ''],
        ['arshad', '18,684', ''],
        ['rahim', '', '24,316'],
        ['comm_s', '', '1,764'],
        ['comm_b', '', '1,764'],
        ['laga', '', '400'],
        ['phone', '', '20'],
        ['labour', '', '250'],
        ['freight', '', '3,000'],
        ['munshiana', '', '50'],
        ['rahim', '5,000', ''],
        ['cash', '', '5,000'],
      ],
    }),
    entry(language, {
      entry_type: 'bikri',
      kind: 'bikri',
      number: '2',
      saved_time: '11:05',
      lots: [lotName('karim', 'سیب', 'Apple')],
      total: '25,600',
      lineList: [
        ['shahid', '12,800', ''],
        ['karim', '', '10,160'],
        ['comm_s', '', '720'],
        ['comm_b', '', '720'],
        ['laga', '', '80'],
        ['phone', '', '20'],
        ['labour', '', '50'],
        ['freight', '', '1,000'],
        ['munshiana', '', '50'],
        ['cash', '12,800', ''],
        ['shahid', '', '12,800'],
      ],
    }),
    entry(language, {
      entry_type: 'receipt',
      kind: 'receipt',
      number: '1',
      saved_time: '13:20',
      parties: [name(language, 'akram')],
      edited: { date: '10-10-2026', time: '13:20', by: 'Owner', reason: null },
      total: '10,000',
      lineList: [
        ['cash', '10,000', ''],
        ['akram', '', '10,000'],
      ],
    }),
    entry(language, {
      entry_type: 'payment',
      kind: 'payment',
      number: '1',
      saved_time: '16:05',
      parties: [name(language, 'rahim')],
      total: '4,316',
      lineList: [
        ['rahim', '4,316', ''],
        ['cash', '', '4,316'],
      ],
    }),
    entry(language, {
      entry_type: 'expense',
      kind: 'shop_expense',
      number: '1',
      saved_time: '18:10',
      expense_head: name(language, 'electricity'),
      total: '3,000',
      lineList: [
        ['electricity', '3,000', ''],
        ['cash', '', '3,000'],
      ],
    }),
    entry(language, {
      entry_type: 'expense',
      kind: 'personal_expense',
      number: '1',
      saved_time: '21:30',
      partner: language === 'ur' ? 'الف' : 'Partner A',
      narration: 'گھر کا خرچ',
      total: '2,000',
      lineList: [
        ['drawings', '2,000', ''],
        ['cash', '', '2,000'],
      ],
    }),
  ];
}

const kind = (k: RoznamchaPrintEntry['kind'], count: string, total: string) => ({
  kind: k,
  count,
  total,
});

/** The print data the stand-in answers with, for the language and paper asked. */
export function roznamchaPrintDataOf(input: RoznamchaPrintInput): RoznamchaPrintData {
  const language = input.language;
  return {
    frame: printFrameFor({
      language,
      title_id: 'print-roznamcha-title',
      facts: [{ label_id: 'print-roznamcha-day', value: '10-10-2026' }],
    }),
    paper: input.paper ?? 'a4',
    date: '10-10-2026',
    date_iso: '2026-10-10',
    day_state: 'open',
    entry_type: input.filters?.entry_type ?? null,
    show_history: input.show_history,
    summary: {
      cash_start: '50,000',
      cash_in: '22,800',
      cash_out: '14,316',
      cash_end: '58,484',
      entry_count: '6',
      dr_total: '81,480',
      cr_total: '81,480',
      balanced: true,
      by_type: [
        { entry_type: 'bikri', count: '2', total: '62,164', kinds: [kind('bikri', '2', '62,164')] },
        { entry_type: 'receipt', count: '1', total: '10,000', kinds: [] },
        { entry_type: 'payment', count: '1', total: '4,316', kinds: [] },
        {
          entry_type: 'expense',
          count: '2',
          total: '5,000',
          kinds: [kind('shop_expense', '1', '3,000'), kind('personal_expense', '1', '2,000')],
        },
      ],
    },
    entries: entries(language),
  };
}
