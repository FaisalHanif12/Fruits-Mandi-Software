// The buyers' list ادھاری تفصیل (R5) is drawn with the full grid of lines between its columns (Umar, 21-11-2026): the
// table asks for the `print-table-grid` class and the report print style gives the class thin vertical lines in the
// same colour as the horizontal lines of the rows, in the heading and in the totals row too. The backend's own
// recorded print of the worked day is drawn in Urdu and in English on A4; a table of another report does not ask
// for the grid, so nothing else changes.

import { render } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import { DaySlipsDocument, ReportPrintDocument, printTableOf } from '../../src/features/reports';
import { useLanguageStore } from '../../src/shared/i18n';
import { adhariLongPrintData, adhariPrintData, daySlipsData } from '../helpers/day-slips';

afterEach(() => {
  useLanguageStore.setState({ language: 'ur' });
});

const LANGS = ['ur', 'en'] as const;

// Plan 113 B2: the buyer column of the real print broke a name letter by letter ("نعما / ن") because every cell of a
// print table may break anywhere. The buyer's cell (his code and his name, one line) and the total's label (it stands
// in the same column) never wrap; the column takes the width it needs and the other columns give way.
describe.each(LANGS)('the buyer column of R5 never wraps, in %s', (language) => {
  const render5 = () => {
    const data = adhariLongPrintData(language, 'a4');
    return render(<ReportPrintDocument data={printTableOf(data, 'R5')} frame={data.frame} />)
      .container;
  };

  it('keeps the code and the name of every buyer in one cell that does not wrap', () => {
    const table = render5().querySelector('table.print-table');
    const cells = Array.from(table?.querySelectorAll('tbody tr td:first-child') ?? []);
    expect(cells).toHaveLength(4);
    for (const cell of cells) expect(cell.classList.contains('print-nowrap')).toBe(true);
    const longest = cells[1]?.textContent ?? '';
    // His running number, his whole name and his tag are all in that one cell.
    expect(longest).toContain('2');
    expect(longest).toContain(language === 'ur' ? 'عبد الرحمان ملتانی' : 'Abdul Rehman Multani');
    expect(longest).toContain('K');
  });

  it('keeps the label of the total on one line', () => {
    const table = render5().querySelector('table.print-table');
    const label = table?.querySelector('tfoot tr td:first-child');
    expect(label?.classList.contains('print-nowrap')).toBe(true);
    expect((label?.textContent ?? '').trim()).not.toBe('');
  });

  it('gives the no-wrap rule to the table cell, in the report print style', () => {
    const css = readFileSync('src/features/reports/reports.css', 'utf8');
    expect(css).toMatch(
      /\.print-report \.print-table td\.print-nowrap[^{]*\{[^}]*white-space:\s*nowrap/,
    );
  });
});

describe('another report does not get the no-wrap buyer column', () => {
  it('the party day sheet R35 draws its party column as before', () => {
    const data = adhariPrintData('en', 'a4');
    const { container } = render(
      <ReportPrintDocument data={printTableOf(data, 'R35')} frame={data.frame} />,
    );
    const first = container.querySelector('table.print-table tbody tr td:first-child');
    expect(first?.classList.contains('print-nowrap')).toBe(false);
  });
});

describe.each(LANGS)('the buyers’ list R5 on A4 in %s', (language) => {
  it('draws its table with the grid class: heading, rows and totals are in the one table that has it', () => {
    const data = adhariPrintData(language, 'a4');
    const { container } = render(
      <ReportPrintDocument data={printTableOf(data, 'R5')} frame={data.frame} />,
    );
    const tables = container.querySelectorAll('table.print-table');
    expect(tables).toHaveLength(1);
    const table = tables[0];
    expect(table?.classList.contains('print-table-grid')).toBe(true);
    expect(table?.querySelectorAll('thead th').length).toBeGreaterThan(1);
    expect(table?.querySelectorAll('tfoot td').length).toBeGreaterThan(1);
  });
});

describe('the grid is asked for by R5 only', () => {
  it('the day slips of the same day do not ask for it', () => {
    const { container } = render(
      <DaySlipsDocument data={daySlipsData('en', 'parchi', 'a4')} variant="parchi" />,
    );
    expect(container.querySelectorAll('table').length).toBeGreaterThan(0);
    expect(container.querySelector('.print-table-grid')).toBeNull();
  });

  it('the report print style gives the grid class thin vertical lines in the colour of the row lines', () => {
    const css = readFileSync('src/features/reports/reports.css', 'utf8');
    const rule =
      /\.print-report \.print-table-grid th,\s*\.print-report \.print-table-grid td \{([^}]*)\}/.exec(
        css,
      );
    expect(rule).not.toBeNull();
    const body = rule?.[1] ?? '';
    // Logical sides only (rule 8), the print rule width and the same token colour as the horizontal lines of the rows.
    expect(body).toMatch(/border-inline:\s*var\(--print-rule\)\s+solid\s+var\(--color-border\)/);
    expect(body).not.toMatch(/left|right/);
  });
});
