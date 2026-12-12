// One value of a card as the Owner reads it on the short line (plan 114 Section 5.1): a record by its name and code, a
// choice by its words, a date as the boxes show it, a text as typed. A raw key (`a21`, `h3`) is never shown: while a
// record is being read, or when it is not found, nothing shows. Nothing is worked out here (CLAUDE.md rule 1).

import { Localized } from '@fluent/react';
import { useQuery } from '@tanstack/react-query';
import { accountsGet } from '../../../../shared/accounts';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { findMaster, type SearchScope } from '../../../../shared/search';
import { Code } from '../../../../shared/ui';
import { usePartnerList } from '../../../partners';
import { choiceId } from '../choice-words';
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
const DATES = new Set(['date', 'sell_date', 'from_date', 'to_date', 'opening_date']);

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

/** The value of one box as words. `fieldKey` is the box's key and `text` what the card holds for it. */
export function ValueText({ fieldKey, text }: { fieldKey: string; text: string }) {
  const kind = recordKindOf(fieldKey);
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
      default:
        return <Master scope={kind} id={id} />;
    }
  }
  if (DATES.has(fieldKey)) return <span className="type-number">{dateShown(text)}</span>;
  const words = choiceId(fieldKey, text);
  if (words !== null) return <Localized id={words} />;
  return <span>{text}</span>;
}
