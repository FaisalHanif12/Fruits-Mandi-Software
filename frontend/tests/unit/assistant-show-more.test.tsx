// Long lists, refusals and the sale print in the question panel (plan 108, PRD FR-7.74, FR-7.79), in
// the Urdu and the English app: a source the answer left rows out of is "Show more" and opens the same
// report with the same filters; a table of 20 rows is drawn in full inside its own scroll area; a
// question outside the books and the app shows only the fixed words; the whole sale print opens its own
// print box for that day.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { AskReply } from '../../src/bindings/AskReply';
import * as assistantApi from '../../src/features/assistant/api';
import * as reportsApi from '../../src/features/reports/api';
import { useAssistantStore } from '../../src/features/assistant/store';
import { LANGUAGES, type Language } from '../../src/i18n';
import { press } from '../helpers/app';
import * as real from '../helpers/assistant-real';
import {
  boxOf,
  named,
  panelOf,
  renderShellRouted,
  resetAssistantFakes,
  routeNow,
  setLanguage,
} from '../helpers/assistant-shell';
import { message, visible } from '../helpers/render';

vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/reports/api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../src/features/reports/api')>()),
  reportsSalePrintData: vi.fn(),
}));

beforeEach(() => {
  resetAssistantFakes();
});

afterEach(() => {
  useAssistantStore.getState().reset();
});

/** The panel opened and the backend's reply to one question on screen. */
async function ask(language: Language, reply: AskReply) {
  vi.mocked(assistantApi.assistantAsk).mockResolvedValue(reply);
  const user = userEvent.setup();
  press('F1');
  await user.type(boxOf(language), 'sab bikri dikhao{Enter}');
  await waitFor(() => {
    expect(useAssistantStore.getState().entries.at(-1)?.working).toBe(false);
  });
  return user;
}

describe.each(LANGUAGES)('long lists and refusals (%s)', (language) => {
  beforeEach(() => {
    setLanguage(language);
  });

  it('a source with rows left out is "Show more" and opens its report; a 20-row table scrolls inside', async () => {
    const base = real.REPLY_ANSWERED;
    const table = base.answer?.tables[0];
    const row = table?.rows[0];
    const report = base.answer?.sources.find((source) => source.kind === 'report');
    if (base.answer === null || table === undefined || row === undefined || report === undefined) {
      throw new Error('the fixture answer has a table and a report');
    }
    const rows = Array.from({ length: 20 }, () => row);
    await renderShellRouted();
    const user = await ask(language, {
      ...base,
      answer: {
        ...base.answer,
        tables: [{ ...table, rows, count: 45 }],
        show_more: [report.result_id],
      },
    });
    const panel = panelOf(language);
    const drawn = within(panel).getByRole('table');
    expect(within(drawn).getAllByRole('row').length).toBeGreaterThanOrEqual(21);
    const scroll = drawn.closest('.max-h-answer-table');
    expect(scroll).toHaveClass('overflow-auto');
    expect(scroll).toHaveAttribute('tabindex', '0');
    expect(
      within(panel).queryByRole('button', { name: named(language, 'assistant-open-report') }),
    ).toBeNull();
    await user.click(
      within(panel).getByRole('button', { name: named(language, 'assistant-show-more') }),
    );
    expect(routeNow().path).toBe('/reports/$id');
    expect(routeNow().params).toEqual({ id: 'R13' });
    expect(routeNow().search).toMatchObject({ party: 20 });
  });

  it('the whole sale print opens its print box for that day, both sides', async () => {
    vi.mocked(reportsApi.reportsSalePrintData).mockReturnValue(new Promise(() => undefined));
    const base = real.REPLY_ANSWERED;
    if (base.answer === null) throw new Error('the fixture has no answer');
    await renderShellRouted();
    const user = await ask(language, {
      ...base,
      answer: {
        ...base.answer,
        print: { kind: 'sale_print', date: '2026-10-10', bikri_id: null },
      },
    });
    await user.click(
      within(panelOf(language)).getByRole('button', { name: named(language, 'assistant-print') }),
    );
    await screen.findByRole('dialog', { name: named(language, 'assistant-print') });
    await waitFor(() => {
      expect(reportsApi.reportsSalePrintData).toHaveBeenCalledWith(
        expect.objectContaining({ date: '2026-10-10', bikri_id: null, sections: 'both' }),
      );
    });
  });

  it('a question outside the books and the app shows only the fixed words', async () => {
    await renderShellRouted();
    await ask(language, { ...real.REPLY_OUTSIDE_BOOKS, answer: null });
    const panel = panelOf(language);
    const words = message(language, 'assistant-outside-books');
    expect(visible(panel.textContent)).toContain(words);
    expect(words).toBe(
      language === 'ur'
        ? 'یہ سوال کھاتوں یا ایپ سے باہر ہے، براہ کرم ایپ سے متعلق پوچھیں'
        : 'This question is outside the books and the app. Please ask about the app.',
    );
    expect(visible(panel.textContent)).not.toContain(
      message(language, 'assistant-outside-books-nearest'),
    );
    expect(
      within(panel).queryByRole('button', { name: named(language, 'assistant-open-report') }),
    ).toBeNull();
  });
});
