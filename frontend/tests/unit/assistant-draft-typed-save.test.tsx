// What he typed counts (PRD FR-7.98, FR-7.99, plan 114 Section 20). Umar typed 30000 in "بجلی: کتنی رقم؟"
// and محفوظ کریں stayed locked: the typed answer went out only on Enter. These tests use the real card and the
// real small form of the entry, with the mouse only and no Enter in the card: one press of Save sends what is
// typed and saves once, but only when what he sees is what is saved.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { AskReply } from '../../src/bindings/AskReply';
import type { AssistantDraftAnswerInput } from '../../src/bindings/AssistantDraftAnswerInput';
import type { DraftCard } from '../../src/bindings/DraftCard';
import type { DraftQuestion } from '../../src/bindings/DraftQuestion';
import * as assistantApi from '../../src/features/assistant/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { useAssistantStore } from '../../src/features/assistant/store';
import * as cashbookApi from '../../src/features/cashbook/api';
import { LANGUAGES } from '../../src/i18n';
import replyReady from '../fixtures/assistant_reply_draft_ready.json';
import closed from '../fixtures/assistant_draft_close.json';
import { press } from '../helpers/app';
import {
  boxOf,
  renderShellRouted,
  resetAssistantFakes,
  setLanguage,
} from '../helpers/assistant-shell';
import { prepareCashbook } from '../helpers/cashbook-screen';
import { message, visible } from '../helpers/render';

vi.mock('../../src/app/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/reports/api');
vi.mock('../../src/features/masters/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/assistant/draft/forms/api');

const READY = replyReady as unknown as AskReply;

const AMOUNT: DraftQuestion = { key: 'amount', ask: 'assistant-ask-amount', choices: [] };

/** "aik bijli ka kharcha add krdo": a shop expense under بجلی with everything but the amount. */
function bijli(fields: Partial<Record<string, string>> = {}): DraftCard {
  const base = READY.draft;
  if (base === undefined) throw new Error('the fixture has no card');
  const box = (key: string, text: string, required: boolean) => ({
    key,
    text: fields[key] ?? text,
    source: 'question' as const,
    required,
  });
  const list = [
    box('head', 'h1', true),
    box('amount', '', true),
    box('date', '2026-10-10', false),
    box('paid_to', '', false),
    box('narration', '', false),
  ];
  const empty = list.filter((field) => field.required && field.text === '');
  const questions = empty.map(() => AMOUNT);
  return {
    ...base,
    draft_id: 'd-bijli',
    action: 'shop_expense',
    fields: list,
    missing: empty.map((field) => field.key),
    question: questions[0] ?? null,
    questions,
  };
}

const ASKS: AskReply = { ...READY, draft: bijli() };

/** The backend reads a typed amount into the card, as `assistant_draft_answer` does. */
function reads(figures: Record<string, string>) {
  return (input: AssistantDraftAnswerInput): Promise<AskReply> => {
    const text = input.text ?? '';
    return Promise.resolve({ ...READY, draft: bijli({ amount: figures[text] ?? text }) });
  };
}

beforeEach(() => {
  resetAssistantFakes();
  useCardStore.getState().close();
  vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue(closed as never);
});

afterEach(() => {
  useCardStore.getState().close();
  useAssistantStore.getState().reset();
});

describe.each(LANGUAGES)('a typed answer counts when he presses Save (%s)', (language) => {
  beforeEach(() => {
    prepareCashbook(language);
    setLanguage(language);
    vi.mocked(assistantApi.assistantDraftAnswer).mockImplementation(reads({}));
  });

  async function askForBijli() {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue(ASKS);
    const user = userEvent.setup();
    press('F1');
    // The only Enter of these tests: it sends his message. Nothing in the card is ever sent with Enter.
    await user.type(boxOf(language), 'aik bijli ka kharcha add krdo{Enter}');
    const card = await screen.findByRole('region', {
      name: message(language, 'assistant-draft-label'),
    });
    const box = () =>
      within(card).getByRole('textbox', {
        name: message(language, 'assistant-draft-answer-label'),
      });
    const save = () =>
      within(card).getByRole('button', {
        name: (name: string) => visible(name) === `${message(language, 'assistant-draft-save')}F10`,
      });
    return { user, card, box, save };
  }

  it('types 30000, clicks Save once, and one expense of 30,000 is saved', async () => {
    const { user, box, save } = await askForBijli();
    await user.type(box(), '30000');
    await user.click(save());
    await waitFor(() => {
      expect(cashbookApi.saveShopExpense).toHaveBeenCalledTimes(1);
    });
    expect(vi.mocked(cashbookApi.saveShopExpense).mock.calls[0]?.[0]).toMatchObject({
      expense_head_id: 1,
      amount: '30000',
    });
    expect(assistantApi.assistantDraftAnswer).toHaveBeenCalledTimes(1);
    expect(assistantApi.assistantDraftAnswer).toHaveBeenCalledWith(
      expect.objectContaining({ key: 'amount', text: '30000' }),
    );
    await waitFor(() => {
      expect(useCardStore.getState().open?.stage).toBe('saved');
    });
  });

  // Plan 114 Section 20 rule 3: the app never saves a figure he has not seen.
  it('shows what "30 hazar" was read as, and saves only on the second press', async () => {
    vi.mocked(assistantApi.assistantDraftAnswer).mockImplementation(reads({ '30 hazar': '30000' }));
    const { user, card, box, save } = await askForBijli();
    await user.type(box(), '30 hazar');
    await user.click(save());
    await waitFor(() => {
      expect(visible(card.textContent)).toContain('30,000');
    });
    await waitFor(() => {
      expect(save()).toBeEnabled();
    });
    expect(cashbookApi.saveShopExpense).not.toHaveBeenCalled();
    await user.click(save());
    await waitFor(() => {
      expect(cashbookApi.saveShopExpense).toHaveBeenCalledTimes(1);
    });
    expect(assistantApi.assistantDraftAnswer).toHaveBeenCalledTimes(1);
  });

  // NFR-REL-1: a double press sends the answer once and saves once.
  it('a double click sends the answer once and saves once', async () => {
    const { user, box, save } = await askForBijli();
    await user.type(box(), '30000');
    await user.dblClick(save());
    await waitFor(() => {
      expect(useCardStore.getState().open?.stage).toBe('saved');
    });
    expect(assistantApi.assistantDraftAnswer).toHaveBeenCalledTimes(1);
    expect(cashbookApi.saveShopExpense).toHaveBeenCalledTimes(1);
  });

  // Rule 4: leaving the box sends it too; nothing is saved until he presses Save.
  it('Tab out of the box sends the answer once, and F10 then saves once', async () => {
    const { user, box, save } = await askForBijli();
    await user.type(box(), '30000');
    await user.tab();
    await waitFor(() => {
      expect(assistantApi.assistantDraftAnswer).toHaveBeenCalledTimes(1);
    });
    await waitFor(() => {
      expect(save()).toBeEnabled();
    });
    expect(cashbookApi.saveShopExpense).not.toHaveBeenCalled();
    press('F10');
    await waitFor(() => {
      expect(cashbookApi.saveShopExpense).toHaveBeenCalledTimes(1);
    });
    expect(assistantApi.assistantDraftAnswer).toHaveBeenCalledTimes(1);
  });

  // Rule 6: a locked Save says why, in one short line.
  it('says what is missing while Save is locked', async () => {
    const { card, save } = await askForBijli();
    expect(save()).toBeDisabled();
    const line = card.querySelector('[data-slot="assistant-draft-locked"]');
    expect(visible(line?.textContent)).toBe(
      visible(message(language, 'assistant-draft-locked-amount')),
    );
    expect(save()).toHaveAttribute('aria-describedby', line?.id);
  });
});
