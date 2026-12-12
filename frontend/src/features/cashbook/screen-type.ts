// The types of the three entry screens of the روکڑ area and the addresses that choose them (PRD
// FR-7.67). Kept apart from the screens so the router can read the address without loading a
// screen (Code Standards F36). A type is the voucher type of the entry it makes, so one word names
// the type list, the number series (`vouchers-number-<type>`) and the posting.

import { partyOfAddress } from '../../shared/accounts/address-party';
import { parseEntryFill, type EntryFill } from '../../shared/navigation';
import type { PickerValue } from '../../shared/ui';

/** The types in the type list of the خرچہ screen, in the order of the list (PRD 16.2). */
export type ExpenseType = 'shop_expense' | 'personal_expense' | 'personal_return';
/** The types of the ادھار رقم screen: money lent, and money returned (PRD 16.5). */
export type LentType = 'money_lent' | 'money_lent_return';
/** The types of the الگ کھاتہ screen: paid out (minus) and received (plus) (PRD 16.6). */
export type KhataType = 'khata_out' | 'khata_in';

export const EXPENSE_TYPES: readonly ExpenseType[] = [
  'shop_expense',
  'personal_expense',
  'personal_return',
];
export const LENT_TYPES: readonly LentType[] = ['money_lent', 'money_lent_return'];
export const KHATA_TYPES: readonly KhataType[] = ['khata_out', 'khata_in'];

function pick<T extends string>(types: readonly T[], value: unknown): T | null {
  return types.find((type) => type === value) ?? null;
}

/**
 * The address of an entry screen is `/rokar/expense?type=personal_expense`. A value that is not
 * one of the screen's types is left out, and the screen starts with its first type.
 */
export interface TypeSearch<T extends string> extends EntryFill {
  type?: T;
  /** A saved entry open for edit (`?id=12`, plan 44, PRD FR-7.70). */
  id?: number;
  /**
   * The person, khata or partner a new entry starts with, as a whole picker value (plan 49, PRD
   * FR-7.79). Every amount stays empty and nothing is saved by it.
   */
  party?: PickerValue;
  /**
   * The expense head a new entry starts with, as a whole picker value, and the other boxes the assistant's "مکمل فارم"
   * fills (plan 114 U2): the amount, the day, the reason and so on, as text. Nothing is saved by it.
   */
  head?: PickerValue;
}

/** A whole positive number of the address, or null. */
function idOf(value: unknown): number | null {
  const id = Number(value);
  return Number.isSafeInteger(id) && id > 0 ? id : null;
}

function parser<T extends string>(types: readonly T[]) {
  return (search: Record<string, unknown>): TypeSearch<T> => {
    const type = pick(types, search['type']);
    const id = idOf(search['id']);
    const party = partyOfAddress(search['party']);
    const head = partyOfAddress(search['head']);
    return {
      ...(type === null ? {} : { type }),
      ...(id === null ? {} : { id }),
      ...(party === undefined ? {} : { party }),
      ...(head === undefined ? {} : { head }),
      ...parseEntryFill(search),
    };
  };
}

export const parseExpenseSearch = parser(EXPENSE_TYPES);
export const parseLentSearch = parser(LENT_TYPES);
export const parseKhataSearch = parser(KHATA_TYPES);

/** The address of the جنرل screen: `/rokar/general?id=12` opens a saved journal for edit (plan 44). */
export function parseGeneralSearch(search: Record<string, unknown>): EntryFill & {
  id?: number;
  party?: PickerValue;
} {
  const id = idOf(search['id']);
  const party = partyOfAddress(search['party']);
  return {
    ...(id === null ? {} : { id }),
    ...(party === undefined ? {} : { party }),
    ...parseEntryFill(search),
  };
}
