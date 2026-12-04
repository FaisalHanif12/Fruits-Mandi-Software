// What the address of the page باغات اور مارکیٹ سفر carries (plan 111 I2, PRD FR-9.1): the kind (gardens,
// market trips or both), the status (open, closed or both) and the search text. `#/ventures?kind=trip`
// opens it on the market trips, the way the tiles do. Everything is optional, and anything that does not
// read is left out, so `#/ventures` shows everything. The filters are kept in the address, so a language
// switch, a reload and the way back from a garden or trip land on the same page. The dates are the
// period box's, remembered like on the lists. There is no money here.

import { useNavigate, useSearch } from '@tanstack/react-router';
import { useCallback, useMemo } from 'react';
import type { VentureKindFilter } from '../../bindings/VentureKindFilter';
import type { VentureStatusFilter } from '../../bindings/VentureStatusFilter';

/** The kinds, in the order the Owner sees them: all, gardens, market trips. */
export const VENTURE_KINDS: readonly VentureKindFilter[] = ['all', 'garden', 'trip'];
/** The states, in the order the Owner sees them: all, open, closed. */
export const VENTURE_STATES: readonly VentureStatusFilter[] = ['all', 'open', 'closed'];

/** The longest search text kept in the address. */
const MAX_TEXT = 100;

/** The address, as it is kept: every key is optional. */
export interface VenturesSearch {
  kind?: VentureKindFilter;
  status?: VentureStatusFilter;
  text?: string;
}

/** What the page shows. */
export interface VenturesFilters {
  kind: VentureKindFilter;
  status: VentureStatusFilter;
  text: string;
}

function oneOf<T extends string>(choices: readonly T[], value: unknown): T | undefined {
  return choices.find((choice) => choice === value);
}

/** Reads the address. A word must be one the page knows; "all" and an empty search are left out. */
export function parseVenturesSearch(search: Record<string, unknown>): VenturesSearch {
  const kind = oneOf(VENTURE_KINDS, search['kind']);
  const status = oneOf(VENTURE_STATES, search['status']);
  const text = typeof search['text'] === 'string' ? search['text'].slice(0, MAX_TEXT) : '';
  return {
    ...(kind === undefined || kind === 'all' ? {} : { kind }),
    ...(status === undefined || status === 'all' ? {} : { status }),
    ...(text === '' ? {} : { text }),
  };
}

export function venturesFiltersOfSearch(search: VenturesSearch): VenturesFilters {
  return { kind: search.kind ?? 'all', status: search.status ?? 'all', text: search.text ?? '' };
}

/** The filters of the page, kept in its address, and the way to change some of them. */
export function useVenturesFilters(): readonly [
  VenturesFilters,
  (change: Partial<VenturesFilters>) => void,
] {
  const navigate = useNavigate();
  const raw: Record<string, unknown> = useSearch({ strict: false });
  const filters = useMemo(() => venturesFiltersOfSearch(parseVenturesSearch(raw)), [raw]);
  const change = useCallback(
    (part: Partial<VenturesFilters>) => {
      const next: VenturesFilters = { ...filters, ...part };
      void navigate({
        to: '.',
        // A plain record, like `useSalesFilters`: the route types of the other screens share some key names.
        search: (): Record<string, unknown> => ({ ...parseVenturesSearch({ ...next }) }),
        // The new address replaces this one, so Back leaves the page and does not step through filters.
        replace: true,
      });
    },
    [filters, navigate],
  );
  return [filters, change];
}
