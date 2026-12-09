// The list card (plan 113 Section 5.3, PRD FR-7.101): the ready rows save one after another in the order written, each
// with its own origin; a row that waits is passed over; a refused row stops the rest; a row can be removed alone.

import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import * as assistantApi from '../../src/features/assistant/api';
import * as formsApi from '../../src/features/assistant/draft/forms/api';
import * as listApi from '../../src/features/assistant/draft/list/api';
import { ListCardView } from '../../src/features/assistant/draft/list/ListCardView';
import { useListStore } from '../../src/features/assistant/draft/list/list-store';
import type { DraftList } from '../../src/bindings/DraftList';
import * as vouchersApi from '../../src/features/vouchers/api';
import { useLanguageStore } from '../../src/shared/i18n';
import * as urduApi from '../../src/shared/urdu/api';
import { fakeAccountSearch, fakeAccounts } from '../helpers/accounts';
import { cardOf, fakeWords } from '../helpers/draft-forms';
import { message, renderIn, visible } from '../helpers/render';
import { suggestionsFor } from '../helpers/translit';
import { AKRAM, RAHIM, fakeVouchers } from '../helpers/vouchers';

vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/assistant/draft/forms/api');
vi.mock('../../src/features/assistant/draft/list/api');

function receipt(number: number, party: string, amount: string, unknown: string | null = null) {
  const card = cardOf('receipt', {
    party: { text: party, required: true },
    amount: { text: amount, required: true },
    date: { text: '2026-10-10', required: true },
  });
  return {
    number,
    card: { ...card, draft_id: `d${String(number)}` },
    name: null,
    amount: Number(amount) * 100,
    state: unknown === null ? 'ready' : 'not_found',
    unknown_name: unknown,
  };
}

const LIST = {
  list_id: 'l1',
  rows: [
    receipt(1, `a${String(AKRAM.id)}`, '1000'),
    receipt(2, `a${String(RAHIM.id)}`, '2000'),
    receipt(3, '', '500', 'Faraz'),
  ],
  totals: { count: 2, money_in: 300000, money_out: 0, cash_after: 6148400 },
  unread: [],
  too_many: false,
} as unknown as DraftList;

const named = (id: string, vars?: Record<string, string>) => (name: string) =>
  visible(name).startsWith(visible(message('en', id, vars)));

async function show() {
  useListStore.getState().show(1, LIST, Date.now());
  const user = userEvent.setup();
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  renderIn(
    'en',
    <QueryClientProvider client={client}>
      <ListCardView />
    </QueryClientProvider>,
  );
  const saveAll = screen.getByRole('button', { name: named('assistant-draft-list-save-all') });
  await waitFor(() => {
    expect(saveAll).toBeEnabled();
  });
  return { user, saveAll };
}

beforeEach(() => {
  vi.clearAllMocks();
  useListStore.getState().close();
  useListStore.getState().dropWaiting();
  useLanguageStore.setState({ language: 'en' });
  fakeAccounts([AKRAM, RAHIM]);
  fakeAccountSearch([AKRAM, RAHIM]);
  fakeWords();
  fakeVouchers();
  vi.mocked(urduApi.translitSuggest).mockImplementation(({ text, direction }) =>
    Promise.resolve(suggestionsFor({}, text, direction)),
  );
  vi.mocked(formsApi.amountWords).mockResolvedValue({ words: null });
  vi.mocked(listApi.assistantListRefresh).mockResolvedValue({ list: LIST } as never);
  vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue({} as never);
});

describe('the list card', () => {
  it('saves the ready rows in the order written, each with its own origin, and passes the waiting one', async () => {
    const { user, saveAll } = await show();

    await user.click(saveAll);

    await waitFor(() => {
      expect(vouchersApi.vouchersSave).toHaveBeenCalledTimes(2);
    });
    expect(vi.mocked(vouchersApi.vouchersSave).mock.calls.map((call) => call[1])).toEqual([
      { kind: 'assistant', draft_id: 'd1' },
      { kind: 'assistant', draft_id: 'd2' },
    ]);
    await waitFor(() => {
      expect(useListStore.getState().open?.rows.map((view) => view.saved !== null)).toEqual([
        true,
        true,
        false,
      ]);
    });
    // The totals are asked again after each save.
    expect(listApi.assistantListRefresh).toHaveBeenCalledTimes(2);
  });

  it('stops at the first row the backend refuses and keeps the rest', async () => {
    vi.mocked(vouchersApi.vouchersSave).mockRejectedValue({
      errors: [{ code: 'ERR_MONTH_CLOSED', field: 'date', params: {} }],
    });
    const { user, saveAll } = await show();

    await user.click(saveAll);

    await screen.findByText(
      (content) =>
        visible(content) ===
        visible(message('en', 'assistant-draft-list-stopped', { number: '1' })),
    );
    expect(vouchersApi.vouchersSave).toHaveBeenCalledTimes(1);
    expect(useListStore.getState().open?.openRow).toBe('d1');
  });

  it('removes one row alone', async () => {
    const { user } = await show();
    const third = screen.getAllByRole('listitem')[2];
    if (third === undefined) throw new Error('The list has three rows.');

    await user.click(
      within(third).getByRole('button', {
        name: named('assistant-draft-list-remove-row', { number: '3' }),
      }),
    );

    await waitFor(() => {
      expect(assistantApi.assistantDraftClose).toHaveBeenCalledWith({
        draft_id: 'd3',
        outcome: 'left',
      });
    });
    expect(vouchersApi.vouchersSave).not.toHaveBeenCalled();
  });
});
