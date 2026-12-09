// The edit cards of the garden and market trip entries (plan 113 D5). Closing a garden and writing a trip's goods off
// have no edit card: they are undone on their screens.

import type { ComponentType } from 'react';
import type { DraftAction } from '../../../../../bindings/DraftAction';
import type { DraftFormProps } from '../../forms/types';
import { GardenEntryEdit, TripCostEdit, TripSaleEdit } from './entries';
import { ArrivalEdit, PurchaseEdit } from './goods';
import { GardenHeaderEdit, TripHeaderEdit } from './headers';

export const VENTURE_EDIT_FORMS: Readonly<
  Partial<Record<DraftAction, ComponentType<DraftFormProps>>>
> = {
  garden_new: GardenHeaderEdit,
  garden_installment: GardenEntryEdit,
  garden_cost: GardenEntryEdit,
  garden_other_sale: GardenEntryEdit,
  garden_arrival: ArrivalEdit,
  trip_new: TripHeaderEdit,
  trip_purchase: PurchaseEdit,
  trip_cost: TripCostEdit,
  trip_other_sale: TripSaleEdit,
};
