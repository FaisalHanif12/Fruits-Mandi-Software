// The backend's REAL answers for plan 112 (PRD FR-19.12): a day slip that names each entry of the day. A
// buyer's day with only a پیشگی (no goods), a buyer's sale day paid on the spot and by a وصولی, and a
// seller's day with an ادائیگی and a پیشگی, as the screen page (`reports_run`) and as the print data in
// Urdu and English (`reports_print_data`). The real engine wrote them in its own test
// (`backend/crates/services/tests/fixtures`); they are copied here by
// `scripts/copy-backend-fixtures.mjs report_r35_slip_`, never edited. Money in them is paisa, as on the
// wire. A reader takes `unknown`, because the money in a binding is a branded type that a plain number is not.

import type { ReportPage } from '../../src/bindings/ReportPage';
import type { ReportPrintData } from '../../src/bindings/ReportPrintData';
import pesghiPage from '../fixtures/report_r35_slip_buyer_pesghi_only.json';
import pesghiPrintEn from '../fixtures/report_r35_slip_buyer_pesghi_only_print_en.json';
import pesghiPrintUr from '../fixtures/report_r35_slip_buyer_pesghi_only_print_ur.json';
import spotPrintEn from '../fixtures/report_r35_slip_buyer_spot_and_receipt_print_en.json';
import spotPrintUr from '../fixtures/report_r35_slip_buyer_spot_and_receipt_print_ur.json';
import sellerPrintEn from '../fixtures/report_r35_slip_seller_payment_and_advance_print_en.json';
import sellerPrintUr from '../fixtures/report_r35_slip_seller_payment_and_advance_print_ur.json';

const readPage = (value: unknown) => value as ReportPage;
const readPrint = (value: unknown) => value as ReportPrintData;

/** A buyer's day with only a پیشگی of 200,000: no goods, no sale lines. */
export const SLIP_PESGHI_ONLY = readPage(pesghiPage);
export const PRINT_PESGHI_ONLY_UR = readPrint(pesghiPrintUr);
export const PRINT_PESGHI_ONLY_EN = readPrint(pesghiPrintEn);

/** A sale day: 48,100 billed, 10,000 on the spot and a وصولی of 5,000. */
export const PRINT_SPOT_AND_RECEIPT_UR = readPrint(spotPrintUr);
export const PRINT_SPOT_AND_RECEIPT_EN = readPrint(spotPrintEn);

/** A seller's day: 5,000 cash with the lots, an ادائیگی of 4,316 and a پیشگی of 2,000. */
export const PRINT_SELLER_ENTRIES_UR = readPrint(sellerPrintUr);
export const PRINT_SELLER_ENTRIES_EN = readPrint(sellerPrintEn);
