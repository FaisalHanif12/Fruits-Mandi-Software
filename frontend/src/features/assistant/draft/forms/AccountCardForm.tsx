// The small form of a new seller or buyer inside the entry card (plan 113 Section 13.1, PRD FR-10.2, FR-10.9, FR-7.24).
// It is the quick add's form (the shared name pair, the tag, the phone, the city) with the opening balance, which the
// Owner chooses: none, بنام or جمع. The names go through the spelling check (PRD FR-7.66) like every save of a name;
// the account that looks like this one shows under the names (PRD FR-7.63, X12). The save is the screen's own
// `accounts_save` with the origin `assistant`; an opening posts through روکڑ on the backend (PRD FR-10.9).
// Nothing here works out money (CLAUDE.md rule 1).

import { Localized } from '@fluent/react';
import { useState, type ReactNode } from 'react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import {
  kindMessageId,
  useAccountNextCode,
  useSaveAccount,
  useSimilarAccounts,
  type AccountDraft,
  type AccountKind,
} from '../../../../shared/accounts';
import { formNavigationProps } from '../../../../shared/keyboard';
import { assistantOrigin, cashAfterOfRefusal } from '../../../../shared/api';
import { todayText } from '../../../../shared/format';
import { useSpellingFlow } from '../../../../shared/hooks';
import { useNameMarks } from '../name-marks';
import {
  Code,
  Field,
  NamePair,
  Notice,
  Select,
  SimilarAccounts,
  TagInput,
  TextInput,
  fieldError,
  type NamePairValue,
} from '../../../../shared/ui';
import { DateBox, MasterBox, MoneyBox, TextBox, TickBox } from './boxes';
import { dateShown, isEmpty, recordIdOf, valuesOf } from './fields';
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
import { DraftNotSaved, type DraftFormProps } from './types';
import { useCardForm } from './useCardForm';
import type { Paisa } from '../../../../shared/format/money';

export const ACCOUNT_PATHS = [
  'account_type',
  'code',
  'name_ur',
  'name_en',
  'tag',
  'phone1',
  'phone2',
  'city_id',
  'father_or_firm_ur',
  'father_or_firm_en',
  'opening_date',
  'opening_dr',
  'opening_cr',
  'credit_limit',
  'note',
];

/** The code the form gives the warning "an account like this one exists" (PRD FR-7.63, X12). */
const SIMILAR = 'similar_account';

/** The backend's own "a name like this one exists": this form looks for the same names itself and draws them (X12). */
const SIMILAR_FROM_BACKEND = 'ERR_SIMILAR_NAME';

type OpeningSide = 'none' | 'debit' | 'credit';
const SIDES: readonly OpeningSide[] = ['none', 'debit', 'credit'];
const KINDS: readonly AccountKind[] = ['buyer', 'seller'];

/** What the card holds for each side of the opening (the backend's own words), and the words the box shows for it. */
const CARD_SIDES: Readonly<Record<OpeningSide, string>> = {
  none: 'none',
  debit: 'dr',
  credit: 'cr',
};

function sideOf(text: string | undefined): OpeningSide | null {
  return SIDES.find((side) => CARD_SIDES[side] === text) ?? null;
}

/**
 * The boxes of an account, for the new card and the edit card. `names` is the name pair with the marks of its spelling
 * check, which the form keeps.
 */
export function accountBoxes(
  card: DraftCard,
  onChange: DraftFormProps['onChange'],
  shown: (path: string) => ReactNode,
  names: { value: NamePairValue; onChange: (next: NamePairValue) => void },
): BoxSpec[] {
  const v = valuesOf(card);
  const type: AccountKind = v['kind'] === 'seller' ? 'seller' : 'buyer';
  const side = sideOf(v['opening_side']);
  const hasOpening = side === 'debit' || side === 'credit';
  const father: NamePairValue = {
    urdu: v['father_or_firm_ur'] ?? '',
    english: v['father_or_firm_en'] ?? '',
  };
  return [
    {
      key: 'kind',
      required: true,
      node: (
        <div data-box="kind">
          <Field label={<Localized id="accounts-field-type" />} error={shown('account_type')}>
            {(props) => (
              <Select
                {...props}
                value={type}
                onChange={(kind: AccountKind) => {
                  onChange('kind', kind);
                }}
                options={KINDS.map((kind) => ({
                  value: kind,
                  label: <Localized id={kindMessageId(kind)} />,
                }))}
              />
            )}
          </Field>
        </div>
      ),
    },
    {
      key: 'names',
      required: true,
      pair: true,
      node: (
        // The two names stand side by side, so the compulsory part fits at 1024 x 600 (FR-7.97).
        <div data-box="name_ur" className="grid grid-cols-2 items-start gap-x-4">
          <NamePair
            value={names.value}
            onChange={names.onChange}
            urduLabel={<Localized id="accounts-field-name-ur" />}
            englishLabel={<Localized id="accounts-field-name-en" />}
            urduError={shown('name_ur')}
            englishError={shown('name_en')}
          />
        </div>
      ),
    },
    {
      key: 'opening_side',
      required: true,
      node: (
        <div data-box="opening_side">
          <Field label={<Localized id="assistant-draft-form-opening-side" />}>
            {(props) => (
              <Select
                {...props}
                value={side ?? undefined}
                onChange={(chosen: OpeningSide) => {
                  onChange('opening_side', CARD_SIDES[chosen]);
                }}
                options={SIDES.map((option) => ({
                  value: option,
                  label: <Localized id={`assistant-draft-form-opening-${option}`} />,
                }))}
              />
            )}
          </Field>
        </div>
      ),
    },
    {
      key: 'opening_amount',
      required: hasOpening,
      node: hasOpening ? (
        <MoneyBox
          name="opening_amount"
          labelId={side === 'debit' ? 'accounts-field-opening-dr' : 'accounts-field-opening-cr'}
          value={v['opening_amount'] ?? ''}
          onChange={onChange}
          error={shown(side === 'debit' ? 'opening_dr' : 'opening_cr')}
          words={<AmountWords text={v['opening_amount'] ?? ''} />}
        />
      ) : null,
    },
    {
      key: 'tag',
      required: false,
      node: (
        <div data-box="tag">
          <Field label={<Localized id="accounts-field-tag" />} error={shown('tag')}>
            {(props) => (
              <TagInput
                {...props}
                value={v['tag'] ?? ''}
                onChange={(text) => {
                  onChange('tag', text);
                }}
              />
            )}
          </Field>
        </div>
      ),
    },
    {
      key: 'city',
      required: false,
      node: (
        <MasterBox
          name="city"
          labelId="accounts-field-city"
          scope="city"
          value={v['city'] ?? ''}
          onChange={onChange}
          error={shown('city_id')}
        />
      ),
    },
    {
      key: 'phone1',
      required: false,
      node: (
        <div data-box="phone1">
          <Field label={<Localized id="accounts-field-phone1" />} error={shown('phone1')}>
            {(props) => (
              <TextInput
                {...props}
                value={v['phone1'] ?? ''}
                lang="en"
                onChange={(text) => {
                  onChange('phone1', text);
                }}
              />
            )}
          </Field>
        </div>
      ),
    },
    {
      key: 'phone2',
      required: false,
      node: (
        <div data-box="phone2">
          <Field label={<Localized id="accounts-field-phone2" />} error={shown('phone2')}>
            {(props) => (
              <TextInput
                {...props}
                value={v['phone2'] ?? ''}
                lang="en"
                onChange={(text) => {
                  onChange('phone2', text);
                }}
              />
            )}
          </Field>
        </div>
      ),
    },
    // The opening date stands here so the optional boxes fill two rows of five at 1366 x 768 (FR-7.97).
    {
      key: 'opening_date',
      required: false,
      node: hasOpening ? (
        <DateBox
          name="opening_date"
          labelId="accounts-field-opening-date"
          value={isEmpty(v['opening_date']) ? todayText(new Date()) : (v['opening_date'] ?? '')}
          onChange={onChange}
          error={shown('opening_date')}
        />
      ) : null,
    },
    {
      key: 'father_or_firm',
      required: false,
      pair: true,
      node: (
        <div data-box="father_or_firm_ur" className="grid grid-cols-2 items-start gap-x-4">
          <NamePair
            value={father}
            checkSpelling={false}
            onChange={(next) => {
              if (next.urdu !== father.urdu) onChange('father_or_firm_ur', next.urdu);
              if (next.english !== father.english) onChange('father_or_firm_en', next.english);
            }}
            urduLabel={<Localized id="accounts-field-father-ur" />}
            englishLabel={<Localized id="accounts-field-father-en" />}
            urduError={shown('father_or_firm_ur')}
            englishError={shown('father_or_firm_en')}
          />
        </div>
      ),
    },
    {
      key: 'credit_allowed',
      required: false,
      node: (
        <TickBox
          name="credit_allowed"
          labelId="accounts-field-credit-allowed"
          checked={v['credit_allowed'] !== 'false'}
          onChange={onChange}
        />
      ),
    },
    {
      key: 'credit_limit',
      required: false,
      node: (
        <MoneyBox
          name="credit_limit"
          labelId="accounts-field-credit-limit"
          value={v['credit_limit'] ?? ''}
          onChange={onChange}
          error={shown('credit_limit')}
        />
      ),
    },
    {
      key: 'note',
      required: false,
      node: (
        <TextBox
          name="note"
          labelId="accounts-field-note"
          value={v['note'] ?? ''}
          onChange={onChange}
          error={shown('note')}
        />
      ),
    },
  ];
}

export function AccountCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const v = valuesOf(card);
  const root = useStartAt(autoFocusKey);
  const saveAccount = useSaveAccount();
  const spelling = useSpellingFlow();
  const type: AccountKind = v['kind'] === 'seller' ? 'seller' : 'buyer';
  const side = sideOf(v['opening_side']);
  const hasOpening = side === 'debit' || side === 'credit';
  // The marks of the spelling check live beside the text of the names, by card: the name question sets them too.
  const [marks, setMarks] = useNameMarks(card.draft_id);
  const names: NamePairValue = {
    urdu: v['name_ur'] ?? '',
    english: v['name_en'] ?? '',
    spelling: marks,
  };
  const father: NamePairValue = {
    urdu: v['father_or_firm_ur'] ?? '',
    english: v['father_or_firm_en'] ?? '',
  };
  const setNames = (next: NamePairValue) => {
    setMarks(next.spelling);
    // The two names are told to the shell one after the other: it must apply each change to the card as it is then.
    if (next.urdu !== names.urdu) onChange('name_ur', next.urdu);
    if (next.english !== names.english) onChange('name_en', next.english);
  };

  const nextCode = useAccountNextCode(type, null, true);
  const similar = useSimilarAccounts(
    names.urdu,
    names.english,
    v['phone1'] ?? '',
    v['tag'] ?? '',
    null,
  );
  // The cash the backend named when it refused the opening for the cash question (PRD FR-6.7).
  const [cashRefused, setCashRefused] = useState<Paisa | null>(null);

  const cityId = recordIdOf(v['city'] ?? '');
  const draft: AccountDraft = {
    id: null,
    version: null,
    account_type: type,
    control_id: null,
    code: nextCode.data ?? '',
    names,
    tag: v['tag'] ?? '',
    father,
    city: cityId === null ? null : { id: cityId, code: '', name_ur: '', name_en: '' },
    adda: null,
    phone1: v['phone1'] ?? '',
    phone2: v['phone2'] ?? '',
    address: '',
    linked_account: null,
    opening_date: hasOpening
      ? isEmpty(v['opening_date'])
        ? todayText(new Date())
        : dateShown(v['opening_date'] ?? '')
      : '',
    opening_dr: side === 'debit' ? (v['opening_amount'] ?? '') : '',
    opening_cr: side === 'credit' ? (v['opening_amount'] ?? '') : '',
    opening_is_advance: false,
    credit_allowed: v['credit_allowed'] !== 'false',
    credit_limit: v['credit_limit'] ?? '',
    default_marka: null,
    collector: null,
    is_active: true,
    note: v['note'] ?? '',
  };

  const complete =
    card.fields.filter((field) => field.required).every((field) => !isEmpty(field.text)) &&
    side !== null &&
    (!hasOpening || !isEmpty(v['opening_amount']));
  // What the backend says about the card besides the look-alikes: a number of his message that is on no box (plan 114
  // Section 21 point 25). They ask and never block, so the card needs his yes.
  const noted = noteWarnings(undefined, card, [SIMILAR_FROM_BACKEND]);
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    // An account has no preview: the backend's checks come with the save, and its refusal shows under the box.
    blocked: false,
    // The look for a name like it, and the next code, are not waited for by the save button, but a press that
    // sends a typed name waits for them, so their warning is seen first.
    reading: similar.pending || nextCode.isFetching,
    warnings: [
      ...((similar.data?.length ?? 0) > 0 ? [SIMILAR] : []),
      ...noted.map((warning) => warning.code),
    ],
    cashNeedsConfirm: cashRefused !== null,
    save: async (confirmed) => {
      try {
        const row = await spelling.guard(names, setNames, (confirmedWords) =>
          saveAccount.mutateAsync({
            draft,
            confirmedWords,
            confirmCashBelowZero: confirmed,
            origin: assistantOrigin(card.draft_id),
          }),
        );
        if (row === undefined) throw new DraftNotSaved();
        return {
          entityId: row.id,
          number: null,
          code: row.code,
          named: {
            name_ur: row.name_ur,
            name_en: row.name_en,
            tag: row.tag ?? null,
            code: row.code,
          },
          action: card.action,
          balanceAfter: row.balance,
          cashAfter: null,
        };
      } catch (failure: unknown) {
        const after = cashAfterOfRefusal(failure);
        if (after !== null) setCashRefused(after);
        throw failure;
      }
    },
  });
  const shown = (path: string) => (tried || error !== null ? fieldError(error, path) : undefined);

  const boxes = accountBoxes(card, onChange, shown, { value: names, onChange: setNames });

  return (
    <div ref={root} {...formNavigationProps} className="flex shrink-0 flex-col gap-2">
      <Boxes
        card={card}
        boxes={boxes}
        between={
          <CardPart titleId="assistant-draft-form-part-effect">
            {/* The code and the note share a line when there is room. */}
            <div className="flex flex-wrap items-baseline gap-x-4">
              {/* Each kind of account has its own codes, so none is shown before the kind is known. */}
              {nextCode.data === undefined || isEmpty(v['kind']) ? null : (
                <Localized
                  id="assistant-draft-form-new-code"
                  vars={{ code: nextCode.data }}
                  elems={{ code: <Code /> }}
                >
                  <p className="type-body" />
                </Localized>
              )}
              {hasOpening ? (
                <Localized id="assistant-draft-form-opening-note">
                  <p className="type-body text-ink-muted" />
                </Localized>
              ) : null}
            </div>
            <SimilarAccounts matches={similar.data ?? []} />
            <WarningNotes warnings={noted} />
            {cashRefused === null ? null : (
              <Notice tone="warn">
                <Localized id="assistant-draft-form-opening-cash" />
              </Notice>
            )}
            <SaveRefusal error={error} fieldsShown={ACCOUNT_PATHS} />
          </CardPart>
        }
      />
      {spelling.dialog}
    </div>
  );
}
