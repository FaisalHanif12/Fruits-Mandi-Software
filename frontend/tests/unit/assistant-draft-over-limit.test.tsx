// An amount above the limit (plan 114 Section 21 point 2, PRD v1.78, FR-7.99). Above 5 crore nothing sends the Owner to
// the full form, because the form refuses it too: not the words and not a button. A lower limit he set himself still
// offers it. An amount typed into an open card and refused keeps the card and the text, with the refusal under the box,
// on a card and on a row of a list. And "nothing left to sell" says where: the shop or the garden (ERR_NOTHING_TO_SELL).

import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useEffect } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { DraftCard } from '../../src/bindings/DraftCard';
import type { DraftList } from '../../src/bindings/DraftList';
import type { UiErrorItem } from '../../src/bindings/UiErrorItem';
import * as assistantApi from '../../src/features/assistant/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { DraftCardView } from '../../src/features/assistant/draft/DraftCardView';
import type { DraftFormProps } from '../../src/features/assistant/draft/forms/types';
import { ListCardView } from '../../src/features/assistant/draft/list/ListCardView';
import { useListStore } from '../../src/features/assistant/draft/list/list-store';
import { useTypedStore } from '../../src/features/assistant/draft/typed';
import { LANGUAGES, type Language } from '../../src/i18n';
import { CommandError } from '../../src/shared/api/invoke';
import { useLanguageStore } from '../../src/shared/i18n';
import { ErrorMessage, type ErrorLike } from '../../src/shared/ui';
import * as urduApi from '../../src/shared/urdu/api';
import { cardOf } from '../helpers/draft-forms';
import { message, renderIn, visible } from '../helpers/render';
import { suggestionsFor } from '../helpers/translit';

vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/assistant/draft/list/api');
vi.mock('../../src/features/assistant/navigation', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  useAssistantNavigation: () => ({
    openCard: () => Promise.resolve(true),
    openEntry: () => undefined,
    openSettings: () => undefined,
  }),
}));
vi.mock('../../src/features/assistant/draft/ActionForm', () => ({
  ActionForm: (props: DraftFormProps) => <Standing {...props} />,
}));

/** A stand-in form: ready once every compulsory box is filled. */
function Standing({ card, onState, registerSave }: DraftFormProps) {
  const filled = card.fields.filter((field) => field.required).every((field) => field.text !== '');
  useEffect(() => {
    onState({ ready: filled, warnings: [], needsConfirm: false, saving: false });
  });
  useEffect(() => {
    registerSave(() => Promise.reject(new Error('nothing is saved in these tests')));
  });
  return null;
}

/** One crore rupees in paisa. */
const CRORE = 1_000_000_000;
/** Words that send him to the full form. */
const OFFERS: Record<Language, string> = { ur: 'مکمل فارم سے', en: 'Use the full form' };

/** The refusal of a typed answer: amount_paisa above the limit_paisa, on the answer's "text". */
const refusal = (limit: number, field = 'text'): UiErrorItem => ({
  code: 'ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT',
  field,
  values: { reason: 'named', amount_paisa: 6 * limit, limit_paisa: limit },
});

function said(language: Language, item: ErrorLike): string {
  const view = renderIn(
    language,
    <ErrorMessage item={item}>
      <p data-testid="words" />
    </ErrorMessage>,
  );
  const words = visible(screen.getByTestId('words').textContent);
  view.unmount();
  return words;
}

/** A shop expense that asks its amount. */
function asking(draftId: string): DraftCard {
  const card = cardOf('shop_expense', {
    head: { text: 'h1', required: true },
    amount: { text: '', required: true },
  });
  const question = { key: 'amount', ask: 'assistant-ask-amount', choices: [] };
  return { ...card, draft_id: draftId, missing: ['amount'], question, questions: [question] };
}

function draw(node: React.ReactNode, language: Language) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  renderIn(language, <QueryClientProvider client={client}>{node}</QueryClientProvider>);
}

function refusing(limit: number) {
  vi.mocked(assistantApi.assistantDraftAnswer).mockRejectedValue(
    new CommandError({ ok: false, errors: [refusal(limit)], ref: '' }),
  );
}

/** The "full form" button or link, by its words. */
const fullForm = (scope: HTMLElement, language: Language) =>
  within(scope).queryByText(
    (content) => visible(content) === message(language, 'assistant-line-full-form'),
  );

beforeEach(() => {
  vi.clearAllMocks();
  useLanguageStore.setState({ language: 'en' });
  useCardStore.getState().close();
  useListStore.getState().close();
  useTypedStore.setState({ texts: {}, names: {}, questions: {} });
  vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue({} as never);
  vi.mocked(urduApi.translitSuggest).mockImplementation(({ text, direction }) =>
    Promise.resolve(suggestionsFor({}, text, direction)),
  );
});

describe.each(LANGUAGES)('the words of a refusal (%s)', (language) => {
  it('points to the full form only when the form would take the amount', () => {
    const most = said(language, refusal(5 * CRORE));
    expect(most).toMatch(/5,00,00,000|50,000,000/);
    expect(most).not.toContain(OFFERS[language]);
    expect(said(language, refusal(CRORE / 100))).toContain(OFFERS[language]);
    // The lines of a جنرل entry together: the form takes each of them.
    expect(said(language, refusal(5 * CRORE, 'l1_amount'))).toContain(OFFERS[language]);
  });

  it('says where nothing is left to sell: the shop, the garden or a lot', () => {
    const where = (values: Record<string, string>) =>
      said(language, { code: 'ERR_NOTHING_TO_SELL', values });
    const [shop, garden, lot] = [where({ where: 'shop' }), where({ where: 'garden' }), where({})];
    expect(new Set([shop, garden, lot]).size).toBe(3);
    expect(shop).toContain(language === 'ur' ? 'دکان' : 'shop');
    expect(garden).toContain(language === 'ur' ? 'باغ' : 'Garden');
    expect(lot).toBe(message(language, 'err-nothing-to-sell', { where: '' }));
  });
});

describe.each(LANGUAGES)('an amount typed into an open card and refused (%s)', (language) => {
  it.each([
    [5 * CRORE, false],
    [CRORE / 100, true],
  ])('keeps the card and the text, the refusal under the box (limit %i)', async (limit, offers) => {
    useLanguageStore.setState({ language });
    const user = userEvent.setup();
    refusing(limit);
    useCardStore.getState().openCard(1, asking('d-card'), Date.now());
    draw(<DraftCardView />, language);
    const box = screen.getByRole('textbox', {
      name: message(language, 'assistant-draft-answer-label'),
    });
    await user.type(box, '60000000{Enter}');
    const words = await screen.findByRole('alert');
    expect(box).toHaveValue('60000000');
    expect(box.compareDocumentPosition(words) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
    expect(useCardStore.getState().open?.stage).toBe('open');
    expect(fullForm(document.body, language) !== null).toBe(offers);
  });

  it.each([
    [5 * CRORE, false],
    [CRORE / 100, true],
  ])('does the same on a row of a list (limit %i)', async (limit, offers) => {
    useLanguageStore.setState({ language });
    const user = userEvent.setup();
    refusing(limit);
    const card = asking('d-row');
    const row = { number: 1, card, name: null, amount: null, state: 'asks', unknown_name: null };
    useListStore.getState().show(
      1,
      {
        list_id: 'l1',
        rows: [row],
        totals: { count: 0, money_in: 0, money_out: 0, cash_after: 0 },
        unread: [],
        too_many: false,
      } as unknown as DraftList,
      Date.now(),
    );
    draw(<ListCardView />, language);
    const line = screen.getByRole('listitem');
    const box = within(line).getByRole('textbox', {
      name: message(language, 'assistant-draft-answer-label'),
    });
    await user.type(box, '60000000{Enter}');
    const words = await within(line).findByRole('alert');
    expect(box).toHaveValue('60000000');
    expect(box.compareDocumentPosition(words) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
    await waitFor(() => {
      expect(fullForm(line, language) !== null).toBe(offers);
    });
  });
});
