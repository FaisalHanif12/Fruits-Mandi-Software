// The pieces the cards of باغات and مارکیٹ سفر share (plan 113 Sections 13.4 and 13.5, PRD FR-12.29, FR-12.30, FR-7.94):
// which garden or trip, the partners' shares and sources of a new one, the sources of one payment, and the small helpers
// of the keys. Each box is the shared component the garden and trip screens use. A share or a source is text in the card
// (`shares`, then per row `p1_partner`, `p1_share`, `p1_source`), so a language switch loses nothing. The total of
// the shares and every partner's part are the backend's: nothing is added up here (CLAUDE.md rule 1).

import { Localized } from '@fluent/react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import type { MoneySource } from '../../../../bindings/MoneySource';
import type { UiError } from '../../../../bindings/UiError';
import type { VenturePartnerRow } from '../../../../bindings/VenturePartnerRow';
import { formatBps } from '../../../../shared/format';
import { useLoadRest } from '../../../../shared/hooks';
import { displayName, useLanguage } from '../../../../shared/i18n';
import {
  EntrySources,
  Field,
  Notice,
  PartnerSharesEditor,
  Select,
  ShareModeChoice,
  isOutOfVenture,
  type ShareMode,
  type VentureShareRow,
  fieldError,
} from '../../../../shared/ui';
import { useAllGardens } from '../../../gardens';
import { SharesTotal, useSharesCheck, type ShareInput, type TotalState } from '../../../partners';
import { useAllTrips } from '../../../trips';
import { isEmpty, recordIdOf, recordKey, type Values } from './fields';
import { useStable } from './useCardForm';

/** The open gardens and the open trips: no day, no partner and no text limit the list. */
const OPEN_ONLY = {
  from: null,
  to: null,
  status: 'open',
  partner_id: null,
  search: null,
  group_by_month: false,
} as const;

/** Every open garden, all pages, for the choice box and for the garden of the card. */
export function useOpenGardens() {
  const query = useAllGardens(OPEN_ONLY);
  useLoadRest(query, true);
  return {
    rows: query.data?.pages.flatMap((page) => page.rows) ?? [],
    pending: query.isPending,
    failed: query.isError,
  };
}

/** Every open trip, all pages. */
export function useOpenTrips() {
  const query = useAllTrips(OPEN_ONLY);
  useLoadRest(query, true);
  return {
    rows: query.data?.pages.flatMap((page) => page.rows) ?? [],
    pending: query.isPending,
    failed: query.isError,
  };
}

/** One garden or trip of the choice box. */
interface VentureChoice {
  id: number;
  code: string;
  name_ur: string;
  name_en: string;
}

/**
 * Which garden or trip the entry is for (`g12`, `r3`). The open ones only: a closed one takes no entry (FR-12.38). With
 * none open the card says so and where to make one.
 */
export function VentureBox({
  kind,
  value,
  rows,
  pending,
  failed,
  onChange,
  error,
}: {
  kind: 'garden' | 'trip';
  value: string;
  rows: readonly VentureChoice[];
  pending: boolean;
  failed: boolean;
  onChange: (key: string, text: string) => void;
  error?: React.ReactNode;
}) {
  const language = useLanguage();
  const id = recordIdOf(value);
  const none = !pending && !failed && rows.length === 0;
  return (
    <div className="min-w-0" data-box={kind}>
      <Field
        label={<Localized id={kind === 'garden' ? 'glossary-bagh' : 'glossary-safar'} />}
        error={failed ? <Localized id="assistant-draft-ventures-list-failed" /> : error}
      >
        {(props) => (
          <Select
            {...props}
            // Not disabled while the list loads: the cursor may start here, and a disabled box cannot take it.
            readOnly={props.readOnly === true || failed}
            value={id === null ? undefined : String(id)}
            onChange={(chosen) => {
              onChange(kind, recordKey(kind === 'garden' ? 'g' : 'r', Number(chosen)));
            }}
            options={rows.map((row) => ({
              value: String(row.id),
              // A trip's name already begins with its code ("0070 10-10-2026"); a garden's name does not.
              label:
                kind === 'trip'
                  ? displayName(row, language)
                  : `${row.code} ${displayName(row, language)}`,
            }))}
          />
        )}
      </Field>
      {none ? (
        <Notice tone="info">
          <Localized
            id={
              kind === 'garden'
                ? 'assistant-draft-ventures-no-garden'
                : 'assistant-draft-ventures-no-trip'
            }
          />
        </Notice>
      ) : null}
    </div>
  );
}

/** The card keeps at most this many partner rows (`p1_…` to `p10_…`). */
const MAX_PARTNER_ROWS = 10;

/**
 * Which card row (`p<n>_…`) is each partner's, in the order of the module's list: the row whose `p<n>_partner` names
 * him, else the next row that names no one. So a source heard for one partner never moves to another.
 */
export function partnerRowsOf(v: Values, partners: readonly VenturePartnerRow[]): number[] {
  const named = new Map<number, number>();
  for (let n = 1; n <= MAX_PARTNER_ROWS; n += 1) {
    const id = recordIdOf(v[`p${String(n)}_partner`] ?? '');
    if (id !== null && !named.has(id)) named.set(id, n);
  }
  const taken = new Set(named.values());
  let next = 1;
  return partners.map((row) => {
    const own = named.get(row.partner.id);
    if (own !== undefined) return own;
    while (taken.has(next)) next += 1;
    taken.add(next);
    return next;
  });
}

/** Writes one partner's share or source, and says whose row it is. */
function writeRow(
  onChange: (key: string, text: string) => void,
  n: number,
  partnerId: number,
  part: 'share' | 'source',
  text: string,
): void {
  onChange(`p${String(n)}_partner`, recordKey('s', partnerId));
  onChange(`p${String(n)}_${part}`, text);
}

function sourceText(text: string | undefined): MoneySource | null {
  return text === 'shop' || text === 'pocket' ? text : null;
}

/** The shares of a new garden or trip as the card holds them over the module's own defaults. */
export function newShares(v: Values, defaults: readonly VenturePartnerRow[] | undefined) {
  const partners = defaults ?? [];
  const places = partnerRowsOf(v, partners);
  const textOf = (index: number, part: 'share' | 'source') =>
    v[`p${String(places[index] ?? 0)}_${part}`] ?? '';
  const typed = partners.some((_, index) => textOf(index, 'share').trim() !== '');
  // `عام` or `اپنے` is a compulsory question of the card (plan 113 Section 13.4): nothing is chosen for him.
  const mode: ShareMode | null =
    v['shares'] === 'custom' || (v['shares'] !== 'default' && typed)
      ? 'custom'
      : v['shares'] === 'default'
        ? 'default'
        : null;
  const rows: VentureShareRow[] = partners.map((row, index) => ({
    partner: row.partner,
    // Default shares are the module's own; custom ones are exactly what the card holds, never a guess. Before he
    // chooses, the module's own are held back so that custom can start from them, as on the screen.
    share:
      mode === 'custom'
        ? textOf(index, 'share')
        : row.share_bps === 0
          ? ''
          : formatBps(row.share_bps),
    source: sourceText(textOf(index, 'source')) ?? row.source,
  }));
  return { mode, rows, places };
}

/** Where the cursor starts: the shares and the two names are one block each on the card. */
export function ventureStartKey(key: string | null | undefined): string | null | undefined {
  if (key === 'name_en') return 'name_ur';
  return /^p\d+_share$/.test(key ?? '') ? 'shares' : key;
}

/**
 * True when every compulsory box of a new garden or trip is filled, but for the shares: the form itself waits for
 * `عام` or `اپنے`, and custom shares are judged by the backend's total.
 */
export function newVentureFilled(card: DraftCard): boolean {
  return card.fields.every(
    (field) =>
      !field.required ||
      field.key === 'shares' ||
      /^p\d+_share$/.test(field.key) ||
      !isEmpty(field.text),
  );
}

/** What the screens send for the running total and for the save: every partner, an empty share as 0. */
export function shareInputsOf(rows: readonly VentureShareRow[]): ShareInput[] {
  return rows.map((row) => ({
    partner_id: row.partner.id,
    share: row.share.trim() === '' ? '0' : row.share.trim(),
  }));
}

/** The running total of the shares, from the backend (`partners_check_shares`), as the screens show it. */
export function useShareTotal(rows: readonly VentureShareRow[]) {
  const shares = useStable(shareInputsOf(rows));
  const { query, current } = useSharesCheck(shares);
  const check = query.data;
  const state: TotalState =
    current && query.isError
      ? 'failed'
      : check === undefined || !current
        ? 'checking'
        : check.is_100
          ? 'ok'
          : 'bad';
  const total = check === undefined || !current ? null : formatBps(check.total_bps);
  /** The problems of the single rows, under the paths of the form (`partners[i].share`). */
  const rowErrors =
    check === undefined || !current
      ? []
      : check.errors
          .filter((item) => item.field.startsWith('shares['))
          .map((item) => ({
            code: item.code,
            field: item.field.replace(/^shares/, 'partners'),
            values: item.values,
          }));
  return { state, total, rowErrors };
}

/**
 * The shares of a new garden or trip: default or custom, each partner's % and where his money comes from, and the
 * backend's total. Below them, in words, what each source does to his کل رقم (PRD FR-12.30).
 */
export function SharesBlock({
  mode,
  rows,
  places,
  total,
  error,
  defaultHelp,
  onChange,
}: {
  mode: ShareMode | null;
  rows: readonly VentureShareRow[];
  /** The card row of each partner, from `newShares`. */
  places: readonly number[];
  total: ReturnType<typeof useShareTotal>;
  error: UiError | null;
  /** What the default shares are ("the firm's", "the last trip's"): a Fluent message. */
  defaultHelp: React.ReactNode;
  onChange: (key: string, text: string) => void;
}) {
  const write = (index: number, part: 'share' | 'source', text: string) => {
    const row = rows[index];
    const n = places[index];
    if (row !== undefined && n !== undefined) writeRow(onChange, n, row.partner.id, part, text);
  };
  const chooseMode = (next: ShareMode) => {
    onChange('shares', next);
    // Custom starts from the shares shown now; default drops what was typed, so nothing hidden is sent.
    rows.forEach((row, index) => {
      write(index, 'share', next === 'custom' ? row.share : '');
    });
  };
  return (
    <div className="flex min-w-0 flex-col gap-1" data-box="shares">
      {/* The choice and its running total on one row, so the compulsory part stays short (FR-7.97). */}
      <div className="flex flex-wrap items-start gap-3">
        <ShareModeChoice mode={mode} onChange={chooseMode} defaultHelp={defaultHelp} quietHelp />
        {mode === null ? null : (
          <div className="min-w-0 flex-1">
            <SharesTotal state={total.state} total={total.total} compact slim />
          </div>
        )}
      </div>
      {mode === null ? null : (
        <PartnerSharesEditor
          rows={rows}
          error={error}
          dense
          sharesLocked={mode === 'default'}
          onShareChange={(index, share) => {
            write(index, 'share', share);
          }}
          onSourceChange={(index, source) => {
            write(index, 'source', source);
          }}
        />
      )}
      {fieldError(error, 'partners')}
    </div>
  );
}

/** What each partner's source does to his کل رقم, in words (PRD FR-12.30). No amount is worked out. */
export function SourceEffect({ rows }: { rows: readonly VentureShareRow[] }) {
  const language = useLanguage();
  return (
    <ul className="flex flex-col type-body text-ink">
      {rows
        .filter((row) => !isOutOfVenture(row.share))
        .map((row) => (
          <li key={row.partner.id}>
            <Localized
              id={
                row.source === 'shop'
                  ? 'assistant-draft-ventures-part-shop'
                  : 'assistant-draft-ventures-part-pocket'
              }
              vars={{ name: displayName(row.partner, language) }}
            />
          </li>
        ))}
    </ul>
  );
}

/** The sources of one payment of a garden or trip: the venture's own, changeable for this entry (PRD A54). */
export function SourcesBox({
  partners,
  v,
  onChange,
}: {
  partners: readonly VenturePartnerRow[];
  v: Values;
  onChange: (key: string, text: string) => void;
}) {
  if (partners.length === 0) return null;
  return (
    <div className="min-w-0" data-box="sources">
      <EntrySources
        partners={partners}
        value={sourcesOf(partners, v)}
        onChange={(partnerId, source) => {
          const index = partners.findIndex((row) => row.partner.id === partnerId);
          const n = partnerRowsOf(v, partners)[index];
          if (n !== undefined) writeRow(onChange, n, partnerId, 'source', source);
        }}
      />
    </div>
  );
}

/** This entry's choices by partner id; a partner with no choice keeps the venture's source. */
export function sourcesOf(
  partners: readonly VenturePartnerRow[],
  v: Values,
): Record<number, MoneySource> {
  const places = partnerRowsOf(v, partners);
  return Object.fromEntries(
    partners.flatMap((row, index) => {
      const chosen = sourceText(v[`p${String(places[index] ?? 0)}_source`]);
      return chosen === null ? [] : [[row.partner.id, chosen] as const];
    }),
  );
}
