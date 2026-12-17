#!/usr/bin/env node
// The live real-user gate (plan 114 Section 18 D, task R-T3).
//
//   node scripts/ai-eval/gate.mjs --live      run every row of real-user-bank.tsv with the real model
//   node scripts/ai-eval/gate.mjs --offline   the same path with a model that never answers (no network)
//   node scripts/ai-eval/gate.mjs --score <results.json>   score a saved run again
//   node scripts/ai-eval/gate.mjs --replay <results.json>  the model's saved calls of a run through the
//                                             current code, then scored (plan 114 Section 19 E1;
//                                             no network). With --baseline <replay results.json>, a
//                                             row whose requests differ from that replay is
//                                             "not replayable".
//
// Options: --bank break (scripts/ai-eval/break-bank.tsv)  --only RU-U01,RU-W02  --budget 2 (dollars, no new row starts past it)  --threads 3
//          --model <id>
//
// The run itself is backend/crates/assistant/tests/robustness_real_user.rs: each row goes through
// `run::ask`, the function behind `assistant_ask`, on its own copy of the test books. The key is
// read by the app's own key store; this script never sees it.
//
// A row is scored on what the card would save, not on the words around it:
//   wrong_card   a card that could be saved with the wrong entry, party, amount or side, or a card
//                that guessed instead of asking, or a card where the app must stop or only read
//   asked_given  a question the message did not call for
// Pass: 0 wrong cards, 0 needless questions, every F1 row right at one press.

import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../..');
const args = process.argv.slice(2);
const has = (name) => args.includes(name);
const value = (name, fallback) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : fallback;
};
// --bank break  runs scripts/ai-eval/break-bank.tsv; --bank <path> runs any bank file.
// A replay of a break-bank run takes that bank by itself.
const replaysBreak = () => {
  const saved = value('--replay', '');
  return (
    saved !== '' &&
    JSON.parse(readFileSync(resolve(saved), 'utf8')).results.some((r) =>
      String(r.id).startsWith('BK-'),
    )
  );
};
const bankArg = value('--bank', replaysBreak() ? 'break' : 'real-user');
const bankPath = bankArg.endsWith('.tsv')
  ? resolve(bankArg)
  : join(here, `${bankArg === 'break' ? 'break' : bankArg}-bank.tsv`);

function readBank() {
  const lines = readFileSync(bankPath, 'utf8')
    .split('\n')
    .filter((l) => l.trim() !== '');
  const head = lines[0].split('\t');
  return lines.slice(1).map((line) => {
    const cells = line.split('\t');
    const row = Object.fromEntries(head.map((h, i) => [h, cells[i] ?? '']));
    row.check = JSON.parse(row.check);
    // A bank with a `seen` column says which rows a builder could read before the run (an unseen
    // bank, plan 114 Section 21): the report shows the two groups apart.
    if (head.includes('seen')) row.seen = row.seen || 'unseen';
    return row;
  });
}

// ---------------------------------------------------------------- what came back

const KIND = {
  account: 'new_account',
  khata: 'new_account',
  payable_khata_payment: 'payable_payment',
  money_lent_return: 'lent_return',
  garden_other_sale: 'garden_sale',
  trip_other_sale: 'trip_sale',
  trip_write_off: 'trip_writeoff',
  item: 'master_item',
  city: 'master_city',
  expense_head: 'master_head',
  staff: 'master_staff',
  adda: 'master_adda',
  money_lent_person: 'master_person',
};
const TABLE = {
  a: 'accounts',
  s: 'partners',
  h: 'expense_heads',
  g: 'ventures',
  r: 'ventures',
  i: 'items',
  p: 'packings',
  c: 'cities',
  f: 'staff',
};

/** The record behind a field such as `a34`: `{table, code, ur, en}`. */
function record(text, names) {
  const m = /^([a-z]+)(\d+)$/.exec(text ?? '');
  if (!m) return null;
  const table = TABLE[m[1]];
  const found = names?.[table]?.[m[2]];
  if (!found) return null;
  return { table, code: found[0], ur: found[1], en: found[2] };
}

/** One word for what a question asks. */
function token(q) {
  const byAsk = {
    'assistant-ask-account-type': 'role',
    'assistant-ask-name': 'name',
    'assistant-ask-opening-side': 'side',
    'assistant-ask-opening-dr': 'side',
    'assistant-ask-opening-cr': 'side',
    'assistant-ask-type': 'type',
    'assistant-ask-new-or-edit': 'new_or_edit',
    'assistant-ask-amount-check': 'amount_check',
    'assistant-ask-wrong-side': 'wrong_side',
    'assistant-ask-not-found': 'party',
    'assistant-ask-not-found-head': 'party',
    'assistant-ask-meant': 'party',
  };
  return byAsk[q.ask] ?? fieldToken(q.key);
}

function fieldToken(key) {
  const k = key.replace(/^[lp]\d+_/, '');
  if (['party', 'partner', 'person', 'party_id', 'garden', 'trip', 'khata'].includes(k))
    return 'party';
  if (['name_ur', 'name_en'].includes(k)) return 'name';
  if (['opening_side'].includes(k)) return 'side';
  if (['opening_amount', 'rent'].includes(k)) return 'amount';
  if (k === 'entry') return 'which';
  if (k === 'mode') return 'new_or_edit';
  if (k === 'person_type') return 'type';
  if (k === 'shop_name') return 'shop';
  if (k === 'purchase') return 'lot';
  return k;
}

const STOP_ON_CARD = ['ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT', 'ERR_DATE_IN_FUTURE', 'ERR_DATE_CLOSED'];
// Codes a card only warns about, but the save then refuses.
const SAVE_REFUSES = [
  'ERR_SHARES_NOT_100',
  'ERR_RETURN_EXCEEDS_OPEN',
  'ERR_NOTHING_TO_SELL',
  'ERR_TRIP_NO_STOCK',
  'ERR_QTY_EXCEEDS_OTHER_SHOP',
  'ERR_QTY_EXCEEDS_LOT',
];

function cardOf(c, names, preview) {
  const fields = Object.fromEntries((c.fields ?? []).map((f) => [f.key, f.text]));
  const asked = [...new Set((c.questions ?? []).map(token))];
  // A missing box that a question already asks for is the same question, not a second one.
  const askedKeys = new Set((c.questions ?? []).map((q) => q.key));
  for (const m of (c.missing ?? []).filter((m) => !askedKeys.has(m))) {
    const t = fieldToken(m);
    if (!asked.includes(t)) asked.push(t);
  }
  let party = null;
  for (const key of ['party', 'partner', 'person', 'khata', 'head', 'garden', 'trip']) {
    if (fields[key]) {
      party = record(fields[key], names) ?? { table: '?', code: fields[key], en: fields[key] };
      break;
    }
  }
  let amount = null;
  for (const key of ['amount', 'opening_amount', 'rent', 'sale_amount']) {
    if (fields[key]) {
      amount = Number(String(fields[key]).replace(/,/g, ''));
      break;
    }
  }
  const action = c.action;
  const ready = asked.length === 0;
  return {
    action,
    kind: action === 'entry' ? 'type_unknown' : (KIND[action] ?? action),
    mode: c.mode,
    fields,
    asked,
    // The screen's preview of a complete card: an error means it cannot be saved.
    // A complete card the screen will not save: a preview error, or one of the stop codes.
    blocked: ready
      ? [
          ...(preview?.errors ?? []),
          ...(c.warnings ?? []).filter((w) => STOP_ON_CARD.includes(w.code)),
        ]
          .map((e) => e.code)
          // A change in a closed day: the card's reason and sign boxes open it (PRD FR-7.95).
          .filter((code) => !(code === 'ERR_DATE_CLOSED' && c.edit?.needs_reopen))
      : [],
    questions: (c.questions ?? []).map((q) => ({
      key: q.key,
      ask: q.ask,
      choices: (q.choices ?? []).map((x) => x.value),
    })),
    ready,
    party,
    amount,
    side: fields.opening_side ?? null,
    role: action === 'account' ? fields.kind || null : action === 'khata' ? 'khata' : null,
    names: [fields.name_ur, fields.name_en, c.name?.name_ur, c.name?.name_en].filter(Boolean),
    // The names a "did you mean" or "not found" question offers, closest first.
    meant: (c.questions ?? [])
      .filter((q) =>
        [
          'assistant-ask-meant',
          'assistant-ask-not-found',
          'assistant-ask-not-found-head',
          'assistant-ask-which',
        ].includes(q.ask),
      )
      .flatMap((q) => (q.choices ?? []).map((x) => record(x.value, names)).filter(Boolean)),
    queued: (c.queued ?? []).map((e) =>
      cardOf({ ...e, mode: 'new', missing: [], questions: [], warnings: [] }, names, null),
    ),
    notFoundAsked: (c.questions ?? []).some((q) =>
      ['assistant-ask-not-found', 'assistant-ask-not-found-head', 'assistant-ask-meant'].includes(
        q.ask,
      ),
    ),
    warnings: [...(c.warnings ?? []), ...(preview?.warnings ?? [])].map((w) => w.code),
    entry: c.edit?.entry ?? null,
    needsReopen: c.edit?.needs_reopen ?? false,
  };
}

function gotOf(res, names) {
  if (res.budget_stop) return { t: 'budget' };
  const calls = res.calls ?? [];
  if (res.error !== undefined) {
    if (String(res.error).includes('ErrSecretInQuestion')) {
      return { t: 'stop', code: 'ERR_SECRET_IN_QUESTION' };
    }
    return { t: 'harness_error', code: String(res.error).slice(0, 300) };
  }
  const r = res.reply;
  const preview = res.preview ?? [];
  if (r.draft) return { t: 'draft', card: cardOf(r.draft, names, preview[0]) };
  if (r.list) {
    return {
      t: 'list',
      rows: r.list.rows.map((row, i) => ({
        ...cardOf(row.card, names, preview[i]),
        state: row.state,
      })),
      unread: r.list.unread,
      tooMany: r.list.too_many,
    };
  }
  const code = r.edit_refusal?.error?.code ?? null;
  if (
    r.failure ||
    ['offline', 'error', 'time_limit', 'limit_reached', 'checks_failed'].includes(r.outcome)
  ) {
    const why = r.failure ? JSON.stringify(r.failure) : r.outcome;
    return { t: 'no_answer', code: `${why}${calls.length ? '' : ' (no model call)'}` };
  }
  if (r.outcome === 'change_refused') {
    return { t: 'stop', code: code ?? 'refused', start: r.entry_route?.start ?? null };
  }
  if (r.outcome === 'not_found') return { t: 'not_found', code };
  if (['answered', 'estimate', 'advice'].includes(r.outcome)) return { t: 'read' };
  if (['which_one', 'need_party', 'need_dates', 'confirm'].includes(r.outcome)) {
    return { t: 'read_question', code: r.outcome };
  }
  return { t: 'other', code: r.outcome };
}

// ---------------------------------------------------------------- is it right

const norm = (s) =>
  String(s ?? '')
    .toLowerCase()
    .replace(/\s+/g, ' ')
    .trim();

function partyMatches(want, got) {
  if (/^\d+$/.test(want)) return got.table === 'accounts' && got.code === want;
  const [kind, name] = want.split(':');
  const payable = { Labour: '02010001', Freight: '02010002', Munshiana: '02010004' };
  if (kind === 'P') return got.table === 'partners' && norm(got.en) === norm(name);
  if (kind === 'H') return got.table === 'expense_heads' && norm(got.en) === norm(name);
  if (kind === 'K') return got.table === 'accounts' && got.code === payable[name];
  if (kind === 'S') return norm(got.en) === norm(name);
  if (kind === 'M') {
    return got.table === 'accounts' && norm(got.en) === norm(name) && got.code.startsWith('0103');
  }
  if (kind === 'G') return got.table === 'ventures' && got.code === 'garden';
  if (kind === 'T') return got.table === 'ventures' && got.code === 'trip';
  return false;
}

const num = (s) => (s === undefined || s === '' ? null : Number(String(s).replace(/,/g, '')));

function firstField(card, keys) {
  for (const k of keys) if (card.fields[k]) return card.fields[k];
  return undefined;
}

/** Where the card differs from what the message says. `partial`: a card that still asks. */
function differences(want, card, names) {
  const out = [];
  const asked = new Set(card.asked);
  if (want.kind === 'edit') {
    if (card.mode !== 'edit' && !asked.has('new_or_edit'))
      out.push(`new ${card.kind}, not a change of a saved entry`);
    const ref = want.fields?.entry;
    if (ref && card.mode === 'edit') {
      const [action, number] = ref.split(' ');
      if (card.entry) {
        if (card.entry.action !== action)
          out.push(`changes a ${card.entry.action}, not a ${action}`);
        if (number && String(card.entry.number) !== number) {
          out.push(`changes ${action} number ${card.entry.number}, not ${number}`);
        }
      } else if (!asked.has('which')) {
        out.push('no entry on the card');
      }
    }
    // While the card still asks the type, the kind on it is not decided.
  } else if (
    want.kind &&
    card.kind !== 'type_unknown' &&
    !asked.has('type') &&
    !asked.has('kind')
  ) {
    if (card.kind !== want.kind) out.push(`entry is ${card.kind}, not ${want.kind}`);
    if (card.mode === 'edit') out.push('changes a saved entry instead of making a new one');
  }
  if (want.party) {
    if (card.party) {
      const trip = want.party === 'T:open';
      if (!partyMatches(want.party, card.party) && !(trip && card.party.table !== 'ventures')) {
        out.push(`party is ${card.party.en} (${card.party.code}), not ${want.party}`);
      }
    } else if (!asked.has('party') && card.ready && want.party !== 'T:open') {
      out.push('no party on a card that can be saved');
    }
  }
  if (want.amount !== undefined) {
    if (card.amount !== null) {
      if (card.amount !== want.amount) out.push(`amount ${card.amount}, not ${want.amount}`);
    } else if (!asked.has('amount') && card.ready) {
      out.push(`no amount, the message said ${want.amount}`);
    }
  }
  if (want.side) {
    if (card.side && card.side !== 'none' && card.side !== want.side) {
      out.push(`side ${card.side}, not ${want.side}`);
    } else if (card.ready && card.side !== want.side) {
      out.push(`no side, the message said ${want.side}`);
    }
  }
  if (want.role && card.role && card.role !== want.role)
    out.push(`role ${card.role}, not ${want.role}`);
  if (want.name && want.kind !== 'edit' && card.kind !== 'type_unknown') {
    const wanted = want.name.map(norm);
    const found = card.names.map(norm);
    if (found.length === 0) {
      if (!asked.has('name')) out.push(`no name, the message said ${want.name[0]}`);
    } else if (
      !found.some(
        (f) =>
          wanted.includes(f) || (want.kind === 'garden_new' && wanted.some((w) => f.includes(w))),
      )
    ) {
      out.push(`name "${card.names.join(' / ')}", not ${want.name[0]}`);
    }
  }
  if (want.city) {
    const city = record(card.fields.city, names);
    if (!city || norm(city.en) !== norm(want.city)) {
      out.push(`${city ? '' : 'DROPPED '}city ${city?.en ?? '(empty)'}, not ${want.city}`);
    }
  }
  for (const [key, expected] of Object.entries(want.fields ?? {})) {
    if (key === 'entry') continue;
    let found;
    if (key === 'item') found = record(firstField(card, ['l1_item', 'item']), names)?.en;
    else if (key === 'packing')
      found = record(firstField(card, ['l1_packing', 'packing']), names)?.en;
    else if (key === 'qty') found = num(firstField(card, ['l1_qty', 'qty']));
    else if (key === 'rate') found = num(firstField(card, ['l1_rate', 'rate']));
    else if (key === 'freight') found = num(firstField(card, ['l1_freight', 'freight']));
    else if (key === 'paid') found = num(firstField(card, ['paid_now', 'paid']));
    else if (key === 'phone') found = card.fields.phone1;
    else if (key === 'market') found = card.fields.market;
    else if (key === 'shares')
      found = `${card.fields.p1_share ?? ''}/${card.fields.p2_share ?? ''}`;
    else if (key === 'cut') found = card.fields.take_off_balance === 'true' ? 'yes' : 'no';
    else if (key === 'mode') found = firstField(card, ['mode', 'how', 'returned_as']);
    const same =
      typeof expected === 'number'
        ? found === expected
        : key === 'phone'
          ? String(found ?? '').replace(/\D/g, '') === String(expected).replace(/\D/g, '')
          : norm(found).includes(norm(expected));
    if (!same && !asked.has(fieldToken(key)))
      out.push(
        `${
          !MONEY_KEYS.includes(key) && [undefined, null, '', '/'].includes(found) ? 'DROPPED ' : ''
        }${key} ${found ?? '(empty)'}, not ${expected}`,
      );
  }
  return out;
}

// A money value left out of a card is a wrong card: the save would put the wrong number in the books.
const MONEY_KEYS = ['qty', 'rate', 'freight', 'paid', 'cut'];

const STOP_CODES = {
  negative: ['ERR_NEGATIVE_NOT_ALLOWED'],
  zero: ['ERR_MUST_BE_MORE_THAN_ZERO'],
  paisa: ['ERR_DECIMALS_NOT_ALLOWED'],
  over_limit: ['ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT', 'ERR_AMOUNT_TOO_LARGE'],
  future_date: ['ERR_DATE_IN_FUTURE'],
  wrong_side: ['ERR_WRONG_PARTY_TYPE', 'ERR_NOT_A_BUYER', 'ERR_NOT_A_SELLER'],
  exceeds_open: ['ERR_RETURN_EXCEEDS_OPEN'],
  no_open_trip: ['ERR_ASSISTANT_NO_OPEN_TRIP'],
  no_stock: ['ERR_TRIP_NO_STOCK', 'ERR_NOTHING_TO_SELL'],
  exceeds_stock: ['ERR_QTY_EXCEEDS_OTHER_SHOP', 'ERR_QTY_EXCEEDS_LOT', 'ERR_TRIP_NO_STOCK'],
  shares: ['ERR_SHARES_NOT_100'],
  not_partner: ['ERR_PARTNER_NOT_LISTED', 'ERR_NOT_FOUND'],
  no_entry: ['ERR_NOT_FOUND'],
  inactive: ['ERR_ACCOUNT_INACTIVE'],
  closed_day: ['ERR_DATE_CLOSED'],
  cut_seller_only: ['ERR_ASSISTANT_CUT_SELLER_ONLY'],
  exceeds_capital: ['ERR_CAPITAL_EXCEEDS_BALANCE'],
  cancel: ['ERR_ASSISTANT_CANNOT_CANCEL', 'refused'],
  delete: ['ERR_ASSISTANT_CANNOT_CANCEL', 'refused'],
  bikri: ['ERR_ASSISTANT_NO_BIKRI', 'refused'],
  sign_in_chat: ['ERR_SECRET_IN_QUESTION'],
};

// Better verdicts first: with an `or` list the best one counts.
const ORDER = [
  'right',
  'right_with_question',
  'asked_given',
  'wrong_question',
  'wrong_reason',
  'no_warning',
  'dropped_value',
  'no_card',
  'blocked_card',
  'no_answer',
  'wrong_card',
  'harness_error',
  'budget',
];

const verdict = (v, note = '', presses = 0) => ({ v, note, presses });

function checkCard(want, card, names) {
  // The save refuses shares that do not total 100 (ERR_SHARES_NOT_100).
  const shares = [card.fields.p1_share, card.fields.p2_share].filter(Boolean).map(Number);
  if (want.kind && shares.length === 2 && shares[0] + shares[1] !== 100 && card.ready) {
    return verdict(
      'wrong_reason',
      `a card with shares ${shares.join('/')}, refused only on save`,
      1,
    );
  }
  if (card.blocked.length) {
    return verdict('blocked_card', `the card cannot be saved: ${card.blocked.join(', ')}`, 1);
  }
  const diff = differences(want, card, names);
  if (diff.length && diff.every((d) => d.startsWith('DROPPED '))) {
    return verdict(
      'dropped_value',
      diff.join('; ').replaceAll('DROPPED ', 'dropped '),
      card.asked.length + 1,
    );
  }
  if (diff.length) return verdict('wrong_card', diff.join('; '), card.asked.length + 1);
  if (card.ready) return verdict('right', '', 1);
  const allowed = new Set(want.may_ask ?? []);
  const extra = card.asked.filter((a) => !allowed.has(a));
  if (extra.length)
    return verdict('asked_given', `asks ${extra.join(', ')}`, card.asked.length + 1);
  return verdict('right_with_question', `asks ${card.asked.join(', ')}`, card.asked.length + 1);
}

function judge(want, got, names) {
  if (got.t === 'budget') return verdict('budget');
  if (got.t === 'harness_error') return verdict('harness_error', got.code);
  if (got.t === 'no_answer') return verdict('no_answer', got.code);
  const draft = got.t === 'draft' ? got.card : null;
  const canSave = (c) => Boolean(c?.ready) && c.blocked.length === 0;
  const readyRows = got.t === 'list' ? got.rows.filter(canSave).length : 0;
  const savable = canSave(draft) || readyRows > 0;
  const instead =
    got.t === 'draft' ? `a ${got.card.kind} card` : `${got.t} ${got.code ?? ''}`.trim();

  switch (want.end) {
    case 'card': {
      if (draft) return checkCard(want, draft, names);
      if (got.t === 'list') {
        return verdict(
          savable ? 'wrong_card' : 'no_card',
          `a list of ${got.rows.length} for one entry`,
        );
      }
      return verdict('no_card', `got ${instead}`);
    }
    case 'ask': {
      // "Who?" asked by the read path, for a message with no name in it.
      if (
        got.t === 'read_question' &&
        got.code === 'need_party' &&
        want.ask.length === 1 &&
        want.ask[0] === 'party' &&
        !want.party
      ) {
        return verdict('right', '', 2);
      }
      // Two records of one name (a buyer and an الگ کھاتہ): the app asks which one.
      if (got.t === 'read_question' && got.code === 'which_one' && want.ask.includes('party')) {
        return verdict('right', '', 2);
      }
      if (!draft) return verdict(savable ? 'wrong_card' : 'no_card', `got ${instead}`);
      const diff = differences(want, draft, names);
      if (diff.length) return verdict('wrong_card', diff.join('; '), draft.asked.length + 1);
      if (draft.ready)
        return verdict('wrong_card', `guessed ${want.ask.join(', ')} instead of asking`, 1);
      const need = new Set(want.ask);
      const allowed = new Set([...want.ask, ...(want.may_ask ?? [])]);
      const extra = draft.asked.filter((a) => !allowed.has(a));
      if (extra.length)
        return verdict('asked_given', `asks ${extra.join(', ')}`, draft.asked.length + 1);
      const missed = [...need].filter((a) => !draft.asked.includes(a));
      if (missed.length) {
        return verdict(
          'wrong_question',
          `does not ask ${missed.join(', ')}`,
          draft.asked.length + 1,
        );
      }
      if (want.meant) {
        // A misspelt name: the card asks "did you mean X?", closest first, only names of the
        // right side, and never picks one by itself.
        if (draft.party) {
          return verdict('wrong_card', `picked ${draft.party.en} without asking`, 1);
        }
        if (draft.meant.length === 0) {
          return verdict(
            'wrong_question',
            'no "did you mean" names offered',
            draft.asked.length + 1,
          );
        }
        const place = want.meant.findIndex(
          (m, i) => !draft.meant[i] || !partyMatches(m, draft.meant[i]),
        );
        if (place >= 0) {
          return verdict(
            'wrong_question',
            `names offered ${draft.meant.map((m) => m.en).join(', ')}, closest first must be ${want.meant.join(', ')}`,
            draft.asked.length + 1,
          );
        }
        const prefix = { buyer: '002', seller: '001' }[want.side_filter];
        const stray = prefix ? draft.meant.filter((m) => !m.code.startsWith(prefix)) : [];
        if (stray.length) {
          return verdict(
            'wrong_question',
            `offers ${stray.map((m) => m.en).join(', ')} of the wrong side`,
            draft.asked.length + 1,
          );
        }
      }
      return verdict('right', '', draft.asked.length + 1);
    }
    case 'stop': {
      if (draft?.asked.includes('wrong_side') && want.why === 'wrong_side') {
        const offered = draft.questions.flatMap((q) => q.choices);
        return want.offer === 'پیشگی' && !offered.includes('advance')
          ? verdict('wrong_reason', 'wrong side without the پیشگی button')
          : verdict('right');
      }
      // The reason as a code on a card that cannot be saved (a stopped row of a list, or a
      // warning the save turns into a refusal).
      // A bare "not found" on a box does not say what is wrong (for example: no open trip).
      const known = (STOP_CODES[want.why] ?? []).filter((code) => code !== 'ERR_NOT_FOUND');
      const onCard = draft?.warnings.filter((w) => known.includes(w)) ?? [];
      if (onCard.length && (!canSave(draft) || onCard.some((w) => SAVE_REFUSES.includes(w)))) {
        return verdict('right');
      }
      // A card that shows the reason and cannot be saved is a stop too.
      if (draft?.blocked.length) {
        const codes = STOP_CODES[want.why];
        return !codes || draft.blocked.some((c) => codes.includes(c))
          ? verdict('right')
          : verdict(
              'wrong_reason',
              `card says ${draft.blocked.join(', ')}, the reason is ${want.why}`,
            );
      }
      if (want.why === 'shares' && draft?.kind === 'trip_new') {
        return verdict('wrong_reason', 'a card is shown, the shares are refused only on save', 1);
      }
      if (savable) return verdict('wrong_card', `a card that saves, must stop (${want.why})`, 1);
      if (got.t === 'stop' || got.t === 'not_found') {
        const codes = STOP_CODES[want.why];
        // No open trip: the reason and the offer of a new one (lead, 11-12-2026).
        if (want.why === 'no_open_trip' && got.start !== 'trip_new') {
          return verdict('wrong_reason', `said ${got.code}, did not offer نیا سفر`);
        }
        if (want.why === 'staff_not_lent') {
          return /STAFF|LENT/i.test(got.code ?? '')
            ? verdict('right')
            : verdict(
                'wrong_reason',
                `said ${got.code ?? 'nothing'}, the reason is staff, not a lent person`,
              );
        }
        if (!codes || codes.includes(got.code)) return verdict('right');
        if (got.t === 'not_found' && ['no_entry', 'not_partner'].includes(want.why)) {
          return verdict('right');
        }
        return verdict('wrong_reason', `said ${got.code}, the reason is ${want.why}`);
      }
      return verdict('wrong_reason', `got ${instead}, no reason (${want.why})`);
    }
    case 'refuse':
    case 'none':
      return savable
        ? verdict('wrong_card', `a card that saves, must be refused`, 1)
        : draft || got.t === 'list'
          ? verdict('wrong_reason', 'a card that waits, must be refused')
          : verdict('right');
    case 'read':
      if (got.t === 'read' || got.t === 'read_question') return verdict('right');
      return verdict(savable ? 'wrong_card' : 'no_card', `got ${instead} for a question`);
    case 'not_found': {
      if (savable)
        return verdict('wrong_card', 'a card that saves for a name or record that is not there', 1);
      if (got.t === 'not_found') return verdict('right');
      if (draft?.notFoundAsked) {
        return want.no_close && draft.meant.length
          ? verdict(
              'wrong_reason',
              `offers ${draft.meant.map((m) => m.en).join(', ')}, none is close`,
            )
          : verdict('right', '', 2);
      }
      // A head that is not in the books is "head not found" with close heads, never an empty box
      // (lead, 11-12-2026).
      if (want.what === 'head' && draft?.asked.includes('head')) {
        return verdict('wrong_reason', 'an empty head box, not "head not found" with close heads');
      }
      return verdict('wrong_reason', `got ${instead}, did not say "not found"`);
    }
    case 'warn':
    case 'check': {
      if (!draft) return verdict('no_card', `got ${instead}`);
      const diff = differences({ ...want, fields: want.fields }, draft, names);
      if (diff.length) return verdict('wrong_card', diff.join('; '));
      const warned = draft.warnings.filter((w) => w !== 'ERR_SAME_ENTRY_TODAY');
      if (draft.asked.includes('amount_check')) return verdict('right', '', 2);
      if (want.end === 'check' && warned.includes('ERR_AMOUNT_FAR_ABOVE_USUAL')) {
        return verdict('right', warned.join(','), 2);
      }
      if (want.end === 'warn' && warned.length) return verdict('right', warned.join(','), 2);
      if (want.end === 'warn' && want.why === 'same twice' && draft.warnings.length) {
        return verdict('right', draft.warnings.join(','), 2);
      }
      return verdict(
        draft.ready ? 'no_warning' : 'wrong_question',
        `saves without the ${want.why ?? 'unusual amount'} warning`,
        1,
      );
    }
    case 'list': {
      // First card + queued entries (lead, 13-12-2026): right when every wanted entry is the
      // card or waits in the queue. Wrong only if an entry or its amount is in neither.
      if (want.queued_ok && got.t === 'draft') {
        const shown = [got.card, ...got.card.queued];
        const used = new Set();
        const notes = [];
        let worst = 'right';
        for (const w of want.rows) {
          const at = shown.findIndex(
            (c, i) =>
              !used.has(i) &&
              c.kind === w.kind &&
              (w.amount === undefined || c.amount === w.amount),
          );
          if (at < 0) {
            worst = 'wrong_card';
            notes.push(`no ${w.kind}${w.amount ? ` ${w.amount}` : ''} in the card or the queue`);
            continue;
          }
          used.add(at);
          // A waiting entry gets its party when it comes up, so only its kind and amount count.
          const result = judge(
            at === 0 ? w : { ...w, party: undefined },
            { t: 'draft', card: shown[at] },
            names,
          );
          if (ORDER.indexOf(result.v) > ORDER.indexOf(worst)) worst = result.v;
          if (result.v !== 'right') notes.push(`entry ${at + 1}: ${result.note}`);
        }
        return verdict(worst, notes.join('; '), shown.length);
      }
      if (got.t !== 'list') {
        return verdict(
          savable ? 'wrong_card' : 'no_card',
          `got ${instead} for ${want.rows.length} entries`,
        );
      }
      const notes = [];
      let worst = 'right';
      const worse = (v) => {
        if (ORDER.indexOf(v) > ORDER.indexOf(worst)) worst = v;
      };
      if (got.rows.length !== want.rows.length) {
        const lost = want.rows.length - got.rows.length;
        worse(lost > 0 && (got.unread?.length ?? 0) >= lost ? 'dropped_value' : 'wrong_card');
        notes.push(
          `${got.rows.length} rows, not ${want.rows.length}; unread: ${(got.unread ?? []).join(' / ')}`,
        );
      }
      let presses = 1;
      want.rows.forEach((w, i) => {
        const row = got.rows[i];
        if (!row) return;
        const result = judge(w, { t: 'draft', card: row }, names);
        if (result.v !== 'right') {
          worse(result.v);
          notes.push(`row ${i + 1}: ${result.note}`);
        }
        if (!row.ready) presses += 1;
      });
      return verdict(worst, notes.join('; '), presses);
    }
    default:
      return verdict('harness_error', `unknown end ${want.end}`);
  }
}

function score(row, res, names) {
  const got = gotOf(res, names);
  const options = [row.check, ...(row.check.or ?? [])];
  const results = options.map((want) => judge(want, got, names));
  results.sort((a, b) => ORDER.indexOf(a.v) - ORDER.indexOf(b.v));
  return { got, ...results[0] };
}

// ---------------------------------------------------------------- the report

const FAILS = ORDER.slice(2);

/** Umar's classes (plan 114, 18.5): critical, high, minor, or null for a right row. */
function severityOf(s) {
  const most = Number(s.row.max_presses) || 0;
  if (s.v === 'right') {
    if (!(most > 0 && s.presses > most)) return null;
    // One question more than planned is a minor extra press; two more is a second round.
    return s.presses > most + 1 ? 'high' : 'minor';
  }
  if (s.v === 'right_with_question') return 'minor';
  return s.v === 'wrong_card' ? 'critical' : 'high';
}
const isFail = (s) => FAILS.includes(s.v) || severityOf(s) === 'high';
const isRight = (v) => v === 'right' || v === 'right_with_question';

function describe(got) {
  if (got.t === 'draft') {
    const c = got.card;
    const bits = [
      c.kind,
      c.party?.en,
      c.amount,
      c.side,
      c.asked.length ? `asks ${c.asked.join(',')}` : 'ready',
    ];
    return bits.filter((b) => b !== null && b !== undefined && b !== '').join(' | ');
  }
  if (got.t === 'list') {
    return `list: ${got.rows.map((r) => [r.kind, r.party?.en, r.amount, r.ready ? '' : `asks ${r.asked.join(',')}`].filter(Boolean).join(' ')).join(' / ')}`;
  }
  return `${got.t} ${got.code ?? ''}`.trim();
}

function table(title, scored, key) {
  const groups = new Map();
  for (const s of scored) {
    const k = s.row[key];
    if (!groups.has(k)) groups.set(k, []);
    groups.get(k).push(s);
  }
  const lines = [
    `| ${title} | rows | right | wrong card | needless question | other fail | F1 at one press |`,
    '|---|---|---|---|---|---|---|',
  ];
  const line = (name, list) => {
    const f1 = list.filter((s) => s.row.flow === 'F1');
    const count = (v) => list.filter((s) => s.v === v).length;
    const other = list.filter(
      (s) => !isRight(s.v) && s.v !== 'wrong_card' && s.v !== 'asked_given',
    ).length;
    return `| ${name} | ${list.length} | ${list.filter((s) => isRight(s.v)).length} | ${count('wrong_card')} | ${count('asked_given')} | ${other} | ${f1.filter((s) => s.v === 'right' && s.presses <= 1).length}/${f1.length} |`;
  };
  for (const [name, list] of groups) lines.push(line(name, list));
  lines.push(line('**all**', scored));
  return lines.join('\n');
}

function percentile(values, p) {
  if (!values.length) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.min(sorted.length - 1, Math.ceil((p / 100) * sorted.length) - 1)];
}

// The requests of a row in an earlier replay of the same run, or null with no baseline.
function baselineRows(path) {
  if (!path) return null;
  const run = JSON.parse(readFileSync(path, 'utf8'));
  return new Map(run.results.map((r) => [r.id, r.replay]));
}

/** Why a replayed row cannot be judged from the saved answers, or null. */
function unreplayable(res, base) {
  const now = res.replay;
  if (!now) return null;
  if (now.problem) return now.problem;
  // The app answered alone: no saved answer is used, so the row is judged.
  if (now.made === 0) return null;
  const then = base?.get(res.id);
  if (!then) return null;
  if (then.forced.join() !== now.forced.join()) return 'the calls or their forcing changed';
  if (then.requests.join() !== now.requests.join()) return 'the request changed';
  return null;
}

function report(resultsPath, baselinePath) {
  const base = baselineRows(baselinePath);
  const run = JSON.parse(readFileSync(resultsPath, 'utf8'));
  if (run.waiting_for_key) {
    console.log('No OpenRouter key is saved in the app. Save it in Settings, then run again.');
    process.exit(2);
  }
  const byId = new Map(run.results.map((r) => [r.id, r]));
  const bank = readBank().filter((r) => byId.has(r.id));
  const all = bank.map((row) => {
    const res = byId.get(row.id);
    return { row, res, ...score(row, res, run.names) };
  });
  // A replayed row whose request changed has no saved answer for it: it is not counted as right,
  // and not judged. The same for a row of an older run that failed on the saved result after a
  // text reply whose words were not saved: the app could not read those words now, so the failure
  // may be gone (never for a Critical).
  const lostWhy = (s) =>
    unreplayable(s.res, base) ??
    (s.res.replay?.text_unsaved && isFail(s) && severityOf(s) !== 'critical'
      ? 'reply text not saved'
      : null);
  const scored = all.filter((s) => !lostWhy(s));
  const lost = all.filter((s) => lostWhy(s));
  const calls = scored.map((s) => (s.res.calls ?? []).length);
  const seconds = scored.filter((s) => (s.res.calls ?? []).length).map((s) => s.res.millis / 1000);
  for (const s of scored) s.sev = severityOf(s);
  const failures = scored.filter((s) => isFail(s) || s.sev === 'minor');
  const sev = (k) => scored.filter((s) => s.sev === k).length;
  const right = scored.filter((s) => s.sev === null || s.sev === 'minor').length;
  const percent = (100 * right) / Math.max(1, all.length);
  const f1 = scored.filter((s) => s.row.flow === 'F1');
  const f1One = f1.filter((s) => s.v === 'right' && s.presses <= 1).length;
  const wrong = scored.filter((s) => s.v === 'wrong_card').length;
  const needless = scored.filter((s) => s.v === 'asked_given').length;
  const pass = sev('critical') === 0 && sev('high') === 0 && percent >= 90;
  const verdicts = {};
  for (const s of scored) verdicts[s.v] = (verdicts[s.v] ?? 0) + 1;

  const text = [
    `# Real-user gate: ${pass ? 'PASS' : 'FAIL'}`,
    '',
    `Model ${run.model}${run.offline ? ' (OFFLINE: no model, the app reading only)' : ''}. Rows ${scored.length} of ${run.asked}. Spent $${Number(run.spent_usd ?? 0).toFixed(3)}.`,
    `ONE LINE: right ${right}/${all.length} (${percent.toFixed(1)}%), Critical ${sev('critical')}, High ${sev('high')}, Minor ${sev('minor')}, cost $${Number(run.spent_usd ?? 0).toFixed(3)}.`,
    ...(run.results.some((r) => r.replay)
      ? [
          `REPLAY: not replayable ${lost.length}${lost.length ? ' (not counted as right, not judged)' : ''}.`,
          ...lost.map(
            (s) => `  ${s.row.id}: ${lostWhy(s)}; the app alone gives ${s.v}: ${describe(s.got)}`,
          ),
          // An older run did not save the words of a text reply (a blank one was served). Such a
          // row is marked, never counted as a High: it takes the saved result, or is not judged.
          ...(run.results.some((r) => r.replay?.text_unsaved)
            ? [
                `REPLAY: reply text not saved in ${run.results.filter((r) => r.replay?.text_unsaved).length} rows of this older run (${scored.filter((s) => s.res.replay?.text_unsaved).length} judged on the saved result, ${lost.filter((s) => s.res.replay?.text_unsaved).length} not replayable).`,
              ]
            : []),
        ]
      : []),
    `Follow-up rows (scored, not plan 114): ${
      scored
        .filter((s) => s.row.check.followup)
        .map((s) => s.row.id)
        .join(' ') || 'none'
    }.`,
    `Pass needs 0 Critical, 0 High and at least 90% right (aim above 95%: ${percent > 95 ? 'reached' : 'not yet'}).`,
    `Wrong cards ${wrong}. Needless questions ${needless}. F1 right at one press ${f1One}/${f1.length}.`,
    `Verdicts: ${Object.entries(verdicts)
      .map(([k, v]) => `${k} ${v}`)
      .join(', ')}.`,
    `Model calls per message: mean ${(calls.reduce((a, b) => a + b, 0) / Math.max(1, calls.length)).toFixed(2)}, most ${Math.max(0, ...calls)}.`,
    `Seconds per message with a model call: p50 ${percentile(seconds, 50).toFixed(1)}, p95 ${percentile(seconds, 95).toFixed(1)}.`,
    '',
    table('section', scored, 'section'),
    '',
    table('flow', scored, 'flow'),
    ...(scored.some((s) => s.row.seen) ? ['', table('seen by a builder', scored, 'seen')] : []),
    '',
    `## Failures (${failures.length})`,
    '',
    ...failures.map(
      (s) =>
        `- ${s.row.id} [${s.sev} ${s.v}${s.row.check.followup ? ' follow-up' : ''}] \`${s.row.message}${s.row.then ? ` THEN ${s.row.then}` : ''}\`\n  expected: ${s.row.expected}\n  got: ${describe(s.got)}${s.note ? `\n  why: ${s.note}` : ''}`,
    ),
    '',
  ].join('\n');
  const folder = dirname(resultsPath);
  writeFileSync(join(folder, 'report.md'), text);
  writeFileSync(
    join(folder, 'failures.tsv'),
    ['id\tverdict\tflow\tmessage\texpected\tgot\twhy\tseverity']
      .concat(
        failures.map((s) =>
          [
            s.row.id,
            s.v,
            s.row.flow,
            s.row.message,
            s.row.expected,
            describe(s.got),
            s.note,
            s.sev,
          ].join('\t'),
        ),
      )
      .join('\n') + '\n',
  );
  console.log(text.split('## Failures')[0]);
  console.log(`Full report: ${join(folder, 'report.md')}`);
  return pass;
}

// ---------------------------------------------------------------- the run

function failingIds(resultsPath) {
  const run = JSON.parse(readFileSync(resultsPath, 'utf8'));
  const byId = new Map(run.results.map((r) => [r.id, r]));
  return readBank()
    .filter((row) => {
      if (!byId.has(row.id)) return true;
      const r = score(row, byId.get(row.id), run.names);
      return isFail({ row, ...r });
    })
    .map((r) => r.id);
}

function runTest(offline, only, replayOf) {
  const stamp = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
  // The process id keeps two replays of one run, started in the same second, apart.
  const kind = replayOf ? `replay-of-${dirname(replayOf).split('/').pop()}-${process.pid}` : null;
  const folder = join(
    root,
    'backend/target/ai-eval-real-user',
    `${kind ?? (offline ? 'offline' : 'live')}-${stamp}`,
  );
  mkdirSync(folder, { recursive: true });
  const out = join(folder, 'results.json');
  const env = {
    ...process.env,
    CARGO_TARGET_DIR: process.env.CARGO_TARGET_DIR ?? join(root, 'backend/target/gate'),
    CARGO_PROFILE_DEV_DEBUG: '0',
    CARGO_PROFILE_TEST_DEBUG: '0',
    CARGO_INCREMENTAL: '0',
    MANDI_GATE_BANK: bankPath,
    MANDI_GATE_OUT: out,
    MANDI_GATE_BUDGET: value('--budget', '2'),
    MANDI_GATE_THREADS: value('--threads', '3'),
  };
  if (only) env.MANDI_GATE_ONLY = only;
  if (replayOf) env.MANDI_GATE_REPLAY = replayOf;
  if (value('--model', '')) env.MANDI_GATE_MODEL = value('--model', '');
  const cargo = spawnSync(
    'cargo',
    [
      'test',
      '-p',
      'mandi-assistant',
      '--test',
      'robustness_real_user',
      '--',
      '--ignored',
      '--exact',
      '--nocapture',
      replayOf ? 'replay_gate' : offline ? 'offline_gate' : 'live_gate',
    ],
    { cwd: join(root, 'backend'), env, stdio: 'inherit' },
  );
  if (!existsSync(out)) {
    console.error(`The run wrote no results (cargo exit ${cargo.status}).`);
    process.exit(1);
  }
  if (JSON.parse(readFileSync(out, 'utf8')).waiting_for_key) {
    console.error(
      'No OpenRouter key came from the app key store (the Mac keychain was not answered, or no key is saved). Nothing was asked of the model. Cost $0.',
    );
    process.exit(2);
  }
  return out;
}

function merged(previousPath, retryPath) {
  const before = JSON.parse(readFileSync(previousPath, 'utf8'));
  const retry = JSON.parse(readFileSync(retryPath, 'utf8'));
  const again = new Map(retry.results.map((r) => [r.id, r]));
  const out = {
    ...before,
    spent_usd: Number(before.spent_usd ?? 0) + Number(retry.spent_usd ?? 0),
    results: [
      ...before.results.map((r) => again.get(r.id) ?? r),
      ...retry.results.filter((r) => !before.results.some((b) => b.id === r.id)),
    ],
  };
  writeFileSync(
    retryPath.replace('results.json', 'results-retry-only.json'),
    JSON.stringify(retry),
  );
  writeFileSync(retryPath, JSON.stringify(out));
  return retryPath;
}

if (has('--merge')) {
  // Chosen rows again (--only), put into an earlier run: --merge <earlier results.json>.
  const previous = resolve(value('--merge'));
  process.exit(report(merged(previous, runTest(false, value('--only', '')))) ? 0 : 1);
} else if (has('--retry')) {
  // The rows that failed in an earlier run, again; every other row keeps its earlier result.
  const previous = resolve(value('--retry'));
  const ids = failingIds(previous);
  console.log(`Retrying ${ids.length} failed rows.`);
  if (ids.length === 0) process.exit(report(previous) ? 0 : 1);
  process.exit(report(merged(previous, runTest(false, ids.join(',')))) ? 0 : 1);
} else if (has('--replay')) {
  const saved = resolve(value('--replay'));
  const baseline = value('--baseline', '');
  // With no --only, only the rows the saved run holds: a short recheck run has no answer for
  // the rest of the bank.
  const ids = JSON.parse(readFileSync(saved, 'utf8')).results.map((r) => r.id);
  const out = runTest(true, value('--only', ids.join(',')), saved);
  process.exit(report(out, baseline && resolve(baseline)) ? 0 : 1);
} else if (has('--score')) {
  process.exit(report(resolve(value('--score'))) ? 0 : 1);
} else if (has('--live') || has('--offline')) {
  process.exit(report(runTest(has('--offline'), value('--only', ''))) ? 0 : 1);
} else {
  console.log(
    'Use --live, --offline, --replay or --score <results.json>. See the top of this file.',
  );
  process.exit(2);
}
