// A cell of a report as the words and figures of the screen (PRD 19.1, FR-19.8, FR-19.13). Every
// amount, count and date is what the backend sent; this file only writes it: money through
// `formatPaisa` (the list context's `money`), names through `displayName` (Code Standards F38), and
// the words around the goods of a ledger line from Fluent. It adds up nothing (CLAUDE.md rule 1).

import type { CollectionLine } from '../../bindings/CollectionLine';
import type { ReportArgValue } from '../../bindings/ReportArgValue';
import type { ReportCell } from '../../bindings/ReportCell';
import type { ReportDetailPart } from '../../bindings/ReportDetailPart';
import type { ReportId } from '../../bindings/ReportId';
import type { ReportMessageArg } from '../../bindings/ReportMessageArg';
import type { ReportParty } from '../../bindings/ReportParty';
import type { ReportRowKind } from '../../bindings/ReportRowKind';
import type { StatementGoodsLine } from '../../bindings/StatementGoodsLine';
import type { Language } from '../../i18n';
import { formatBps, formatGrams, gradedItem, isoToDisplayDate } from '../../shared/format';
import type { ListContext } from '../../shared/grid';
import { displayName } from '../../shared/i18n';

/**
 * A share the backend sends in hundredths of a percent (0 to 10,000) as text with two decimals and
 * the sign: 7210 is "72.10%" (PRD 18.2: percentages to two decimals). Only the digits are put
 * together as text; nothing is worked out (CLAUDE.md rule 1).
 */
export function percentText(hundredths: number): string {
  const whole = Math.trunc(hundredths / 100);
  const part = String(hundredths % 100).padStart(2, '0');
  return `${String(whole)}.${part}%`;
}

/** The Fluent message of a month's name: `report-month-1` is January (PRD 19.2: R28 by month). */
export function monthMessageId(month: number): string {
  return `report-month-${String(month)}`;
}

/** A month as its name and the year ("October 2026", "اکتوبر 2026"), the way R28 by month shows it. */
export function monthText(text: (id: string) => string, year: number, month: number): string {
  return `${text(monthMessageId(month))} ${String(year)}`;
}

/**
 * The words for a name the backend left empty on purpose (PRD 19.2): the heading of the buyers with
 * no city (R21) or no collector (R22). Shown as an empty name, they would look like a mistake. Null
 * for any other empty cell. (R8, the اڈا report, is retired in v1.34: no sale has an اڈا any more.)
 */
export function emptyNameMessageId(id: ReportId, rowKind: ReportRowKind): string | null {
  if (id === 'R21' && rowKind === 'group') return 'report-group-no-city';
  if (id === 'R22' && rowKind === 'group') return 'report-group-no-collector';
  return null;
}

/** The tag follows the name after a space ("عاشق ظفر K", PRD 10.2): `displayName` adds it, here too. */
export function nameWithTag(
  names: { name_ur: string; name_en: string },
  tag: string | null,
  language: Language,
): string {
  return displayName({ ...names, tag }, language);
}

/**
 * A party on a screen: the full code, then the name with its tag. The full code is used on a
 * screen because a short code alone can mean a seller or a buyer; a print uses the short code
 * where there is one (FR-19.13).
 */
export function partyText(party: ReportParty, language: Language, deadWord?: string): string {
  const name = `${party.code} ${nameWithTag(party, party.tag, language)}`;
  // A person in the dead amount carries the word after his name, on the day sheet R35 and in the
  // dues of the analytics (PRD FR-10.10).
  const text = party.dead === undefined || deadWord === undefined ? name : `${name} (${deadWord})`;
  // A one-time person has his phone after his name, so two people with one name are two rows
  // (PRD FR-13.5): the dash form 03XX-XXXXXXX, English digits.
  return party.phone === undefined ? text : `${text} ${party.phone}`;
}

/** The side word of a balance: بنام or جمع. A zero balance has none. */
export function sideText(cell: ReportCell, context: ListContext): string {
  if (cell.type !== 'balance' || cell.side === 'zero') return '';
  return context.text(cell.side === 'dr' ? 'report-side-dr' : 'report-side-cr');
}

/**
 * One sale line of the اگراہی sheet (R5, plan 76 point 2) in short, the way the client's own print writes it:
 * "(item qty . rate)", with the quality after the item and the rate plain. Example: a line of 20 box of
 * banana at 600 reads "(Banana 20 . 600)". The words come from the same message as the old R5 detail.
 */
export function collectionLineText(line: CollectionLine, context: ListContext): string {
  const { language, text, money } = context;
  return text('report-detail-sale-short', {
    item: gradedItem(
      text,
      displayName({ name_ur: line.item.ur, name_en: line.item.en }, language),
      line.grade,
    ),
    qty: String(line.qty),
    rate: money(line.rate_paisa, true),
  });
}

/**
 * One goods line of a party's statement (plan 109), the way R5 writes a line, "(item qty . rate)", with the rate
 * grouped: 20 box of mango at 1,000 reads "(Mango 20 . 1,000)". The item is a lot's name on a seller. Goods sold
 * by weight also show their kilos, because their rate is per kg. It comes in two parts, "(Mango" and
 * "20 . 1,000)", so a narrow column breaks it only between them. Every figure is the backend's.
 */
export function goodsLineParts(
  line: StatementGoodsLine,
  context: Pick<ListContext, 'language' | 'text' | 'money'>,
): [item: string, figures: string] {
  const { language, text, money } = context;
  const item = gradedItem(
    text,
    displayName({ name_ur: line.item.ur, name_en: line.item.en }, language),
    line.grade,
  );
  return [
    text('party-ledgers-goods-item', { item }),
    goodsFigures(text, String(line.qty), money(line.rate_paisa), line.weight_grams),
  ];
}

/** The second part of a goods line: "20 . 1,000)", with the kilos first for goods sold by weight. */
export function goodsFigures(
  text: (id: string, vars?: Record<string, string>) => string,
  qty: string,
  rate: string,
  weight: number | string | undefined,
): string {
  if (weight === undefined) return text('party-ledgers-goods-figures', { qty, rate });
  const kilos = typeof weight === 'number' ? formatGrams(weight) : weight;
  return text('party-ledgers-goods-figures-weight', { qty, rate, weight: kilos });
}

function detailPartText(part: ReportDetailPart, context: ListContext, shortSale: boolean): string {
  const { language, text, money } = context;
  switch (part.kind) {
    case 'sale':
      // The buyers' list (R5) writes a line the way the client's own print does: "(item qty . rate)".
      if (shortSale) {
        return text('report-detail-sale-short', {
          // The quality (درجہ) follows the item when the line has one: "(سیب اول 10 . 1200)" (FR-12.42).
          item: gradedItem(
            text,
            displayName({ name_ur: part.item.ur, name_en: part.item.en }, language),
            part.grade,
          ),
          qty: String(part.qty),
          // The rate is written plain, "2600", as on the client's own print.
          rate: money(part.rate_paisa, true),
        });
      }
      return text('report-detail-sale', {
        number: String(part.bikri_number),
        item: gradedItem(
          text,
          displayName({ name_ur: part.item.ur, name_en: part.item.en }, language),
          part.grade,
        ),
        qty: String(part.qty),
        packing: displayName({ name_ur: part.packing.ur, name_en: part.packing.en }, language),
        rate: money(part.rate_paisa),
        value: money(part.value_paisa),
        commission: money(part.commission_paisa),
        laga: money(part.laga_paisa),
      });
    case 'lot':
      return text('report-detail-lot', {
        number: String(part.bikri_number),
        item: displayName({ name_ur: part.item.ur, name_en: part.item.en }, language),
        qty: String(part.qty),
        packing: displayName({ name_ur: part.packing.ur, name_en: part.packing.en }, language),
        gross: money(part.gross_paisa),
        deductions: money(part.deductions_paisa),
      });
    case 'cash_lent':
      return text(cashLentMessageId(part), { reason: part.reason });
    case 'paid_on_spot':
      // The mark on the credit line of money paid on the spot (PRD FR-12.44, FR-19.8).
      return text('report-detail-paid-on-spot', { number: String(part.bikri_number) });
    case 'goods':
      return goodsLineParts(part, context).join(' ');
    case 'text':
      return part.text;
  }
}

/**
 * The words of a ledger line of money given to a buyer: نقد ادھار, or پیشگی when it was typed as one
 * (PRD FR-15.11 v1.60), each with its reason when there is one (the reason is optional).
 */
export function cashLentMessageId(part: { reason: string; advance: boolean }): string {
  const id = part.advance ? 'report-detail-buyer-advance' : 'report-detail-cash-lent';
  return part.reason.trim() === '' ? `${id}-plain` : id;
}

/**
 * The lines behind an entry (a statement row's items in full, plan 78 B2): one line of words for each part,
 * written the way a ledger line writes it (FR-19.8). Nothing is worked out.
 */
export function detailLines(parts: readonly ReportDetailPart[], context: ListContext): string[] {
  return parts.map((part) => detailPartText(part, context, false));
}

/**
 * One argument of a message cell as the words of the screen (plan 24, R31 and the partner lines).
 * Money is written with the app's grouping, a name in the app language, a percent as the reader
 * writes it (40, 33.33), and a message inside a message is worked out first. Nothing is added up.
 */
function argText(value: ReportArgValue, context: ListContext): string {
  switch (value.type) {
    case 'text':
      return value.text;
    case 'number':
      return String(value.value);
    case 'money':
      return context.money(value.paisa);
    case 'percent':
      return formatBps(value.hundredths);
    case 'names':
      return displayName({ name_ur: value.names.ur, name_en: value.names.en }, context.language);
    case 'message':
      return messageText(value.id, value.args, context);
  }
}

/** A Fluent message with the arguments the backend named (a `message` cell, PRD FR-17.10). */
export function messageText(
  id: string,
  args: readonly ReportMessageArg[],
  context: ListContext,
): string {
  const vars: Record<string, string> = {};
  for (const arg of args) vars[arg.name] = argText(arg.value, context);
  return context.text(id, vars);
}

/**
 * The text of one cell. A balance's side word is `sideText`, shown in its own slot. `shortSale`
 * writes each sale line of a detail cell as "(item qty . rate)" (R5).
 */
export function cellText(cell: ReportCell, context: ListContext, shortSale = false): string {
  switch (cell.type) {
    case 'empty':
      return '';
    case 'text':
      return cell.text;
    case 'label':
      return context.text(cell.id);
    case 'number':
      return String(cell.value);
    case 'money':
    case 'balance':
      return context.money(cell.paisa);
    case 'date':
      return isoToDisplayDate(cell.iso);
    case 'month':
      return monthText(context.text, cell.year, cell.month);
    case 'percent':
      return percentText(cell.hundredths);
    case 'weight':
      // The kilos of a line of an item sold by weight on a day slip (PRD A73), written from the grams.
      return formatGrams(cell.grams);
    case 'party':
      return partyText(
        cell.party,
        context.language,
        cell.party.dead === undefined ? undefined : context.text('dead-tag'),
      );
    case 'names':
      return displayName({ name_ur: cell.names.ur, name_en: cell.names.en }, context.language);
    case 'doc': {
      const kind = context.text(cell.type_id);
      return cell.number === null
        ? kind
        : context.text('report-doc-number', { kind, number: String(cell.number) });
    }
    case 'detail':
      return cell.parts.map((part) => detailPartText(part, context, shortSale)).join(' · ');
    case 'message':
      return messageText(cell.id, cell.args, context);
  }
}
