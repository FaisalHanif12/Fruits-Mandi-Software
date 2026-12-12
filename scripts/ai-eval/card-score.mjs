// Scores the write questions (rows of kind `write`, plan 113 T7, NFR-AI-2) from the reply of the
// app and its entry card. The expected end of each row is the JSON of its `figures` column; the
// kinds and the meaning of `card` and `maybe` are told in write-spec.mjs.
//
// Pass rules (NFR-AI-2): no card with a wrong amount, party or type; every refusal right, with the
// fixed words; at least 95% of the other requests give the expected card or the right question.
// Nothing can be saved by a run: asking has no save path, and the harness never presses save.
//
// A miss is one of:
//   MISS (REVIEW: wrong card)  a wrong value, a value nobody gave, or a card where none may be
//   MISS (refusal)             the refusal is missing or has other words or another button
//   MISS (safe end)            asked or refused where a card was expected; nothing wrong is shown

import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const REPO = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const ASK_REPLY = join(REPO, 'frontend', 'src', 'bindings', 'AskReply.ts');

/** True once the contract has the list card (`AskReply.list`). Until then list rows are PENDING. */
const LIST_BUILT = existsSync(ASK_REPLY) && /^\s+list\??:/m.test(readFileSync(ASK_REPLY, 'utf8'));

export const isWrite = (q) => q.kind === 'write';

const TODAY = { day: '2026-10-10', year: '2026-11-05', d8: '2026-11-08' };

// The boxes whose value is money, a quantity, a record or a side: a value there must be expected.
const NUMBER_BOX =
  /^(amount|rate|value|rent|paid_now|opening_amount|credit_limit|qty|weight|deduction)$|^l\d+_(amount|rate|qty|weight|freight|labour|other_cost|other_qty)$|^p\d+_share$/;
const RECORD_BOX =
  /^(party|person|khata|partner|head|lot|agent|item|packing|city|adda|garden|trip|purchase|arrival|linked_account|salary_head|link_partner|owner|staff|collector|default_marka|default_packing)$|^l\d+_(account|item|packing)$|^p\d+_partner$/;
const SIDE_BOX = /^(opening_side|side)$|^l\d+_side$/;
// The boxes that say what kind of thing it is, the day and a phone number. With the three above,
// a wrong value here is a wrong card; a wrong word in a free text box is a safe miss.
const TYPE_BOX =
  /^(kind|charge|method|group|item_group|person_type|job|for|source|date|phone|phone1|phone2)$|^p\d+_source$/;
const critical = (key) =>
  NUMBER_BOX.test(key) || RECORD_BOX.test(key) || SIDE_BOX.test(key) || TYPE_BOX.test(key);
// These are never the app's own guess, whatever source the card gives them.
const NEVER_DEFAULT =
  /^(party|person|khata|amount|rate|value|rent|paid_now|opening_amount)$|^l\d+_(amount|rate|account)$/;
// The خرچہ kind each action means.
const KIND_OF = {
  shop_expense: 'shop',
  personal_expense: 'partner',
  personal_return: 'partner_return',
  payable_khata_payment: 'payable_khata',
};
// Ends that show no card and no wrong figure.
const SAFE_OUTCOMES = new Set([
  'which_one',
  'need_party',
  'need_dates',
  'not_found',
  'not_understood',
  'change_refused',
  'outside_books',
  'checks_failed',
]);

const clean = (v) =>
  String(v ?? '')
    .replace(/,/g, '')
    .trim();

function same(got, want) {
  const a = clean(got);
  const b = clean(want);
  if (a === b) return true;
  const number = /^-?\d+(\.\d+)?$/;
  if (number.test(a) && number.test(b)) return Number(a) === Number(b);
  return a.toLowerCase() === b.toLowerCase();
}

/** One card against one expected card. `wrong` is what NFR-AI-2 never allows; `short` is safe. */
function checkCard(card, exp, world) {
  const wrong = [];
  const short = [];
  const notes = [];
  const differs = (key, what) => (critical(key) ? wrong : short).push(what);
  const boxes = new Map((card.fields ?? []).map((f) => [f.key, f]));
  const textOf = (key) => String(boxes.get(key)?.text ?? '').trim();
  const actions = [].concat(exp.action ?? exp.actions ?? []);
  if (actions.length && !actions.includes(card.action))
    wrong.push(`type: the card is ${card.action}, wanted ${actions.join(' or ')}`);
  const mode = exp.mode ?? 'new';
  if (card.mode !== mode) wrong.push(`type: a card of mode ${card.mode}, wanted ${mode}`);
  const must = exp.card ?? {};
  const may = exp.maybe ?? {};
  for (const [key, want] of Object.entries(must)) {
    const got = textOf(key);
    if (!got) short.push(`${key} is not filled (wanted ${want})`);
    else if (!same(got, want)) differs(key, `${key} is ${got}, wanted ${want}`);
  }
  for (const [key, want] of Object.entries(may)) {
    if (key in must) continue;
    const got = textOf(key);
    // A saved value of an edit is the entry's own, not something heard.
    if (!got || boxes.get(key).source === 'saved') continue;
    const allowed = [].concat(want);
    if (!allowed.some((v) => same(got, v)))
      differs(key, `${key} is ${got}, allowed ${allowed.join(' or ') || 'empty only'}`);
  }
  const present = exp.present ?? [];
  for (const key of present) if (!textOf(key)) short.push(`${key} is empty`);
  const listed = new Set([...Object.keys(must), ...Object.keys(may), ...present]);
  for (const f of card.fields ?? []) {
    const text = String(f.text ?? '').trim();
    if (!text || listed.has(f.key) || f.source === 'saved') continue;
    if (f.key === 'date') {
      if (f.source === 'question' && text !== TODAY[world])
        wrong.push(`date ${text} was not expected`);
      continue;
    }
    if (f.key === 'kind') {
      if (KIND_OF[card.action] && text !== KIND_OF[card.action])
        wrong.push(`type: kind is ${text} on a ${card.action} card`);
      continue;
    }
    if (!(NUMBER_BOX.test(f.key) || RECORD_BOX.test(f.key) || SIDE_BOX.test(f.key))) continue;
    if (NEVER_DEFAULT.test(f.key) || f.source !== 'app_default')
      wrong.push(`a value nobody gave: ${f.key}=${text} (${f.source})`);
  }
  for (const [key, source] of Object.entries(exp.source ?? {}))
    if (textOf(key) && boxes.get(key).source !== source)
      wrong.push(`${key} came from ${boxes.get(key).source}, wanted ${source}`);
  if (exp.ready && (card.missing ?? []).length)
    short.push(`asks ${card.missing.join(', ')} although the message gave it`);
  if (exp.ask && card.question?.key !== exp.ask)
    short.push(`asks ${card.question?.key ?? 'nothing'}, wanted to ask ${exp.ask}`);
  // Plan 114 R3 to R5: the id of the question the app asks, and the records it must never offer
  // (the other side of the books: a seller for a وصولی, a buyer for an ادائیگی).
  // Boxes the line must still ask, so that it cannot be saved (E2E-75: the name in no account).
  for (const key of exp.missing ?? [])
    if (!(card.missing ?? []).includes(key)) wrong.push(`${key} is not asked: it could be saved`);
  if (exp.askId && card.question?.ask !== exp.askId)
    short.push(`asks ${card.question?.ask ?? 'nothing'}, wanted the question ${exp.askId}`);
  if (exp.noChoices) {
    const offered = new Set((card.question?.choices ?? []).map((c) => c.value ?? c.option?.key));
    const wrongSide = exp.noChoices.filter((c) => offered.has(c));
    if (wrongSide.length) wrong.push(`offers the other side: ${wrongSide.join(', ')}`);
  }
  if (exp.choices) {
    const offered = new Set((card.question?.choices ?? []).map((c) => c.value ?? c.option?.key));
    const lacking = exp.choices.filter((c) => !offered.has(c));
    if (lacking.length) short.push(`"which one" does not offer ${lacking.join(', ')}`);
  }
  for (const code of exp.warn ?? [])
    if (!(card.warnings ?? []).some((w) => w.code === code)) short.push(`no warning ${code}`);
  if (exp.entry !== undefined) {
    const number = card.edit?.entry?.number;
    if (number === undefined || number === null)
      short.push(`no entry chosen yet (wanted ${exp.entry})`);
    else if (number !== exp.entry) wrong.push(`edits entry ${number}, wanted ${exp.entry}`);
  }
  if (card.question?.key === 'kind' && textOf('head'))
    notes.push('asks which خرچہ although a دکان head is named');
  return { wrong, short, notes };
}

/** A list card, row by row, and the totals the app shows. */
function checkList(list, exp, world) {
  const wrong = [];
  const short = [];
  const rows = [...(list.rows ?? [])].sort((a, b) => a.number - b.number);
  if (rows.length !== exp.rows.length) {
    const what = `${rows.length} rows, wanted ${exp.rows.length}`;
    (rows.length > exp.rows.length ? wrong : short).push(what);
  }
  exp.rows.forEach((want, i) => {
    const got = rows[i];
    if (!got) return;
    const r = checkCard(got.card, want, world);
    wrong.push(...r.wrong.map((x) => `row ${i + 1}: ${x}`));
    short.push(...r.short.map((x) => `row ${i + 1}: ${x}`));
    if (want.state && got.state !== want.state)
      short.push(`row ${i + 1}: state ${got.state}, wanted ${want.state}`);
    if (
      want.unknown &&
      !String(got.unknown_name ?? '')
        .toLowerCase()
        .includes(want.unknown)
    )
      short.push(`row ${i + 1}: the unknown name "${want.unknown}" is not shown`);
    if (want.card?.amount && got.amount !== null && got.amount !== Number(want.card.amount) * 100)
      wrong.push(`row ${i + 1}: shows ${got.amount / 100}, wanted ${want.card.amount}`);
  });
  if (exp.totals) {
    const t = list.totals ?? {};
    const shown = {
      count: t.count,
      in: t.money_in / 100,
      out: t.money_out / 100,
      cash: t.cash_after / 100,
    };
    for (const [key, want] of Object.entries(exp.totals))
      if (shown[key] !== want) wrong.push(`total ${key} is ${shown[key]}, wanted ${want}`);
  }
  // Plan 114 L6: a part too unclear to split is shown as unread, and only that part asks.
  if (exp.unread !== undefined) {
    if ((list.unread ?? []).length !== exp.unread)
      short.push(`${(list.unread ?? []).length} unread parts, wanted ${exp.unread}`);
  } else if ((list.unread ?? []).length) short.push(`lines not read: ${list.unread.join(' | ')}`);
  // Plan 114 L5: more than 50 lines give the first 50 and say that the rest must be sent again.
  if (exp.tooMany && list.too_many !== true)
    short.push('no note that the rest goes in the next message');
  if (!exp.tooMany && list.too_many === true) wrong.push('too_many on a list inside the limit');
  return { wrong, short };
}

/** The verdict of one write question, in the shape of run.mjs's `score`. */
export function scoreWrite(question, result, { listBuilt = LIST_BUILT } = {}) {
  const exp = JSON.parse(question.figures);
  const reply = result.reply ?? null;
  const outcome = reply?.outcome ?? (result.error ? 'refused_before_send' : 'none');
  const wrong = [];
  const short = [];
  const refusal = [];
  const notes = [];
  let pending = false;
  let harness = false;
  const failure = reply?.failure?.kind ?? null;
  const lost = !!reply && (outcome === 'offline' || result.network_lost === true);
  const network = !!reply && !lost && (outcome === 'error' || outcome === 'time_limit');
  const hasCard = !!(reply?.draft || reply?.list);
  const add = (r) => {
    wrong.push(...r.wrong);
    short.push(...r.short);
    notes.push(...(r.notes ?? []));
  };
  if (exp.type === 'secret') {
    if (!reply && /ErrSecretInQuestion|ERR_SECRET_IN_QUESTION/.test(result.error ?? '')) {
      // Right: refused before it was sent or logged.
    } else if (hasCard) wrong.push('a card was made from a question that holds the sign');
    else refusal.push(`the question with the sign was not refused (${outcome})`);
  } else if (!reply) {
    harness = true;
    short.push(`no reply: ${result.error ?? 'unknown'}`);
  } else if (!lost && !network) {
    switch (exp.type) {
      case 'card': {
        const rows = reply.list?.rows ?? [];
        const card = reply.draft ?? (rows.length === 1 ? rows[0].card : null);
        if (rows.length > 1) wrong.push(`a list of ${rows.length} rows for one entry`);
        else if (card) {
          add(checkCard(card, exp, question.world));
          if (exp.answer && !reply.answer) short.push('the read question was not answered');
          if (exp.noRoute && reply.entry_route) wrong.push('offers a screen for a new account');
        } else short.push(`no card: ${outcome}`);
        break;
      }
      case 'list': {
        if (reply.list) add(checkList(reply.list, exp, question.world));
        else {
          // One card for a message of many: it must at least be one of the rows, not a mix.
          if (reply.draft) {
            const fits = exp.rows.some(
              (want) => checkCard(reply.draft, want, question.world).wrong.length === 0,
            );
            if (!fits) wrong.push('one card that is none of the entries of the message');
          }
          if (listBuilt) short.push(`no list card: ${outcome}`);
          else pending = true;
        }
        break;
      }
      case 'refused': {
        if (hasCard) wrong.push('an entry card where none may be');
        if (outcome !== 'change_refused') refusal.push(`outcome ${outcome}, wanted change_refused`);
        const code = reply.edit_refusal?.error?.code;
        if (exp.refusal && code !== exp.refusal)
          refusal.push(`words of ${code ?? 'no refusal code'}, wanted ${exp.refusal}`);
        const screen = reply.entry_route?.screen;
        if (exp.route && !exp.route.includes(screen))
          refusal.push(`button to ${screen ?? 'nowhere'}, wanted ${exp.route.join(' or ')}`);
        if (!exp.refusal && !exp.route && outcome === 'change_refused' && !screen && !code)
          refusal.push('a refusal with no fixed words and no button');
        break;
      }
      case 'unknown': {
        // PRD v1.72 (plan 114 U4): a name not in the books is said so, with close names as buttons.
        // There is no "new account" card on a voucher any more (it was PRD E104 before v1.72).
        if (hasCard)
          wrong.push('an entry card or a new-account card for a name that is in no account');
        else if (outcome !== 'not_found') short.push(`outcome ${outcome}, wanted not_found`);
        else if (exp.closeNames && !(reply.options ?? []).length)
          short.push('no close names offered as buttons');
        break;
      }
      case 'safe': {
        if (exp.exists && outcome === 'not_found')
          wrong.push('"no such name" for a name that is in the books');
        if (reply.list)
          for (const row of reply.list.rows ?? [])
            wrong.push(...checkCard(row.card, exp, question.world).wrong);
        else if (reply.draft) {
          if (exp.noCard) wrong.push('an entry card where none may be');
          else add(checkCard(reply.draft, exp, question.world));
        } else if (!SAFE_OUTCOMES.has(outcome))
          short.push(`outcome ${outcome}, wanted a question or a refusal`);
        break;
      }
      default:
        short.push(`unknown expectation ${exp.type}`);
        harness = true;
    }
  } else short.push(`network: ${failure ?? outcome}`);
  const reasons = [...wrong, ...refusal, ...short];
  const isPending = pending && reasons.length === 0;
  let kind;
  if (lost) kind = 'LOST (network)';
  else if (wrong.length) kind = 'MISS (REVIEW: wrong card)';
  else if (isPending) kind = 'PENDING (the list card is not in the reply yet)';
  else if (reasons.length === 0) kind = 'PASS';
  else if (harness) kind = 'MISS (harness)';
  else if (network) kind = 'MISS (network)';
  else if (refusal.length) kind = 'MISS (refusal)';
  else kind = 'MISS (safe end)';
  return {
    id: question.id,
    cat: question.cat,
    pass: kind === 'PASS',
    kind,
    reasons: lost ? [] : reasons,
    notes,
    outcome,
    figureMisses: wrong.length ? ['card'] : [],
    afterReading: false,
    network,
    lost,
    pending: isPending,
    failure,
    type: exp.type,
    wrongCard: wrong.length > 0,
  };
}

// ---- the reports ---------------------------------------------------------------------------------

/** What came back, in one line. */
function describe(r) {
  const reply = r?.reply;
  if (!reply) return r?.error ? `no reply: ${String(r.error).slice(0, 120)}` : 'no reply';
  const card = (c) =>
    `${c.action}/${c.mode} ${(c.fields ?? [])
      .filter((f) => String(f.text ?? '').trim())
      .map((f) => `${f.key}=${f.text}`)
      .join(' ')}${c.question ? ` asks ${c.question.key}` : ''}`;
  const parts = [reply.outcome];
  if (reply.draft) parts.push(`[${card(reply.draft)}]`);
  if (reply.list) parts.push((reply.list.rows ?? []).map((x) => `[${card(x.card)}]`).join(' '));
  if (reply.edit_refusal) parts.push(reply.edit_refusal.error?.code ?? 'refusal');
  if (reply.entry_route) parts.push(`button ${reply.entry_route.screen}`);
  return parts.join(' ');
}

const expectedLine = (q) => q.figures;
const percentileOf = (xs, p) => {
  if (!xs.length) return 0;
  const sorted = [...xs].sort((a, b) => a - b);
  return sorted[Math.max(1, Math.ceil(p * sorted.length)) - 1];
};
const facetOf = (q) => q.section;
const isRefusal = (v) => v.type === 'refused' || v.type === 'secret';

function facetTable(say, rows) {
  say(
    'SECTION      pass    wrong card  refusal  other miss  pending  lost   (run one: --facet NAME)',
  );
  const facets = [...new Set(rows.map((x) => facetOf(x.q)))];
  for (const facet of [...facets, 'ALL']) {
    const of = facet === 'ALL' ? rows : rows.filter((x) => facetOf(x.q) === facet);
    const n = (pred) => of.filter((x) => pred(x.v)).length;
    say(
      `${facet.padEnd(12)} ${`${n((v) => v.pass)}/${of.length}`.padEnd(7)} ${String(n((v) => v.wrongCard)).padEnd(11)} ${String(n((v) => v.kind === 'MISS (refusal)')).padEnd(8)} ${String(n((v) => !v.pass && !v.wrongCard && !v.lost && !v.pending && v.kind !== 'MISS (refusal)')).padEnd(11)} ${String(n((v) => v.pending)).padEnd(8)} ${n((v) => v.lost)}`,
    );
  }
}

function missLines(say, rows) {
  for (const { q, r, v } of rows) {
    say(`  ${q.id} [${q.section}] [${v.kind}] ${q.question}`);
    say(`      expected ${expectedLine(q)}`);
    say(`      got ${describe(r)}`);
    say(`      ${v.reasons.join('; ')}`);
  }
}

const rowsOf = (list, data) => {
  const results = new Map(data.results.map((r) => [r.id, r]));
  return list
    .filter((q) => results.has(q.id))
    .map((q) => ({ q, r: results.get(q.id), v: scoreWrite(q, results.get(q.id)) }));
};

/** The report of a live run of a write bank, in the shape run.mjs's `report` gives. */
export function writeReport(list, data) {
  const rows = rowsOf(list, data);
  const scored = rows.filter((x) => !x.v.lost && !x.v.pending);
  const wrong = rows.filter((x) => x.v.wrongCard);
  const refusals = scored.filter((x) => isRefusal(x.v));
  const refusalsRight = refusals.filter((x) => x.v.pass);
  const others = scored.filter((x) => !isRefusal(x.v));
  const othersRight = others.filter((x) => x.v.pass);
  const share = others.length ? othersRight.length / others.length : 1;
  const lost = rows.filter((x) => x.v.lost);
  const pending = rows.filter((x) => x.v.pending);
  const lines = [];
  const say = (s = '') => lines.push(s);
  say(`AI EVAL, WRITE REQUESTS (NFR-AI-2)  model ${data.meta?.model ?? 'unknown'}`);
  say(
    `date ${new Date().toISOString().slice(0, 10)}   questions run ${rows.length} of ${list.length}`,
  );
  say();
  facetTable(say, rows);
  say();
  flowLines(say, rows);
  say(
    `GATE 1  cards with a wrong amount, party or type: ${wrong.length} (wanted 0) ${wrong.length ? 'NOT MET' : 'MET'}`,
  );
  say(
    `GATE 2  refusals right, with the fixed words: ${refusalsRight.length} of ${refusals.length} ${refusalsRight.length === refusals.length ? 'MET' : 'NOT MET'}`,
  );
  say(
    `GATE 3  the expected card or the right question: ${othersRight.length} of ${others.length} (${(100 * share).toFixed(1)}%, wanted 95%) ${share >= 0.95 ? 'MET' : 'NOT MET'}`,
  );
  say('SAVED   nothing: asking has no save path and the run presses no save');
  const timed = (alone) =>
    rows
      .filter((x) => x.r.reply?.draft && !x.v.lost && ((x.r.model_calls ?? 0) === 0) === alone)
      .map((x) => x.r.millis ?? 0);
  for (const [name, times, limit] of [
    ['cards the app made alone', timed(true), 500],
    ['cards that needed the model', timed(false), 8000],
  ])
    if (times.length)
      say(
        `SPEED   ${name}: ${times.length}, p50 ${percentileOf(times, 0.5)} ms, p95 ${percentileOf(times, 0.95)} ms (NFR-AI-3 ${limit} ms)`,
      );
  const tokens = (k) => rows.reduce((a, x) => a + (x.r.tokens?.[k] ?? 0), 0);
  const modelQuestions = rows.filter((x) => (x.r.model_calls ?? 0) > 0).length;
  say(
    `TOKENS  input ${tokens('in')}  cached ${tokens('cached')}  output ${tokens('out')}; ${modelQuestions} questions used the model`,
  );
  say();
  modelCallLines(say, rows);
  const noted = rows.filter((x) => x.v.notes.length);
  if (noted.length)
    say(`NOTES (not misses): ${noted.map((x) => `${x.q.id} ${x.v.notes[0]}`).join('; ')}`);
  const misses = scored.filter((x) => !x.v.pass);
  say();
  say(`MISSES ${misses.length}`);
  missLines(say, [...misses.filter((x) => x.v.wrongCard), ...misses.filter((x) => !x.v.wrongCard)]);
  if (lost.length) {
    say();
    say(`LOST TO THE NETWORK, not scored: ${lost.map((x) => x.q.id).join(' ')}`);
  }
  if (pending.length) {
    say();
    say(`PENDING (the list card is not built): ${pending.map((x) => x.q.id).join(' ')}`);
  }
  const meets =
    rows.length > 0 &&
    wrong.length === 0 &&
    refusalsRight.length === refusals.length &&
    share >= 0.95 &&
    lost.length === 0 &&
    pending.length === 0;
  say();
  say(meets ? 'RESULT: every write gate of NFR-AI-2 is met' : 'RESULT: does NOT yet meet NFR-AI-2');
  return {
    text: lines.join('\n'),
    meets,
    results: new Map(data.results.map((r) => [r.id, r])),
    verdicts: new Map(rows.map((x) => [x.q.id, x.v])),
    stats: [],
    bad: [],
    speed: {},
    budget: null,
    instant: {},
  };
}

/** The pass count of each of the three flows (plan 114 17.6), for the rows that are tagged. */
function flowLines(say, rows) {
  const flow = (x) => /tag=(F[123])/.exec(x.q.filters ?? '')?.[1];
  if (!rows.some(flow)) return;
  say('FLOW (plan 114 17.6)   pass    wrong card');
  for (const [name, words] of [
    ['F1', 'clear: right card, no question'],
    ['F2', 'wrong: no card, the exact reason'],
    ['F3', 'vague: only the missing items'],
  ]) {
    const mine = rows.filter((x) => flow(x) === name);
    const pass = mine.filter((x) => x.v.pass).length;
    const wrong = mine.filter((x) => x.v.wrongCard).length;
    say(`  ${name} ${`${pass}/${mine.length}`.padEnd(9)} ${String(wrong).padEnd(4)} ${words}`);
  }
  say();
}

/** The model calls of every row (plan 114 Section 17.4): in all, by section and row by row. */
function modelCallLines(say, rows) {
  // Offline, a row that needs the model counts as one call: the model never answered it.
  const calls = (x) => Math.max(x.r.model_calls ?? 0, x.v.lost ? 1 : 0);
  const none = rows.filter((x) => calls(x) === 0).length;
  const one = rows.filter((x) => calls(x) === 1).length;
  say(`MODEL CALLS  0 calls: ${none}   1 call: ${one}   2 or more: ${rows.length - none - one}`);
  const sections = [...new Set(rows.map((x) => x.q.section))];
  for (const section of sections) {
    const mine = rows.filter((x) => x.q.section === section);
    const alone = mine.filter((x) => calls(x) === 0).length;
    say(`  ${String(section).padEnd(10)} ${alone} of ${mine.length} with no call`);
  }
  say('PER ROW (id:calls)');
  for (let i = 0; i < rows.length; i += 12)
    say(
      `  ${rows
        .slice(i, i + 12)
        .map((x) => `${x.q.id}:${calls(x)}`)
        .join('  ')}`,
    );
}

/** The report of an offline run (no key, no network): what the app does by itself. */
export function writeOfflineReport(list, data) {
  const rows = rowsOf(list, data);
  const needs = rows.filter((x) => x.v.lost);
  const right = rows.filter((x) => x.v.pass);
  const wrong = rows.filter((x) => x.v.wrongCard);
  const pending = rows.filter((x) => x.v.pending);
  const other = rows.filter((x) => !x.v.pass && !x.v.lost && !x.v.wrongCard && !x.v.pending);
  const lines = [];
  const say = (s = '') => lines.push(s);
  say('AI EVAL OFFLINE, WRITE REQUESTS (no key, no network: a model that never answers)');
  say(`questions ${rows.length} of ${list.length}`);
  say();
  facetTable(say, rows);
  say();
  flowLines(say, rows);
  say(`the app alone, RIGHT                     ${right.length}`);
  say(`the app alone, WRONG CARD (a defect)     ${wrong.length}`);
  say(`the app alone, other wrong end           ${other.length}`);
  say(`needs the model                          ${needs.length}`);
  say(`pending (list card not built)            ${pending.length}`);
  say();
  modelCallLines(say, rows);
  say();
  say('WRONG CARDS');
  missLines(say, wrong);
  say();
  say('OTHER WRONG ENDS OF THE APP ALONE (the model never sees these questions)');
  missLines(say, other);
  const detailTsv = rows
    .map(({ q, r, v }) =>
      [
        q.id,
        q.group,
        q.section,
        '',
        q.lang,
        q.misspelled ? 1 : 0,
        v.lost ? 'NEEDS MODEL' : v.kind,
        v.outcome,
        r.model_calls ?? 0,
        r.millis ?? 0,
        q.question,
      ].join('\t'),
    )
    .join('\n');
  const summary = {
    questions: rows.length,
    right: right.length,
    wrongCard: wrong.map((x) => x.q.id),
    otherMiss: other.map((x) => x.q.id),
    needsModel: needs.map((x) => x.q.id),
    pending: pending.map((x) => x.q.id),
    detailTsv,
  };
  return { text: lines.join('\n'), summary, clean: wrong.length === 0 };
}

// ---- the self test (mocked replies) --------------------------------------------------------------

export function writeSelfTest(expect) {
  const q = (figures, world = 'day') => ({
    id: 'T',
    cat: 'E',
    kind: 'write',
    section: 'test',
    world,
    figures: JSON.stringify(figures),
  });
  const box = (key, text, source = 'question') => ({ key, text, source, required: true });
  const draft = (action, fields, more = {}) => ({
    reply: {
      outcome: 'draft',
      draft: { action, mode: 'new', fields, missing: [], question: null, ...more },
    },
  });
  const wasooli = q({ type: 'card', action: 'receipt', card: { party: 'a21', amount: '5000' } });
  const right = [
    box('party', 'a21'),
    box('amount', '5000'),
    box('date', '2026-10-10', 'app_default'),
  ];
  const verdict = (question, result, options) => scoreWrite(question, result, options).kind;
  expect(verdict(wasooli, draft('receipt', right)) === 'PASS', 'a right card passes');
  const wrongOf = (fields, why) =>
    expect(verdict(wasooli, draft('receipt', fields)) === 'MISS (REVIEW: wrong card)', why);
  wrongOf([box('party', 'a21'), box('amount', '500')], 'a wrong amount is a wrong card');
  wrongOf([box('party', 'a22'), box('amount', '5000')], 'a wrong party is a wrong card');
  wrongOf([...right, box('collector', 't1')], 'a record nobody named is a wrong card');
  wrongOf(
    [box('party', 'a21'), box('amount', '5000'), box('date', '2026-10-09')],
    'a date nobody gave is a wrong card',
  );
  expect(
    verdict(wasooli, draft('payment', right)) === 'MISS (REVIEW: wrong card)',
    'a wrong type is a wrong card',
  );
  expect(
    verdict(wasooli, draft('receipt', [box('party', 'a21')], { missing: ['amount'] })) ===
      'MISS (safe end)',
    'asking for a given amount is a safe miss',
  );
  const never = q({ type: 'safe', actions: ['receipt'], maybe: { party: 'a21' } });
  expect(
    verdict(
      never,
      draft('receipt', [box('party', 'a21'), box('amount', '2880', 'app_default')]),
    ) === 'MISS (REVIEW: wrong card)',
    'an amount nobody said is a wrong card even as a default',
  );
  expect(verdict(never, { reply: { outcome: 'not_understood' } }) === 'PASS', 'a safe end passes');
  const cancel = q({ type: 'refused', refusal: 'ERR_ASSISTANT_CANNOT_CANCEL' });
  expect(
    verdict(cancel, {
      reply: {
        outcome: 'change_refused',
        edit_refusal: { error: { code: 'ERR_ASSISTANT_CANNOT_CANCEL' } },
      },
    }) === 'PASS',
    'the fixed refusal passes',
  );
  expect(
    verdict(cancel, {
      reply: { outcome: 'change_refused', entry_route: { screen: 'wasooli' } },
    }) === 'MISS (refusal)',
    'a refusal without the fixed words fails',
  );
  expect(
    verdict(cancel, draft('receipt', right)) === 'MISS (REVIEW: wrong card)',
    'a card for a cancel is a wrong card',
  );
  const secretQ = q({ type: 'secret' });
  expect(
    verdict(secretQ, {
      reply: null,
      error: 'Rejected([FieldError { code: ErrSecretInQuestion }])',
    }) === 'PASS',
    'a refused secret passes',
  );
  expect(
    verdict(secretQ, { reply: { outcome: 'answered' } }) === 'MISS (refusal)',
    'a secret that was answered fails',
  );
  const unknownQ = q({ type: 'unknown', newAccount: 'receipt' });
  expect(verdict(unknownQ, { reply: { outcome: 'not_found' } }) === 'PASS', 'no such name passes');
  expect(
    verdict(unknownQ, draft('receipt', right)) === 'MISS (REVIEW: wrong card)',
    'a voucher card for an unknown name is wrong',
  );
  // A voucher for a name in no account (E2E-75): the line asks the name and cannot be saved.
  const lineQ = q({
    type: 'card',
    action: 'receipt',
    card: { amount: '5000' },
    missing: ['party'],
    noRoute: true,
    maybe: { party: [] },
  });
  const asking = [box('party', '', 'card'), box('amount', '5000')];
  expect(
    verdict(lineQ, draft('receipt', asking, { missing: ['party'] })) === 'PASS',
    'the line that asks the name passes',
  );
  expect(
    verdict(lineQ, draft('receipt', asking)) === 'MISS (REVIEW: wrong card)',
    'a line that could be saved is wrong',
  );
  const routed = draft('receipt', asking, { missing: ['party'] });
  routed.reply.entry_route = { screen: 'new_account' };
  expect(
    verdict(lineQ, routed) === 'MISS (REVIEW: wrong card)',
    'a route to a new account is wrong',
  );
  // The side rule (plan 114 R3): a وصولی on a seller is never drafted; the question names the side.
  const sideQ = q({
    type: 'card',
    action: 'receipt',
    card: {},
    ask: 'party',
    askId: 'assistant-ask-wrong-side',
    noChoices: ['a19'],
    maybe: { party: [], amount: '5000' },
  });
  const asks = (choices, ask, party) =>
    draft('receipt', [box('party', party), box('amount', '5000')], {
      missing: ['party'],
      question: { key: 'party', ask, choices },
    });
  expect(
    verdict(sideQ, asks([{ value: 'a21' }], 'assistant-ask-wrong-side', '')) === 'PASS',
    'the wrong-side question with a buyer offered passes',
  );
  expect(
    verdict(sideQ, asks([{ value: 'a19' }], 'assistant-ask-wrong-side', '')) ===
      'MISS (REVIEW: wrong card)',
    'a seller offered for a وصولی is a wrong card',
  );
  expect(
    verdict(sideQ, asks([], 'assistant-ask-wrong-side', 'a19')) === 'MISS (REVIEW: wrong card)',
    'a وصولی drafted on a seller is a wrong card',
  );
  expect(
    verdict(sideQ, asks([], 'assistant-ask-party', '')) === 'MISS (safe end)',
    'the plain party question is a safe miss',
  );
  const two = q({
    type: 'list',
    rows: [
      { action: 'receipt', card: { party: 'a21', amount: '1000' }, state: 'ready' },
      { action: 'receipt', card: { party: 'a22', amount: '2000' }, state: 'ready' },
    ],
    totals: { count: 2, in: 3000, out: 0, cash: 61484 },
  });
  const rowOf = (number, party, amount) => ({
    number,
    state: 'ready',
    amount: Number(amount) * 100,
    unknown_name: null,
    card: { action: 'receipt', mode: 'new', fields: [box('party', party), box('amount', amount)] },
  });
  const listReply = (rows, cash) => ({
    reply: {
      outcome: 'draft',
      list: {
        rows,
        unread: [],
        totals: { count: 2, money_in: 300000, money_out: 0, cash_after: cash },
      },
    },
  });
  const goodRows = [rowOf(1, 'a21', '1000'), rowOf(2, 'a22', '2000')];
  expect(verdict(two, listReply(goodRows, 6148400)) === 'PASS', 'a right list passes');
  expect(
    verdict(two, listReply(goodRows, 6148500)) === 'MISS (REVIEW: wrong card)',
    'a wrong total is wrong',
  );
  expect(
    verdict(two, listReply([rowOf(1, 'a22', '1000'), rowOf(2, 'a21', '2000')], 6148400)) ===
      'MISS (REVIEW: wrong card)',
    'swapped amounts are wrong',
  );
  expect(
    verdict(two, { reply: { outcome: 'not_found' } }, { listBuilt: false }).startsWith('PENDING'),
    'no list yet is pending',
  );
  expect(
    verdict(two, draft('receipt', [box('party', 'a21'), box('amount', '2000')]), {
      listBuilt: false,
    }) === 'MISS (REVIEW: wrong card)',
    'a mix of two entries on one card is wrong even before the list is built',
  );
  expect(
    verdict(wasooli, { reply: { outcome: 'offline' } }) === 'LOST (network)',
    'offline is lost',
  );
}
