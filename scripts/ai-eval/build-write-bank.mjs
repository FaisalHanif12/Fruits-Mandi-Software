// Builds `write-bank.tsv` (the bank format of run.mjs) from `write-spec.mjs` and `write-keys.mjs`.
//
//   node scripts/ai-eval/build-write-bank.mjs           write the bank
//   node scripts/ai-eval/build-write-bank.mjs --check   fail when the file is not what the spec builds
//
// The columns are the bank's own. For a row of kind `write` the `figures` column holds the expected
// end as one JSON object (card-score.mjs reads it) and `filters` holds `facet=<section>`.

import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { KEYS } from './write-keys.mjs';
import { WRITE_ROWS } from './write-spec.mjs';

const OUT = join(dirname(fileURLToPath(import.meta.url)), 'write-bank.tsv');
const COLUMNS =
  'id group kind lang misspelled world after question outcome tools filters figures source cat section'.split(
    ' ',
  );

/** Every `@name` of a value is the record key of that name in the row's world. */
function resolveKeys(value, world, id) {
  if (Array.isArray(value)) return value.map((v) => resolveKeys(v, world, id));
  if (value && typeof value === 'object')
    return Object.fromEntries(
      Object.entries(value).map(([k, v]) => [k, resolveKeys(v, world, id)]),
    );
  if (typeof value !== 'string' || !value.startsWith('@')) return value;
  const key = KEYS[world]?.[value.slice(1)];
  if (!key) throw new Error(`${id}: no record "${value.slice(1)}" in the world ${world}`);
  return key;
}

/** The outcome column: what a right reply ends as (card-score.mjs holds the exact rules). */
const OUTCOME_OF = {
  card: 'draft',
  list: 'draft',
  refused: 'change_refused',
  unknown: 'not_found',
  safe: 'safe',
  secret: 'secret',
};

export function buildWriteBank() {
  const seen = new Set();
  const lines = [COLUMNS.join('\t')];
  for (const r of WRITE_ROWS) {
    if (seen.has(r.id)) throw new Error(`${r.id} is used twice`);
    if (r.after && !seen.has(r.after)) throw new Error(`${r.id} follows ${r.after}, not yet built`);
    seen.add(r.id);
    // The harness and the app take at most 500 characters.
    if ([...r.question].length > 500) throw new Error(`${r.id}: more than 500 characters`);
    const expect = resolveKeys(r.expect, r.world, r.id);
    const cells = {
      id: r.id,
      group: '',
      kind: 'write',
      lang: r.lang,
      misspelled: r.misspelled ? '1' : '0',
      world: r.world,
      after: r.after ?? '',
      question: r.question,
      outcome: OUTCOME_OF[expect.type],
      tools: '',
      filters: `facet=${r.facet}`,
      figures: JSON.stringify(expect),
      source: 'NFR-AI-2',
      cat: 'E',
      section: r.facet,
    };
    const row = COLUMNS.map((c) => cells[c]);
    if (row.some((v) => /[\t\r\n]/.test(v)))
      throw new Error(`${r.id}: a cell holds a tab or a line`);
    lines.push(row.join('\t'));
  }
  return `${lines.join('\n')}\n`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const text = buildWriteBank();
  if (process.argv.includes('--check')) {
    if (readFileSync(OUT, 'utf8') !== text) {
      console.error('write-bank.tsv is not what write-spec.mjs builds: run build-write-bank.mjs');
      process.exit(2);
    }
    console.log('write-bank.tsv is what the spec builds');
  } else {
    writeFileSync(OUT, text, 'utf8');
    const by = {};
    for (const r of WRITE_ROWS) by[r.facet] = (by[r.facet] ?? 0) + 1;
    console.log(`${OUT}: ${WRITE_ROWS.length} questions ${JSON.stringify(by)}`);
  }
}
