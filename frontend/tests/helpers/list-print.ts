// Test helper: the whole-list print of the روکڑ lists (plan 112) answered like a healthy backend. The
// wrappers (`features/vouchers/api` and `features/cashbook/api`) must be mocked with vi.mock in the test
// file; this sets their answers. The sheet is the shape the backend writes: every row and the totals,
// already in the print language.

import { vi } from 'vitest';
import type { Language } from '../../src/bindings/Language';
import type { TablePrintData } from '../../src/bindings/TablePrintData';
import * as cashbookApi from '../../src/features/cashbook/api';
import * as vouchersApi from '../../src/features/vouchers/api';
import { adhariPrintData } from './day-slips';
import { printOutcomeFor } from './print-job';

/** A sheet of two receipts, with the backend's total over them. */
export function listPrintData(language: Language, rows = 2): TablePrintData {
  const frame = adhariPrintData(language).frame;
  const name = language === 'ur' ? 'اکرم ٹول ٹیکس' : 'Akram Toll Tax';
  const cells = [
    { type: 'text' as const, text: 'R-1' },
    { type: 'date' as const, text: '10-10-2026' },
    { type: 'names' as const, text: name },
    { type: 'money' as const, text: '10,000' },
  ];
  return {
    frame: {
      ...frame,
      header: {
        ...frame.header,
        title_id: 'vouchers-list-title-receipt',
        facts: [],
      },
    },
    paper: 'a4',
    columns: [
      { key: 'number', title_id: 'vouchers-col-number', kind: 'text' },
      { key: 'date', title_id: 'vouchers-col-date', kind: 'date' },
      { key: 'account', title_id: 'vouchers-col-account', kind: 'party' },
      { key: 'amount', title_id: 'vouchers-col-amount', kind: 'money' },
    ],
    column_labels: [null, null, null, null],
    rows: Array.from({ length: rows }, () => ({ cells, kind: 'normal' as const })),
    row_count: String(rows),
    totals_label_id: 'report-total',
    totals: [
      { type: 'empty' },
      { type: 'empty' },
      { type: 'empty' },
      { type: 'money', text: rows === 0 ? '0' : '20,000' },
    ],
    words: null,
    extra_totals: [],
  };
}

/** Makes the data and print commands of both list prints answer; `rows` is how many rows a sheet has. */
export function fakeListPrint(rows = 2): void {
  vi.mocked(vouchersApi.vouchersListPrintData).mockImplementation((input) =>
    Promise.resolve(listPrintData(input.language, rows)),
  );
  vi.mocked(vouchersApi.vouchersPrintList).mockImplementation((input) =>
    Promise.resolve(printOutcomeFor(input.to, `list-${input.sheet.language}.pdf`)),
  );
  vi.mocked(cashbookApi.partnerTakesPrintData).mockImplementation((input) =>
    Promise.resolve(listPrintData(input.language, rows)),
  );
  vi.mocked(cashbookApi.partnerTakesPrint).mockImplementation((input) =>
    Promise.resolve(printOutcomeFor(input.to, `takes-${input.sheet.language}.pdf`)),
  );
}
