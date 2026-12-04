// What the print box of a روکڑ list works with (plan 112, PRD FR-19.10, FR-19.3): the list on screen as
// something that can be read in full and sent to the printer, and the one entry that has focus. The
// list's own module says how to read it; the box knows nothing about vouchers or partner money.

import type { Language } from '../../../bindings/Language';
import type { PrintOutcome } from '../../../bindings/PrintOutcome';
import type { PrintTo } from '../../../bindings/PrintTo';
import type { TablePrintData } from '../../../bindings/TablePrintData';
import type { PeriodRange } from '../../../shared/format';
import type { VoucherPrintTarget } from './VoucherSlipPanel';

/** The list on screen, as the box prints it: every row of the days given, never one page of it. */
export interface ListPrintSource {
  /** The Fluent message ID of the list's name, for the title of the box. */
  titleId: string;
  /** The days of the window on screen, `DD-MM-YYYY`. */
  range: PeriodRange;
  /** Names what is printed (the list and its filters, without the days), for the preview's cache. */
  scope: readonly unknown[];
  /** Every row of the days given, in the print language, with the backend's totals. */
  read: (range: PeriodRange, language: Language) => Promise<TablePrintData>;
  /** Sends that list to the printer or to a PDF file. */
  send: (
    range: PeriodRange,
    language: Language,
    to: PrintTo,
    copies: string | null,
  ) => Promise<PrintOutcome>;
}

/** The entry of the list that can be printed alone. */
export interface SelectedEntryPrint extends VoucherPrintTarget {
  /** True on the voucher screen: its box keeps the "print after save" tick. */
  afterSaveTick: boolean;
}

/** An open box: the entry that was chosen when it opened, or null when none was. */
export interface ListPrintRequest {
  selected: SelectedEntryPrint | null;
}
