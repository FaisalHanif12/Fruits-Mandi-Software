// The page باغات اور مارکیٹ سفر as a hook (plan 111 I2, PRD FR-19.11, Code Standards F6): one page of 30 at a
// time, newest first, with the count, the totals and the month headings over the whole filter, all from the
// backend in one read. Rows are never added up here. A save changes them, and the page reads again when it
// is opened again.

import type { VenturesList } from '../../bindings/VenturesList';
import { RECORDS_PAGE_SIZE, useDebouncedValue, usePagedQuery } from '../../shared/hooks';
import { venturesList } from './api';
import type { VenturesFilters } from './ventures-search';

/** A short pause so a burst of key presses in the search box asks once (Code Standards F35). */
const FILTER_DELAY_MS = 150;

/** Text or nothing: an empty filter is sent as no limit. */
function textOrNull(text: string): string | null {
  const trimmed = text.trim();
  return trimmed === '' ? null : trimmed;
}

export interface VenturesAsk extends VenturesFilters {
  /** `DD-MM-YYYY` or empty, from the period box. */
  from: string;
  to: string;
}

export function useVenturesList(ask: VenturesAsk, enabled: boolean) {
  const settled = useDebouncedValue(ask, FILTER_DELAY_MS);
  return usePagedQuery<VenturesList>({
    screen: 'dashboard.ventures',
    queryKey: ['dashboard', 'ventures', settled],
    fetchPage: (offset, limit) =>
      venturesList({
        kind: settled.kind,
        status: settled.status,
        text: textOrNull(settled.text),
        from: textOrNull(settled.from),
        to: textOrNull(settled.to),
        // The pager always starts a page at a whole number of rows.
        page: Math.floor(offset / limit) + 1,
        limit,
      }),
    rowsIn: (page) => page.rows.length,
    totalOf: (page) => page.total_rows,
    enabled,
    keepPrevious: true,
    defaultPageSize: RECORDS_PAGE_SIZE,
  });
}
