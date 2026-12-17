// Plan 114 Section 20, Q2: every kind of question a card asks, answered with the mouse only and saved. The buttons
// (which amount, is this amount right, which one, did you mean, not found, wrong side, what kind, new or change, head
// not found) and the typed boxes behind them, in Urdu and in English. Never Enter (but for the one test of Enter).

import { waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { AskReply } from '../../src/bindings/AskReply';
import type { AssistantDraftAnswerInput } from '../../src/bindings/AssistantDraftAnswerInput';
import type { DraftCard } from '../../src/bindings/DraftCard';
import type { DraftChoice } from '../../src/bindings/DraftChoice';
import * as assistantApi from '../../src/features/assistant/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { useAssistantStore } from '../../src/features/assistant/store';
import * as cashbookApi from '../../src/features/cashbook/api';
import * as vouchersApi from '../../src/features/vouchers/api';
import { LANGUAGES, type Language } from '../../src/i18n';
import closed from '../fixtures/assistant_draft_close.json';
import replyReady from '../fixtures/assistant_reply_draft_ready.json';
import { message, visible } from '../helpers/render';
import {
  askingCard,
  clickChoice,
  FakeDraft,
  openCard,
  questionBox,
  saveButton,
  settle,
  theCard,
  typeAnswer,
  word,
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

const TODAY = '2026-10-10';
const has = (text: string) => ({ text, required: true });
const asks = { text: '', required: true };

const AKRAM_OPTION = {
  key: 'a21',
  name: { name_ur: 'اکرم ٹول ٹیکس', name_en: 'Akram Toll Tax', tag: null, code: '0020' },
  balance: null,
  city: null,
  dead: false,
  checked: true,
};
const ARSHAD_OPTION = {
  key: 'a22',
  name: { name_ur: 'ارشد ملتانی', name_en: 'Arshad Multani', tag: null, code: '0021' },
  balance: null,
  city: null,
  dead: false,
  checked: true,
};

/** A button of a record, with the record itself, as the backend writes it. */
const record = (option: typeof AKRAM_OPTION): DraftChoice => ({ value: option.key, option });

const WORLD: Record<'voucher' | 'money', FinishCase> = {
  voucher: { world: 'voucher', action: 'receipt' } as FinishCase,
  money: { world: 'money', action: 'shop_expense' } as FinishCase,
};

/** A card that lets the test say what the app answers, card by card. */
function scripted(
  start: DraftCard,
  next: (input: AssistantDraftAnswerInput, card: DraftCard) => DraftCard,
) {
  let card = start;
  const answers: AssistantDraftAnswerInput[] = [];
  vi.mocked(assistantApi.assistantDraftAnswer).mockImplementation((input) => {
    answers.push(input);
    card = next(input, card);
    return Promise.resolve({
      ...(replyReady as unknown as AskReply),
      outcome: 'draft',
      draft: card,
    });
  });
  return { answers, card: start };
}

/** Installs the plain fake behind the card and opens it. */
function plain(language: Language, card: DraftCard, reads: Record<string, string> = {}) {
  const draft = new FakeDraft(card, (input) => {
    const read = reads[input.key];
    if (read !== undefined && input.text !== null) return { [input.key]: read };
    return { [input.key]: (input.text ?? input.choice ?? '').trim() };
  });
  draft.install();
  openCard(language, draft.card);
  return draft;
}

async function ready(language: Language) {
  await waitFor(
    () => {
      expect(saveButton(language), 'Save is locked').toBeEnabled();
    },
    { timeout: 4000 },
  );
}

async function savedOnce(mock: ReturnType<typeof vi.mocked<(...args: never[]) => unknown>>) {
  await waitFor(
    () => {
      expect(mock, 'nothing was saved').toHaveBeenCalled();
    },
    { timeout: 4000 },
  );
  await settle();
  expect(mock, 'saved more than once').toHaveBeenCalledTimes(1);
}

/** Clicks Save once; if the rules hold it back (a name read for him), checks nothing was saved and clicks again. */
async function twoPresses(
  user: ReturnType<typeof userEvent.setup>,
  language: Language,
  mock: ReturnType<typeof vi.mocked<(...args: never[]) => unknown>>,
) {
  await ready(language);
  await user.click(saveButton(language));
  await settle(600);
  expect(mock, 'a name the app looked up was saved without being shown').not.toHaveBeenCalled();
  await ready(language);
  await user.click(saveButton(language));
  await savedOnce(mock);
}

const sentTo = (mock: { mock: { calls: unknown[][] } }) => JSON.stringify(mock.mock.calls[0] ?? []);

const receipt = (party: string, amount: string, ask: ReturnType<typeof askingCard>['questions']) =>
  askingCard(
    'receipt',
    {
      party: party === '' ? asks : has(party),
      amount: amount === '' ? asks : has(amount),
      date: has(TODAY),
      collector: '',
      narration: '',
    },
    ask,
  );

describe.each(LANGUAGES)('every question kind, answered by mouse and saved (%s)', (language) => {
  const vouchers = () => vi.mocked(vouchersApi.vouchersSave) as never;

  beforeEach(async () => {
    vi.resetAllMocks();
    useCardStore.getState().close();
    useAssistantStore.getState().reset();
    vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue(closed as never);
    await setupWorld(WORLD.voucher, language);
  });
  afterEach(() => {
    useCardStore.getState().close();
  });

  it('which of these is the amount: a number button', async () => {
    const user = userEvent.setup();
    plain(
      language,
      receipt('a21', '', [
        {
          key: 'amount',
          ask: 'assistant-ask-which-amount',
          choices: [word('5000'), word('500')],
        },
      ]),
    );
    const box = await waitFor(() => questionBox(language, 'amount'));
    await user.click(
      within(box).getByRole('button', { name: (name) => visible(name) === '5,000' }),
    );
    await ready(language);
    await user.click(saveButton(language));
    await savedOnce(vouchers());
    expect(sentTo(vouchersApi.vouchersSave as never)).toContain('"5000"');
  });

  it('is this amount right: yes', async () => {
    const user = userEvent.setup();
    // Below his dues, so no other warning asks him for a second yes.
    const card = receipt('a21', '9000', [
      {
        key: 'amount_check',
        ask: 'assistant-ask-amount-check',
        choices: [word('yes'), word('no')],
      },
    ]);
    const draft = plain(language, card);
    await waitFor(() => questionBox(language, 'amount_check'));
    expect(saveButton(language), 'Save is open before he said the amount is right').toBeDisabled();
    await clickChoice(user, language, 'amount_check', 'assistant-draft-choice-amount-yes');
    await ready(language);
    await user.click(saveButton(language));
    await savedOnce(vouchers());
    expect(sentTo(vouchersApi.vouchersSave as never)).toContain('"9000"');
    expect(draft.answers).toHaveLength(1);
  });

  it('is this amount right: no, then he types the right one', async () => {
    const user = userEvent.setup();
    const card = receipt('a21', '500000', [
      {
        key: 'amount_check',
        ask: 'assistant-ask-amount-check',
        choices: [word('yes'), word('no')],
      },
    ]);
    const script = scripted(card, (input, now) => {
      const fields = now.fields.map((field) =>
        field.key !== 'amount'
          ? field
          : { ...field, text: input.key === 'amount_check' ? '' : (input.text ?? '') },
      );
      const amount = { key: 'amount', ask: 'assistant-ask-amount', choices: [] };
      const questions = input.key === 'amount_check' ? [amount] : [];
      return {
        ...now,
        fields,
        questions,
        question: questions[0] ?? null,
        missing: questions.map((one) => one.key),
      };
    });
    openCard(language, script.card);
    await clickChoice(user, language, 'amount_check', 'assistant-draft-choice-amount-no');
    await typeAnswer(user, language, 'amount', '5000');
    await ready(language);
    await user.click(saveButton(language));
    await savedOnce(vouchers());
    expect(sentTo(vouchersApi.vouchersSave as never)).toContain('"5000"');
    expect(sentTo(vouchersApi.vouchersSave as never)).not.toContain('500000');
  });

  it.each([
    ['assistant-ask-which', undefined],
    ['assistant-ask-meant', 'akrm'],
    ['assistant-ask-not-found', 'Faraz'],
  ] as const)('a person is picked from buttons (%s)', async (ask, typed) => {
    const user = userEvent.setup();
    const choices =
      ask === 'assistant-ask-meant'
        ? [record(AKRAM_OPTION)]
        : [record(AKRAM_OPTION), record(ARSHAD_OPTION)];
    plain(
      language,
      receipt('', '5000', [
        { key: 'party', ask, choices, ...(typed === undefined ? {} : { typed }) },
      ]),
    );
    const box = await waitFor(() => questionBox(language, 'party'));
    const name = language === 'ur' ? AKRAM_OPTION.name.name_ur : AKRAM_OPTION.name.name_en;
    await user.click(
      within(box).getByRole('button', { name: (words) => visible(words).includes(name) }),
    );
    await ready(language);
    await user.click(saveButton(language));
    await savedOnce(vouchers());
    expect(sentTo(vouchersApi.vouchersSave as never)).toContain('"account_id":21');
  });

  it.each(['assistant-ask-not-found', 'assistant-ask-narrow', 'assistant-ask-which'] as const)(
    'a name is typed again (%s): shown first, saved on the second press',
    async (ask) => {
      const user = userEvent.setup();
      plain(language, receipt('', '5000', [{ key: 'party', ask, choices: [], typed: 'Faraz' }]), {
        party: 'a21',
      });
      await typeAnswer(user, language, 'party', 'akram');
      await twoPresses(user, language, vouchers());
      expect(sentTo(vouchersApi.vouchersSave as never)).toContain('"account_id":21');
    },
  );

  it('the wrong side: "make it an advance" gives the advance card, which saves', async () => {
    const user = userEvent.setup();
    const card = askingCard(
      'payment',
      { party: asks, amount: has('1000'), date: has(TODAY), collector: '', narration: '' },
      [
        {
          key: 'party',
          ask: 'assistant-ask-wrong-side',
          choices: [word('advance')],
          typed: 'akram',
        },
      ],
    );
    const script = scripted(card, (input, now) =>
      input.choice === 'advance'
        ? {
            ...now,
            action: 'advance',
            fields: askingCard(
              'advance',
              { party: has('a31'), amount: has('1000'), date: has(TODAY), narration: '' },
              [],
            ).fields,
            questions: [],
            question: null,
            missing: [],
          }
        : now,
    );
    openCard(language, script.card);
    await clickChoice(user, language, 'party', 'assistant-draft-choice-make-advance');
    await ready(language);
    await user.click(saveButton(language));
    await savedOnce(vouchers());
    expect(sentTo(vouchersApi.vouchersSave as never)).toContain('"advance"');
  });

  it('what kind of entry: the button gives that card, which saves', async () => {
    const user = userEvent.setup();
    const card = askingCard(
      'receipt',
      { party: has('a31'), amount: has('1000'), date: has(TODAY), collector: '', narration: '' },
      [
        {
          key: 'type',
          ask: 'assistant-ask-type',
          choices: [word('receipt'), word('payment'), word('advance')],
        },
      ],
    );
    const script = scripted(card, (input, now) =>
      input.choice === 'payment'
        ? { ...now, action: 'payment', questions: [], question: null, missing: [] }
        : now,
    );
    openCard(language, script.card);
    await clickChoice(user, language, 'type', 'vouchers-type-payment');
    await ready(language);
    await user.click(saveButton(language));
    await savedOnce(vouchers());
    expect(sentTo(vouchersApi.vouchersSave as never)).toContain('"payment"');
  });

  describe('خرچہ', () => {
    const expense = (over: Parameters<typeof askingCard>[1], ask: DraftCard['questions']) =>
      askingCard(
        'shop_expense',
        {
          head: has('h1'),
          amount: has('300'),
          date: has(TODAY),
          paid_to: '',
          narration: '',
          ...over,
        },
        ask,
      );
    const shop = () => vi.mocked(cashbookApi.saveShopExpense) as never;

    beforeEach(async () => {
      vi.resetAllMocks();
      vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue(closed as never);
      await setupWorld(WORLD.money, language);
    });

    it('a new one or change the saved one: "a new one" saves', async () => {
      const user = userEvent.setup();
      plain(
        language,
        expense({}, [
          { key: 'mode', ask: 'assistant-ask-new-or-edit', choices: [word('new'), word('edit')] },
        ]),
      );
      await clickChoice(user, language, 'mode', 'assistant-draft-choice-mode-new');
      await ready(language);
      await user.click(saveButton(language));
      await savedOnce(shop());
    });

    it('a head that was not found, typed again', async () => {
      const user = userEvent.setup();
      plain(
        language,
        expense({ head: asks }, [
          { key: 'head', ask: 'assistant-ask-not-found-head', choices: [], typed: 'bjli' },
        ]),
        { head: 'h1' },
      );
      await typeAnswer(user, language, 'head', 'bijli');
      await twoPresses(user, language, shop());
      expect(sentTo(cashbookApi.saveShopExpense as never)).toContain('"expense_head_id":1');
    });

    it('the card says in one line what is missing while Save is locked (rule 6)', async () => {
      plain(
        language,
        expense({ amount: asks }, [{ key: 'amount', ask: 'assistant-ask-amount', choices: [] }]),
      );
      await waitFor(() => questionBox(language, 'amount'));
      expect(saveButton(language)).toBeDisabled();
      const line = theCard(language).querySelector('[data-slot="assistant-draft-locked"]');
      expect(line, 'Save looks dead: no line says why').not.toBeNull();
      expect(visible(line?.textContent ?? '')).toBe(
        visible(message(language, 'assistant-draft-locked-amount')),
      );
    });
  });
});
