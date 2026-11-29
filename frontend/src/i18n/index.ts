// Both Fluent bundles are built once at start, so a language switch needs no loading
// (Tech Stack 3 and 4.2, PRD FR-7.33). The files are bundled into the app: nothing is fetched.

import { FluentBundle, FluentResource } from '@fluent/bundle';

export type Language = 'ur' | 'en';

export const LANGUAGES: readonly Language[] = ['ur', 'en'];

/** Urdu is the default for a new user (PRD FR-7.30). */
export const DEFAULT_LANGUAGE: Language = 'ur';

const sources: Record<Language, Record<string, string>> = {
  ur: import.meta.glob<string>('./ur/*.ftl', { query: '?raw', import: 'default', eager: true }),
  en: import.meta.glob<string>('./en/*.ftl', { query: '?raw', import: 'default', eager: true }),
};

const ISOLATE = /\u2068([^\u2068\u2069]*)\u2069/gu;
const URDU_WORDS = /^[\p{Script_Extensions=Arabic}\p{M}\u200c\u200d\s.()-]*$/u;
const A_LETTER = /\p{L}/u;

/**
 * Leaves out the bidi isolation marks around Urdu words only; marks around figures, Latin words and codes
 * stay (NFR-URD-13). WebKit (the Mac app) draws Gulzar wrong where such a mark ends before a space: after a
 * word such as "باغ" the rest of the line is drawn higher and a table row cuts it off (Umar, 29-11-2026,
 * plan 101 T5). In Urdu text an isolate around Urdu words changes nothing else.
 * Example: "\u2068باغ\u2069 کی رقم" becomes "باغ کی رقم"; "\u206815,000\u2069" stays.
 */
export function withoutUrduIsolates(text: string): string {
  // A term inside a term gives an isolate inside an isolate: the inner one goes first.
  let current = text;
  for (;;) {
    const next = current.replace(ISOLATE, (whole, inner: string) =>
      A_LETTER.test(inner) && URDU_WORDS.test(inner) ? inner : whole,
    );
    if (next === current) return current;
    current = next;
  }
}

/**
 * Builds the bundle for one language from all of its .ftl files, plus `extra` files (the
 * development gallery adds its own words this way, so they never ship). A file that cannot be
 * read is a programming error (pnpm i18n:check catches it first), so it stops the app loudly.
 */
export function createBundle(language: Language, extra: Record<string, string> = {}): FluentBundle {
  // Keep Fluent's bidi isolation on, so numbers and names never flip inside Urdu (NFR-URD-13).
  const bundle = new FluentBundle(language, { useIsolating: true });
  for (const [path, source] of Object.entries({ ...sources[language], ...extra }).sort(([a], [b]) =>
    a.localeCompare(b),
  )) {
    const errors = bundle.addResource(new FluentResource(source));
    const first = errors[0];
    if (first !== undefined) {
      throw new Error(`Fluent file ${path} cannot be read: ${first.message}`);
    }
  }
  if (language === 'ur') {
    const format = bundle.formatPattern.bind(bundle);
    bundle.formatPattern = (pattern, args, errors) =>
      withoutUrduIsolates(format(pattern, args, errors));
  }
  return bundle;
}

export const bundles: Record<Language, FluentBundle> = {
  ur: createBundle('ur'),
  en: createBundle('en'),
};
