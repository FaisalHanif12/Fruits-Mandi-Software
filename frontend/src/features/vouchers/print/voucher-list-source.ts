// A list of vouchers as something to print in full (plan 112, PRD FR-19.10, FR-19.11, B31): the same
// filter and order the screen asks `vouchers_list` for, with other days when the user chooses them. The
// backend reads every row of it and its totals; paging is not sent. Used by the وصولی, ادائیگی and پیشگی
// list and by the lists of the روکڑ entry screens.

import type { Language } from '../../../bindings/Language';
import type { SortInput } from '../../../bindings/SortInput';
import type { VouchersListInput } from '../../../bindings/VouchersListInput';
import type { PeriodRange } from '../../../shared/format';
import { vouchersListPrintData, vouchersPrintList } from '../api';
import type { ListPrintSource } from './list-print';

export function voucherListSource(
  titleId: string,
  filter: Omit<VouchersListInput, 'offset' | 'limit' | 'sort'>,
  sort: SortInput | null,
): ListPrintSource {
  const sheetOf = (range: PeriodRange, language: Language) => ({
    list: { ...filter, from: range.from, to: range.to, sort, offset: 0, limit: 0 },
    language,
    paper: null,
  });
  return {
    titleId,
    range: { from: filter.from, to: filter.to },
    scope: ['vouchers', filter, sort],
    read: (range, language) => vouchersListPrintData(sheetOf(range, language)),
    send: (range, language, to, copies) =>
      vouchersPrintList({ sheet: sheetOf(range, language), to, copies }),
  };
}
