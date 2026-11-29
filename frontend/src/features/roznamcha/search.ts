// What the address of the day book carries (plan 103, PRD FR-19.18, FR-7.92):
// `#/reports/roznamcha?date=2026-10-10&type=receipt&q=12&history=true` opens that day with the
// filters. Everything is optional; with nothing the page opens on today. The filters live in the
// address, so a language switch, a reload and Back from an opened entry land on the same page.
// Dates are `YYYY-MM-DD`; there is no money here.

import { useNavigate, useSearch } from '@tanstack/react-router';
import { useCallback, useMemo } from 'react';
import { addDays, isIsoDay, monthBounds, monthOf, addMonths } from '../../shared/format';
import { pickedOrNull } from '../../shared/screen-state';
import type { PickerValue } from '../../shared/ui';
import { isRoznamchaType } from './kinds';
import type { RoznamchaDayInput, RoznamchaType, RoznamchaWireFilters } from './types';

/** A day told in words by an old report link ("yesterday"): it is worked out once today is known. */
export type RelativeDay = 'yesterday' | 'last_month';

const RELATIVE_DAYS: readonly RelativeDay[] = ['yesterday', 'last_month'];

export interface RoznamchaSearch {
  date?: string;
  rel?: RelativeDay;
  type?: RoznamchaType;
  /** One party or account. */
  account?: PickerValue;
  /** One چکتا buyer inside the account چکتا کھاتہ (a link carries his key). */
  person?: string;
  /** The number of an entry, as typed. */
  q?: string;
  /** Old versions and reversals are shown too. */
  history?: true;
}

/** Reads the address. Anything that does not read is left out. */
export function parseRoznamchaSearch(search: Record<string, unknown>): RoznamchaSearch {
  const date = search['date'];
  const type = search['type'];
  const person = search['person'];
  const account = pickedOrNull(search['account']);
  // The router reads `q=12` as the number 12: both are the typed number.
  const raw = search['q'];
  const q = typeof raw === 'number' ? String(raw) : typeof raw === 'string' ? raw : '';
  const history = search['history'] === true || search['history'] === 'true';
  const rel = RELATIVE_DAYS.find((day) => day === search['rel']);
  return {
    ...(isIsoDay(date) ? { date } : {}),
    ...(rel === undefined || isIsoDay(date) ? {} : { rel }),
    ...(isRoznamchaType(type) ? { type } : {}),
    ...(account === null ? {} : { account }),
    ...(account === null || typeof person !== 'string' || person === '' ? {} : { person }),
    ...(q === '' ? {} : { q }),
    ...(history ? { history: true as const } : {}),
  };
}

/** What the page shows. A null date is today. */
export interface RoznamchaFilters {
  date: string | null;
  rel: RelativeDay | null;
  type: RoznamchaType | null;
  account: PickerValue | null;
  person: string | null;
  q: string;
  history: boolean;
}

export function filtersOfSearch(search: RoznamchaSearch): RoznamchaFilters {
  return {
    date: search.date ?? null,
    rel: search.rel ?? null,
    type: search.type ?? null,
    account: search.account ?? null,
    person: search.person ?? null,
    q: search.q ?? '',
    history: search.history ?? false,
  };
}

export function searchOfFilters(filters: RoznamchaFilters): RoznamchaSearch {
  return {
    ...(filters.date === null ? {} : { date: filters.date }),
    ...(filters.date !== null || filters.rel === null ? {} : { rel: filters.rel }),
    ...(filters.type === null ? {} : { type: filters.type }),
    ...(filters.account === null ? {} : { account: filters.account }),
    ...(filters.account === null || filters.person === null ? {} : { person: filters.person }),
    ...(filters.q === '' ? {} : { q: filters.q }),
    ...(filters.history ? { history: true as const } : {}),
  };
}

/**
 * The day the page shows: the date of the address, else the day an old link said in words, else today.
 * A day after today shows today: the day book never goes past today.
 */
export function dayShown(filters: Pick<RoznamchaFilters, 'date' | 'rel'>, today: string): string {
  let day = filters.date;
  if (day === null && filters.rel === 'yesterday') day = addDays(today, -1);
  if (day === null && filters.rel === 'last_month') {
    day = monthBounds(addMonths(monthOf(today), -1)).to;
  }
  return day === null || day > today ? today : day;
}

const FULL_DATE = /^(\d{1,2})-(\d{1,2})-(\d{4})$/;

/** A whole date DD-MM-YYYY of a report address as YYYY-MM-DD, or nothing. */
function isoOfReportDate(text: string | undefined): string | undefined {
  const found = text === undefined ? null : FULL_DATE.exec(text.trim());
  if (found === null) return undefined;
  const iso = `${found[3] ?? ''}-${(found[2] ?? '').padStart(2, '0')}-${(found[1] ?? '').padStart(2, '0')}`;
  return isIsoDay(iso) ? iso : undefined;
}

/**
 * The day book's address for a link to the old day book report (R11), such as the button under an
 * answer. The report took a range; the day book shows one day, so it opens on the last day of that
 * range (`to`, else `from`, else `as_of`), or the day a shortcut names. A party stays as a filter.
 */
export function roznamchaSearchOfReport(report: {
  from?: string;
  to?: string;
  as_of?: string;
  period?: string;
  party?: number;
  person_key?: string;
}): RoznamchaSearch {
  const date =
    isoOfReportDate(report.to) ?? isoOfReportDate(report.from) ?? isoOfReportDate(report.as_of);
  const rel = RELATIVE_DAYS.find((day) => day === report.period);
  return {
    ...(date === undefined ? {} : { date }),
    ...(date !== undefined || rel === undefined ? {} : { rel }),
    // A party comes with its id only; the backend names it in its answer.
    ...(report.party === undefined
      ? {}
      : {
          account: { id: report.party, name_ur: '', name_en: '' },
          ...(report.person_key === undefined ? {} : { person: report.person_key }),
        }),
  };
}

/** True when a filter narrows the day: the empty state then offers to take the filters away. */
export function isFiltered(filters: RoznamchaFilters): boolean {
  return filters.type !== null || filters.account !== null || filters.q.trim() !== '';
}

/** A number the backend can search for: digits only (English, Urdu or Arabic digits), or nothing. */
export function isEntryNumber(text: string): boolean {
  return /^[0-9\u06f0-\u06f9\u0660-\u0669]*$/.test(text.trim());
}

/** The filters as the commands take them. A choice that is not made is left out. */
export function wireFilters(
  filters: Pick<RoznamchaFilters, 'type' | 'account' | 'person'>,
  number: string,
): RoznamchaWireFilters {
  return {
    ...(filters.type === null ? {} : { entry_type: filters.type }),
    ...(filters.account === null
      ? {}
      : { party: { account_id: filters.account.id, person_key: filters.person } }),
    ...(number === '' ? {} : { number }),
  };
}

/** What the day's read asks for. */
export function dayInput(
  date: string,
  filters: RoznamchaFilters,
  number: string,
  page: { offset: number; limit: number },
): RoznamchaDayInput {
  return {
    date,
    filters: wireFilters(filters, number),
    show_history: filters.history,
    offset: page.offset,
    limit: page.limit,
  };
}

/**
 * The filters of the page, kept in its address, and the way to change some of them. The new address
 * replaces the entry in the history, so Back leaves the page and does not step through the days.
 */
export function useRoznamchaFilters(): readonly [
  RoznamchaFilters,
  (change: Partial<RoznamchaFilters>) => void,
] {
  const navigate = useNavigate();
  const raw: Record<string, unknown> = useSearch({ strict: false });
  const filters = useMemo(() => filtersOfSearch(parseRoznamchaSearch(raw)), [raw]);
  const change = useCallback(
    (part: Partial<RoznamchaFilters>) => {
      const next: RoznamchaFilters = { ...filters, ...part };
      void navigate({
        to: '.',
        search: (): Record<string, unknown> => ({ ...searchOfFilters(next) }),
        replace: true,
      });
    },
    [filters, navigate],
  );
  return [filters, change];
}
