// The words of the day book's types and entries (PRD FR-19.18). A type is a chip; a kind is what one
// entry is ("خرچہ" holds دکان خرچہ, ذاتی خرچہ and its واپسی).

import type { RoznamchaKind, RoznamchaType } from './types';

/** Every type, in the order the chips stand (the backend's order). */
export const ROZNAMCHA_TYPES: readonly RoznamchaType[] = [
  'bikri',
  'receipt',
  'payment',
  'advance',
  'expense',
  'lent',
  'khata',
  'capital',
  'garden',
  'trip',
  'fruit',
  'general',
  'opening',
  'month_close',
  'other',
];

export function isRoznamchaType(value: unknown): value is RoznamchaType {
  return typeof value === 'string' && (ROZNAMCHA_TYPES as readonly string[]).includes(value);
}

/** The word of a type: وصولی, خرچہ, باغ ... */
export function typeMessageId(type: RoznamchaType): string {
  return `roznamcha-type-${type.replaceAll('_', '-')}`;
}

/** The word of one entry: دکان خرچہ, باغ کی قسط, نقد ادھار ... */
export function entryMessageId(kind: RoznamchaKind): string {
  return `roznamcha-entry-${kind.replaceAll('_', '-')}`;
}
