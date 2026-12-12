// The public face of the vouchers module (Tech Stack 5.3). Other modules import only from here.
// The receipt and payment screens of D3 and D4 reuse the same payment fields and number series.
// The entry screens of the روکڑ area (plan 17) ask the same preview command and read the same
// list of vouchers.
export { vouchersPreview, vouchersSave } from './api';
export { VOUCHERS_KEY, useEditVoucher, useVoucherEditable, useVouchersList } from './hooks';
export { vouchersEditPreview } from './api';
export type { VoucherEditable } from '../../bindings/VoucherEditable';
export { voucherNumberText } from './list-columns';
export { usePrintVoucher } from './print/usePrintVoucherAfterSave';
// The print box of the lists of the cash book area (plan 112, PRD FR-19.10).
export { ListPrintButton, useListPrintBox } from './print/ListPrintButton';
export type { ListPrintSource, SelectedEntryPrint } from './print/list-print';
export { voucherListSource } from './print/voucher-list-source';
// The hidden print window reads the same sheet (app/print-kinds).
export { vouchersListPrintData } from './api';
export { SavedVoucherView } from './components/SavedVoucherView';
export type { VoucherEntry, VoucherPreview, VoucherRow, VoucherSaved, VoucherType } from './types';
// The entry card of the question panel (plan 113) builds a voucher from what the Owner typed and checks and
// saves it with these, the screen's own functions.
export {
  build as buildVoucher,
  entryOf as voucherEntryOf,
  newDraft as newVoucherDraft,
} from './draft';
export type { VoucherDraft } from './types';
export type { ScreenType as VoucherScreenType } from './screen-type';
