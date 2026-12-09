// The small form of a commission rule inside the entry card (plan 113 Section 13.2, PRD 11.1, 11.2, FR-11.5, FR-7.94).
// The boxes are the rules screen's own: the side, the charge (only the charges the side has), the party, the item or the
// group (a party or an item shuts the group, as on the screen), the method (only what the charge allows), the value as
// typed, and the dates. The screen has no preview, so the card says in words what the rule will be and shows the
// backend's overlap warning (X15, PRD FR-11.5); the save is the screen's own `rules_save` with the origin `assistant`.
// Nothing here works out a rate or an amount (CLAUDE.md rule 1).

import type { ReactNode } from 'react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import { Localized } from '@fluent/react';
import { formNavigationProps } from '../../../../shared/keyboard';
import { assistantOrigin } from '../../../../shared/api';
import { Field, TextInput, fieldError } from '../../../../shared/ui';
import type { ChargeType, RuleMethod, RuleSide } from '../../../rules/types';
import { chargesOf, methodsOf, rulesSave, type RuleDraft } from '../../../rules';
import { ChoiceBox, DateBox, MasterBox, PartyBox, TextBox } from './boxes';
import { dateShown, isEmpty, recordIdOf, valuesOf } from './fields';
import {
  Boxes,
  CardPart,
  SaveRefusal,
  WarningNotes,
  noteWarnings,
  useStartAt,
  type BoxSpec,
} from './parts';
import type { DraftFormProps } from './types';
import { useCardForm } from './useCardForm';

export const RULE_PATHS = [
  'side',
  'charge_type',
  'account_id',
  'item_id',
  'item_group',
  'method',
  'value',
  'from_date',
  'to_date',
  'note',
];
const SIDES = [
  { value: 'seller', labelId: 'rules-side-seller' },
  { value: 'buyer', labelId: 'rules-side-buyer' },
] as const;
const GROUPS = [
  { value: 'fruit', labelId: 'rules-group-fruit' },
  { value: 'vegetable', labelId: 'rules-group-vegetable' },
] as const;
/** The words of each charge and method, as the rules screen has them (a literal id for each, never built from a value). */
const CHARGE_WORDS: Readonly<Record<ChargeType, string>> = {
  commission: 'rules-charge-commission',
  laga: 'rules-charge-laga',
  labour: 'rules-charge-labour',
  munshiana: 'rules-charge-munshiana',
  phone: 'rules-charge-phone',
};
const METHOD_WORDS: Readonly<Record<RuleMethod, string>> = {
  percent: 'rules-method-percent',
  per_unit: 'rules-method-per_unit',
  per_lot: 'rules-method-per_lot',
};
const VALUE_WORDS: Readonly<Record<RuleMethod, string>> = {
  percent: 'rules-value-percent',
  per_unit: 'rules-value-per-unit',
  per_lot: 'rules-value-per-lot',
};
const VALUE_HINTS: Readonly<Record<RuleMethod, string>> = {
  percent: 'rules-value-hint-percent',
  per_unit: 'rules-value-hint-per_unit',
  per_lot: 'rules-value-hint-per_lot',
};

/** A choice as the plain text the choice boxes take. */
function plain(text: string): string {
  return text;
}

function sideOf(text: string | undefined): RuleSide {
  return text === 'buyer' ? 'buyer' : 'seller';
}

function chargeOf(side: RuleSide, text: string | undefined): ChargeType {
  const all = chargesOf(side);
  return all.find((charge) => charge === text) ?? all[0] ?? 'commission';
}

function methodOf(side: RuleSide, charge: ChargeType, text: string | undefined): RuleMethod {
  const all = methodsOf(side, charge);
  return all.find((method) => method === text) ?? all[0] ?? 'percent';
}

/** The boxes of a commission rule, for the new card and the edit card. */
export function ruleBoxes(
  card: DraftCard,
  onChange: DraftFormProps['onChange'],
  shown: (path: string) => ReactNode,
): BoxSpec[] {
  const v = valuesOf(card);
  const side = sideOf(v['side']);
  const charge = chargeOf(side, v['charge']);
  const method = methodOf(side, charge, v['method']);
  // A party or an item is more specific than a group, so the group is shut then (PRD 11.1).
  const groupShut = recordIdOf(v['party'] ?? '') !== null || recordIdOf(v['item'] ?? '') !== null;
  const group = groupShut ? '' : (v['group'] ?? '');
  // A side that does not have the chosen charge, or a charge that does not allow the chosen method, moves them to the
  // first that is allowed (as the rules screen does, PRD 11.2), so the card never holds a combination that is refused.
  const change = (key: string, text: string) => {
    onChange(key, text);
    if (key === 'side') {
      const next = sideOf(text);
      const nextCharge = chargeOf(next, v['charge']);
      if (nextCharge !== v['charge']) onChange('charge', nextCharge);
      const nextMethod = methodOf(next, nextCharge, v['method']);
      if (nextMethod !== v['method']) onChange('method', nextMethod);
    } else if (key === 'charge') {
      const nextMethod = methodOf(side, chargeOf(side, text), v['method']);
      if (nextMethod !== v['method']) onChange('method', nextMethod);
    }
  };
  return [
    {
      key: 'side',
      required: true,
      node: (
        <ChoiceBox
          name="side"
          labelId="rules-field-side"
          options={SIDES}
          value={plain(side)}
          onChange={change}
          error={shown('side')}
        />
      ),
    },
    {
      key: 'charge',
      required: true,
      node: (
        <ChoiceBox
          name="charge"
          labelId="rules-field-charge"
          options={chargesOf(side).map((option) => ({
            value: option,
            labelId: CHARGE_WORDS[option],
          }))}
          value={plain(charge)}
          onChange={change}
          error={shown('charge_type')}
        />
      ),
    },
    {
      key: 'method',
      required: true,
      node: (
        <ChoiceBox
          name="method"
          labelId="rules-field-method"
          options={methodsOf(side, charge).map((option) => ({
            value: option,
            labelId: METHOD_WORDS[option],
          }))}
          value={plain(method)}
          onChange={change}
          error={shown('method')}
        />
      ),
    },
    {
      key: 'value',
      required: true,
      node: (
        <div data-box="value">
          <Field
            label={<Localized id="rules-field-value" />}
            info={
              <Localized id={VALUE_HINTS[method]}>
                <p />
              </Localized>
            }
            error={shown('value')}
          >
            {(props) => (
              <TextInput
                {...props}
                value={v['value'] ?? ''}
                lang="en"
                onChange={(text) => {
                  onChange('value', text);
                }}
              />
            )}
          </Field>
        </div>
      ),
    },
    {
      key: 'from_date',
      required: true,
      node: (
        <DateBox
          name="from_date"
          labelId="rules-field-from"
          value={v['from_date'] ?? ''}
          onChange={onChange}
          error={shown('from_date')}
        />
      ),
    },
    {
      key: 'party',
      required: false,
      node: (
        <PartyBox
          name="party"
          labelId="rules-field-party"
          scope={side}
          value={v['party'] ?? ''}
          onChange={onChange}
          error={shown('account_id')}
        />
      ),
    },
    {
      key: 'item',
      required: false,
      node: (
        <MasterBox
          name="item"
          labelId="rules-field-item"
          scope="item"
          value={v['item'] ?? ''}
          onChange={onChange}
          error={shown('item_id')}
        />
      ),
    },
    {
      key: 'group',
      required: false,
      node: groupShut ? null : (
        <ChoiceBox
          name="group"
          labelId="rules-field-group"
          options={GROUPS}
          value={group}
          onChange={onChange}
          error={shown('item_group')}
        />
      ),
    },
    {
      key: 'to_date',
      required: false,
      node: (
        <DateBox
          name="to_date"
          labelId="rules-field-to"
          value={v['to_date'] ?? ''}
          onChange={onChange}
          error={shown('to_date')}
        />
      ),
    },
    {
      key: 'note',
      required: false,
      node: (
        <TextBox
          name="note"
          labelId="rules-field-note"
          value={v['note'] ?? ''}
          onChange={onChange}
          error={shown('note')}
        />
      ),
    },
  ];
}

export function RuleCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const v = valuesOf(card);
  const root = useStartAt(autoFocusKey);
  const side = sideOf(v['side']);
  const charge = chargeOf(side, v['charge']);
  const method = methodOf(side, charge, v['method']);
  const party = recordIdOf(v['party'] ?? '');
  const item = recordIdOf(v['item'] ?? '');
  // A party or an item is more specific than a group, so the group is shut then (PRD 11.1).
  const groupShut = party !== null || item !== null;
  const group = groupShut ? '' : (v['group'] ?? '');
  const record = (id: number | null) =>
    id === null ? null : { id, code: '', name_ur: '', name_en: '' };
  const draft: RuleDraft = {
    id: null,
    version: null,
    side,
    charge_type: charge,
    account: record(party),
    item: record(item),
    item_group: group === 'fruit' || group === 'vegetable' ? group : '',
    method,
    value: (v['value'] ?? '').trim(),
    from_date: dateShown(v['from_date'] ?? ''),
    to_date: dateShown(v['to_date'] ?? ''),
    is_active: true,
    note: (v['note'] ?? '').trim(),
  };
  const noted = noteWarnings(undefined, card);
  const complete = card.fields
    .filter((field) => field.required)
    .every((field) => !isEmpty(field.text));
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    blocked: false,
    warnings: noted.map((warning) => warning.code),
    cashNeedsConfirm: false,
    save: async () => {
      const saved = await rulesSave(draft, assistantOrigin(card.draft_id));
      return {
        entityId: saved.row.id,
        number: null,
        code: null,
        action: card.action,
        balanceAfter: null,
        cashAfter: null,
      };
    },
  });
  const shown = (path: string) => (tried || error !== null ? fieldError(error, path) : undefined);

  const boxes = ruleBoxes(card, onChange, shown);

  return (
    <div ref={root} {...formNavigationProps} className="flex shrink-0 flex-col gap-2">
      <Boxes
        card={card}
        boxes={boxes}
        between={
          <CardPart titleId="assistant-draft-form-part-effect">
            {isEmpty(v['value']) ? (
              <Localized id="assistant-draft-form-effect-wait">
                <p className="type-body text-ink-muted" />
              </Localized>
            ) : (
              <p className="flex flex-wrap items-baseline gap-x-2 type-body">
                <span>
                  <Localized id={`rules-side-${side}`} />
                </span>
                <span>
                  <Localized id={CHARGE_WORDS[charge]} />
                </span>
                <span>
                  <Localized id={VALUE_WORDS[method]} vars={{ value: draft.value }} />
                </span>
              </p>
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={error} fieldsShown={RULE_PATHS} />
          </CardPart>
        }
      />
    </div>
  );
}
