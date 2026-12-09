// The public face of the trips module (Tech Stack 5.3). Other modules import only from here. The
// screens are opened by the router (lazy routes, Code Standards F36), so the pages are not
// exported here. The dashboard tile مارکیٹ سفر (D5) reads `useTripsSummary`.
export { useAllTrips, useTripsList, useTripsSummary } from './hooks';
export type { TripRow, TripsSummary } from './types';
export type { TripOpenType } from './screen-type';
// What the entry card of the question panel calls (plan 113 T5): the screens' own commands.
export {
  tripsCostPreview,
  tripsCostSave,
  tripsCreate,
  tripsDefaults,
  tripsGet,
  tripsList,
  tripsOtherSalePreview,
  tripsOtherSaleSave,
} from './api';
export { readAgainAfterTrip } from './hooks';
export {
  COST_FIELD_PATHS,
  SALE_FIELD_PATHS,
  TRIP_FIELD_PATHS,
  buildEntryCost,
  buildEntrySale,
  buildTrip,
} from './draft';
export { CostNumbersCard } from './components/CostNumbersCard';
export { OtherSaleNumbersCard } from './components/OtherSaleNumbersCard';
export { draftOfEntry, tripHeaderInput } from './edit-seed';
export { tripsCostEditPreview, tripsHeaderEditPreview, tripsOtherSaleEditPreview } from './api';
