// The typed wrappers of the روزنامچہ commands (plan 103, PRD FR-19.18). Components never call
// invoke() (Code Standards F4). Reads only: the print writes nothing but its audit row.

import type { PrintOutcome } from '../../bindings/PrintOutcome';
import { callCommand } from '../../shared/api';
import type {
  PrintRoznamchaInput,
  RoznamchaDay,
  RoznamchaDayInput,
  RoznamchaPrintData,
  RoznamchaPrintInput,
} from './types';

/** One day of the day book: its cash, its entries by type, the balance check and one page of blocks. */
export function roznamchaDay(input: RoznamchaDayInput): Promise<RoznamchaDay> {
  return callCommand<RoznamchaDay>('roznamcha_day', { input });
}

/** Every block of the day and filter, written in the print language by the backend (FR-19.3). */
export function roznamchaPrintData(input: RoznamchaPrintInput): Promise<RoznamchaPrintData> {
  return callCommand<RoznamchaPrintData>('roznamcha_print_data', { input });
}

/** Sends the day's print to the printer or to a PDF file. */
export function roznamchaPrint(input: PrintRoznamchaInput): Promise<PrintOutcome> {
  return callCommand<PrintOutcome>('roznamcha_print', { input });
}
