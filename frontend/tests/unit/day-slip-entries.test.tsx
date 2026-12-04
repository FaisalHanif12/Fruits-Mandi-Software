// The party day slip printed names each entry of the day (plan 112, PRD FR-19.12), drawn from the
// backend's own print data in Urdu and in English. A day with only a پیشگی has no goods table and no
// zero goods lines: the پیشگی is a line of its own, by its kind and number, with its side. What was paid
// today shows what made it up, indented under it. The slip is titled by the party's name. The page lays
// out what the backend sent; it adds up nothing.

import { render } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import type { ReportPrintData } from '../../src/bindings/ReportPrintData';
import { DaySlipsDocument } from '../../src/features/reports/print/DaySlipsDocument';
import { ReportPrintDocument } from '../../src/features/reports/print/ReportPrintDocument';
import { useLanguageStore } from '../../src/shared/i18n';
import { FOOTER_PROPERTY } from '../../src/shared/print';
import { bareDigits } from '../helpers/bare-digits';
import {
  PRINT_PESGHI_ONLY_EN,
  PRINT_PESGHI_ONLY_UR,
  PRINT_SELLER_ENTRIES_EN,
  PRINT_SELLER_ENTRIES_UR,
  PRINT_SPOT_AND_RECEIPT_EN,
  PRINT_SPOT_AND_RECEIPT_UR,
} from '../helpers/day-slip-entries-real';
import { daySlipsData } from '../helpers/day-slips';
import { printFrameFor } from '../helpers/print-frame';
import { message, visible } from '../helpers/render';

afterEach(() => {
  useLanguageStore.setState({ language: 'ur' });
  document.documentElement.style.removeProperty(FOOTER_PROPERTY);
});

function show(data: ReportPrintData) {
  const frame = {
    ...printFrameFor({ language: data.language, title_id: data.title_id, facts: data.filters }),
    dir: data.dir,
  };
  const { container } = render(<ReportPrintDocument data={data} frame={frame} />);
  const root = container.querySelector<HTMLElement>('.print-doc');
  if (root === null) throw new Error('no print document');
  return root;
}

const textOf = (element: Element | null | undefined) => visible(element?.textContent);

/** The labelled lines of the slip: label, figure and side word, and whether it stands under the line. */
function linesOf(root: HTMLElement): [string, string][] {
  return Array.from(root.querySelectorAll('.print-slip-lines tr')).map((line) => [
    textOf(line.querySelector('th')),
    Array.from(line.querySelectorAll('td .type-number, td .print-balance-side'))
      .map(textOf)
      .filter((part) => part !== '')
      .join(' '),
  ]);
}

const subLabels = (root: HTMLElement) =>
  Array.from(root.querySelectorAll('.print-slip-lines tr.print-slip-sub th')).map(textOf);

const LANGUAGES = [
  ['ur', PRINT_PESGHI_ONLY_UR, PRINT_SPOT_AND_RECEIPT_UR, PRINT_SELLER_ENTRIES_UR],
  ['en', PRINT_PESGHI_ONLY_EN, PRINT_SPOT_AND_RECEIPT_EN, PRINT_SELLER_ENTRIES_EN],
] as const;

describe.each(LANGUAGES)('the day slip names each entry (%s)', (language, pesghi, spot, seller) => {
  const m = (id: string, vars: Record<string, string> = {}) => message(language, id, vars);
  const numbered = (kind: string, number: string) =>
    m('report-doc-number', { kind: m(kind), number });
  const side = { dr: m('print-slip-side-dr'), cr: m('print-slip-side-cr') };

  it('names the پیشگی of a day with no sale, with no goods table and no zero goods lines', () => {
    const root = show(pesghi);
    expect(root.querySelector('.print-table')).toBeNull();
    expect(linesOf(root)).toEqual([
      [numbered('report-doc-advance', '1'), `200,000 ${side.dr}`],
      [m('report-r35-paid-today'), ''],
      [m('report-r35-today-left'), `200,000 ${side.dr}`],
      [m('report-r35-previous'), '0'],
      [m('report-r35-new-balance'), `200,000 ${side.dr}`],
    ]);
    // Nothing was paid: the collector has a line to write on, not a zero.
    expect(root.querySelector('.print-write-line')).not.toBeNull();
    expect(textOf(root)).not.toContain(m('report-r35-other'));
    expect(bareDigits(root)).toEqual([]);
  });

  it('has no goods list on the 80 mm roll either', () => {
    const root = show({ ...pesghi, paper: 'mm80' });
    expect(root.querySelector('.print-compact')).toBeNull();
    expect(linesOf(root)[0]?.[0]).toBe(numbered('report-doc-advance', '1'));
  });

  it('is titled by the party’s name, not by the report', () => {
    const root = show(pesghi);
    const title = textOf(root.querySelector('.print-title'));
    expect(title).toBe(m('print-buyer-day-slip-title', { name: pesghi.party?.name ?? '' }));
    expect(title).not.toBe(m('report-r35-title'));
  });

  it('shows what made up the cash paid in, under it: on the spot and the وصولی', () => {
    const root = show(spot);
    expect(linesOf(root)).toContainEqual([m('report-r35-today-total'), '48,100']);
    const lines = linesOf(root);
    const paid = lines.findIndex(([label]) => label === m('report-r35-paid-today'));
    expect(lines.slice(paid, paid + 4)).toEqual([
      [m('report-r35-paid-today'), '15,000'],
      [m('glossary-mauqa-par-jama'), '10,000'],
      [numbered('report-doc-receipt', '1'), '5,000'],
      [m('report-r35-today-left'), `33,100 ${side.dr}`],
    ]);
    expect(subLabels(root)).toEqual([
      m('glossary-mauqa-par-jama'),
      numbered('report-doc-receipt', '1'),
    ]);
    expect(root.querySelector('.print-table')).not.toBeNull();
    expect(bareDigits(root)).toEqual([]);
  });

  it('keeps the parchi short: no parts under what was paid, the other entries still named', () => {
    const base = daySlipsData(language, 'parchi');
    const [first] = base.buyers;
    if (first === undefined) throw new Error('no parchi');
    // His slip with a پیشگی of the day and a day paid on the spot and by a وصولی.
    const other = pesghi.summary.find((line) => line.label_id === 'report-r35-other');
    if (other === undefined) throw new Error('no other line');
    const slip = { ...first, summary: [other, ...spot.summary] };
    const { container } = render(
      <DaySlipsDocument data={{ ...base, buyers: [slip] }} variant="parchi" />,
    );
    const root = container.querySelector<HTMLElement>('.print-parchi-slip');
    if (root === null) throw new Error('no slip drawn');
    expect(root.querySelector('.print-slip-sub')).toBeNull();
    const labels = linesOf(root).map(([label]) => label);
    expect(labels).toContain(numbered('report-doc-advance', '1'));
    expect(labels).toContain(m('report-r35-paid-today'));
    expect(labels).not.toContain(numbered('report-doc-receipt', '1'));
  });

  it('shows the parts of what was paid on a seller’s bill, which has a page of its own', () => {
    const base = daySlipsData(language, 'seller-bills');
    const [first] = base.sellers;
    if (first === undefined) throw new Error('no bill');
    const slip = { ...first, summary: seller.summary };
    const { container } = render(
      <DaySlipsDocument data={{ ...base, sellers: [slip] }} variant="seller-bills" />,
    );
    expect(Array.from(container.querySelectorAll('.print-slip-sub th')).map(textOf)).toEqual([
      m('report-r35-entry-lot-cash'),
      numbered('report-doc-payment', '1'),
    ]);
  });

  it('names a seller’s پیشگی and what was paid to him, with the seller’s words', () => {
    const root = show(seller);
    const lines = linesOf(root);
    const net = lines.findIndex(([label]) => label === m('report-r35-net-sale'));
    expect(lines.slice(net, net + 5)).toEqual([
      [m('report-r35-net-sale'), `24,316 ${side.cr}`],
      [numbered('report-doc-advance', '2'), `2,000 ${side.dr}`],
      [m('report-r35-paid-today-seller'), '9,316'],
      [m('report-r35-entry-lot-cash'), '5,000'],
      [numbered('report-doc-payment', '1'), '4,316'],
    ]);
    // The cash with his lots has its own words, never the words of the line above it.
    expect(m('report-r35-entry-lot-cash')).not.toBe(m('report-r35-paid-today-seller'));
    expect(textOf(root.querySelector('.print-title'))).toBe(
      m('print-seller-day-slip-title', { name: seller.party?.name ?? '' }),
    );
    expect(bareDigits(root)).toEqual([]);
  });
});
