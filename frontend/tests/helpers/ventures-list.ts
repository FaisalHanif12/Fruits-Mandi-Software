// Test helper: the answers of `ventures_list` (plan 111 I2) for the page باغات اور مارکیٹ سفر. The figures are
// the worked ones of the PRD: the garden of E2E-40 (profit 11,400, commission 8,000) and the trip of E2E-34b
// (loss 1,940, commission 1,200), both made in October 2026. Both together: 9,460 and 9,200. The wrapper is
// mocked in the test file with vi.mock.

import type { VentureListRow } from '../../src/bindings/VentureListRow';
import type { VenturesList } from '../../src/bindings/VenturesList';
import { paisaForTest } from './paisa';

const money = (rupees: number) => paisaForTest(rupees * 100);

export const SHAHPUR: VentureListRow = {
  kind: 'garden',
  id: 1,
  code: '0080',
  name_ur: 'شاہ پور باغ',
  name_en: 'Shahpur Garden',
  market: null,
  entry_date: '2026-10-10',
  status: 'closed',
  result_paisa: money(11_400),
  commission_paisa: money(8_000),
};

export const SARGODHA: VentureListRow = {
  kind: 'trip',
  id: 2,
  code: '0070',
  name_ur: 'سفر 0070',
  name_en: 'Trip 0070',
  market: 'Sargodha',
  entry_date: '2026-10-05',
  status: 'open',
  result_paisa: money(-1_940),
  commission_paisa: money(1_200),
};

/** One page as the backend answers it. */
export function venturesPage(overrides: Partial<VenturesList> = {}): VenturesList {
  return {
    rows: [SHAHPUR, SARGODHA],
    total_rows: 2,
    page_count: 1,
    page: 1,
    totals: {
      gardens_result_paisa: money(11_400),
      trips_result_paisa: money(-1_940),
      all_result_paisa: money(9_460),
      commission_paisa: money(9_200),
    },
    months: [
      {
        month: '2026-10',
        count: 2,
        figures: [
          { key: 'result_paisa', is_money: true, value: 946_000 },
          { key: 'commission_paisa', is_money: true, value: 920_000 },
        ],
      },
    ],
    ...overrides,
  };
}

/** A page with nothing in it. */
export function noVentures(): VenturesList {
  return venturesPage({
    rows: [],
    total_rows: 0,
    page_count: 0,
    months: [],
    totals: {
      gardens_result_paisa: money(0),
      trips_result_paisa: money(0),
      all_result_paisa: money(0),
      commission_paisa: money(0),
    },
  });
}
