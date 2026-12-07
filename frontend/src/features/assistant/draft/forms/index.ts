// The small forms of the entry card (plan 113 T3). The card shell asks `draftFormFor` for the form of a card's action
// and draws it; the props are in `types.ts`. Phase A: وصولی, ادائیگی, پیشگی, the three خرچہ types, a new seller or buyer, سرمایہ. Phase B: ادھار رقم دی and واپسی,
// الگ کھاتہ رقم دی and آئی, a payable khata's ادائیگی.

import type { ComponentType } from 'react';
import type { DraftAction } from '../../../../bindings/DraftAction';
import { AccountCardForm } from './AccountCardForm';
import { ArrivalCardForm } from './ArrivalCardForm';
import { GardenCardForm } from './GardenCardForm';
import { GardenCloseCardForm } from './GardenCloseCardForm';
import { GardenEntryCardForm } from './GardenEntryCardForm';
import { PurchaseCardForm } from './PurchaseCardForm';
import { TripCardForm } from './TripCardForm';
import { TripCostCardForm } from './TripCostCardForm';
import { TripSaleCardForm } from './TripSaleCardForm';
import { TripWriteOffCardForm } from './TripWriteOffCardForm';
import { CapitalCardForm } from './CapitalCardForm';
import { ExpenseCardForm } from './ExpenseCardForm';
import { GeneralCardForm } from './GeneralCardForm';
import { FruitCardForm } from './FruitCardForm';
import { MasterCardForm } from './MasterCardForm';
import { RuleCardForm } from './RuleCardForm';
import { KhataCardForm, PayableKhataCardForm } from './KhataCardForm';
import { LentCardForm } from './LentCardForm';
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
  personal_expense: ExpenseCardForm,
  personal_return: ExpenseCardForm,
  account: AccountCardForm,
  money_lent: LentCardForm,
  money_lent_return: LentCardForm,
  khata_out: KhataCardForm,
  khata_in: KhataCardForm,
  payable_khata_payment: PayableKhataCardForm,
  general: GeneralCardForm,
  commission_rule: RuleCardForm,
  fruit: FruitCardForm,
  money_lent_person: MasterCardForm,
  khata: MasterCardForm,
  item: MasterCardForm,
  packing: MasterCardForm,
  city: MasterCardForm,
  store: MasterCardForm,
  expense_head: MasterCardForm,
  adda: MasterCardForm,
  marka: MasterCardForm,
  narration: MasterCardForm,
  staff: MasterCardForm,
  agent_shop: MasterCardForm,
  capital_in: CapitalCardForm,
  capital_out: CapitalCardForm,
  // Phase C: باغات and مارکیٹ سفر (plan 113 Sections 13.4 and 13.5).
  garden_new: GardenCardForm,
  garden_installment: GardenEntryCardForm,
  garden_cost: GardenEntryCardForm,
  garden_other_sale: GardenEntryCardForm,
  garden_arrival: ArrivalCardForm,
  garden_close: GardenCloseCardForm,
  trip_new: TripCardForm,
  trip_purchase: PurchaseCardForm,
  trip_cost: TripCostCardForm,
  trip_other_sale: TripSaleCardForm,
  trip_write_off: TripWriteOffCardForm,
};

/** The form of an action, or null when its form is not built yet (the card then offers the full screen only). */
export function draftFormFor(action: DraftAction): ComponentType<DraftFormProps> | null {
  return DRAFT_FORMS[action] ?? null;
}
