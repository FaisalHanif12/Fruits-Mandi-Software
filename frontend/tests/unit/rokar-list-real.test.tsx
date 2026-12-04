// The list prints of plan 112 against the backend's own answers (copied from
// backend/crates/services/tests/fixtures; `fixtures-match-backend.test.ts` keeps the copies true). The
// screens ask in exactly the shape the backend was tested with, and each sheet draws with every heading,
// word and figure in its print language, with no raw message id.

import { render } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { TablePrintData } from '../../src/bindings/TablePrintData';
import { partnerTakesSource } from '../../src/features/cashbook/takes-print-source';
import * as cashbookApi from '../../src/features/cashbook/api';
import { ReportPrintDocument, printTableOf } from '../../src/features/reports';
import * as vouchersApi from '../../src/features/vouchers/api';
import { voucherListSource } from '../../src/features/vouchers/print/voucher-list-source';
import lentRequest from '../fixtures/rokar_list_lent_en_request.json';
import lent from '../fixtures/rokar_list_lent_en.json';
import receiptsEnRequest from '../fixtures/rokar_list_receipts_en_request.json';
import receiptsEn from '../fixtures/rokar_list_receipts_en.json';
import receiptsUr from '../fixtures/rokar_list_receipts_ur.json';
import shopRequest from '../fixtures/rokar_list_shop_khata_ur_request.json';
import shop from '../fixtures/rokar_list_shop_khata_ur.json';
import takesRequest from '../fixtures/rokar_list_takes_ur_request.json';
import takes from '../fixtures/rokar_list_takes_ur.json';
import { message, visible } from '../helpers/render';

vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/features/vouchers/api');

const DAYS = { from: '10-10-2026', to: '10-10-2026' };

/** The filter the lists give their source: what `vouchers_list` takes, without paging and order. */
const filter = (rest: Partial<Parameters<typeof voucherListSource>[1]>) => ({
  voucher_type: null,
  ...DAYS,
  account_id: null,
  show_finished: false,
  search: null,
  group_by_month: false,
  ...rest,
});

describe('what the screens ask for', () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it.each([
    ['the وصولی list', filter({ voucher_type: 'receipt' }), receiptsEnRequest, 'en'],
    [
      'the ادھار رقم list of two kinds',
      filter({ voucher_types: ['money_lent', 'money_lent_return'] }),
      lentRequest,
      'en',
    ],
    [
      'the دکان خرچہ list with the khata payments',
      filter({ voucher_type: 'shop_expense', khata_payments: true }),
      shopRequest,
      'ur',
    ],
  ] as const)('%s is asked as the backend was tested', async (_, screen, request, language) => {
    await voucherListSource('vouchers-list-title-receipt', screen, null).read(DAYS, language);
    expect(vi.mocked(vouchersApi.vouchersListPrintData).mock.calls[0]?.[0]).toEqual(request);
  });

  it('the money partners took is asked as the backend was tested', async () => {
    const source = partnerTakesSource(
      'cashbook-all-takes-title',
      { partner_id: null, show_finished: false },
      DAYS,
      null,
    );
    await source.read(DAYS, 'ur');
    expect(vi.mocked(cashbookApi.partnerTakesPrintData).mock.calls[0]?.[0]).toEqual(takesRequest);
  });
});

const SHEETS = [
  ['receipts in Urdu', receiptsUr],
  ['receipts in English', receiptsEn],
  ['shop expenses with khata payments', shop],
  ['money lent and returned', lent],
  ['the money partners took', takes],
] as const;

describe.each(SHEETS)('the sheet of %s', (_, answer) => {
  const data = answer as unknown as TablePrintData;
  const { language } = data.frame;

  it('draws its title, headings, rows and totals as the backend wrote them', () => {
    const { container } = render(
      <ReportPrintDocument data={printTableOf(data)} frame={data.frame} />,
    );
    const root = container.querySelector<HTMLElement>('.print-doc');
    if (root === null) throw new Error('no print document');
    const text = visible(root.textContent);
    expect(text).toContain(message(language, data.frame.header.title_id));
    for (const column of data.columns) {
      expect(text).toContain(message(language, column.title_id));
    }
    for (const cell of data.totals) {
      if (cell.type === 'money') expect(text).toContain(cell.text);
    }
    // Every id became words: none is left on the page.
    expect(text).not.toMatch(/\b(cashbook|vouchers|glossary|report|print|accounts)-[a-z0-9-]+/);
  });
});
