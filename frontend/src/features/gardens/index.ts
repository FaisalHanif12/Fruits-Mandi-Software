// The public face of the gardens module (Tech Stack 5.3). Other modules import only from here. The
// screens are opened by the router (lazy routes, Code Standards F36), so the pages are not
// exported here. The dashboard tile باغات reads its figures from `dashboard_get`; `useGardensSummary`
// (`gardens_summary`) stays for a screen that wants only the open gardens.
export { useGardensSummary } from './hooks';
export type { GardenRow, GardensSummary } from './types';
export type { GardenOpenType } from './screen-type';
export { arrivalNumberText } from './list-columns';
export { useOpenArrival } from './open-arrival';
export { GardenFilterSelect } from './components/GardenFilterSelect';
// What the entry card of the question panel calls (plan 113 T5): the screens' own commands and the
// text side of their forms, so the card sends what the screen would send.
export {
  gardensArrivalEntryPreview,
  gardensArrivalEntrySave,
  gardensArrivalsList,
  gardensClose,
  gardensClosePreview,
  gardensCreate,
  gardensCreatePreview,
  gardensDefaults,
  gardensEntryPreview,
  gardensEntrySave,
  gardensGet,
  gardensList,
} from './api';
export { readAgainAfterGarden, useAllArrivals, useAllGardens } from './hooks';
export { ENTRY_FIELD_PATHS, GARDEN_FIELD_PATHS, buildEntry, buildGarden } from './draft';
export { GardenEntryNumbersCard } from './components/GardenEntryNumbersCard';
export { GardenPartnersCard } from './components/GardenPartnersCard';
export {
  ARRIVAL_EDIT_FIELD_PATHS,
  arrivalEditDraftOf,
  buildArrivalEdit,
  draftOfGardenEntry,
  gardenHeaderDraftOf,
} from './edit-seed';
export {
  gardensArrivalEditPreview,
  gardensArrivalGet,
  gardensEntryEditPreview,
  gardensHeaderEditPreview,
} from './api';
