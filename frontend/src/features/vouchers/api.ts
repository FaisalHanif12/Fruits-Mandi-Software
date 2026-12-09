// Typed wrappers around the voucher commands (plans 10 and 15; module `vouchers`, Tech Stack 5.2).
// Components never call invoke() (Code Standards F4). The only file that knows the wire shape.

import { callCommand, originArg, type Origin } from '../../shared/api';
import type { VoucherCancelRequest } from '../../bindings/VoucherCancelRequest';
import type { CancelSecrets } from '../../shared/ui';
import type { VoucherEditable } from '../../bindings/VoucherEditable';
import type { EditPreview } from '../../bindings/EditPreview';
import type { Link } from '../../bindings/Link';
import type { AdvancesInfo } from '../../bindings/AdvancesInfo';
import type { CollectionList } from '../../bindings/CollectionList';
import type { CollectionListInput } from '../../bindings/CollectionListInput';
import type { OpenBills } from '../../bindings/OpenBills';
import type { OpenBillsInput } from '../../bindings/OpenBillsInput';
import type { OpenPayables } from '../../bindings/OpenPayables';
import type { OpenPayablesInput } from '../../bindings/OpenPayablesInput';
import type { ReceiptInput } from '../../bindings/ReceiptInput';
import type { ReceiptsSaved } from '../../bindings/ReceiptsSaved';
import type { VouchersList } from '../../bindings/VouchersList';
import type { VouchersListInput } from '../../bindings/VouchersListInput';
import type { PrintOutcome } from '../../bindings/PrintOutcome';
import type { PrintVouchersListInput } from '../../bindings/PrintVouchersListInput';
import type { TablePrintData } from '../../bindings/TablePrintData';
import type { VouchersListPrintInput } from '../../bindings/VouchersListPrintInput';
import type { VouchersPreviewRequest } from '../../bindings/VouchersPreviewRequest';
import type { BuiltVoucher } from './draft';
import type {
  VoucherCancelled,
  VoucherEntry,
  VoucherPreview,
  VoucherRow,
  VoucherSaved,
} from './types';

/**
 * Checks an entry and says what saving it would do: the balance before and after, the bills a
 * receipt settles, the payable, the warnings and the cash after (PRD FR-7.58, FR-7.59, FR-6.7).
 * Saves nothing (the same function as the save, Code Standards B5). `replacing` is the voucher an
 * edit would take back first.
 */
export function vouchersPreview(
  entry: VoucherEntry,
  replacing: number | null,
  link: Link | null = null,
): Promise<VoucherPreview> {
  // `link` is what the person's loans would be linked to, as typed on the form of a NEW loan, so the preview
  // shows what the save will post for each partner (PRD FR-16.13). Every other caller sends null.
  const input: VouchersPreviewRequest = { entry, replacing_voucher_id: replacing, link };
  return callCommand<VoucherPreview>('vouchers_preview', { input });
}

/** Saves one voucher: one posting event and one transaction (PRD 15.2 to 15.4, NFR-SPD-9). */
export function vouchersSave(built: BuiltVoucher, origin?: Origin): Promise<VoucherSaved> {
  // `origin` is set only by an entry card of the question panel (plan 113); a screen leaves it out.
  const extra = originArg(origin);
  switch (built.type) {
    case 'receipt':
      return callCommand<VoucherSaved>('vouchers_save_receipt', { input: built.input, ...extra });
    case 'payment':
      return callCommand<VoucherSaved>('vouchers_save_payment', { input: built.input, ...extra });
    case 'advance':
      return callCommand<VoucherSaved>('vouchers_save_advance', { input: built.input, ...extra });
  }
}

/**
 * Edits a saved voucher while its day is open (PRD FR-15.3): the old posting is reversed and the
 * new one posted in one transaction. `version` is the one read with the voucher.
 */
export function vouchersEdit(
  input: {
    id: number;
    version: number;
    entry: VoucherEntry;
    /** Why it is changed. A وصولی, ادائیگی or پیشگی always needs it (PRD FR-15.3, plan 92); the others when not of today. */
    reason: string;
    /**
     * The Owner's sign, as typed. A وصولی, ادائیگی or پیشگی needs it (PRD FR-15.3, FR-21.4, plan 92); it may be empty only
     * when the day was reopened to fix this entry, which took the sign already. The other kinds of voucher leave it out.
     */
    sign?: string;
    confirm: boolean;
  },
  /** Set only by an entry card of the question panel (plan 113 Section 17). */
  origin?: Origin,
): Promise<VoucherSaved> {
  return callCommand<VoucherSaved>('vouchers_edit', {
    input: {
      id: input.id,
      version: input.version,
      entry: input.entry,
      reason: input.reason,
      ...(input.sign === undefined ? {} : { sign: input.sign }),
      confirm_cash_below_zero: input.confirm,
    },
    ...originArg(origin),
  });
}

/** The changes of an edit and their effect on balances, cash and partners (plan 44, FR-7.70). */
export function vouchersEditPreview(input: {
  id: number;
  version: number;
  entry: VoucherEntry;
  reason: string;
}): Promise<EditPreview> {
  return callCommand<EditPreview>('vouchers_edit_preview', {
    input: {
      id: input.id,
      version: input.version,
      entry: input.entry,
      reason: input.reason,
      confirm_cash_below_zero: false,
    },
  });
}

/**
 * A saved voucher as the typed entry that an edit sends back (plan 44, PRD FR-7.70): for every kind
 * of voucher, with its row, its version and its flags. A cancelled voucher is refused.
 */
export function vouchersOpenForEdit(id: number): Promise<VoucherEditable> {
  return callCommand<VoucherEditable>('vouchers_open_for_edit', { input: { id } });
}

/**
 * Cancels a saved voucher with a reason, by reversal (PRD FR-15.3). It carries the Owner's sign and the
 * partner code, which the backend checks first (PRD FR-7.93).
 */
export function vouchersCancel(
  input: CancelSecrets & { id: number; version: number; confirm: boolean },
): Promise<VoucherCancelled> {
  const request: VoucherCancelRequest = {
    id: input.id,
    version: input.version,
    reason: input.reason,
    sign: input.sign,
    partner_code: input.partner_code,
    confirm_cash_below_zero: input.confirm,
  };
  return callCommand<VoucherCancelled>('vouchers_cancel', { input: request });
}

/** One saved voucher, with its version and whether it can still be edited. */
export function vouchersGet(id: number): Promise<VoucherRow> {
  return callCommand<VoucherRow>('vouchers_get', { input: { id } });
}

/** The vouchers of a kind in a date range, newest first (the list under the form). */
export function vouchersList(input: VouchersListInput): Promise<VouchersList> {
  return callCommand<VouchersList>('vouchers_list', { input });
}

/**
 * Every row of a list of vouchers as it prints, with the totals over the whole filter, written by the
 * backend in the print language (plan 112, PRD FR-19.10, B31). Read only.
 */
export function vouchersListPrintData(input: VouchersListPrintInput): Promise<TablePrintData> {
  return callCommand<TablePrintData>('vouchers_list_print_data', { input });
}

/** Sends that list to the printer or to a PDF file. */
export function vouchersPrintList(input: PrintVouchersListInput): Promise<PrintOutcome> {
  return callCommand<PrintOutcome>('vouchers_print_list', { input });
}

/** A buyer's open bills, oldest first (PRD FR-7.58). Read only. */
export function assistOpenBills(input: OpenBillsInput): Promise<OpenBills> {
  // Without an offset and a limit the backend sends the first page, the oldest 200 (plan 76 point 8).
  return callCommand<OpenBills>('assist_open_bills', { input });
}

/** A seller's payable postings, oldest first, with the advance already adjusted (FR-7.59). */
export function assistOpenPayables(input: OpenPayablesInput): Promise<OpenPayables> {
  return callCommand<OpenPayables>('assist_open_payables', { input });
}

/** A seller's open advances and his last one, for his card (PRD FR-7.60). Read only. */
export function assistAdvances(sellerId: number): Promise<AdvancesInfo> {
  return callCommand<AdvancesInfo>('assist_advances', { input: { seller_id: sellerId } });
}

/** The اگراہی فہرست of a day: the buyers planned for it, by collector and city (FR-15.6, FR-7.61). */
export function assistCollectionList(input: CollectionListInput): Promise<CollectionList> {
  return callCommand<CollectionList>('assist_collection_list', { input });
}

/**
 * Saves the receipts of the collection round, each as its own posting event. A row with no amount
 * is skipped. The answer has one result for each row, with its problems (PRD FR-7.61, FR-15.1).
 */
export function vouchersSaveReceiptsBatch(rows: readonly ReceiptInput[]): Promise<ReceiptsSaved> {
  return callCommand<ReceiptsSaved>('vouchers_save_receipts_batch', { input: { rows } });
}
