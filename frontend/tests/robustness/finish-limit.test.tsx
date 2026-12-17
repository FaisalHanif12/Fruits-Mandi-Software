// Plan 114 Section 21 point 2 (PRD v1.78, FR-7.99): the largest typed amount is 5 crore for the whole app. An amount
// above it is stopped with the most he can write, and nothing offers the full form, because the form refuses it too.
// A lower limit the Owner set himself still offers the form. In Urdu and in English.

import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as assistantApi from '../../src/features/assistant/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { useAssistantStore } from '../../src/features/assistant/store';
import { LANGUAGES, type Language } from '../../src/i18n';
import { press } from '../helpers/app';
import { REPLY_CHANGE_REFUSED } from '../helpers/assistant-real';
import {
  boxOf,
  panelOf,
  renderShellRouted,
  resetAssistantFakes,
  setLanguage,
} from '../helpers/assistant-shell';
import { message, visible } from '../helpers/render';
import { settle } from './finish-backend';

vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/partners/api');

const CRORE = 1_000_000_000; // one crore rupees in paisa

beforeEach(() => {
  resetAssistantFakes();
  useCardStore.getState().close();
});

afterEach(() => {
  useCardStore.getState().close();
  useAssistantStore.getState().reset();
});

/** Asks, and the backend stops the entry with this error. Gives the words of the panel. */
async function stopped(
  language: Language,
  code: 'ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT' | 'ERR_AMOUNT_TOO_LARGE',
  values: Record<string, string | number>,
): Promise<string> {
  setLanguage(language);
  await renderShellRouted();
  vi.mocked(assistantApi.assistantAsk).mockResolvedValue({
    ...REPLY_CHANGE_REFUSED,
    edit_refusal: { error: { code, field: 'amount', values }, entry: null },
  });
  const user = userEvent.setup();
  press('F1');
  await user.type(boxOf(language), 'akram se 60000000 wasooli{Enter}');
  await waitFor(() => {
    expect(assistantApi.assistantAsk).toHaveBeenCalled();
  });
  // Time for the reply's line to be drawn.
  await settle(800);
  return visible(panelOf(language).textContent);
}

const fullForm = (language: Language) =>
  screen.queryByRole('button', { name: message(language, 'assistant-line-full-form') });

/** Words that send him to the full form. */
const OFFERS: Record<Language, string> = { ur: 'مکمل فارم سے', en: 'Use the full form' };
/** 5 crore as the app may write it. */
const MOST = /5,00,00,000|50,000,000|5 crore|5 کروڑ/i;

describe.each(LANGUAGES)('an amount above 5 crore (%s)', (language) => {
  it.each([
    [
      'ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT',
      { reason: 'named', amount_paisa: 6 * CRORE, limit_paisa: 5 * CRORE },
    ],
    ['ERR_AMOUNT_TOO_LARGE', { max: 50_000_000 }],
  ] as const)(
    '%s: says the most is 5 crore and does not offer the full form',
    async (code, values) => {
      const words = await stopped(language, code, values);
      expect(words, 'the most he can write is not said').toMatch(MOST);
      expect(words, 'the words send him to the full form').not.toContain(OFFERS[language]);
      expect(fullForm(language), 'a button offers the full form').toBeNull();
    },
  );

  it('a lower limit the Owner set still offers the full form', async () => {
    await stopped(language, 'ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT', {
      reason: 'named',
      amount_paisa: 20_000_000,
      limit_paisa: 10_000_000,
    });
    expect(fullForm(language)).not.toBeNull();
  });
});
