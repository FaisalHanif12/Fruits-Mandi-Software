// "This part of your message is not on this card" (plan 114 Section 21 point 25, PRD FR-7.97, FR-7.99, S16): the card is
// ready, but a number of his message is on none of its boxes, and the app stopped asking the model. The backend sends
// ErrAssistantNumberLeftOut as a warning on the card, with the part of his message as he typed it (`line`). The card
// shows it as the amber note of every warning, asks his own yes before it saves, and drops it when the next card from
// the backend has no warning. It holds for a new account card and for one row of a list, in the Urdu and the English app.
// The code is not in the generated types until `pnpm gen:types` lists it, so it is built through `unknown` here.

import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { AskReply } from '../../src/bindings/AskReply';
import type { DraftCard } from '../../src/bindings/DraftCard';
import type { DraftList } from '../../src/bindings/DraftList';
import type { FieldError } from '../../src/bindings/FieldError';
import * as assistantApi from '../../src/features/assistant/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { ListCardView } from '../../src/features/assistant/draft/list/ListCardView';
import { useListStore } from '../../src/features/assistant/draft/list/list-store';
import * as listApi from '../../src/features/assistant/draft/list/api';
import { useAssistantStore } from '../../src/features/assistant/store';
import { LANGUAGES, type Language } from '../../src/i18n';
import * as accountApi from '../../src/shared/accounts/api';
import { useLanguageStore } from '../../src/shared/i18n';
import * as searchApi from '../../src/shared/search/api';
import * as urduApi from '../../src/shared/urdu/api';
import closed from '../fixtures/assistant_draft_close.json';
import replyReady from '../fixtures/assistant_reply_draft_ready.json';
import { press } from '../helpers/app';
import {
  boxOf,
  named,
  renderShellRouted,
  resetAssistantFakes,
  setLanguage,
} from '../helpers/assistant-shell';
import { cardOf, fakeWords } from '../helpers/draft-forms';
import { message, renderIn, visible } from '../helpers/render';

vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/reports/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/masters/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/assistant/draft/forms/api');
vi.mock('../../src/features/assistant/draft/list/api');

/** The part of his message that was left out, as he typed it: Roman Urdu, inside an Urdu sentence in the Urdu app. */
const LINE = 'pehle ka baqaya 12000';
/** A long part: it has to wrap, and no word of it may be cut. */
const LONG_LINE =
  'pehle ka baqaya 12000 aur uske upar wala purana hisaab jo pichle saal ke aakhir tak ka baqi hai 3500000';

/** The warning as the backend sends it: on the card itself, so its field names no box. */
function leftOut(line: string): FieldError {
  return {
    code: 'ERR_ASSISTANT_NUMBER_LEFT_OUT',
    field: '',
    values: { line },
  } as unknown as FieldError;
}

/** The new buyer of "naya gahak tariq banao, limit 50000, pehle ka baqaya 12000": ready, and the 12,000 on no box. */
function newBuyer(id: string, warnings: FieldError[]): DraftCard {
  const card = cardOf('account', {
    kind: { text: 'buyer', required: true },
    name_ur: { text: 'طارق محمود', required: true },
    name_en: { text: 'Tariq Mehmood', required: true },
    opening_side: { text: 'none', required: true },
    credit_limit: '50000',
  });
  return { ...card, draft_id: id, warnings };
}

/** The element that holds exactly these words (not the one around it). */
function sayingOnly(expected: string) {
  return (_content: string, element: Element | null): boolean =>
    element !== null &&
    visible(element.textContent) === expected &&
    ![...element.children].some((child) => visible(child.textContent) === expected);
}

const wordsOf = (language: Language, line: string) =>
  visible(message(language, 'err-assistant-number-left-out', { line }));

function fakeAccountForms() {
  fakeWords();
  vi.mocked(urduApi.translitSuggest).mockResolvedValue({ items: [] });
  vi.mocked(urduApi.translitLearn).mockResolvedValue(null);
  vi.mocked(searchApi.searchMasters).mockResolvedValue([]);
  vi.mocked(searchApi.searchRecent).mockResolvedValue([]);
  vi.mocked(searchApi.searchTouch).mockResolvedValue(null);
  vi.mocked(accountApi.accountsNextCode).mockResolvedValue('0022');
  vi.mocked(accountApi.accountsSimilar).mockResolvedValue([]);
}

beforeEach(() => {
  resetAssistantFakes();
  useCardStore.getState().close();
  useListStore.getState().close();
  useListStore.getState().dropWaiting();
  fakeAccountForms();
  vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue(closed as never);
});

afterEach(() => {
  useCardStore.getState().close();
  useListStore.getState().close();
  useAssistantStore.getState().reset();
});

describe.each(LANGUAGES)('a number left out of the card (%s)', (language) => {
  beforeEach(() => {
    setLanguage(language);
    useLanguageStore.setState({ language });
  });

  async function openCard(warnings: FieldError[]) {
    await renderShellRouted();
    const base = replyReady as unknown as AskReply;
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue({
      ...base,
      draft: newBuyer('d-left-1', warnings),
    });
    const user = userEvent.setup();
    press('F1');
    await user.type(
      boxOf(language),
      'naya gahak tariq banao, limit 50000, pehle ka baqaya 12000{Enter}',
    );
    const card = await screen.findByRole('region', {
      name: message(language, 'assistant-draft-label'),
    });
    return { user, card };
  }

  it('shows the note on a new account card, asks his yes before Save, and drops the note with the next card', async () => {
    const { user, card } = await openCard([leftOut(LINE)]);
    const note = await within(card).findByText(sayingOnly(wordsOf(language, LINE)));
    const line = note.closest('[role="status"]');
    expect(line, 'the note is the amber note of a warning').not.toBeNull();
    // His own part of the message stays in one piece, in the order he typed it, inside its own isolating marks.
    expect(note.textContent).toContain(`⁨${LINE}⁩`);

    // Like every warning: his yes is on the line of the note, and Save waits for it.
    const yes = within(card).getByRole('button', { name: named(language, 'assistant-line-yes') });
    expect(line).toContainElement(yes);
    const save = within(card).getByRole('button', {
      name: (name) => visible(name) === `${message(language, 'assistant-draft-save')}F10`,
    });
    expect(save).toBeDisabled();
    await user.click(yes);
    await waitFor(() => {
      expect(save).toBeEnabled();
    });

    // The backend's next card has no warning: the note goes, and so does the need of a yes.
    act(() => {
      useCardStore.getState().updateCard(newBuyer('d-left-1', []), Date.now(), 'reply');
    });
    await waitFor(() => {
      expect(within(card).queryByText(sayingOnly(wordsOf(language, LINE)))).toBeNull();
    });
    expect(
      within(card).queryByRole('button', { name: named(language, 'assistant-line-yes') }),
    ).toBeNull();
    expect(save).toBeEnabled();
  });

  it('a long part wraps, and every word of it is on the note', async () => {
    const { card } = await openCard([leftOut(LONG_LINE)]);
    const note = await within(card).findByText(sayingOnly(wordsOf(language, LONG_LINE)));
    // It may break at any place, so a part with no spaces cannot push the card sideways.
    expect(note.className).toContain('break-words');
  });

  describe('one row of a list', () => {
    const row = (number: number, warnings: FieldError[]) => ({
      number,
      card: { ...newBuyer(`d-row-${String(number)}`, warnings) },
      name: null,
      amount: 0,
      state: 'ready',
      unknown_name: null,
    });
    const listOf = (warned: FieldError[]) =>
      ({
        list_id: 'l-left',
        rows: [row(1, []), row(2, warned)],
        totals: { count: 2, money_in: 0, money_out: 0, cash_after: 6148400 },
        unread: [],
        too_many: false,
      }) as unknown as DraftList;

    async function showList(warned: FieldError[]) {
      const list = listOf(warned);
      vi.mocked(listApi.assistantListRefresh).mockResolvedValue({ list } as never);
      useListStore.getState().show(1, list, Date.now());
      const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
      renderIn(
        language,
        <QueryClientProvider client={client}>
          <ListCardView />
        </QueryClientProvider>,
      );
      const rows = await screen.findAllByRole('listitem');
      const [one, two] = rows;
      if (one === undefined || two === undefined) throw new Error('The list has two rows.');
      return { one, two };
    }

    it('shows the note on that row only, asks his yes on it, and drops it when the row comes again without it', async () => {
      const { one, two } = await showList([leftOut(LINE)]);
      const words = wordsOf(language, LINE);
      const note = await within(two).findByText(sayingOnly(words));
      expect(within(one).queryByText(sayingOnly(words))).toBeNull();
      expect(note.textContent).toContain(`⁨${LINE}⁩`);

      // His yes is on the line of the note of that row; the other row needs none.
      const yes = within(two).getByRole('button', { name: named(language, 'assistant-line-yes') });
      expect(note.closest('[role="status"]')).toContainElement(yes);
      expect(
        within(one).queryByRole('button', { name: named(language, 'assistant-line-yes') }),
      ).toBeNull();
      const user = userEvent.setup();
      await user.click(yes);
      expect(visible(two.textContent)).toContain(
        visible(message(language, 'assistant-line-yes-given')),
      );

      // The row comes again from the backend with no warning: the note goes.
      act(() => {
        useListStore.getState().update(listOf([]), Date.now(), 'reply');
      });
      await waitFor(() => {
        expect(within(two).queryByText(sayingOnly(words))).toBeNull();
      });
      expect(
        within(two).queryByRole('button', { name: named(language, 'assistant-line-yes') }),
      ).toBeNull();
    });
  });
});
