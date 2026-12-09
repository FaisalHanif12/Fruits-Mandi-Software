// The small form of پھل (fruit taken) inside the entry card (plan 113 Section 13.2, PRD 16.7, FR-16.10, FR-16.11, FR-7.94).
// The boxes are the screen's own: for whom (a partner, or the shop's guests), the day, where it comes from (a lot of our
// shop, or another shop's account with its item and packing and a total deduction), the quantity, the weight, the rate and
// a note. The rate is never filled by the app (PRD FR-7.53, Code Standards F43): it is what the Owner typed. The effect is
// the screen's own `fruit_preview` (the same function as the save, C27): the value, the credit, each partner's part with his
// total now and after, and the lot's balance. The save is the screen's own `fruit_save` with the origin `assistant`.
// Nothing here works out money (CLAUDE.md rule 1).

import type { ReactNode } from 'react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import { Localized } from '@fluent/react';
import { formNavigationProps } from '../../../../shared/keyboard';
import { assistantOrigin } from '../../../../shared/api';
import { usePreviewQuery } from '../../../../shared/hooks';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { CalcInfo, Fact, Num, PartnerLockedBox, fieldError } from '../../../../shared/ui';
import { fruitPreview, fruitSave, type FruitInput, type FruitPreviewAnswer } from '../../../fruit';
import { SignedNum } from '../../../cashbook';
import {
  ChoiceBox,
  DateBox,
  LotBox,
  MasterBox,
  MoneyBox,
  PartnerBox,
  PartyBox,
  QtyBox,
  TextBox,
} from './boxes';
import { dateShown, isEmpty, recordIdOf, textOrNull, valuesOf } from './fields';
import {
  AmountWords,
  Boxes,
  CardPart,
  SaveRefusal,
  WarningNotes,
  noteWarnings,
  useStartAt,
  type BoxSpec,
} from './parts';
import type { DraftFormProps } from './types';
import { useCardForm, useStable } from './useCardForm';

export const FRUIT_PATHS = [
  'partner_id',
  'date',
  'lot_id',
  'agent_account_id',
  'item_id',
  'packing_id',
  'qty',
  'weight',
  'rate',
  'deduction',
  'note',
];
const FOR = [
  { value: 'partner', labelId: 'cashbook-field-partner' },
  { value: 'guests', labelId: 'fruit-for-guests' },
] as const;
const SOURCES = [
  { value: 'shop', labelId: 'fruit-source-own' },
  { value: 'other_shop', labelId: 'fruit-source-other' },
] as const;

/** The boxes of پھل taken, for the new card and the edit card. */
export function fruitBoxes(
  card: DraftCard,
  onChange: DraftFormProps['onChange'],
  shown: (path: string) => ReactNode,
): BoxSpec[] {
  const v = valuesOf(card);
  const guests = v['for'] === 'guests';
  const shop = v['source'] !== 'other_shop';
  // The words the two choice boxes show as chosen, as plain text (the boxes take text).
  const forText: string = guests ? FOR[1].value : FOR[0].value;
  const sourceText: string = shop ? SOURCES[0].value : SOURCES[1].value;
  return [
    {
      key: 'for',
      required: true,
      node: (
        <ChoiceBox
          name="for"
          labelId="fruit-field-for"
          options={FOR}
          value={forText}
          onChange={onChange}
          error={shown('partner_id')}
        />
      ),
    },
    {
      key: 'partner',
      required: !guests,
      node: guests ? null : (
        <PartnerBox
          name="partner"
          labelId="cashbook-field-partner"
          value={v['partner'] ?? ''}
          onChange={onChange}
          error={shown('partner_id')}
        />
      ),
    },
    {
      key: 'source',
      required: true,
      node: (
        <ChoiceBox
          name="source"
          labelId="fruit-field-source"
          options={SOURCES}
          value={sourceText}
          onChange={onChange}
        />
      ),
    },
    {
      key: 'lot',
      required: shop,
      node: shop ? (
        <LotBox
          name="lot"
          labelId="fruit-field-lot"
          value={v['lot'] ?? ''}
          onChange={onChange}
          error={shown('lot_id')}
        />
      ) : null,
    },
    {
      key: 'agent',
      required: !shop,
      node: shop ? null : (
        <PartyBox
          name="agent"
          labelId="fruit-field-agent"
          scope="agent_shop"
          value={v['agent'] ?? ''}
          onChange={onChange}
          error={shown('agent_account_id')}
        />
      ),
    },
    {
      key: 'item',
      required: !shop,
      node: shop ? null : (
        <MasterBox
          name="item"
          labelId="glossary-qism-maal"
          scope="item"
          value={v['item'] ?? ''}
          onChange={onChange}
          error={shown('item_id')}
        />
      ),
    },
    {
      key: 'packing',
      required: !shop,
      node: shop ? null : (
        <MasterBox
          name="packing"
          labelId="glossary-packing"
          scope="packing"
          value={v['packing'] ?? ''}
          onChange={onChange}
          error={shown('packing_id')}
        />
      ),
    },
    {
      key: 'qty',
      required: true,
      node: (
        <QtyBox
          name="qty"
          labelId="fruit-field-qty"
          value={v['qty'] ?? ''}
          onChange={onChange}
          error={shown('qty')}
        />
      ),
    },
    {
      key: 'rate',
      required: true,
      node: (
        <MoneyBox
          name="rate"
          labelId="fruit-field-rate"
          value={v['rate'] ?? ''}
          onChange={onChange}
          error={shown('rate')}
          words={<AmountWords text={v['rate'] ?? ''} />}
        />
      ),
    },
    {
      key: 'date',
      required: true,
      node: (
        <DateBox
          name="date"
          labelId="fruit-field-date"
          value={v['date'] ?? ''}
          onChange={onChange}
          error={shown('date')}
        />
      ),
    },
    {
      key: 'weight',
      required: false,
      node: (
        <QtyBox
          name="weight"
          labelId="fruit-field-weight"
          value={v['weight'] ?? ''}
          onChange={onChange}
          error={shown('weight')}
        />
      ),
    },
    {
      key: 'deduction',
      required: false,
      node: shop ? null : (
        <MoneyBox
          name="deduction"
          labelId="fruit-field-deduction"
          value={v['deduction'] ?? ''}
          onChange={onChange}
          error={shown('deduction')}
        />
      ),
    },
    {
      key: 'note',
      required: false,
      node: (
        <TextBox
          name="note"
          labelId="fruit-field-note"
          value={v['note'] ?? ''}
          onChange={onChange}
          error={shown('note')}
        />
      ),
    },
  ];
}

export function FruitCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const language = useLanguage();
  const v = valuesOf(card);
  const root = useStartAt(autoFocusKey);
  const guests = v['for'] === 'guests';
  const shop = v['source'] !== 'other_shop';

  const input: FruitInput = {
    for_guests: guests,
    partner_id: guests ? null : recordIdOf(v['partner'] ?? ''),
    date: dateShown(v['date'] ?? ''),
    source: shop ? 'shop' : 'other_shop',
    lot_id: shop ? recordIdOf(v['lot'] ?? '') : null,
    agent_account_id: shop ? null : recordIdOf(v['agent'] ?? ''),
    item_id: shop ? null : recordIdOf(v['item'] ?? ''),
    packing_id: shop ? null : recordIdOf(v['packing'] ?? ''),
    qty: (v['qty'] ?? '').trim(),
    weight: textOrNull(v['weight']),
    rate: (v['rate'] ?? '').trim(),
    deduction: shop ? null : textOrNull(v['deduction']),
    note: textOrNull(v['note']),
    editing_id: null,
  };
  // The backend is asked only when the boxes that decide the figures are filled.
  const enough =
    (guests || input.partner_id !== null) &&
    input.qty !== '' &&
    input.rate !== '' &&
    (shop ? input.lot_id !== null : input.agent_account_id !== null);
  const asked = useStable(enough ? input : null);
  const { query, current } = usePreviewQuery<FruitInput, FruitPreviewAnswer>(
    ['assistant-draft', 'fruit-preview'],
    asked,
    (value) => fruitPreview(value),
  );
  const preview = query.data;
  const noted = noteWarnings(preview?.warnings, card);
  const complete = card.fields
    .filter((field) => field.required)
    .every((field) => !isEmpty(field.text));
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    blocked: !current || (preview?.errors.length ?? 0) > 0,
    warnings: noted.map((warning) => warning.code),
    cashNeedsConfirm: false,
    save: async () => {
      const saved = await fruitSave(input, assistantOrigin(card.draft_id));
      return {
        entityId: saved.id,
        number: saved.number,
        code: null,
        action: card.action,
        balanceAfter: null,
        cashAfter: null,
      };
    },
  });
  const shown = (path: string) => {
    const mine = preview?.errors.find((item) => item.field === path);
    return fieldError(
      error ?? (tried && mine !== undefined ? { ok: false, errors: [mine], ref: '' } : null),
      path,
    );
  };

  const boxes = fruitBoxes(card, onChange, shown);

  const numbers = preview?.numbers ?? null;
  return (
    <div ref={root} {...formNavigationProps} className="flex shrink-0 flex-col gap-2">
      <Boxes
        card={card}
        boxes={boxes}
        between={
          <CardPart titleId="assistant-draft-form-part-effect">
            {numbers === null || preview === undefined ? (
              <Localized id="assistant-draft-form-effect-wait">
                <p className="type-body text-ink-muted" />
              </Localized>
            ) : (
              <>
                <dl className="grid grid-cols-3 gap-3">
                  <Fact stat label={<Localized id="fruit-numbers-value" />}>
                    <span className="flex items-center gap-1">
                      <span>
                        <Num inherit paisa={numbers.value_paisa} />
                      </span>
                      <CalcInfo working={numbers.value_working} />
                    </span>
                  </Fact>
                  {shop ? null : (
                    <Fact stat label={<Localized id="fruit-numbers-net" />}>
                      <Num inherit paisa={numbers.net_paisa} />
                    </Fact>
                  )}
                  <Fact
                    label={
                      <Localized
                        id="fruit-numbers-credit"
                        vars={{ name: displayName(numbers.credit.account, language) }}
                      />
                    }
                  >
                    {displayName(numbers.credit.account, language)}
                  </Fact>
                  {numbers.lot === null ? null : (
                    <Fact stat label={<Localized id="fruit-numbers-lot-after" />}>
                      <Num inherit>{String(numbers.lot.balance_after)}</Num>
                    </Fact>
                  )}
                </dl>
                {preview.partners_locked ? (
                  <PartnerLockedBox />
                ) : (
                  <ul className="flex flex-col gap-1 type-body">
                    {numbers.parts.map((part) => (
                      <li key={part.partner.id} className="flex flex-wrap items-baseline gap-x-3">
                        <span>{displayName(part.partner, language)}</span>
                        <Num paisa={part.amount_paisa} />
                        <Localized id="fruit-parts-col-now" />
                        <SignedNum paisa={part.total_before_paisa} />
                        <Localized id="fruit-parts-col-after" />
                        <SignedNum paisa={part.total_after_paisa} />
                      </li>
                    ))}
                  </ul>
                )}
              </>
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={error} fieldsShown={FRUIT_PATHS} />
          </CardPart>
        }
      />
    </div>
  );
}
