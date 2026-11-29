// Date text helpers (PRD FR-7.19, Tech Stack 4.5). Business dates are typed and shown as
// DD-MM-YYYY. The backend reads the typed text and is the final judge (FR-6.6). This file only
// moves a date by one day for the + and - keys, and expands the typing shortcuts first so the
// key moves from the date the user means. No money is touched here.

const DAY_MS = 86_400_000;
const FULL = /^(\d{1,2})-(\d{1,2})-(\d{4})$/;
const DAY_MONTH = /^(\d{1,2})-(\d{1,2})$/;
const DAY_ONLY = /^(\d{1,2})$/;

interface Parts {
  day: number;
  month: number;
  year: number;
}

function pad(value: number, width: number): string {
  return String(value).padStart(width, '0');
}

/** A real calendar date as parts, or null (31-02-2026 is null). */
function realDate(day: number, month: number, year: number): Parts | null {
  const moment = new Date(Date.UTC(year, month - 1, day));
  const real =
    moment.getUTCFullYear() === year &&
    moment.getUTCMonth() === month - 1 &&
    moment.getUTCDate() === day;
  return real ? { day, month, year } : null;
}

/**
 * The date the text means: DD-MM-YYYY, "10-9" (this year) or "10" (this month and year).
 * Null when the text is empty, partial or not a real date.
 */
export function readDateText(text: string, today: Date): Parts | null {
  const trimmed = text.trim();
  const full = FULL.exec(trimmed);
  if (full) return realDate(Number(full[1]), Number(full[2]), Number(full[3]));
  const dayMonth = DAY_MONTH.exec(trimmed);
  if (dayMonth) return realDate(Number(dayMonth[1]), Number(dayMonth[2]), today.getFullYear());
  const dayOnly = DAY_ONLY.exec(trimmed);
  if (dayOnly) {
    return realDate(Number(dayOnly[1]), today.getMonth() + 1, today.getFullYear());
  }
  return null;
}

/** Parts as DD-MM-YYYY. */
export function formatDateParts({ day, month, year }: Parts): string {
  return `${pad(day, 2)}-${pad(month, 2)}-${pad(year, 4)}`;
}

/**
 * The text one day later (+1) or earlier (-1) than the date in `text`. Empty or unreadable text
 * starts from `today`, the computer's local date.
 */
export function shiftDateText(text: string, days: 1 | -1, today: Date): string {
  const start =
    readDateText(text, today) ??
    ({
      day: today.getDate(),
      month: today.getMonth() + 1,
      year: today.getFullYear(),
    } satisfies Parts);
  const moved = new Date(Date.UTC(start.year, start.month - 1, start.day) + days * DAY_MS);
  return formatDateParts({
    day: moved.getUTCDate(),
    month: moved.getUTCMonth() + 1,
    year: moved.getUTCFullYear(),
  });
}

const ISO = /^(\d{4})-(\d{2})-(\d{2})$/;

/** A date from the backend, YYYY-MM-DD, shown as DD-MM-YYYY (Tech Stack 4.5). Anything else is shown as it is. */
export function isoToDisplayDate(iso: string): string {
  const match = ISO.exec(iso);
  return match ? `${match[3] ?? ''}-${match[2] ?? ''}-${match[1] ?? ''}` : iso;
}

/**
 * Text that is exactly a real calendar day, YYYY-MM-DD, shown as DD-MM-YYYY. Anything else (other
 * text, 2026-02-30, 2026-10, a reference such as E-20261010-0001) comes back unchanged. For the
 * values of a backend error, which can be any text.
 */
export function isoDayToDisplay(text: string): string {
  const match = ISO.exec(text);
  if (!match) return text;
  const day = realDate(Number(match[3]), Number(match[2]), Number(match[1]));
  return day === null ? text : formatDateParts(day);
}

function two(value: number): string {
  return String(value).padStart(2, '0');
}

/** Pakistan is UTC+5 all year, with no daylight saving (Code Standards G9). */
const PAKISTAN_OFFSET_MS = 5 * 3_600_000;
/** The start of a stored time: a date, then `T` or a space, then hours and minutes. */
const STORED_TIME = /^\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}/;
/** A zone written at the end of a time: `Z` or `+05:00`. A time without one is UTC, as the backend stores it. */
const HAS_ZONE = /(?:Z|[+-]\d{2}:?\d{2})$/i;

/**
 * A UTC time from the backend as the Pakistan wall clock, held in the UTC fields of a Date, so the
 * computer's own time zone never comes into it (plan 101 T6). Null when the text is not such a time.
 */
function pakistanMoment(text: string): Date | null {
  const trimmed = text.trim();
  if (!STORED_TIME.test(trimmed)) return null;
  const zoned = HAS_ZONE.test(trimmed) ? trimmed : `${trimmed}Z`;
  const moment = new Date(zoned.replace(' ', 'T'));
  return Number.isNaN(moment.getTime()) ? null : new Date(moment.getTime() + PAKISTAN_OFFSET_MS);
}

/**
 * A time from the backend (UTC, ISO text; with no "Z" it is UTC too) shown as DD-MM-YYYY HH:MM in
 * Pakistan time, whatever zone the computer is set to (Code Standards G9, plan 101 T6). Anything
 * unreadable is shown as it is. Example: "2026-11-28T00:36:12Z" is "28-11-2026 05:36".
 */
export function utcToLocalDisplay(iso: string): string {
  const moment = pakistanMoment(iso);
  if (moment === null) return iso;
  const day = `${two(moment.getUTCDate())}-${two(moment.getUTCMonth() + 1)}-${String(moment.getUTCFullYear())}`;
  return `${day} ${two(moment.getUTCHours())}:${two(moment.getUTCMinutes())}`;
}

/**
 * The time of day (HH:MM) of a time from the backend, in Pakistan time as in `utcToLocalDisplay`.
 * Unreadable text is shown as it is.
 */
export function utcToLocalTime(iso: string): string {
  const moment = pakistanMoment(iso);
  return moment === null ? iso : `${two(moment.getUTCHours())}:${two(moment.getUTCMinutes())}`;
}

/** The computer's local date as DD-MM-YYYY, for a new record's date (PRD FR-6.6). */
export function todayText(today: Date): string {
  return formatDateParts({
    day: today.getDate(),
    month: today.getMonth() + 1,
    year: today.getFullYear(),
  });
}
