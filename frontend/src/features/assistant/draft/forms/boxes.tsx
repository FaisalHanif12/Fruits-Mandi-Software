// The boxes of the entry card (plan 113 Section 7.2). Each is the shared component the screen itself uses (Code
// Standards F7, F40, F41): the account picker, the master picker, the partner list, the date, the money and the text
// box. A box is controlled by the card: its text comes from `card.fields`, and a change goes to the shell as
// `onChange(key, text)`. A record is kept in the card as its key (`a20`), so a language switch redraws its name.

import { Localized } from '@fluent/react';
import { useQuery } from '@tanstack/react-query';
import { useState, type ReactNode } from 'react';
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
  DateInput,
  Field,
  FreeTextInput,
  MoneyInput,
  Picker,
  Select,
  type PickerValue,
} from '../../../../shared/ui';
import { dateShown, recordIdOf, recordKey } from './fields';

/** What every box takes: the key of the field, its label, its text, and what the backend refused at it. */
interface BoxProps {
  name: string;
  /** The Fluent id of the label. */
  labelId: string;
  value: string;
  onChange: (key: string, text: string) => void;
  error?: ReactNode;
  hint?: ReactNode;
}

/** A box in its own element, so the form can put the cursor on it by its key. */
function Box({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className="min-w-0" data-box={name}>
      {children}
    </div>
  );
}

export function TextBox({ name, labelId, value, onChange, error, hint }: BoxProps) {
  return (
    <Box name={name}>
      <Field label={<Localized id={labelId} />} error={error} hint={hint}>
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
}: Omit<BoxProps, 'hint'> & { words?: ReactNode }) {
  return (
    <Box name={name}>
      <Field label={<Localized id={labelId} />} error={error} hint={words}>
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
}: Omit<BoxProps, 'hint'> & { scope: AccountScope; includeDead?: boolean }) {
  const row = useAccountRow(value);
  const id = recordIdOf(value);
  // What the Owner just picked shows at once, before the row of the backend is read.
  const [picked, setPicked] = useState<{ id: number; value: PickerValue } | null>(null);
  const shown =
    row === undefined ? (picked !== null && picked.id === id ? picked.value : null) : pickedOf(row);
  return (
    <Box name={name}>
      <Field label={<Localized id={labelId} />} error={error}>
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

/** The letters of the key of a master record, as the backend writes it (`eh12` is an expense head). */
const KEY_LETTERS: Partial<Record<SearchScope, string>> = {
  expense_head: 'eh',
  collector: 'st',
  staff: 'st',
  city: 'ct',
};

/** A record of a master list (an expense head, a collector, a city): the shared master picker. */
export function MasterBox({
  name,
  labelId,
  scope,
  value,
  onChange,
  error,
}: Omit<BoxProps, 'hint'> & { scope: SearchScope }) {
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
      <Field label={<Localized id={labelId} />} error={error}>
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
              onChange(name, recordKey(KEY_LETTERS[scope] ?? 'x', hit.id));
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
