// The boxes of the entry card (plan 113 Section 7.2). Each is the shared component the screen itself uses (Code
// Standards F7, F40, F41): the account picker, the master picker, the partner list, the date, the money and the text
// box. A box is controlled by the card: its text comes from `card.fields`, and a change goes to the shell as
// `onChange(key, text)`. A record is kept in the card as its key (`a20`), so a language switch redraws its name.

import { Localized } from '@fluent/react';
import { useQuery } from '@tanstack/react-query';
import { useState, type ReactNode } from 'react';
import { LOT_SOURCE, fruitLots, lotHitOf, type LotHit } from '../../../fruit';
import { usePartnerList } from '../../../partners';
import {
  accountsGet,
  pickedOf,
  type AccountRow,
  type AccountScope,
} from '../../../../shared/accounts';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { findMaster, type SearchScope } from '../../../../shared/search';
import {
  AccountPicker,
  Checkbox,
  ControlAccountPicker,
  DateInput,
  Field,
  FreeTextInput,
  MoneyInput,
  Picker,
  PickerBase,
  QtyInput,
  Select,
  type PickerValue,
} from '../../../../shared/ui';
import { dateShown, recordIdOf, recordKey } from './fields';

/** How many lots of our shop with goods left the card reads to name the lot it holds. */
export const LOT_LIST_LIMIT = 100;

/** What every box takes: the key of the field, its label, its text, and what the backend refused at it. */
interface BoxProps {
  name: string;
  /** The Fluent id of the label. */
  labelId: string;
  value: string;
  onChange: (key: string, text: string) => void;
  error?: ReactNode;
  hint?: ReactNode;
  /** The label is for a screen reader only: a row of a table of lines shows its labels once (a جنرل). */
  hideLabel?: boolean;
}

/** A box in its own element, so the form can put the cursor on it by its key. */
function Box({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className="min-w-0" data-box={name}>
      {children}
    </div>
  );
}

export function TextBox({ name, labelId, value, onChange, error, hint, hideLabel }: BoxProps) {
  return (
    <Box name={name}>
      <Field
        label={<Localized id={labelId} />}
        error={error}
        hint={hint}
        hideLabel={hideLabel === true}
      >
        {(props) => (
          <FreeTextInput
            {...props}
            value={value}
            onChange={(text) => {
              onChange(name, text);
            }}
          />
        )}
      </Field>
    </Box>
  );
}

/** An amount as typed. `words` is the amount in words under it, from the backend (PRD FR-19.7). */
export function MoneyBox({
  name,
  labelId,
  value,
  onChange,
  error,
  words,
  hideLabel,
}: Omit<BoxProps, 'hint'> & { words?: ReactNode }) {
  return (
    <Box name={name}>
      <Field
        label={<Localized id={labelId} />}
        error={error}
        hint={words}
        hideLabel={hideLabel === true}
      >
        {(props) => (
          <MoneyInput
            {...props}
            value={value}
            onChange={(text) => {
              onChange(name, text);
            }}
          />
        )}
      </Field>
    </Box>
  );
}

/** A quantity or a weight as typed (a simple sum such as `20+25` is read by the backend, PRD FR-7.48). */
export function QtyBox({ name, labelId, value, onChange, error, hint, hideLabel }: BoxProps) {
  return (
    <Box name={name}>
      <Field
        label={<Localized id={labelId} />}
        error={error}
        hint={hint}
        hideLabel={hideLabel === true}
      >
        {(props) => (
          <QtyInput
            {...props}
            value={value}
            onChange={(text) => {
              onChange(name, text);
            }}
          />
        )}
      </Field>
    </Box>
  );
}

/** A day. The card holds `YYYY-MM-DD`; the box shows and takes `DD-MM-YYYY` and its shortcuts (PRD FR-7.19). */
export function DateBox({ name, labelId, value, onChange, error }: Omit<BoxProps, 'hint'>) {
  return (
    <Box name={name}>
      <Field label={<Localized id={labelId} />} error={error}>
        {(props) => (
          <DateInput
            {...props}
            value={dateShown(value)}
            onChange={(text) => {
              onChange(name, text);
            }}
          />
        )}
      </Field>
    </Box>
  );
}

export function TickBox({
  name,
  labelId,
  checked,
  onChange,
}: Omit<BoxProps, 'error' | 'hint' | 'value'> & { checked: boolean }) {
  return (
    <Box name={name}>
      <Checkbox
        checked={checked}
        onChange={(checked) => {
          onChange(name, checked ? 'true' : 'false');
        }}
        label={<Localized id={labelId} />}
      />
    </Box>
  );
}

/** The account a card key names, read from the backend. Undefined while it loads or when the key is empty. */
export function useAccountRow(text: string): AccountRow | undefined {
  const id = recordIdOf(text);
  const found = useQuery({
    queryKey: ['assistant-draft', 'account', id],
    queryFn: () => accountsGet(id ?? 0),
    enabled: id !== null,
  });
  return id === null ? undefined : found.data;
}

/** The party of a voucher: the shared account picker, with the same short codes and smart search as the screens. */
export function PartyBox({
  name,
  labelId,
  scope,
  value,
  onChange,
  error,
  includeDead = false,
  hideLabel,
}: Omit<BoxProps, 'hint'> & { scope: AccountScope; includeDead?: boolean }) {
  const row = useAccountRow(value);
  const id = recordIdOf(value);
  // What the Owner just picked shows at once, before the row of the backend is read.
  const [picked, setPicked] = useState<{ id: number; value: PickerValue } | null>(null);
  const shown =
    row === undefined ? (picked !== null && picked.id === id ? picked.value : null) : pickedOf(row);
  return (
    <Box name={name}>
      <Field label={<Localized id={labelId} />} error={error} hideLabel={hideLabel === true}>
        {(props) => (
          <AccountPicker
            {...props}
            // A new key for each side: the picker starts from its own list when the scope changes.
            key={scope}
            scope={scope}
            showCard={false}
            includeDead={includeDead}
            value={shown}
            onChange={(hit) => {
              if (hit === null) {
                setPicked(null);
                onChange(name, '');
                return;
              }
              setPicked({ id: hit.id, value: pickedOf(hit) });
              onChange(name, recordKey('a', hit.id));
            }}
          />
        )}
      </Field>
    </Box>
  );
}

/**
 * The letter of the key of each master record, as the backend takes it (`h12` is an expense head). It must be exactly the
 * engine's own letter (`record_key_ok` in the draft engine): a key with another letter is refused. Only the lists named
 * here can be picked on a card, so a new one cannot be added without its letter.
 */
const KEY_LETTERS = {
  expense_head: 'h',
  collector: 't',
  staff: 't',
  city: 'c',
  adda: 'd',
  marka: 'm',
  item: 'i',
  packing: 'p',
} as const satisfies Partial<Record<SearchScope, string>>;

/** A record of a master list (an expense head, a collector, a city): the shared master picker. */
export function MasterBox({
  name,
  labelId,
  scope,
  value,
  onChange,
  error,
  hideLabel,
}: Omit<BoxProps, 'hint'> & { scope: keyof typeof KEY_LETTERS }) {
  const id = recordIdOf(value);
  const found = useQuery({
    queryKey: ['assistant-draft', 'master', scope, id],
    queryFn: () => findMaster(scope, id ?? 0),
    enabled: id !== null,
  });
  const [picked, setPicked] = useState<{ id: number; value: PickerValue } | null>(null);
  const shown =
    found.data != null
      ? pickedOf(found.data)
      : picked !== null && picked.id === id
        ? picked.value
        : null;
  return (
    <Box name={name}>
      <Field label={<Localized id={labelId} />} error={error} hideLabel={hideLabel === true}>
        {(props) => (
          <Picker
            {...props}
            scope={scope}
            value={shown}
            onChange={(hit) => {
              if (hit === null) {
                setPicked(null);
                onChange(name, '');
                return;
              }
              setPicked({ id: hit.id, value: pickedOf(hit) });
              onChange(name, recordKey(KEY_LETTERS[scope], hit.id));
            }}
          />
        )}
      </Field>
    </Box>
  );
}

/** A partner, from the list of the active partners (as the خرچہ and سرمایہ screens choose one). */
export function PartnerBox({ name, labelId, value, onChange, error }: Omit<BoxProps, 'hint'>) {
  const language = useLanguage();
  const partners = usePartnerList();
  const id = recordIdOf(value);
  return (
    <Box name={name}>
      <Field label={<Localized id={labelId} />} error={error}>
        {(props) => (
          <Select
            {...props}
            readOnly={props.readOnly === true || partners.isPending}
            value={id === null ? undefined : String(id)}
            onChange={(chosen) => {
              onChange(name, recordKey('s', Number(chosen)));
            }}
            options={(partners.data ?? [])
              .filter((partner) => partner.is_active)
              .map((partner) => ({
                value: String(partner.id),
                label: displayName(partner, language),
              }))}
          />
        )}
      </Field>
    </Box>
  );
}

/**
 * A person or a khata of one control (the persons who can borrow, 0103; the separate khatas, 0305): the shared control
 * picker the entry screens use. The record is kept as its account key (`a20`). `F4` to add one is not offered on the
 * card: a name that is nowhere is added by its own card (plan 113 X1).
 */
export function ControlBox({
  name,
  labelId,
  controlCode,
  value,
  onChange,
  error,
  includeDead = false,
}: Omit<BoxProps, 'hint'> & { controlCode: string; includeDead?: boolean }) {
  const row = useAccountRow(value);
  const id = recordIdOf(value);
  const [picked, setPicked] = useState<{ id: number; value: PickerValue } | null>(null);
  const shown =
    row === undefined ? (picked !== null && picked.id === id ? picked.value : null) : pickedOf(row);
  return (
    <Box name={name}>
      <Field label={<Localized id={labelId} />} error={error}>
        {(props) => (
          <ControlAccountPicker
            {...props}
            controlCode={controlCode}
            showCard={false}
            includeDead={includeDead}
            value={shown}
            onChange={(hit) => {
              if (hit === null) {
                setPicked(null);
                onChange(name, '');
                return;
              }
              setPicked({ id: hit.id, value: pickedOf(hit) });
              onChange(name, recordKey('a', hit.id));
            }}
          />
        )}
      </Field>
    </Box>
  );
}

/** One choice of a fixed list: the value the backend stores and the Fluent id of its words. */
export interface ChoiceOption {
  value: string;
  labelId: string;
}

/** A choice from a short fixed list (cash or salary, a side): the shared select. The card holds the value. */
export function ChoiceBox({
  name,
  labelId,
  value,
  onChange,
  error,
  options,
  hideLabel,
}: Omit<BoxProps, 'hint'> & { options: readonly ChoiceOption[] }) {
  return (
    <Box name={name}>
      <Field label={<Localized id={labelId} />} error={error} hideLabel={hideLabel === true}>
        {(props) => (
          <Select
            {...props}
            value={options.some((option) => option.value === value) ? value : undefined}
            onChange={(chosen) => {
              onChange(name, chosen);
            }}
            options={options.map((option) => ({
              value: option.value,
              label: <Localized id={option.labelId} />,
            }))}
          />
        )}
      </Field>
    </Box>
  );
}

/**
 * A lot of our shop with goods left (a پھل from our shop, PRD FR-16.11): the screen's own lot picker. The card keeps it as
 * `l<id>`; the lot is found again in the list of lots with goods left, so a lot the backend named shows its name. A lot that
 * has no goods left any more is not in that list, and the box then shows nothing (the backend refuses it on save).
 */
export function LotBox({ name, labelId, value, onChange, error }: Omit<BoxProps, 'hint'>) {
  const id = recordIdOf(value);
  const lots = useQuery({
    queryKey: ['assistant-draft', 'fruit-lots'],
    queryFn: () => fruitLots({ search: null, offset: 0, limit: LOT_LIST_LIMIT }),
    enabled: id !== null,
  });
  const [picked, setPicked] = useState<{ id: number; hit: LotHit } | null>(null);
  const found = lots.data?.rows.find((row) => row.lot_id === id);
  const shown: LotHit | null =
    found !== undefined ? lotHitOf(found) : picked !== null && picked.id === id ? picked.hit : null;
  return (
    <Box name={name}>
      <Field label={<Localized id={labelId} />} error={error}>
        {(props) => (
          <PickerBase<LotHit>
            {...props}
            source={LOT_SOURCE}
            value={shown}
            onChange={(hit) => {
              if (hit === null) {
                setPicked(null);
                onChange(name, '');
                return;
              }
              setPicked({ id: hit.id, hit });
              onChange(name, recordKey('l', hit.id));
            }}
            renderEnd={(hit) => (
              <Localized id="fruit-lot-left" vars={{ remaining: String(hit.row.balance) }}>
                <span className="type-body text-ink-muted" />
              </Localized>
            )}
          />
        )}
      </Field>
    </Box>
  );
}
