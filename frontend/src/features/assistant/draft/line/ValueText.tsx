// One value of a card as the Owner reads it on the short line (plan 114 Section 5.1): a record by its name and code, a
// choice by its words, a date as the boxes show it, a text as typed. A raw key (`a21`, `h3`) is never shown: while a
// record is being read, or when it is not found, nothing shows. Nothing is worked out here (CLAUDE.md rule 1).

import { Localized, useLocalization } from '@fluent/react';
import { useQuery } from '@tanstack/react-query';
import { accountsGet } from '../../../../shared/accounts';
import { groupDigits, useGrouping } from '../../../../shared/format';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { findMaster, type SearchScope } from '../../../../shared/search';
import { Code } from '../../../../shared/ui';
import { fruitLots, lotHitOf } from '../../../fruit';
import { arrivalNumberText, gardensArrivalGet } from '../../../gardens';
import { usePartnerList } from '../../../partners';
import { purchaseNumberText, purchasesGet } from '../../../purchases';
import { choiceId } from '../choice-words';
import { LOT_LIST_LIMIT } from '../forms/boxes';
import { dateShown, recordIdOf } from '../forms/fields';
import { useOpenGardens, useOpenTrips } from '../forms/venture-parts';

/** The master list each key of a card reads its record from. A box not listed here is an account, a partner or text. */
const MASTERS: Readonly<Record<string, SearchScope>> = {
  head: 'expense_head',
  salary_head: 'expense_head',
  collector: 'collector',
  staff: 'staff',
  city: 'city',
  adda: 'adda',
  default_marka: 'marka',
  default_packing: 'packing',
  item: 'item',
  packing: 'packing',
};

const ACCOUNTS = new Set(['party', 'khata', 'person', 'linked_account', 'owner']);
const DATES = new Set([
  'date',
  'sell_date',
  'from_date',
  'to_date',
  'opening_date',
  'season_end',
  'return_by',
]);
/** The boxes that hold a yes or a no (`true`, `false`). */
const FLAGS = new Set(['credit_allowed', 'opening_is_advance', 'take_off_balance']);
/** The boxes that hold money, as text: shown with the app's group marks. Display only, nothing is worked out. */
const MONEY =
  /^(rent|paid_now|rate|deduction|credit_limit|l\d+_(amount|rate|freight|labour|other_cost))$/;
/** The fruit a garden is rented for: `item1` to `item5` are items like any other. */
const GARDEN_ITEM = /^item[1-5]$/;

/** The kind of record a key of a card names, or null for a value that is not a record. */
export type RecordKind = 'account' | 'partner' | 'garden' | 'trip' | SearchScope;

export function recordKindOf(key: string): RecordKind | null {
  const line = /^l\d+_(account|item|packing)$/.exec(key)?.[1];
  const box = line === undefined ? key : line === 'account' ? 'party' : line;
  if (ACCOUNTS.has(box)) return 'account';
  if (box === 'partner') return 'partner';
  if (box === 'garden' || box === 'trip') return box;
  return MASTERS[box] ?? null;
}

/**
 * The kind of record the short line reads a key as. It also reads the boxes the full form passes by their id alone: the
 * goods (a lot, a purchase, an arrival), another shop's account, the partner a person is linked to and the fruit of a
 * garden (S16: every value that one press saves is told).
 */
function shownKindOf(key: string): RecordKind | 'lot' | 'purchase' | 'arrival' | null {
  if (key === 'lot' || key === 'purchase' || key === 'arrival') return key;
  if (key === 'agent') return 'account';
  if (key === 'link_partner') return 'partner';
  return recordKindOf(GARDEN_ITEM.test(key) ? 'item' : key);
}

function Account({ id }: { id: number }) {
  const language = useLanguage();
  const found = useQuery({
    queryKey: ['assistant-draft', 'account', id],
    queryFn: () => accountsGet(id),
  });
  const row = found.data;
  if (row === undefined) return null;
  return (
    <span className="inline-flex items-baseline gap-2">
      <span>{displayName(row, language)}</span>
      {row.code === '' ? null : <Code>{row.code}</Code>}
    </span>
  );
}

function Master({ scope, id }: { scope: SearchScope; id: number }) {
  const language = useLanguage();
  const found = useQuery({
    queryKey: ['assistant-draft', 'master', scope, id],
    queryFn: () => findMaster(scope, id),
  });
  return found.data == null ? null : <span>{displayName(found.data, language)}</span>;
}

function Partner({ id }: { id: number }) {
  const language = useLanguage();
  const partners = usePartnerList();
  const row = partners.data?.find((partner) => partner.id === id);
  return row === undefined ? null : <span>{displayName(row, language)}</span>;
}

function Garden({ id }: { id: number }) {
  const language = useLanguage();
  const row = useOpenGardens().rows.find((garden) => garden.id === id);
  return row === undefined ? null : <span>{displayName(row, language)}</span>;
}

function Trip({ id }: { id: number }) {
  const language = useLanguage();
  const row = useOpenTrips().rows.find((trip) => trip.id === id);
  return row === undefined ? null : <span>{displayName(row, language)}</span>;
}

/** The goods a lot holds: its item, counter and packing, and the seller. A lot not in the first page shows nothing. */
function Lot({ id }: { id: number }) {
  const language = useLanguage();
  const lots = useQuery({
    queryKey: ['assistant-draft', 'fruit-lots'],
    queryFn: () => fruitLots({ search: null, offset: 0, limit: LOT_LIST_LIMIT }),
  });
  const row = lots.data?.rows.find((lot) => lot.lot_id === id);
  if (row === undefined) return null;
  const hit = lotHitOf(row);
  return (
    <span className="inline-flex items-baseline gap-2">
      <span>{language === 'ur' ? hit.name_ur : hit.name_en}</span>
      <Code>{hit.code}</Code>
    </span>
  );
}

/** The goods of a trip's purchase: its number, item and packing, and the trip it belongs to. */
function Purchase({ id }: { id: number }) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const found = useQuery({
    queryKey: ['assistant-draft', 'purchase', id],
    queryFn: () => purchasesGet(id),
  });
  const row = found.data;
  if (row === undefined) return null;
  const number = purchaseNumberText(row.number, (key, vars) => l10n.getString(key, vars));
  return (
    <span className="inline-flex flex-wrap items-baseline gap-x-2">
      <span>{number}</span>
      <span>{displayName(row.item, language)}</span>
      <span>{displayName(row.packing, language)}</span>
      <span>{displayName(row.trip, language)}</span>
    </span>
  );
}

/** The goods a garden's arrival brought: its number, item and packing. */
function Arrival({ id }: { id: number }) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const found = useQuery({
    queryKey: ['assistant-draft', 'arrival', id],
    queryFn: () => gardensArrivalGet(id),
  });
  const row = found.data;
  if (row === undefined) return null;
  const number = arrivalNumberText(row.number, (key, vars) => l10n.getString(key, vars));
  return (
    <span className="inline-flex flex-wrap items-baseline gap-x-2">
      <span>{number}</span>
      <span>{displayName(row.item, language)}</span>
      <span>{displayName(row.packing, language)}</span>
    </span>
  );
}

/** The value of one box as words. `fieldKey` is the box's key and `text` what the card holds for it. */
export function ValueText({ fieldKey, text }: { fieldKey: string; text: string }) {
  const grouping = useGrouping();
  const kind = shownKindOf(fieldKey);
  const id = recordIdOf(text);
  if (text.trim() === '') return null;
  if (kind !== null) {
    if (id === null) return null;
    switch (kind) {
      case 'account':
        // A card that has not chosen its kind yet may hold a partner in its party box: his key is `s12` (plan 114 18).
        return /^s\d+$/.test(text.trim()) ? <Partner id={id} /> : <Account id={id} />;
      case 'partner':
        return <Partner id={id} />;
      case 'garden':
        return <Garden id={id} />;
      case 'trip':
        return <Trip id={id} />;
      case 'lot':
        return <Lot id={id} />;
      case 'purchase':
        return <Purchase id={id} />;
      case 'arrival':
        return <Arrival id={id} />;
      default:
        return <Master scope={kind} id={id} />;
    }
  }
  if (DATES.has(fieldKey)) return <span className="type-number">{dateShown(text)}</span>;
  if (FLAGS.has(fieldKey)) return <Localized id={text === 'true' ? 'common-yes' : 'common-no'} />;
  if (MONEY.test(fieldKey)) {
    const plain = text.trim();
    return (
      <bdi dir="ltr" className="type-number">
        {/^\d+$/.test(plain) ? groupDigits(plain, grouping) : plain}
      </bdi>
    );
  }
  const words = choiceId(fieldKey, text);
  if (words !== null) return <Localized id={words} />;
  return <span>{text}</span>;
}
