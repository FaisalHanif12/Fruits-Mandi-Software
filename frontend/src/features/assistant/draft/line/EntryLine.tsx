// What a new entry is about, at the top of its card (plan 114 Sections 5.1 and 16, PRD FR-7.97): who with his code, the
// amount large, the date only when it is not today, and every other value the app read from the Owner's words ("tafseel:
// cheque", the collector), so he sees exactly what one press will save (S16). Nothing is drawn that the backend did not
// put on the card, and nothing is worked out: an amount is shown as the text it came as, with the group marks of the
// app's grouping (display only).

import { Localized, useLocalization } from '@fluent/react';
import type { ReactNode } from 'react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import { useDayStatus } from '../../../../app/use-day-status';
import { groupDigits, useGrouping } from '../../../../shared/format';
import { useLanguage } from '../../../../shared/i18n';
import { choiceId } from '../choice-words';
import { dateShown, isEmpty, valuesOf } from '../forms/fields';
import { Joined } from './Sep';
import { ValueText } from './ValueText';
import { Button } from '../../../../shared/ui';
import { useCardStore } from '../card-store';
import { titleIdOf } from '../model';

/** Who the entry is about, in the order the keys are looked for. */
export const WHO = ['party', 'khata', 'person', 'head', 'partner', 'garden', 'trip'];

/** The two names of a new record: the one in the app's script shows, the other when it is the only one. */
const NAMES: Readonly<Record<string, readonly [string, string]>> = {
  name: ['name_ur', 'name_en'],
  text: ['text_ur', 'text_en'],
};

/**
 * The other values the line shows, each with the words of its box when it needs them (a rate alone is no use). A key
 * that is not listed is not drawn: the full screen holds it.
 */
const EXTRAS: Readonly<Record<string, string | null>> = {
  kind: null,
  side: null,
  mode: null,
  for: null,
  source: null,
  item_group: null,
  job: null,
  person_type: null,
  charge: null,
  method: null,
  collector: 'vouchers-field-collector',
  narration: 'vouchers-field-narration',
  reason: 'cashbook-field-reason',
  expected_goods: 'vouchers-field-expected',
  rent: 'gardens-field-rent',
  paid_now: 'gardens-field-paid-now',
  qty: 'fruit-field-qty',
  rate: 'fruit-field-rate',
  weight: 'fruit-field-weight',
  shop: 'gardens-sale-shop',
  mark_text: null,
  // The goods of an entry: a lot, another shop's goods, the trip's or the garden's goods it is about (S16).
  lot: 'fruit-field-lot',
  agent: 'fruit-field-agent',
  item: 'glossary-qism-maal',
  packing: 'glossary-packing',
  deduction: 'fruit-field-deduction',
  purchase: 'trips-sale-purchase',
  arrival: 'gardens-sale-arrival',
  item1: 'glossary-qism-maal',
  item2: 'glossary-qism-maal',
  item3: 'glossary-qism-maal',
  item4: 'glossary-qism-maal',
  item5: 'glossary-qism-maal',
  market: 'trips-field-market',
  season_end: 'gardens-field-season-end',
  sell_date: 'glossary-sell-date',
  // Who is paid or who takes it, and when it comes back.
  paid_to: 'cashbook-field-paid-to',
  taken_by: 'cashbook-field-taken-by',
  return_by: 'cashbook-field-return-by',
  // A rule: from when to when, and for which group of goods.
  from_date: 'rules-field-from',
  to_date: 'rules-field-to',
  group: 'rules-field-group',
  // The optional boxes of a new account, a person, a khata and the lists.
  city: 'accounts-field-city',
  adda: 'accounts-field-adda',
  phone: 'masters-staff-phone',
  phone1: 'accounts-field-phone1',
  phone2: 'accounts-field-phone2',
  address: 'accounts-field-address',
  tag: 'accounts-field-tag',
  linked_account: 'accounts-field-linked',
  default_marka: 'accounts-field-marka',
  opening_date: 'accounts-field-opening-date',
  opening_is_advance: 'accounts-field-opening-advance',
  credit_allowed: 'accounts-field-credit-allowed',
  credit_limit: 'accounts-field-credit-limit',
  link_partner: 'cashbook-link-partner',
  link: 'cashbook-link-label',
  staff: 'cashbook-add-staff',
  sold_by: 'masters-item-sold-by',
  default_packing: 'masters-item-packing',
  approx_kg: 'masters-packing-weight',
  owner: 'masters-marka-owner',
  note: 'accounts-field-note',
};

/** A day that is only told when it is not the day of the entry or today: the app fills it, so it is no news. */
const DAYS_OF_THE_APP = new Set(['opening_date', 'from_date', 'sell_date']);

/** True when the words of the card's kind (a shop expense) are the words of its title, so they need not be said twice. */
function useKindRepeatsTitle(card: DraftCard): boolean {
  const { l10n } = useLocalization();
  const kind = valuesOf(card)['kind'] ?? '';
  const words = kind === '' ? null : choiceId('kind', kind);
  if (words === null) return false;
  const plain = (id: string) => l10n.getString(id).replace(/[\u2068\u2069]/g, '');
  return plain(words) === plain(titleIdOf(card.action));
}

/**
 * What follows the amount: the date when it is not today, then every other value the app read. Each part is a node of
 * the line; a row of a list, whose name and amount the backend gives, uses only this.
 */
function tailOf(card: DraftCard, today: string | undefined, repeated: boolean): ReactNode[] {
  const v = valuesOf(card);
  const date = v['date'] ?? '';
  const parts: ReactNode[] = [];
  // The day is told only when it is not today: an entry for today needs no date (plan 114 Section 5.1).
  if (date !== '' && today !== undefined && date !== today) {
    parts.push(
      <bdi key="date" dir="ltr" className="type-number">
        {dateShown(date)}
      </bdi>,
    );
  }
  const quiet = (key: string) =>
    DAYS_OF_THE_APP.has(key) && ((v[key] ?? '') === today || (v[key] ?? '') === date);
  // The kind of an expense says the same words as the title of the card: it is told once.
  const shown = (extra: string) =>
    !isEmpty(v[extra]) && !quiet(extra) && !(repeated && extra === 'kind');
  for (const key of Object.keys(EXTRAS).filter(shown)) {
    const label = EXTRAS[key];
    parts.push(
      <span key={key} className="inline-flex items-baseline gap-1">
        {label === null || label === undefined ? null : (
          <span className="text-ink-muted">
            <Localized id={label} />
          </span>
        )}
        <ValueText fieldKey={key} text={v[key] ?? ''} />
      </span>,
    );
  }
  return parts;
}

/** The parts after the amount, for a row of a list: its name and amount come from the backend, only this is read here. */
export function useTail(card: DraftCard): ReactNode[] {
  const today = useDayStatus().data?.today;
  return tailOf(card, today, useKindRepeatsTitle(card));
}

export function EntryLine({ card }: { card: DraftCard }) {
  const language = useLanguage();
  const grouping = useGrouping();
  const today = useDayStatus().data?.today;
  const v = valuesOf(card);
  const who = WHO.find((key) => !isEmpty(v[key]));
  const named = Object.values(NAMES).find((pair) => pair.some((key) => !isEmpty(v[key])));
  // A new record shows the name in the app's script, and the other spelling under it so he can check both before he
  // saves (plan 114 Section 17 W4).
  const [first, second] =
    named === undefined ? ['', ''] : language === 'ur' ? named : [named[1], named[0]];
  const ownName = (v[first] ?? '').trim() || (v[second] ?? '').trim();
  const otherName = (v[first] ?? '').trim() === '' ? '' : (v[second] ?? '').trim();
  // A new account's money is its opening balance, with its side.
  const opening = (v['opening_amount'] ?? '').trim();
  const amount = (v['amount'] ?? '').trim() || opening;
  const side = v['opening_side'] === 'dr' || v['opening_side'] === 'cr' ? v['opening_side'] : null;
  const sideWords = side === null ? null : choiceId('opening_side', side);

  const tail = tailOf(card, today, useKindRepeatsTitle(card));
  // A vague message ("wasooli likh do") has nothing to say yet: no empty strip stands above the questions.
  if (who === undefined && ownName === '' && amount === '' && tail.length === 0) return null;
  return (
    <div
      data-slot="assistant-draft-line"
      // At 1024 x 600 the name, the amount and the rest share a line, so what follows them is in view (FR-7.97).
      className="flex min-w-0 flex-col gap-1 short:gap-0 shortest:flex-row shortest:flex-wrap shortest:items-baseline shortest:gap-x-4"
    >
      {who !== undefined ? (
        <p className="type-lead text-ink">
          <ValueText fieldKey={who} text={v[who] ?? ''} />
        </p>
      ) : ownName === '' ? null : (
        <p className="flex flex-wrap items-baseline gap-x-2">
          <span className="type-lead text-ink">{ownName}</span>
          {otherName === '' || otherName === ownName ? null : (
            <bdi lang={language === 'ur' ? 'en' : 'ur'} className="type-label text-ink-muted">
              {otherName}
            </bdi>
          )}
        </p>
      )}
      {amount === '' ? null : (
        <p className="flex items-baseline gap-2">
          <bdi dir="ltr" className="type-amount text-ink">
            {/^\d+$/.test(amount) ? groupDigits(amount, grouping) : amount}
          </bdi>
          {amount === opening && sideWords !== null ? (
            <Localized id={sideWords}>
              <span className="type-lead text-ink" />
            </Localized>
          ) : null}
        </p>
      )}
      {card.action === 'account' && card.mode !== 'edit' && side !== null && opening !== '' ? (
        <Owes
          side={side}
          name={ownName}
          amount={/^\d+$/.test(opening) ? groupDigits(opening, grouping) : opening}
        />
      ) : null}
      {tail.length === 0 ? null : (
        <p className="flex flex-wrap items-baseline gap-x-2 type-body text-ink-muted">
          <Joined parts={tail} />
        </p>
      )}
    </div>
  );
}

/**
 * Who owes whom, in plain words, before the one press (PRD FR-7.98, v1.79): the amount of a new account is its opening
 * balance, and the app takes the side from the role without asking. One press writes it on the other side.
 */
function Owes({ side, name, amount }: { side: 'dr' | 'cr'; name: string; amount: string }) {
  if (name === '') return null;
  return (
    <p data-slot="assistant-draft-owes" className="flex flex-wrap items-center gap-x-3 gap-y-1">
      <Localized
        id={side === 'dr' ? 'assistant-draft-owes-shop' : 'assistant-draft-owes-them'}
        vars={{ name, amount }}
      >
        <span className="type-lead text-ink" />
      </Localized>
      <Button
        variant="secondary"
        small
        onClick={() => {
          useCardStore.getState().setField('opening_side', side === 'dr' ? 'cr' : 'dr', Date.now());
        }}
      >
        <Localized
          id={side === 'dr' ? 'assistant-draft-owes-to-jama' : 'assistant-draft-owes-to-banam'}
        />
      </Button>
    </p>
  );
}
