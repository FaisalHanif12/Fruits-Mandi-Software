// "Do you mean ...?" in the question panel (plan 107 2b, 2c), from the backend's own fixtures, in the
// Urdu and the English app: the question and two buttons, Yes and No, and no figure until the Owner
// chooses; Yes sends the first reading and No the second, as a continuation; the answer after it shows
// the line of what the app understood.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { AskReply } from '../../src/bindings/AskReply';
import * as assistantApi from '../../src/features/assistant/api';
import { useAssistantStore } from '../../src/features/assistant/store';
import { LANGUAGES } from '../../src/i18n';
import pickYes from '../fixtures/assistant_pick_confirm_yes.json';
import replyConfirm from '../fixtures/assistant_reply_confirm.json';
import { press } from '../helpers/app';
import {
  boxOf,
  named,
  panelOf,
  renderShellRouted,
  resetAssistantFakes,
  setLanguage,
} from '../helpers/assistant-shell';
import { message, visible } from '../helpers/render';

vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/partners/api');

const CONFIRM = replyConfirm as unknown as AskReply;
const ANSWERED = pickYes as unknown as AskReply;

beforeEach(() => {
  resetAssistantFakes();
});

afterEach(() => {
  useAssistantStore.getState().reset();
});

describe.each(LANGUAGES)('do you mean ...? (%s)', (language) => {
  beforeEach(() => {
    setLanguage(language);
  });

  it.each([
    ['assistant-confirm-yes', 'seller_comm'],
    ['assistant-confirm-no', 'total_comm'],
  ])('asks with Yes and No and no figure; %s sends the reading %s', async (id, key) => {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue(CONFIRM);
    vi.mocked(assistantApi.assistantPick).mockResolvedValue(ANSWERED);
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'akram se kitna commission{Enter}');
    const panel = panelOf(language);
    const yes = await within(panel).findByRole('button', {
      name: named(language, 'assistant-confirm-yes'),
    });
    expect(
      within(panel).getByRole('button', { name: named(language, 'assistant-confirm-no') }),
    ).toBeEnabled();
    expect(visible(panel.textContent)).toContain('پوچھ رہے ہیں');
    expect(visible(panel.textContent)).not.toContain('3,780');
    // By the keyboard: the focus on the button and Enter.
    (id === 'assistant-confirm-yes'
      ? yes
      : within(panel).getByRole('button', { name: named(language, id) })
    ).focus();
    await user.keyboard('{Enter}');
    await waitFor(() => {
      expect(assistantApi.assistantPick).toHaveBeenCalledWith({
        question_id: CONFIRM.question_id,
        choice: { type: 'match', key },
      });
    });
    await waitFor(() => {
      expect(visible(panel.textContent)).toContain('3,780');
    });
    const understood = panel.querySelector('[data-understood]');
    expect(visible(understood?.textContent)).toContain(message(language, 'assistant-understood'));
    expect(visible(understood?.textContent)).toContain('(بیوپاری)');
    expect(
      screen.queryByRole('button', { name: named(language, 'assistant-confirm-no') }),
    ).toBeNull();
  });
});
