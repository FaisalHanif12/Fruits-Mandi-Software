// The small forms of the entry card (plan 113 T3). The card shell asks `draftFormFor` for the form of a card's action
// and draws it; the props are in `types.ts`. Phase A: وصولی, ادائیگی, پیشگی, دکان خرچہ, a new seller or buyer, سرمایہ.

import type { ComponentType } from 'react';
import type { DraftAction } from '../../../../bindings/DraftAction';
import { AccountCardForm } from './AccountCardForm';
import { CapitalCardForm } from './CapitalCardForm';
import { ExpenseCardForm } from './ExpenseCardForm';
import type { DraftFormProps } from './types';
import { VoucherCardForm } from './VoucherCardForm';

export { DraftNotSaved } from './types';
export type { DraftFormProps, DraftFormState, DraftSaved, DraftSaveFn } from './types';

/** The one table of the forms. The shell reads it through `draftFormFor` (and the card, which draws a form, straight from it). */
export const DRAFT_FORMS: Partial<Record<DraftAction, ComponentType<DraftFormProps>>> = {
  receipt: VoucherCardForm,
  payment: VoucherCardForm,
  advance: VoucherCardForm,
  shop_expense: ExpenseCardForm,
  account: AccountCardForm,
  capital_in: CapitalCardForm,
  capital_out: CapitalCardForm,
};

/** The form of an action, or null when its form is not built yet (the card then offers the full screen only). */
export function draftFormFor(action: DraftAction): ComponentType<DraftFormProps> | null {
  return DRAFT_FORMS[action] ?? null;
}
