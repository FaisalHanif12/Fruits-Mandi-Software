// The partners' money taken as something to print in full (plan 112, PRD FR-19.10, FR-16.2, B31): the
// same partner, tick and order as the list on screen, with other days when the user chooses them. The
// backend reads every row and its totals; paging is not sent.

import type { Language } from '../../bindings/Language';
import type { PartnerTakesInput } from '../../bindings/PartnerTakesInput';
import type { SortInput } from '../../bindings/SortInput';
import type { PeriodRange } from '../../shared/format';
import type { ListPrintSource } from '../vouchers';
import { partnerTakesPrint, partnerTakesPrintData } from './api';

export function partnerTakesSource(
  titleId: string,
  filter: Pick<PartnerTakesInput, 'partner_id' | 'show_finished'>,
  range: PeriodRange,
  sort: SortInput | null,
): ListPrintSource {
  const sheetOf = (days: PeriodRange, language: Language) => ({
    list: {
      ...filter,
      from: days.from,
      to: days.to,
      sort,
      offset: 0,
      limit: 0,
      group_by_month: false,
    },
    language,
    paper: null,
  });
  return {
    titleId,
    range,
    scope: ['takes', filter, sort],
    read: (days, language) => partnerTakesPrintData(sheetOf(days, language)),
    send: (days, language, to, copies) =>
      partnerTakesPrint({ sheet: sheetOf(days, language), to, copies }),
  };
}
