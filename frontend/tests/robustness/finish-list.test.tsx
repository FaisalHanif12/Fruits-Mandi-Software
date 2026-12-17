// Plan 114 Section 20 F1 on the list card: a row asks its amount or its party, the Owner types or clicks (never Enter)
// and clicks "سب محفوظ کریں" or the row's own save once. Every row is saved once, with what he gave. A figure in words
// is shown first and saved on the second press. In Urdu and in English.

import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, render, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { LocalizationProvider } from '@fluent/react';
import { Direction } from 'radix-ui';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { AskReply } from '../../src/bindings/AskReply';
import type { DraftList } from '../../src/bindings/DraftList';
import type { DraftListRow } from '../../src/bindings/DraftListRow';
import * as assistantApi from '../../src/features/assistant/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import * as formsApi from '../../src/features/assistant/draft/forms/api';
import * as listApi from '../../src/features/assistant/draft/list/api';
import { ListCardView } from '../../src/features/assistant/draft/list/ListCardView';
import { useListStore } from '../../src/features/assistant/draft/list/list-store';
import * as vouchersApi from '../../src/features/vouchers/api';
import { LANGUAGES, type Language } from '../../src/i18n';
import { createLocalization } from '../../src/i18n/localization';
import { directionOf, useLanguageStore } from '../../src/shared/i18n';
import * as urduApi from '../../src/shared/urdu/api';
import replyReady from '../fixtures/assistant_reply_draft_ready.json';
import { fakeAccountSearch, fakeAccounts } from '../helpers/accounts';
import { cardOf, fakeWords } from '../helpers/draft-forms';
import { message, visible } from '../helpers/render';
import { suggestionsFor } from '../helpers/translit';
import { AKRAM, RAHIM, fakeVouchers } from '../helpers/vouchers';
import { must } from '../helpers/must';
import { settle } from './finish-backend';

vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/assistant/draft/forms/api');
vi.mock('../../src/features/assistant/draft/list/api');

function receipt(number: number, party: string, amount: string): DraftListRow {
  const card = cardOf('receipt', {
    party: { text: party, required: true },
    amount: { text: amount, required: true },
    date: { text: '2026-10-10', required: true },
  });
  const asked = [
    ...(party === '' ? [{ key: 'party', ask: 'assistant-ask-party', choices: [] }] : []),
    ...(amount === '' ? [{ key: 'amount', ask: 'assistant-ask-amount', choices: [] }] : []),
  ];
  return {
    number,
    card: {
      ...card,
      draft_id: `d${String(number)}`,
      missing: asked.map((one) => one.key),
      questions: asked,
      question: asked[0] ?? null,
    },
    name: null,
    amount: amount === '' ? null : ((Number(amount) * 100) as never),
    state: asked.length === 0 ? 'ready' : 'asks',
    unknown_name: null,
    saved: null,
  };
}

const listOf = (rows: DraftListRow[]) =>
  ({
    list_id: 'l1',
    rows,
    totals: { count: rows.length, money_in: 0, money_out: 0, cash_after: 6148400 },
    unread: [],
    too_many: false,
  }) as unknown as DraftList;

/**
 * The backend's list: an answer fills the row's box; "30 hazar" reads as 30000 and a name as its account.
 * `hold`: every answer waits until `release` lets it through.
 */
function fakeList(rows: DraftListRow[], hold = false) {
  const waiting: (() => void)[] = [];
  let list = listOf(rows);
  const answers: { draft_id: string; key: string; text: string | null }[] = [];
  vi.mocked(listApi.assistantListRefresh).mockImplementation(() =>
    Promise.resolve({ list } as never),
  );
  vi.mocked(assistantApi.assistantDraftAnswer).mockImplementation((input) => {
    answers.push(input);
    const given = (input.text ?? input.choice ?? '').trim();
    const read = { '30 hazar': '30000', '9 hazar': '9000', akram: 'a21' }[given] ?? given;
    list = listOf(
      list.rows.map((row) => {
        if (row.card.draft_id !== input.draft_id) return row;
        const questions = row.card.questions.filter((one) => one.key !== input.key);
        return {
          ...row,
          card: {
            ...row.card,
            fields: row.card.fields.map((field) =>
              field.key === input.key ? { ...field, text: read } : field,
            ),
            missing: row.card.missing.filter((key) => key !== input.key),
            questions,
            question: questions[0] ?? null,
          },
          state: questions.length === 0 ? 'ready' : 'asks',
        };
      }),
    );
    const base: AskReply = { ...(replyReady as unknown as AskReply), outcome: 'draft', list };
    delete base.draft;
    if (!hold) return Promise.resolve(base);
    return new Promise<AskReply>((resolve) => {
      waiting.push(() => {
        resolve(base);
      });
    });
  });
  const release = async () => {
    for (let turn = 0; turn < 3; turn += 1) {
      await act(async () => {
        waiting.splice(0).forEach((go) => {
          go();
        });
        await Promise.resolve();
      });
      await settle(400);
    }
  };
  return { list, answers, release };
}

function show(language: Language, list: DraftList) {
  act(() => {
    useLanguageStore.setState({ language });
  });
  useListStore.getState().show(1, list, Date.now());
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const dir = directionOf(language);
  render(
    <LocalizationProvider l10n={createLocalization(language)}>
      <Direction.Provider dir={dir}>
        <div lang={language} dir={dir}>
          <QueryClientProvider client={client}>
            <ListCardView />
          </QueryClientProvider>
        </div>
      </Direction.Provider>
    </LocalizationProvider>,
  );
}

const saveAllButton = () => {
  const found = document.querySelector<HTMLButtonElement>('[data-list-save-all] button');
  if (found === null) throw new Error('The list has no save all button.');
  return found;
};

/** The typed box of a row's question, by the row's place. */
async function rowBox(key: string): Promise<HTMLInputElement> {
  const question = await waitFor(() => {
    const found = document.querySelector<HTMLElement>(`[data-draft-question="${key}"]`);
    if (found === null) throw new Error(`no row asks "${key}"`);
    return found;
  });
  return within(question).getByRole<HTMLInputElement>('textbox');
}

const saves = () => vi.mocked(vouchersApi.vouchersSave);

async function saveAllOnce(user: ReturnType<typeof userEvent.setup>) {
  await waitFor(
    () => {
      expect(saveAllButton(), 'save all is locked after he filled the rows (rule 1)').toBeEnabled();
    },
    { timeout: 4000 },
  );
  await user.click(saveAllButton());
}

async function savedRows(amounts: string[]) {
  await waitFor(
    () => {
      expect(saves()).toHaveBeenCalledTimes(amounts.length);
    },
    { timeout: 6000 },
  );
  await settle(400);
  expect(saves(), 'a row was saved twice').toHaveBeenCalledTimes(amounts.length);
  const sent = saves().mock.calls.map((call) => JSON.stringify(call[0]));
  amounts.forEach((amount, at) => {
    expect(sent[at]).toContain(`"${amount}"`);
  });
}

describe.each(LANGUAGES)('the list card: typed rows saved by the mouse (%s)', (language) => {
  beforeEach(() => {
    vi.resetAllMocks();
    useListStore.getState().close();
    useListStore.getState().dropWaiting();
    useCardStore.getState().close();
    useLanguageStore.setState({ language });
    fakeAccounts([AKRAM, RAHIM]);
    fakeAccountSearch([AKRAM, RAHIM]);
    fakeWords();
    fakeVouchers();
    vi.mocked(urduApi.translitSuggest).mockImplementation(({ text, direction }) =>
      Promise.resolve(suggestionsFor({}, text, direction)),
    );
    vi.mocked(formsApi.amountWords).mockResolvedValue({ words: null });
    vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue({} as never);
  });
  afterEach(() => {
    cleanup();
    useListStore.getState().close();
  });

  it('a row asks its amount: typed, then save all once saves both rows', async () => {
    const user = userEvent.setup();
    const fake = fakeList([receipt(1, `a${String(AKRAM.id)}`, '1000'), receipt(2, 'a31', '')]);
    show(language, fake.list);
    const box = await rowBox('amount');
    await user.click(box);
    await user.type(box, '2000');
    await saveAllOnce(user);
    await savedRows(['1000', '2000']);
    expect(fake.answers).toHaveLength(1);
  });

  it('two rows ask: both typed, save all once saves both', async () => {
    const user = userEvent.setup();
    const fake = fakeList([receipt(1, 'a21', ''), receipt(2, 'a31', '')]);
    show(language, fake.list);
    const boxes = await waitFor(() => {
      const found = [
        ...document.querySelectorAll<HTMLInputElement>('[data-draft-question="amount"] input'),
      ];
      expect(found).toHaveLength(2);
      return found;
    });
    await user.click(must(boxes[0]));
    await user.type(must(boxes[0]), '700');
    // Leaving the first box sends it (rule 4); the second is sent by the press.
    await user.click(must(boxes[1]));
    await user.type(must(boxes[1]), '900');
    await saveAllOnce(user);
    await savedRows(['700', '900']);
    expect(fake.answers).toHaveLength(2);
  });

  it('typed on in a row after save all: nothing is saved until he presses again', async () => {
    const user = userEvent.setup();
    const fake = fakeList(
      [receipt(1, `a${String(AKRAM.id)}`, '1000'), receipt(2, 'a31', '')],
      true,
    );
    show(language, fake.list);
    const box = await rowBox('amount');
    await user.click(box);
    await user.type(box, '200');
    await saveAllOnce(user);
    await user.click(box);
    await user.type(box, '0');
    // A box locked while sending keeps 200, and then 200 is what he sees.
    const seen = box.value;
    await fake.release();
    if (seen !== '200') {
      expect(saves(), 'saved although he typed on after the press').not.toHaveBeenCalled();
    }
    if (saves().mock.calls.length === 0) {
      await saveAllOnce(user);
      await fake.release();
    }
    await savedRows(['1000', seen]);
  });

  it('a figure in words is shown first and saved on the second press', async () => {
    const user = userEvent.setup();
    const fake = fakeList([receipt(1, 'a21', '')]);
    show(language, fake.list);
    const box = await rowBox('amount');
    await user.click(box);
    await user.type(box, '9 hazar');
    await saveAllOnce(user);
    await settle(800);
    expect(saves(), 'saved a figure he has not seen').not.toHaveBeenCalled();
    await saveAllOnce(user);
    await savedRows(['9000']);
    expect(fake.answers).toHaveLength(1);
  });

  it('an empty asked row locks save all and says why', async () => {
    const fake = fakeList([receipt(1, 'a21', '')]);
    show(language, fake.list);
    await rowBox('amount');
    expect(saveAllButton()).toBeDisabled();
    const line = document.querySelector('[data-slot="assistant-draft-locked"]');
    expect(line, 'save all looks dead: no line says why').not.toBeNull();
    expect(visible(line?.textContent ?? '')).toBe(
      visible(message(language, 'assistant-draft-locked-rows-question')),
    );
  });
});
