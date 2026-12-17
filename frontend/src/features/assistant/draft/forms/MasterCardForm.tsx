// The small form of a new list record inside the entry card (plan 113 Section 13.2, PRD 10.3, FR-7.69, FR-7.94): an item,
// a packing, a city, a store, an expense head, an اڈا, a مارکہ, a narration, a staff member, a person who can borrow, a
// الگ کھاتہ and another shop (آڑھتی دکان). One form drives them all: the names (the shared name pair, so the other script
// is filled and the spelling is checked, PRD FR-7.24, FR-7.66), the fields that kind has on its own screen, and the next
// free code. The save is the screen's own command with the origin `assistant`: `masters_save`, `lent_person_create`,
// `khata_create` or `fruit_agent_shop_add`. Nothing here works out money (CLAUDE.md rule 1).

import { Localized } from '@fluent/react';
import { useQuery } from '@tanstack/react-query';
import { useState, type ReactNode } from 'react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import type { DraftAction } from '../../../../bindings/DraftAction';
import type { PersonType } from '../../../../bindings/PersonType';
import { agentShopAdd, pickedOf } from '../../../../shared/accounts';
import { assistantOrigin } from '../../../../shared/api';
import { useSpellingFlow } from '../../../../shared/hooks';
import { formNavigationProps } from '../../../../shared/keyboard';
import {
  Checkbox,
  Code,
  Field,
  NamePair,
  fieldError,
  type NamePairValue,
} from '../../../../shared/ui';
import { khataCreate, lentPersonCreate } from '../../../cashbook';
import { mastersNextCode, mastersSave, type MasterDraft, type MasterKind } from '../../../masters';
import { ChoiceBox, MasterBox, PartnerBox, PartyBox, TextBox } from './boxes';
import { isEmpty, recordIdOf, textOrNull, valuesOf } from './fields';
import {
  Boxes,
  CardPart,
  SaveRefusal,
  WarningNotes,
  noteWarnings,
  useStartAt,
  type BoxSpec,
} from './parts';
import { DraftNotSaved, type DraftFormProps, type DraftSaved } from './types';
import { useCardForm } from './useCardForm';

/** The actions this form makes, and what each is called by the backend's masters command (null: its own command). */
const MASTER_KIND: Readonly<Partial<Record<DraftAction, MasterKind>>> = {
  item: 'item',
  packing: 'packing',
  city: 'city',
  store: 'store',
  expense_head: 'expense_head',
  adda: 'adda',
  marka: 'marka',
  narration: 'narration',
  staff: 'staff',
};
/** The actions with a code of their own, shown and changeable (the next free one is filled). */
const HAS_CODE: ReadonlySet<DraftAction> = new Set([
  'item',
  'packing',
  'city',
  'store',
  'expense_head',
  'adda',
  'marka',
  'staff',
]);
/** What a name is about, for the spelling words it learns (the screens' own choice, PRD FR-7.26). */
const NAME_KIND: Readonly<Partial<Record<DraftAction, 'name' | 'place' | 'item' | 'word'>>> = {
  item: 'item',
  packing: 'item',
  city: 'place',
  adda: 'place',
  expense_head: 'word',
  narration: 'word',
};
export const MASTER_PATHS = [
  'name_ur',
  'name_en',
  'text_ur',
  'text_en',
  'code',
  'item_group',
  'default_packing_id',
  'sold_by',
  'approx_kg',
  'city_id',
  'mark_text',
  'owner_account_id',
  'used_in',
  'job',
  'phone',
  'person_type',
  'link',
  'note',
];

const ITEM_GROUPS = [
  { value: 'fruit', labelId: 'masters-item-group-fruit' },
  { value: 'vegetable', labelId: 'masters-item-group-vegetable' },
] as const;
const SOLD_BY = [
  { value: 'unit', labelId: 'masters-sold-by-unit' },
  { value: 'weight', labelId: 'masters-sold-by-weight' },
] as const;
const JOBS = [
  { value: 'munshi', labelId: 'masters-staff-job-munshi' },
  { value: 'collector', labelId: 'masters-staff-job-collector' },
  { value: 'labour', labelId: 'masters-staff-job-labour' },
] as const;
const PERSON_TYPES = [
  { value: 'staff', labelId: 'cashbook-person-type-staff' },
  { value: 'garden_owner', labelId: 'cashbook-person-type-garden-owner' },
  { value: 'trip_person', labelId: 'cashbook-person-type-trip-person' },
  { value: 'other', labelId: 'cashbook-person-type-other' },
] as const;
const LINKS_PERSON = [
  { value: 'shop', labelId: 'cashbook-link-kind-shop' },
  { value: 'partner', labelId: 'cashbook-link-kind-partner' },
] as const;
const LINKS_KHATA = [
  { value: 'none', labelId: 'cashbook-link-kind-none' },
  { value: 'shop', labelId: 'cashbook-link-kind-shop' },
  { value: 'partner', labelId: 'cashbook-link-kind-partner' },
] as const;
/** The vouchers a narration is offered in (a literal message for each, never built from a value). */
const USED_IN = [
  { value: 'receipt', labelId: 'masters-used-in-receipt' },
  { value: 'payment', labelId: 'masters-used-in-payment' },
  { value: 'advance', labelId: 'masters-used-in-advance' },
  { value: 'shop_expense', labelId: 'masters-used-in-shop_expense' },
  { value: 'personal_expense', labelId: 'masters-used-in-personal_expense' },
  { value: 'personal_return', labelId: 'masters-used-in-personal_return' },
  { value: 'money_lent', labelId: 'masters-used-in-money_lent' },
  { value: 'money_lent_return', labelId: 'masters-used-in-money_lent_return' },
  { value: 'general', labelId: 'masters-used-in-general' },
] as const;

function personTypeOf(text: string | undefined): PersonType {
  return PERSON_TYPES.find((option) => option.value === text)?.value ?? 'other';
}

function linkOf(action: DraftAction, text: string | undefined) {
  const options = action === 'khata' ? LINKS_KHATA : LINKS_PERSON;
  return options.find((option) => option.value === text)?.value ?? options[0].value;
}

/** The ticked vouchers of a narration, as the card keeps them (the codes, joined by commas). */
function listOf(text: string | undefined): string[] {
  return (text ?? '')
    .split(',')
    .map((part) => part.trim())
    .filter((part) => part !== '');
}

/**
 * The boxes of a list record, for the new card and the edit card. `names` is the name pair with the marks of its
 * spelling check, which the form keeps; `code` is the code to show, or null on a card with no code box (an edit).
 */
export function masterBoxes(
  card: DraftCard,
  onChange: DraftFormProps['onChange'],
  shown: (path: string) => ReactNode,
  names: { value: NamePairValue; onChange: (next: NamePairValue) => void },
  code: string | null,
): BoxSpec[] {
  const { action } = card;
  const v = valuesOf(card);
  const narration = action === 'narration';
  const nameKeys = narration
    ? (['text_ur', 'text_en'] as const)
    : (['name_ur', 'name_en'] as const);
  const soldBy: string = isEmpty(v['sold_by']) ? SOLD_BY[0].value : (v['sold_by'] ?? '');
  const link = linkOf(action, v['link']);
  const checked = (value: string) => listOf(v['used_in']).includes(value);
  const toggle = (value: string, on: boolean) => {
    const now = listOf(v['used_in']).filter((part) => part !== value);
    onChange('used_in', (on ? [...now, value] : now).join(','));
  };
  return [
    {
      key: 'names',
      required: true,
      pair: true,
      node:
        action === 'marka' ? null : (
          // The two names stand side by side, so the card stays short (FR-7.97).
          <div data-box={nameKeys[0]} className="grid grid-cols-2 items-start gap-x-4">
            <NamePair
              value={names.value}
              onChange={names.onChange}
              kind={NAME_KIND[action]}
              checkSpelling={!narration}
              urduLabel={
                <Localized id={narration ? 'masters-narration-text-ur' : 'masters-field-name-ur'} />
              }
              englishLabel={
                <Localized id={narration ? 'masters-narration-text-en' : 'masters-field-name-en'} />
              }
              urduError={shown(nameKeys[0])}
              englishError={shown(nameKeys[1])}
            />
          </div>
        ),
    },
    {
      key: 'mark_text',
      required: true,
      node:
        action === 'marka' ? (
          <TextBox
            name="mark_text"
            labelId="masters-marka-text"
            value={v['mark_text'] ?? ''}
            onChange={onChange}
            error={shown('mark_text')}
          />
        ) : null,
    },
    {
      key: 'item_group',
      required: true,
      node:
        action === 'item' ? (
          <ChoiceBox
            name="item_group"
            labelId="masters-item-group"
            options={ITEM_GROUPS}
            value={v['item_group'] ?? ''}
            onChange={onChange}
            error={shown('item_group')}
          />
        ) : null,
    },
    {
      key: 'job',
      required: true,
      node:
        action === 'staff' ? (
          <ChoiceBox
            name="job"
            labelId="masters-staff-job"
            options={JOBS}
            value={v['job'] ?? ''}
            onChange={onChange}
            error={shown('job')}
          />
        ) : null,
    },
    {
      key: 'person_type',
      required: true,
      node:
        action === 'money_lent_person' ? (
          <ChoiceBox
            name="person_type"
            labelId="cashbook-person-type"
            options={PERSON_TYPES}
            value={v['person_type'] ?? ''}
            onChange={onChange}
            error={shown('person_type')}
          />
        ) : null,
    },
    {
      key: 'link',
      required: false,
      node:
        action === 'money_lent_person' || action === 'khata' ? (
          <ChoiceBox
            name="link"
            labelId="cashbook-link-label"
            options={action === 'khata' ? LINKS_KHATA : LINKS_PERSON}
            value={link}
            onChange={onChange}
            error={shown('link')}
          />
        ) : null,
    },
    {
      key: 'link_partner',
      required: link === 'partner',
      node:
        (action === 'money_lent_person' || action === 'khata') && link === 'partner' ? (
          <PartnerBox
            name="link_partner"
            labelId="cashbook-link-partner"
            value={v['link_partner'] ?? ''}
            onChange={onChange}
            error={shown('link')}
          />
        ) : null,
    },
    {
      key: 'sold_by',
      required: false,
      node:
        action === 'item' ? (
          <ChoiceBox
            name="sold_by"
            labelId="masters-item-sold-by"
            options={SOLD_BY}
            value={soldBy}
            onChange={onChange}
            error={shown('sold_by')}
          />
        ) : null,
    },
    {
      key: 'default_packing',
      required: false,
      node:
        action === 'item' ? (
          <MasterBox
            name="default_packing"
            labelId="masters-item-packing"
            scope="packing"
            value={v['default_packing'] ?? ''}
            onChange={onChange}
            error={shown('default_packing_id')}
          />
        ) : null,
    },
    {
      key: 'approx_kg',
      required: false,
      node:
        action === 'packing' ? (
          <TextBox
            name="approx_kg"
            labelId="masters-packing-weight"
            value={v['approx_kg'] ?? ''}
            onChange={onChange}
            error={shown('approx_kg')}
          />
        ) : null,
    },
    {
      key: 'city',
      required: false,
      node:
        action === 'adda' ? (
          <MasterBox
            name="city"
            labelId="masters-adda-city"
            scope="city"
            value={v['city'] ?? ''}
            onChange={onChange}
            error={shown('city_id')}
          />
        ) : null,
    },
    {
      key: 'owner',
      required: false,
      node:
        action === 'marka' ? (
          <PartyBox
            name="owner"
            labelId="masters-marka-owner"
            scope="seller"
            value={v['owner'] ?? ''}
            onChange={onChange}
            error={shown('owner_account_id')}
          />
        ) : null,
    },
    {
      key: 'phone',
      required: false,
      node:
        action === 'staff' || action === 'money_lent_person' || action === 'agent_shop' ? (
          <TextBox
            name="phone"
            labelId="masters-staff-phone"
            value={v['phone'] ?? ''}
            onChange={onChange}
            error={shown('phone')}
          />
        ) : null,
    },
    {
      key: 'staff',
      required: false,
      node:
        action === 'money_lent_person' ? (
          <MasterBox
            name="staff"
            labelId="cashbook-add-staff"
            scope="staff"
            value={v['staff'] ?? ''}
            onChange={onChange}
            error={shown('staff_id')}
          />
        ) : null,
    },
    {
      key: 'note',
      required: false,
      node:
        action === 'khata' ? (
          <TextBox
            name="note"
            labelId="cashbook-add-note"
            value={v['note'] ?? ''}
            onChange={onChange}
            error={shown('note')}
          />
        ) : null,
    },
    {
      key: 'code',
      required: false,
      node:
        code !== null && HAS_CODE.has(action) ? (
          <TextBox
            name="code"
            labelId="masters-field-code"
            value={code}
            onChange={onChange}
            error={shown('code')}
          />
        ) : null,
    },
    {
      key: 'used_in',
      required: false,
      wide: true,
      node: narration ? (
        <div data-box="used_in">
          <Field label={<Localized id="masters-narration-used-in" />} error={shown('used_in')}>
            {() => (
              <div className="flex flex-wrap gap-x-4 gap-y-1">
                {USED_IN.map((option) => (
                  <Checkbox
                    key={option.value}
                    checked={checked(option.value)}
                    onChange={(on) => {
                      toggle(option.value, on);
                    }}
                    label={<Localized id={option.labelId} />}
                  />
                ))}
              </div>
            )}
          </Field>
        </div>
      ) : null,
    },
  ];
}

export function MasterCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const { action } = card;
  const v = valuesOf(card);
  const root = useStartAt(autoFocusKey);
  const spelling = useSpellingFlow();
  const kind = MASTER_KIND[action] ?? null;
  const narration = action === 'narration';
  const hasCode = HAS_CODE.has(action);
  const nameKeys = narration
    ? (['text_ur', 'text_en'] as const)
    : (['name_ur', 'name_en'] as const);
  const [marks, setMarks] = useState<NamePairValue['spelling']>(undefined);
  const names: NamePairValue = {
    urdu: v[nameKeys[0]] ?? '',
    english: v[nameKeys[1]] ?? '',
    spelling: marks,
  };
  const setNames = (next: NamePairValue) => {
    setMarks(next.spelling);
    // The two names are told to the shell one after the other: it applies each change to the card as it is then.
    if (next.urdu !== names.urdu) onChange(nameKeys[0], next.urdu);
    if (next.english !== names.english) onChange(nameKeys[1], next.english);
  };

  // The code is the next free one unless the Owner typed another (the card holds the sentinel until then).
  const nextCode = useQuery({
    queryKey: ['assistant-draft', 'next-code', action],
    queryFn: () => mastersNextCode(kind ?? 'city'),
    enabled: hasCode && kind !== null,
    staleTime: 0,
    gcTime: 0,
  });
  const typedCode = isEmpty(v['code']) || v['code'] === 'next_free_code' ? null : (v['code'] ?? '');
  const code = typedCode ?? nextCode.data ?? '';

  const soldBy: string = isEmpty(v['sold_by']) ? SOLD_BY[0].value : (v['sold_by'] ?? '');
  const partnerId = recordIdOf(v['link_partner'] ?? '');
  const link = linkOf(action, v['link']);
  const complete =
    card.fields.filter((field) => field.required).every((field) => !isEmpty(field.text)) &&
    (link !== 'partner' ||
      partnerId !== null ||
      (action !== 'money_lent_person' && action !== 'khata'));

  const masterDraft = (): MasterDraft => {
    const ref = (key: string) => {
      const id = recordIdOf(v[key] ?? '');
      return id === null ? null : pickedOf({ id, code: '', name_ur: '', name_en: '' });
    };
    return {
      id: null,
      version: null,
      code,
      names: { urdu: names.urdu, english: names.english },
      text: {
        item_group: v['item_group'] ?? '',
        sold_by: soldBy,
        approx_kg: (v['approx_kg'] ?? '').trim(),
        mark_text: (v['mark_text'] ?? '').trim(),
        job: v['job'] ?? '',
        phone: (v['phone'] ?? '').trim(),
      },
      refs: { default_packing: ref('default_packing'), city: ref('city'), owner: ref('owner') },
      lists: { used_in: listOf(v['used_in']) },
    };
  };

  const saveAs = async (confirmedWords: string[]): Promise<DraftSaved> => {
    const origin = assistantOrigin(card.draft_id);
    const made = (id: number, saved: { code: string; name_ur: string; name_en: string }) => ({
      entityId: id,
      number: null,
      code: saved.code === '' ? null : saved.code,
      named: {
        name_ur: saved.name_ur,
        name_en: saved.name_en,
        tag: null,
        code: saved.code === '' ? null : saved.code,
      },
      action,
      balanceAfter: null,
      cashAfter: null,
    });
    if (kind !== null) {
      const row = await mastersSave(kind, masterDraft(), confirmedWords, origin);
      return made(row.id, {
        code: row.code,
        name_ur: row.names?.name_ur ?? row.text['mark_text'] ?? '',
        name_en: row.names?.name_en ?? row.text['mark_text'] ?? '',
      });
    }
    if (action === 'money_lent_person') {
      const saved = await lentPersonCreate(
        {
          person_type: personTypeOf(v['person_type']),
          link: {
            kind: link === 'partner' ? 'partner' : 'shop',
            partner_id: link === 'partner' ? partnerId : null,
          },
          name_ur: names.urdu,
          name_en: names.english,
          phone: textOrNull(v['phone']),
          staff_id: recordIdOf(v['staff'] ?? ''),
          confirmed_rules_words: confirmedWords,
        },
        origin,
      );
      return made(saved.account.id, saved.account);
    }
    if (action === 'khata') {
      const saved = await khataCreate(
        {
          link: {
            kind: link === 'shop' || link === 'partner' ? link : 'none',
            partner_id: link === 'partner' ? partnerId : null,
          },
          name_ur: names.urdu,
          name_en: names.english,
          note: textOrNull(v['note']),
          confirmed_rules_words: confirmedWords,
        },
        origin,
      );
      return made(saved.account.id, saved.account);
    }
    const saved = await agentShopAdd(
      {
        name_ur: names.urdu,
        name_en: names.english,
        phone: (v['phone'] ?? '').trim(),
        confirmed_rules_words: confirmedWords,
      },
      origin,
    );
    return made(saved.id, saved);
  };

  // What the backend says about the card: a number of his message that is on no box (plan 114 Section 21 point 25).
  const noted = noteWarnings(undefined, card);
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    // These have no preview: the backend's checks come with the save, and its refusal shows under the box.
    blocked: false,
    // The next free code goes into the save.
    reading: nextCode.isFetching,
    warnings: noted.map((warning) => warning.code),
    cashNeedsConfirm: false,
    save: async () => {
      const saved = await spelling.guard({ ...names }, setNames, (confirmedWords) =>
        saveAs(confirmedWords),
      );
      if (saved === undefined) throw new DraftNotSaved();
      return saved;
    },
  });
  const shown = (path: string) => (tried || error !== null ? fieldError(error, path) : undefined);

  const boxes = masterBoxes(card, onChange, shown, { value: names, onChange: setNames }, code);

  return (
    <div ref={root} {...formNavigationProps} className="flex shrink-0 flex-col gap-2">
      <Boxes
        card={card}
        boxes={boxes}
        between={
          <CardPart titleId="assistant-draft-form-part-effect">
            {hasCode && code !== '' ? (
              <Localized
                id="assistant-draft-form-new-code"
                vars={{ code }}
                elems={{ code: <Code /> }}
              >
                <p className="type-body" />
              </Localized>
            ) : (
              <Localized id="assistant-draft-form-master-note">
                <p className="type-body text-ink-muted" />
              </Localized>
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={error} fieldsShown={MASTER_PATHS} />
          </CardPart>
        }
      />
      {spelling.dialog}
    </div>
  );
}
