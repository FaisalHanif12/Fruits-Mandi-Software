// The addresses of the capital and statement screens (PRD 17.4, FR-17.9): kept apart from the
// screens so the router can read them without loading a screen (Code Standards F36).
//
// - `/partners/capital?type=capital_out&partner=2`: the type of the entry and the partner whose
//   capital is shown. A value that is not valid is left out, and the screen starts without it.
// - `/partners/statement?partner=2&from=01-10-2026&to=31-10-2026`: the partner and the days.
// - `/partners/capital?party={...}`: the partner as a whole picker value (plan 49, PRD FR-7.79); it is
//   the same as `partner=<its id>`, and `partner` wins when both are given.

import { partyOfAddress } from '../../shared/accounts/address-party';
import { parseEntryFill, type EntryFill } from '../../shared/navigation';

/** The types in the type list of the سرمایہ screen: invested and taken back (PRD 17.4). */
export type CapitalType = 'capital_in' | 'capital_out';
export const CAPITAL_TYPES: readonly CapitalType[] = ['capital_in', 'capital_out'];

export interface CapitalSearch extends EntryFill {
  type?: CapitalType;
  partner?: number;
  /** A saved entry open for edit (plan 44, PRD FR-7.70). */
  id?: number;
}

function idOf(value: unknown): number | null {
  const id = typeof value === 'number' ? value : typeof value === 'string' ? Number(value) : NaN;
  return Number.isSafeInteger(id) && id > 0 ? id : null;
}

export function parseCapitalSearch(search: Record<string, unknown>): CapitalSearch {
  const type = CAPITAL_TYPES.find((one) => one === search['type']);
  const party = partyOfAddress(search['party']);
  const partner = idOf(search['partner']) ?? party?.id ?? null;
  const id = idOf(search['id']);
  return {
    ...(type === undefined ? {} : { type }),
    ...(partner === null ? {} : { partner }),
    ...(id === null ? {} : { id }),
    ...parseEntryFill(search),
  };
}

export interface StatementSearch {
  partner?: number;
  from?: string;
  to?: string;
  /** The month the statement shows, `YYYY-MM` (plan 76 point 11). */
  month?: string;
}

function textOf(value: unknown): string | null {
  return typeof value === 'string' && value.trim() !== '' ? value.trim() : null;
}

export function parseStatementSearch(search: Record<string, unknown>): StatementSearch {
  const partner = idOf(search['partner']);
  const from = textOf(search['from']);
  const to = textOf(search['to']);
  // The month the statement shows, `?month=2026-10` (plan 76 point 11).
  const month = textOf(search['month']);
  return {
    ...(month !== null && /^\d{4}-(0[1-9]|1[0-2])$/.test(month) ? { month } : {}),
    ...(partner === null ? {} : { partner }),
    ...(from === null ? {} : { from }),
    ...(to === null ? {} : { to }),
  };
}
