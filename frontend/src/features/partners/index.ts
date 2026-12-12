// The public face of the partners module (Tech Stack 5.3). Other modules import only from here.
// The first-run wizard shows the same setup form as the setup page (NFR-INS-2).
export { PartnerSetupForm } from './components/PartnerSetupForm';
export { usePartnerSetupStore } from './setup-store';
// The running total of typed shares (the backend adds them up) and its box, for the new trip form
// (PRD FR-12.29): the shares of a trip total 100% like the firm's.
export { SharesTotal, type TotalState } from './components/SharesTotal';
export { useSharesCheck } from './hooks';
export type { ShareInput, SharesCheck } from './types';
// The list of partners, for the pickers of the entry screens (plan 17: the خرچہ screen).
export { PARTNERS_KEY, usePartnerList } from './hooks';
export type { PartnerRow } from './types';
// The partner code (plan 44, PRD FR-17.11): the door of the section, the box the shell shows, the
// change and the status, for Settings and the shell.
export { PartnerCodeFlow } from './components/PartnerCodeFlow';
export { PartnerCodeHost } from './components/PartnerCodeHost';
export { PartnerGate } from './components/PartnerGate';
export {
  PARTNER_CODE_KEY,
  useChangePartnerCode,
  useLockPartners,
  usePartnerCodeStatus,
} from './code-hooks';
export { ChangeCodeCard } from './components/ChangeCodeCard';
// Plan 78: the hidden print window of a partner's month statement reads this (app/print-kinds).
export { partnersStatementMonthPrintData } from './api';
// The entry card of the question panel (plan 113) saves a partner's capital with the screen's own functions.
export { saveCapitalIn, saveCapitalOut } from './api';
// The assistant's "مکمل فارم" opens the capital screen on the type of its entry (plan 114 U2).
export { CAPITAL_TYPES } from './screen-type';
