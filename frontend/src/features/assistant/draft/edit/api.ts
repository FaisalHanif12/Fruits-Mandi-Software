// The commands an edit card calls with its origin (plan 113 Section 17): each is the module's own, from its `api.ts`.
// This only gathers them, so the card's saves are found in one place.

export { fruitEdit as fruitEditFromCard } from '../../../fruit/api';
export { vouchersEdit as vouchersEditFromCard } from '../../../vouchers/api';
export {
  dayFixClose as dayFixCloseFromCard,
  dayFixOpen as dayFixOpenFromCard,
} from '../../../../shared/edit/api';
export {
  gardensArrivalChangeSplit as arrivalSplitFromCard,
  gardensArrivalEditSave as arrivalEditFromCard,
  gardensArrivalSetSellDate as arrivalSellDateFromCard,
  gardensEntryEditSave as gardenEntryEditFromCard,
  gardensHeaderEditSave as gardenHeaderEditFromCard,
} from '../../../gardens/api';
export {
  purchasesChangeSplit as purchaseSplitFromCard,
  purchasesEditSave as purchaseEditFromCard,
  purchasesSetSellDate as purchaseSellDateFromCard,
} from '../../../purchases/api';
export {
  tripsCostEditSave as tripCostEditFromCard,
  tripsHeaderEditSave as tripHeaderEditFromCard,
  tripsOtherSaleEditSave as tripSaleEditFromCard,
} from '../../../trips/api';
