// The slip of one entry of every kind on the روکڑ lists (plan 112, PRD FR-19.10): the words the backend
// names exist in both languages, and a جنرل entry's slip shows its lines (account, بنام, جمع, note) with
// no party block, on A5 and on the 80 mm roll. Every amount is shown as the backend wrote it.

import { render, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import type { Language } from '../../src/bindings/Language';
import type { Paper } from '../../src/bindings/Paper';
import type { PrintData } from '../../src/bindings/PrintData';
import { ReceiptSlipTemplate } from '../../src/features/vouchers/print/ReceiptSlipTemplate';
import { LANGUAGES } from '../../src/i18n';
import { voucherPrintData } from '../helpers/print-data';
import { message, visible } from '../helpers/render';

const KINDS = [
  'shop-expense',
  'personal-expense',
  'personal-return',
  'money-lent',
  'money-lent-return',
  'khata-out',
  'khata-in',
  'general',
] as const;

const IDS = [
  ...KINDS.map((kind) => `print-${kind}-slip-title`),
  'print-slip-amount-returned',
  'print-slip-amount-general',
  'print-fact-paid-to',
  'print-fact-taken-by',
  'print-fact-return-by',
  'print-fact-partner',
];

/** A جنرل entry's slip as the backend writes it: no party, two lines and the total. */
function generalSlip(language: Language, paper: Paper): PrintData {
  const base = voucherPrintData('receipt', { language });
  const [page] = base.pages;
  if (page === undefined) throw new Error('no page');
  return {
    ...base,
    paper,
    header: { ...base.header, title_id: 'print-general-slip-title' },
    pages: [
      {
        ...page,
        party: {
          role_id: 'print-party-account',
          code: null,
          short_code: null,
          name: '',
          phone: null,
        },
        amounts: [{ label_id: 'print-slip-amount-general', amount: '1,000', role: 'total' }],
        journal: [
          {
            code: '0010',
            name: 'Rahim',
            tag: 'K',
            debit: '1,000',
            credit: null,
            note: 'Goods back',
          },
          { code: '0020', name: 'Akram', debit: null, credit: '1,000', note: null },
        ],
      },
    ],
  };
}

describe.each(LANGUAGES)('the slips of the other entry kinds (%s)', (language) => {
  it('have all their words', () => {
    for (const id of IDS) expect(message(language, id), id).not.toBe(id);
  });

  it.each(['a5', 'mm80'] as const)('a journal slip on %s shows its lines and no party', (paper) => {
    const { container } = render(<ReceiptSlipTemplate data={generalSlip(language, paper)} />);
    const root = container.querySelector<HTMLElement>('.print-doc');
    if (root === null) throw new Error('no print document');
    const text = visible(root.textContent);
    expect(text).toContain(message(language, 'print-general-slip-title'));
    expect(text).toContain('0010');
    expect(text).toContain('Rahim');
    expect(text).toContain('Akram');
    expect(text).toContain('Goods back');
    expect(text).toContain(message(language, 'print-journal-col-debit'));
    expect(text).toContain(message(language, 'print-journal-col-credit'));
    // The party block of the other slips is not drawn.
    expect(root.querySelector('.print-party')).toBeNull();
    // Numbers are written left to right, so they never flip next to Urdu.
    const amounts = within(root).getAllByText(
      (_, element) => element?.tagName === 'BDI' && visible(element.textContent) === '1,000',
    );
    expect(amounts.length).toBeGreaterThanOrEqual(3);
  });
});
