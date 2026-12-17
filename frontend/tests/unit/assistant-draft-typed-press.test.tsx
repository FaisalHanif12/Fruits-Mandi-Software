// What is saved is exactly what the box shows at the moment of saving (plan 114 Section 20 rule 5, NFR-REL-1). The bug
// these tests hold down: 3000 typed, Save pressed, a 0 added while the answer was on its way, and 3,000 was written
// while the box had shown 30,000. A change after the press saves nothing: the new words are read and he presses again.
// The form is a stand-in (it is ready when the card holds what it needs, and records what it saved), so the tests are
// of the press itself: one card, a name question and a row of a list card.

import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useEffect } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { AskReply } from '../../src/bindings/AskReply';
import type { AssistantDraftAnswerInput } from '../../src/bindings/AssistantDraftAnswerInput';
import type { DraftCard } from '../../src/bindings/DraftCard';
import type { DraftList } from '../../src/bindings/DraftList';
import * as assistantApi from '../../src/features/assistant/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { DraftCardView } from '../../src/features/assistant/draft/DraftCardView';
import type { DraftFormProps } from '../../src/features/assistant/draft/forms/types';
import * as listApi from '../../src/features/assistant/draft/list/api';
import { ListCardView } from '../../src/features/assistant/draft/list/ListCardView';
import { useListStore } from '../../src/features/assistant/draft/list/list-store';
import { useTypedStore } from '../../src/features/assistant/draft/typed';
import { LANGUAGES, type Language } from '../../src/i18n';
import { useLanguageStore } from '../../src/shared/i18n';
import * as urduApi from '../../src/shared/urdu/api';
import replyReady from '../fixtures/assistant_reply_draft_ready.json';
import { cardOf } from '../helpers/draft-forms';
import { message, renderIn, visible } from '../helpers/render';
import { suggestionsFor } from '../helpers/translit';

vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/assistant/draft/list/api');
vi.mock('../../src/features/assistant/draft/ActionForm', () => ({
  ActionForm: (props: DraftFormProps) => <Standing {...props} />,
}));

/** What each save wrote: the text of every box at that moment. */
const saves: Record<string, string>[] = [];

function Standing({ card, onState, registerSave }: DraftFormProps) {
  const filled = card.fields.filter((field) => field.required).every((field) => field.text !== '');
  useEffect(() => {
    onState({ ready: filled, warnings: [], needsConfirm: false, saving: false });
  });
  useEffect(() => {
    registerSave(() => {
      saves.push(Object.fromEntries(card.fields.map((field) => [field.key, field.text])));
      return Promise.resolve({
        entityId: 1,
        number: 1,
        code: null,
        action: card.action,
        balanceAfter: null,
        cashAfter: null,
      });
    });
  });
  return (
    <p data-testid={`figures-${card.draft_id}`}>{card.fields.map((f) => f.text).join(' | ')}</p>
  );
}

const READY = replyReady as unknown as AskReply;

/** A shop expense card that asks its amount, or a new city that asks its name. */
function asking(kind: 'amount' | 'name', draftId: string): DraftCard {
  const card =
    kind === 'amount'
      ? cardOf('shop_expense', {
          head: { text: 'h1', required: true },
          amount: { text: '', required: true },
        })
      : cardOf('city', {
          name_ur: { text: '', required: true },
          name_en: { text: '', required: true },
        });
  const key = kind === 'amount' ? 'amount' : 'name_ur';
  const question = {
    key,
    ask: kind === 'amount' ? 'assistant-ask-amount' : 'assistant-ask-name',
    choices: [],
  };
  return {
    ...card,
    draft_id: draftId,
    missing: card.fields.filter((field) => field.text === '').map((field) => field.key),
    question,
    questions: [question],
  };
}

/** The app reads an answer into its box and drops the question; each answer waits until the test lets it through. */
function held(start: DraftCard, reply: (card: DraftCard) => AskReply) {
  let card = start;
  const waiting: (() => void)[] = [];
  const answers: AssistantDraftAnswerInput[] = [];
  vi.mocked(assistantApi.assistantDraftAnswer).mockImplementation((input) => {
    answers.push(input);
    return new Promise<AskReply>((resolve) => {
      waiting.push(() => {
        const fields = card.fields.map((field) =>
          field.key === input.key ? { ...field, text: input.text ?? '' } : field,
        );
        card = {
          ...card,
          fields,
          missing: card.missing.filter((key) => key !== input.key),
          question: null,
          questions: [],
        };
        resolve(reply(card));
      });
    });
  });
  return {
    answers,
    release: async () => {
      await act(async () => {
        waiting.splice(0).forEach((go) => {
          go();
        });
        await new Promise((done) => setTimeout(done, 20));
      });
    },
  };
}

const saveButton = (id: string) =>
  screen.getByRole('button', {
    name: (name: string) => visible(name) === `${message('en', id)}F10`,
  });

function draw(node: React.ReactNode, language: Language = 'en') {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  renderIn(language, <QueryClientProvider client={client}>{node}</QueryClientProvider>);
}

/** Lets every answer through, then gives the press time to do what it will. */
async function finish(backend: ReturnType<typeof held>) {
  for (let turn = 0; turn < 4; turn += 1) await backend.release();
  await act(async () => {
    await new Promise((done) => setTimeout(done, 100));
  });
}

beforeEach(() => {
  useLanguageStore.setState({ language: 'en' });
  vi.clearAllMocks();
  saves.length = 0;
  useCardStore.getState().close();
  useListStore.getState().close();
  useTypedStore.setState({ texts: {}, names: {}, questions: {} });
  vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue({} as never);
  vi.mocked(urduApi.translitSuggest).mockImplementation(({ text, direction }) =>
    Promise.resolve(suggestionsFor({}, text, direction)),
  );
});

describe('a change after the press is never saved unseen', () => {
  it('saves nothing when a 0 is added while 3000 is being read, then saves 30000 on the next press', async () => {
    const user = userEvent.setup();
    const card = asking('amount', 'd-one');
    const backend = held(card, (next) => ({ ...READY, draft: next }));
    useCardStore.getState().openCard(1, card, Date.now());
    draw(<DraftCardView />);
    const box = screen.getByRole('textbox', {
      name: message('en', 'assistant-draft-answer-label'),
    });
    await user.type(box, '3000');
    await user.click(saveButton('assistant-draft-save'));
    await user.type(box, '0');
    expect(box).toHaveValue('30000');
    await finish(backend);
    expect(saves).toEqual([]);
    // His words stay in their box, and are sent by the next press.
    expect(box).toHaveValue('30000');
    expect(backend.answers.map((answer) => answer.text)).toEqual(['3000']);
    await user.click(saveButton('assistant-draft-save'));
    await finish(backend);
    expect(backend.answers.map((answer) => answer.text)).toEqual(['3000', '30000']);
    expect(saves).toEqual([{ head: 'h1', amount: '30000' }]);
  });

  it('never reads a half typed figure by itself', async () => {
    const user = userEvent.setup();
    const card = asking('amount', 'd-half');
    const backend = held(card, (next) => ({ ...READY, draft: next }));
    useCardStore.getState().openCard(1, card, Date.now());
    draw(<DraftCardView />);
    const box = screen.getByRole('textbox', {
      name: message('en', 'assistant-draft-answer-label'),
    });
    await user.type(box, '3000');
    await user.click(saveButton('assistant-draft-save'));
    await user.clear(box);
    await user.type(box, '5');
    await finish(backend);
    expect(backend.answers.map((answer) => answer.text)).toEqual(['3000']);
    expect(box).toHaveValue('5');
    expect(box).toHaveFocus();
    await user.type(box, '000');
    await user.click(saveButton('assistant-draft-save'));
    await finish(backend);
    expect(saves).toEqual([{ head: 'h1', amount: '5000' }]);
  });

  it('reads the new words when Enter asks for them while the first are on their way', async () => {
    const user = userEvent.setup();
    const card = asking('amount', 'd-enter');
    const backend = held(card, (next) => ({ ...READY, draft: next }));
    useCardStore.getState().openCard(1, card, Date.now());
    draw(<DraftCardView />);
    const box = screen.getByRole('textbox', {
      name: message('en', 'assistant-draft-answer-label'),
    });
    await user.type(box, '3000{Enter}');
    await user.type(box, '0{Enter}');
    await finish(backend);
    expect(backend.answers.map((answer) => answer.text)).toEqual(['3000', '30000']);
    expect(screen.getByTestId('figures-d-enter')).toHaveTextContent('30000');
    expect(saves).toEqual([]);
  });

  it('keeps a box he emptied while it was being read, and saves nothing', async () => {
    const user = userEvent.setup();
    const card = asking('amount', 'd-clear');
    const backend = held(card, (next) => ({ ...READY, draft: next }));
    useCardStore.getState().openCard(1, card, Date.now());
    draw(<DraftCardView />);
    const box = screen.getByRole('textbox', {
      name: message('en', 'assistant-draft-answer-label'),
    });
    await user.type(box, '3000');
    await user.click(saveButton('assistant-draft-save'));
    await user.clear(box);
    await finish(backend);
    expect(saves).toEqual([]);
    expect(box).toHaveValue('');
    expect(saveButton('assistant-draft-save')).toBeDisabled();
  });

  it('saves nothing when a name is changed while it is being read', async () => {
    const user = userEvent.setup();
    const card = asking('name', 'd-name');
    const backend = held(card, (next) => ({ ...READY, draft: next }));
    useCardStore.getState().openCard(1, card, Date.now());
    draw(<DraftCardView />);
    const english = screen.getByLabelText(message('en', 'accounts-field-name-en'));
    await user.type(screen.getByLabelText(message('en', 'accounts-field-name-ur')), 'بون');
    await user.type(english, 'Boon');
    await user.click(saveButton('assistant-draft-save'));
    await user.type(english, 'e');
    await finish(backend);
    expect(saves).toEqual([]);
    expect(screen.getByLabelText(message('en', 'accounts-field-name-en'))).toHaveValue('Boone');
    await user.click(saveButton('assistant-draft-save'));
    await finish(backend);
    expect(saves).toEqual([{ name_ur: 'بون', name_en: 'Boone' }]);
  });

  it('saves no row of a list when its box is changed while it is being read', async () => {
    const user = userEvent.setup();
    const card = asking('amount', 'd-row');
    const row = { number: 1, card, name: null, amount: null, state: 'asks', unknown_name: null };
    const list = {
      list_id: 'l1',
      rows: [row],
      totals: { count: 0, money_in: 0, money_out: 0, cash_after: 0 },
      unread: [],
      too_many: false,
    } as unknown as DraftList;
    const backend = held(card, (next) => {
      const read = { ...list, rows: [{ ...row, card: next, state: 'ready' }] };
      return { ...READY, draft: undefined, list: read } as unknown as AskReply;
    });
    vi.mocked(listApi.assistantListRefresh).mockResolvedValue({ list } as never);
    useListStore.getState().show(1, list, Date.now());
    draw(<ListCardView />);
    const line = screen.getByRole('listitem');
    const box = within(line).getByRole('textbox', {
      name: message('en', 'assistant-draft-answer-label'),
    });
    await user.type(box, '3000');
    await user.click(saveButton('assistant-draft-list-save-all'));
    await user.type(box, '0');
    await finish(backend);
    expect(saves).toEqual([]);
    expect(
      within(line).getByRole('textbox', { name: message('en', 'assistant-draft-answer-label') }),
    ).toHaveValue('30000');
    await user.click(saveButton('assistant-draft-list-save-all'));
    await finish(backend);
    expect(saves).toEqual([{ head: 'h1', amount: '30000' }]);
  });
});

// PRD FR-7.98 (v1.79): the amount of a new account is its opening balance; the card says who owes whom before the press.
describe.each(LANGUAGES)('a new account says who owes whom (%s)', (language) => {
  it('names the side in words and switches it with one press', async () => {
    useLanguageStore.setState({ language });
    const user = userEvent.setup();
    const card = cardOf('account', {
      kind: { text: 'buyer', required: true },
      name_ur: { text: 'علی', required: true },
      name_en: { text: 'Ali', required: true },
      opening_side: { text: 'dr', required: true },
      opening_amount: { text: '50000', required: true },
    });
    useCardStore.getState().openCard(1, card, Date.now());
    draw(<DraftCardView />, language);
    const name = language === 'ur' ? 'علی' : 'Ali';
    const words = () =>
      visible(document.querySelector('[data-slot="assistant-draft-owes"] span')?.textContent);
    const said = (id: string) => visible(message(language, id, { name, amount: '50,000' }));
    expect(words()).toBe(said('assistant-draft-owes-shop'));
    await user.click(
      screen.getByRole('button', {
        name: (n) => visible(n) === visible(message(language, 'assistant-draft-owes-to-jama')),
      }),
    );
    expect(words()).toBe(said('assistant-draft-owes-them'));
    expect(
      useCardStore.getState().open?.card.fields.find((field) => field.key === 'opening_side')?.text,
    ).toBe('cr');
  });
});
