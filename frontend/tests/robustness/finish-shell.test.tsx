// Plan 114 Section 20 acceptance: Umar's exact case through the whole app shell and the real خرچہ card. He asks
// "aik bijli ka kharcha add krdo", the card asks "بجلی: کتنی رقم؟", he types 30000 and clicks محفوظ کریں once: one
// shop expense of 30,000 under بجلی is saved, marked as the card's. In Urdu and in English.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { AskReply } from '../../src/bindings/AskReply';
import type { DraftCard } from '../../src/bindings/DraftCard';
import * as assistantApi from '../../src/features/assistant/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { useAssistantStore } from '../../src/features/assistant/store';
import * as cashbookApi from '../../src/features/cashbook/api';
import { LANGUAGES, type Language } from '../../src/i18n';
import closed from '../fixtures/assistant_draft_close.json';
import replyReady from '../fixtures/assistant_reply_draft_ready.json';
import { press } from '../helpers/app';
import {
  boxOf,
  named,
  panelOf,
  renderShellRouted,
  resetAssistantFakes,
  setLanguage,
} from '../helpers/assistant-shell';
import { DRAFT_ID } from '../helpers/draft-forms';
import { message, visible } from '../helpers/render';
import {
  askingCard,
  FakeDraft,
  questionBox,
  saveButton,
  settle,
  typeAnswer,
} from './finish-backend';
import type { FinishCase } from './finish-cases';
import { setupWorld } from './finish-run';

vi.mock('../../src/app/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/assistant/draft/forms/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/features/day/api');
vi.mock('../../src/features/fruit/api');
vi.mock('../../src/features/gardens/api');
vi.mock('../../src/features/masters/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/purchases/api');
vi.mock('../../src/features/reports/api');
vi.mock('../../src/features/rules/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/trips/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');

const umarsCard = () =>
  askingCard(
    'shop_expense',
    {
      head: { text: 'h1', required: true },
      amount: { text: '', required: true },
      date: { text: '2026-10-10', required: true },
      paid_to: '',
      narration: '',
    },
    [{ key: 'amount', ask: 'assistant-ask-amount', choices: [] }],
  );

/** The card asks بجلی's amount, he types it, and then writes a second entry without saving the first. */
async function secondEntry(language: Language) {
  const draft = new FakeDraft(umarsCard());
  draft.install();
  const reply = (card: DraftCard): AskReply => ({
    ...(replyReady as unknown as AskReply),
    outcome: 'draft',
    draft: card,
  });
  vi.mocked(assistantApi.assistantAsk).mockResolvedValue(reply(draft.card));
  await renderShellRouted();
  const user = userEvent.setup();
  press('F1');
  await user.type(boxOf(language), 'aik bijli ka kharcha add krdo{Enter}');
  await screen.findByRole('region', { name: message(language, 'assistant-draft-label') });
  await typeAnswer(user, language, 'amount', '30000');
  vi.mocked(assistantApi.assistantAsk).mockResolvedValue(
    reply({ ...umarsCard(), draft_id: 'd-second' }),
  );
  await user.type(boxOf(language), 'bijli ka aur kharcha likho{Enter}');
  await waitFor(() => {
    expect(visible(panelOf(language).textContent)).toContain(
      visible(message(language, 'assistant-draft-waiting')),
    );
  });
  const answer = async (id: string) => {
    await user.click(within(panelOf(language)).getByRole('button', { name: named(language, id) }));
  };
  return { user, draft, answer };
}

describe.each(LANGUAGES)("Umar's case in the app shell (%s)", (language) => {
  beforeEach(async () => {
    vi.resetAllMocks();
    useCardStore.getState().close();
    await setupWorld({ world: 'money', action: 'shop_expense' } as FinishCase, language);
    resetAssistantFakes();
    vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue(closed as never);
    setLanguage(language);
  });
  afterEach(() => {
    useCardStore.getState().close();
    useAssistantStore.getState().reset();
  });

  it('types 30000 and clicks Save once: one خرچہ of 30,000 under بجلی', async () => {
    const draft = new FakeDraft(umarsCard());
    draft.install();
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue({
      ...(replyReady as unknown as AskReply),
      outcome: 'draft',
      draft: draft.card,
    });
    await renderShellRouted();
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'aik bijli ka kharcha add krdo{Enter}');
    await screen.findByRole('region', { name: message(language, 'assistant-draft-label') });
    await waitFor(() => questionBox(language, 'amount'));
    await typeAnswer(user, language, 'amount', '30000');
    await waitFor(
      () => {
        expect(saveButton(language), 'Save is locked').toBeEnabled();
      },
      { timeout: 4000 },
    );
    await user.click(saveButton(language));
    await waitFor(
      () => {
        expect(cashbookApi.saveShopExpense, 'nothing was saved').toHaveBeenCalled();
      },
      { timeout: 4000 },
    );
    await settle(500);
    expect(cashbookApi.saveShopExpense).toHaveBeenCalledTimes(1);
    const call = JSON.stringify(vi.mocked(cashbookApi.saveShopExpense).mock.calls[0]);
    expect(call).toContain('"amount":"30000"');
    expect(call).toContain('"expense_head_id":1');
    expect(call).toContain(DRAFT_ID);
    await waitFor(() => {
      expect(useCardStore.getState().open?.stage).toBe('saved');
    });
    expect(draft.answers).toHaveLength(1);
  });

  it('a second entry over an unsaved card: "go back" leaves the first untouched', async () => {
    const { user, answer } = await secondEntry(language);
    await answer('assistant-draft-waiting-no');
    expect(useCardStore.getState().open?.card.draft_id).toBe(DRAFT_ID);
    await waitFor(
      () => {
        expect(saveButton(language), 'Save is locked').toBeEnabled();
      },
      { timeout: 4000 },
    );
    expect(cashbookApi.saveShopExpense).not.toHaveBeenCalled();
    await user.click(saveButton(language));
    await waitFor(
      () => {
        expect(cashbookApi.saveShopExpense).toHaveBeenCalledTimes(1);
      },
      { timeout: 4000 },
    );
    const call = JSON.stringify(vi.mocked(cashbookApi.saveShopExpense).mock.calls[0]);
    expect(call).toContain('"amount":"30000"');
    expect(call).toContain(DRAFT_ID);
  });

  it('a second entry over an unsaved card: "leave it" opens the second, empty', async () => {
    const { answer } = await secondEntry(language);
    await answer('assistant-draft-waiting-yes');
    await waitFor(() => {
      expect(useCardStore.getState().open?.card.draft_id).toBe('d-second');
    });
    await settle(500);
    expect(cashbookApi.saveShopExpense).not.toHaveBeenCalled();
    const box = await waitFor(() => questionBox(language, 'amount'));
    expect(within(box).getByRole('textbox'), 'the first amount came along').toHaveValue('');
  });
});
