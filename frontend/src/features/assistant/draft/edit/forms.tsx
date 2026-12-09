// The edit card of each action (plan 113 D4, PRD FR-7.95): the boxes are the new-entry card's own (`../forms`), wrapped
// by the edit frame of its module. A card shows only the boxes the backend put on it, so what an edit cannot change
// (the kind, the code, the day) is never drawn. D5's gardens and trips add their forms to the same table.

import type { ComponentType, ReactNode } from 'react';
import type { DraftAction } from '../../../../bindings/DraftAction';
import type { DraftCard } from '../../../../bindings/DraftCard';
import { ACCOUNT_PATHS, accountBoxes } from '../forms/AccountCardForm';
import { MasterBox, PartyBox, TextBox, TickBox } from '../forms/boxes';
import { CAPITAL_PATHS, capitalBoxes } from '../forms/CapitalCardForm';
import { EXPENSE_PATHS, expenseBoxes, expenseTypeOf } from '../forms/ExpenseCardForm';
import { isTicked, valuesOf } from '../forms/fields';
import { FRUIT_PATHS, fruitBoxes } from '../forms/FruitCardForm';
import { useGeneralLines } from '../forms/GeneralCardForm';
import { KHATA_PATHS, khataBoxes, usePayableKhataBoxes } from '../forms/KhataCardForm';
import { LENT_PATHS, lentBoxes } from '../forms/LentCardForm';
import { MASTER_PATHS, masterBoxes } from '../forms/MasterCardForm';
import type { BoxSpec } from '../forms/parts';
import { RULE_PATHS, ruleBoxes } from '../forms/RuleCardForm';
import type { DraftFormProps } from '../forms/types';
import { useVoucherBoxes, VOUCHER_PATHS } from '../forms/VoucherCardForm';
import type { MasterKind } from '../../../masters';
import { AccountEditFrame } from './AccountEditFrame';
import { FruitEditFrame } from './FruitEditFrame';
import { MasterEditFrame } from './MasterEditFrame';
import { isChanged } from './model';
import { RuleEditFrame } from './RuleEditFrame';
import type { EditNames } from './useEditNames';
import { VENTURE_EDIT_FORMS } from './ventures/forms';
import { VoucherEditFrame } from './VoucherEditFrame';

/** A box that holds more than one field of the card, by the fields it holds. */
const HOLDS: Readonly<Record<string, readonly string[]>> = {
  names: ['name_ur', 'name_en', 'text_ur', 'text_en'],
  father_or_firm: ['father_or_firm_ur', 'father_or_firm_en'],
  lines: ['l1_account'],
  add_line: ['l1_account'],
};

/** Only the boxes the card has: a field the backend left out of an edit keeps its saved value. */
function onCard(card: DraftCard, boxes: readonly BoxSpec[]): BoxSpec[] {
  const has = (key: string) => card.fields.some((field) => field.key === key);
  return boxes.filter((box) => has(box.key) || (HOLDS[box.key]?.some(has) ?? false));
}

/** The path the backend names a box's problem at, where it is not the box's own key. */
const ACCOUNT_BOX_PATHS: Readonly<Record<string, readonly string[]>> = {
  city: ['city_id'],
  adda: ['adda_id'],
  linked_account: ['linked_account_id'],
  default_marka: ['default_marka_id'],
  collector: ['collector_staff_id'],
  father_or_firm: ['father_or_firm_ur', 'father_or_firm_en'],
};

/**
 * An account has some twenty boxes, so on its edit card an optional box waits behind "more boxes" while it holds
 * nothing, is not changed, is not asked about and has no problem (PRD FR-7.97). A filled or changed box always shows.
 */
function foldEmpty(
  card: DraftCard,
  boxes: readonly BoxSpec[],
  shown: (path: string) => ReactNode,
): BoxSpec[] {
  const quiet = (key: string) => {
    const field = card.fields.find((one) => one.key === key);
    if (field === undefined) return true;
    // An unticked "this opening is an advance" is the same as nothing.
    const empty =
      field.text.trim() === '' || (key === 'opening_is_advance' && field.text !== 'true');
    return empty && !isChanged(field) && !card.missing.includes(key) && card.question?.key !== key;
  };
  return boxes.map((box) => ({
    ...box,
    fold:
      (HOLDS[box.key] ?? [box.key]).every(quiet) &&
      (ACCOUNT_BOX_PATHS[box.key] ?? [box.key]).every((path) => !shown(path)),
  }));
}

/** The day of a saved entry never changes, so a problem at it is told in the notice, not under a box. */
const noDate = (paths: readonly string[]) => paths.filter((path) => path !== 'date');

function VoucherEdit(props: DraftFormProps) {
  const voucher = useVoucherBoxes(props.card, props.onChange);
  return (
    <VoucherEditFrame
      {...props}
      boxes={(shown) => onCard(props.card, voucher.boxes(shown))}
      fieldsShown={noDate(VOUCHER_PATHS)}
    />
  );
}

/** A voucher whose boxes need nothing read first. */
function plainVoucherEdit(
  boxesOf: (
    card: DraftCard,
    onChange: DraftFormProps['onChange'],
    shown: (path: string) => ReactNode,
  ) => BoxSpec[],
  pathsOf: (card: DraftCard) => readonly string[],
) {
  return function PlainVoucherEdit(props: DraftFormProps) {
    return (
      <VoucherEditFrame
        {...props}
        boxes={(shown) => onCard(props.card, boxesOf(props.card, props.onChange, shown))}
        fieldsShown={noDate(pathsOf(props.card))}
      />
    );
  };
}

function PayableKhataEdit(props: DraftFormProps) {
  const payable = usePayableKhataBoxes(props.card, props.onChange);
  return (
    <VoucherEditFrame
      {...props}
      boxes={(shown) => onCard(props.card, payable.boxes(shown))}
      fieldsShown={noDate(KHATA_PATHS)}
    />
  );
}

/** A جنرل: its lines and its تفصیل. The reason and the sign are the frame's own, as on every edit. */
function GeneralEdit(props: DraftFormProps) {
  const general = useGeneralLines(props.card, props.onChange);
  const v = valuesOf(props.card);
  return (
    <VoucherEditFrame
      {...props}
      boxes={(shown) =>
        onCard(props.card, [
          { key: 'lines', required: true, wide: true, node: general.linesNode(shown) },
          { key: 'add_line', required: true, wide: true, node: <div>{general.addButton}</div> },
          {
            key: 'narration',
            required: false,
            node: (
              <TextBox
                name="narration"
                labelId="cashbook-field-narration"
                value={v['narration'] ?? ''}
                onChange={props.onChange}
                error={shown('narration')}
              />
            ),
          },
        ])
      }
      fieldsShown={['narration']}
    />
  );
}

function FruitEdit(props: DraftFormProps) {
  return (
    <FruitEditFrame
      {...props}
      boxes={(shown) => onCard(props.card, fruitBoxes(props.card, props.onChange, shown))}
      fieldsShown={noDate(FRUIT_PATHS)}
    />
  );
}

/** The words of each box of an account, for the list of what changed. */
const ACCOUNT_LABELS: Readonly<Record<string, string>> = {
  name_ur: 'accounts-field-name-ur',
  name_en: 'accounts-field-name-en',
  tag: 'accounts-field-tag',
  father_or_firm_ur: 'accounts-field-father-ur',
  father_or_firm_en: 'accounts-field-father-en',
  city: 'accounts-field-city',
  adda: 'accounts-field-adda',
  phone: 'accounts-field-phone1',
  phone1: 'accounts-field-phone1',
  phone2: 'accounts-field-phone2',
  address: 'accounts-field-address',
  linked_account: 'accounts-field-linked',
  opening_side: 'assistant-draft-form-opening-side',
  opening_amount: 'assistant-draft-ask-amount',
  opening_date: 'accounts-field-opening-date',
  opening_is_advance: 'accounts-field-opening-advance',
  credit_allowed: 'accounts-field-credit-allowed',
  credit_limit: 'accounts-field-credit-limit',
  default_marka: 'accounts-field-marka',
  collector: 'accounts-field-collector',
  note: 'accounts-field-note',
};

/** The fields of an account the new card leaves to the full form, but an edit can name (PRD 10.2). */
function moreAccountBoxes(
  card: DraftCard,
  onChange: DraftFormProps['onChange'],
  shown: (path: string) => ReactNode,
): BoxSpec[] {
  const v = valuesOf(card);
  const master = (
    key: string,
    labelId: string,
    scope: 'adda' | 'marka' | 'collector',
    path: string,
  ): BoxSpec => ({
    key,
    required: false,
    node: (
      <MasterBox
        name={key}
        labelId={labelId}
        scope={scope}
        value={v[key] ?? ''}
        onChange={onChange}
        error={shown(path)}
      />
    ),
  });
  return [
    master('adda', 'accounts-field-adda', 'adda', 'adda_id'),
    {
      key: 'address',
      required: false,
      node: (
        <TextBox
          name="address"
          labelId="accounts-field-address"
          value={v['address'] ?? ''}
          onChange={onChange}
          error={shown('address')}
        />
      ),
    },
    {
      key: 'linked_account',
      required: false,
      node: (
        <PartyBox
          name="linked_account"
          labelId="accounts-field-linked"
          scope="seller_buyer"
          value={v['linked_account'] ?? ''}
          onChange={onChange}
          error={shown('linked_account_id')}
        />
      ),
    },
    {
      key: 'opening_is_advance',
      required: false,
      node: (
        <TickBox
          name="opening_is_advance"
          labelId="accounts-field-opening-advance"
          checked={isTicked(v['opening_is_advance'])}
          onChange={onChange}
        />
      ),
    },
    master('default_marka', 'accounts-field-marka', 'marka', 'default_marka_id'),
    master('collector', 'accounts-field-collector', 'collector', 'collector_staff_id'),
  ];
}

const ACCOUNT_SHOWN = [
  ...noDate(ACCOUNT_PATHS),
  'adda_id',
  'address',
  'linked_account_id',
  'default_marka_id',
  'collector_staff_id',
];

function AccountEdit(props: DraftFormProps) {
  return (
    <AccountEditFrame
      {...props}
      boxes={(shown, names) =>
        foldEmpty(
          props.card,
          onCard(props.card, [
            ...accountBoxes(props.card, props.onChange, shown, names),
            ...moreAccountBoxes(props.card, props.onChange, shown),
          ]),
          shown,
        )
      }
      fieldsShown={ACCOUNT_SHOWN}
      labels={ACCOUNT_LABELS}
    />
  );
}

/** A person who can borrow, a الگ کھاتہ and another shop are accounts with only their names and a phone or a note. */
function SmallAccountEdit(props: DraftFormProps) {
  return (
    <AccountEditFrame
      {...props}
      boxes={(shown, names: EditNames) =>
        onCard(props.card, masterBoxes(props.card, props.onChange, shown, names, null))
      }
      fieldsShown={MASTER_PATHS}
      labels={{ ...ACCOUNT_LABELS, phone: 'masters-staff-phone', note: 'cashbook-add-note' }}
    />
  );
}

/** The words of each box of a list record. */
const MASTER_LABELS: Readonly<Record<string, string>> = {
  name_ur: 'masters-field-name-ur',
  name_en: 'masters-field-name-en',
  text_ur: 'masters-narration-text-ur',
  text_en: 'masters-narration-text-en',
  mark_text: 'masters-marka-text',
  item_group: 'masters-item-group',
  sold_by: 'masters-item-sold-by',
  default_packing: 'masters-item-packing',
  approx_kg: 'masters-packing-weight',
  city: 'masters-adda-city',
  owner: 'masters-marka-owner',
  job: 'masters-staff-job',
  phone: 'masters-staff-phone',
  used_in: 'masters-narration-used-in',
};

function masterEdit(kind: MasterKind) {
  return function MasterEdit(props: DraftFormProps) {
    return (
      <MasterEditFrame
        {...props}
        kind={kind}
        boxes={(shown, names) =>
          onCard(props.card, masterBoxes(props.card, props.onChange, shown, names, null))
        }
        fieldsShown={MASTER_PATHS}
        labels={MASTER_LABELS}
      />
    );
  };
}

const RULE_LABELS: Readonly<Record<string, string>> = {
  side: 'rules-field-side',
  charge: 'rules-field-charge',
  method: 'rules-field-method',
  value: 'rules-field-value',
  from_date: 'rules-field-from',
  to_date: 'rules-field-to',
  party: 'rules-field-party',
  item: 'rules-field-item',
  group: 'rules-field-group',
  note: 'rules-field-note',
};

function RuleEdit(props: DraftFormProps) {
  return (
    <RuleEditFrame
      {...props}
      boxes={(shown) => onCard(props.card, ruleBoxes(props.card, props.onChange, shown))}
      fieldsShown={RULE_PATHS}
      labels={RULE_LABELS}
    />
  );
}

const ExpenseEdit = plainVoucherEdit(
  expenseBoxes,
  (card) => EXPENSE_PATHS[expenseTypeOf(card.action)],
);
const LentEdit = plainVoucherEdit(lentBoxes, () => LENT_PATHS);
const KhataEdit = plainVoucherEdit(khataBoxes, () => KHATA_PATHS);
const CapitalEdit = plainVoucherEdit(capitalBoxes, () => CAPITAL_PATHS);

export const EDIT_FORMS: Partial<Record<DraftAction, ComponentType<DraftFormProps>>> = {
  ...VENTURE_EDIT_FORMS,
  receipt: VoucherEdit,
  payment: VoucherEdit,
  advance: VoucherEdit,
  payable_khata_payment: PayableKhataEdit,
  shop_expense: ExpenseEdit,
  personal_expense: ExpenseEdit,
  personal_return: ExpenseEdit,
  money_lent: LentEdit,
  money_lent_return: LentEdit,
  khata_out: KhataEdit,
  khata_in: KhataEdit,
  general: GeneralEdit,
  capital_in: CapitalEdit,
  capital_out: CapitalEdit,
  fruit: FruitEdit,
  account: AccountEdit,
  money_lent_person: SmallAccountEdit,
  khata: SmallAccountEdit,
  agent_shop: SmallAccountEdit,
  item: masterEdit('item'),
  packing: masterEdit('packing'),
  city: masterEdit('city'),
  store: masterEdit('store'),
  expense_head: masterEdit('expense_head'),
  adda: masterEdit('adda'),
  marka: masterEdit('marka'),
  narration: masterEdit('narration'),
  staff: masterEdit('staff'),
  commission_rule: RuleEdit,
};
