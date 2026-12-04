// "tum kon ho" in the question panel (plan 111 I4, PRD FR-7.90), in the Urdu and the English app: the
// app's fixed words about who the assistant is are drawn as a normal answer, not the grey "outside the
// books" box, with no figure, source, button or band. The total اگراہی answer of the کل اگراہی tile
// ("total gurahi") is drawn with its label and its checked figure.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Answer } from '../../src/bindings/Answer';
import type { AskReply } from '../../src/bindings/AskReply';
import * as assistantApi from '../../src/features/assistant/api';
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
  setLanguage,
} from '../helpers/assistant-shell';
import { paisaForTest } from '../helpers/paisa';
import { message, visible } from '../helpers/render';

vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/partners/api');

beforeEach(() => {
  resetAssistantFakes();
});

afterEach(() => {
  useAssistantStore.getState().reset();
});

/** An answered reply that holds only these words and figures: nothing was read to show under them. */
function answeredWith(parts: Answer['parts']): AskReply {
  return {
    ...real.REPLY_ANSWERED,
    outcome: 'answered',
    entry_route: null,
    options: [],
    answer: {
      parts,
      tables: [],
      charts: [],
      estimate: null,
      advice: false,
      general_advice: false,
      sources: [],
      how: [],
      differences: [],
      next: [],
      print: null,
      show_more: [],
      read_at: '2026-10-10T13:12:00Z',
    },
  };
}

/** The panel opened, the question typed and sent, and the reply on screen. */
async function ask(language: Language, question: string, reply: AskReply) {
  vi.mocked(assistantApi.assistantAsk).mockResolvedValue(reply);
  const user = userEvent.setup();
  press('F1');
  await user.type(boxOf(language), `${question}{Enter}`);
  await waitFor(() => {
    expect(useAssistantStore.getState().entries.at(-1)?.working).toBe(false);
  });
  return within(panelOf(language)).getByLabelText(message(language, 'assistant-answer-label'));
}

const WORDS: Record<Language, { question: string; identity: string; total: string }> = {
  ur: {
    question: 'tum kon ho',
    identity:
      'میں عدنان اسسٹنٹ ہوں۔ میں اس دکان کے تمام کھاتوں اور حسابات سے متعلق آپ کے ہر سوال کا جواب دے سکتا ہوں۔',
    total: 'کل اگراہی: ',
  },
  en: {
    question: 'who are you',
    identity:
      "I am Adnan Assistant. I can answer any question about this shop's ledgers and accounts.",
    total: 'Total Dues: ',
  },
};

describe.each(LANGUAGES)('who are you, and the total dues (%s)', (language) => {
  beforeEach(() => {
    setLanguage(language);
  });

  it('draws the identity answer as a normal answer, with no figure, source, button or band', async () => {
    // The words are the plan's own, in the Fluent file the backend reads too.
    const words = message(language, 'assistant-identity-answer');
    expect(words).toBe(WORDS[language].identity);

    await renderShellRouted();
    const answer = await ask(
      language,
      WORDS[language].question,
      answeredWith([{ type: 'text', text: words }]),
    );
    const panel = panelOf(language);

    expect(visible(answer.textContent)).toBe(words);
    expect(answer).toHaveClass('type-lead', 'text-ink');
    expect(answer.closest('[data-outcome]')).toHaveAttribute('data-outcome', 'answered');
    // Not a note box: neither the grey "outside the books" box nor a warning.
    expect(answer.closest('[role="status"], [role="alert"], [role="note"]')).toBeNull();
    expect(visible(panel.textContent)).not.toContain(message(language, 'assistant-outside-books'));
    expect(within(panel).queryByRole('note')).toBeNull();
    // Nothing was read, so there is no figure, no ✓, no source line, no button and no next question.
    expect(answer.querySelector('bdi.number-run, [data-checked]')).toBeNull();
    const sources = message(language, 'assistant-sources-line', { sources: 'SRC', time: 'TIME' });
    expect(visible(panel.textContent)).not.toContain(sources.slice(0, sources.indexOf('SRC')));
    for (const id of ['assistant-open-report', 'assistant-print', 'assistant-show-more']) {
      expect(within(panel).queryByRole('button', { name: named(language, id) })).toBeNull();
    }
    expect(visible(panel.textContent)).not.toContain(message(language, 'assistant-next-label'));
    expect(screen.queryByRole('table')).toBeNull();
  });

  it('draws the total dues answer with the tile’s own label and its checked figure (E2E-51)', async () => {
    // The backend's instant sentence of the کل اگراہی tile: its words, then the figure in its place.
    const sentence = message(language, 'assistant-instant-shop', {
      kind: 'total-dues',
      figure: 'FIGURE',
    });
    const lead = sentence.slice(0, sentence.indexOf('FIGURE'));
    expect(lead).toBe(WORDS[language].total);
    expect(lead).toContain(message(language, 'glossary-kul-agrahi'));

    await renderShellRouted();
    const answer = await ask(
      language,
      'total gurahi kitni hai',
      answeredWith([
        { type: 'text', text: lead },
        {
          type: 'figure',
          cell: { type: 'money', paisa: paisaForTest(2_156_400) },
          dir: null,
          checked: true,
          working: null,
        },
      ]),
    );

    expect(visible(answer.textContent)).toContain(`${lead}21,564`);
    expect([...answer.querySelectorAll('bdi.number-run')].map((node) => node.textContent)).toEqual([
      '21,564',
    ]);
    expect(answer.querySelectorAll('[data-checked]')).toHaveLength(1);
  });
});
