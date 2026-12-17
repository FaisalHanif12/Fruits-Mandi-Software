// The list card (plan 113 Section 5.3, PRD FR-7.101): the ready rows save one after another in the order written, each
// with its own origin; a row that waits is passed over; a refused row stops the rest; a row can be removed alone.

import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import * as assistantApi from '../../src/features/assistant/api';
import * as formsApi from '../../src/features/assistant/draft/forms/api';
import * as listApi from '../../src/features/assistant/draft/list/api';
import { ListCardView } from '../../src/features/assistant/draft/list/ListCardView';
import { useListStore } from '../../src/features/assistant/draft/list/list-store';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { WaitingNotice } from '../../src/features/assistant/draft/WaitingNotice';
import type { DraftList } from '../../src/bindings/DraftList';
import * as vouchersApi from '../../src/features/vouchers/api';
import { DEFAULT_GROUPING, groupDigits } from '../../src/shared/format';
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
  useCardStore.getState().close();
  useCardStore.getState().dropWaiting();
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

  // Plan 114 L7 (a line refused during save all): it stops there, says why on that line, the rest stay as they were.
  it('stops at the first row the backend refuses, says why on that row, and keeps the rest (plan 114 L7)', async () => {
    vi.mocked(vouchersApi.vouchersSave).mockRejectedValue({
      ok: false,
      errors: [{ code: 'ERR_MONTH_CLOSED', field: 'date', values: {} }],
      ref: '',
    });
    const { user, saveAll } = await show();

    await user.click(saveAll);

    await screen.findByText(
      (content) =>
        visible(content) ===
        visible(message('en', 'assistant-draft-list-stopped', { number: '1' })),
    );
    expect(vouchersApi.vouchersSave).toHaveBeenCalledTimes(1);
    expect(useListStore.getState().open?.stoppedAt).toBe(1);
    // The reason is on the first row's own line, not far away.
    const first = screen.getAllByRole('listitem')[0];
    if (first === undefined) throw new Error('The list has rows.');
    expect(
      await within(first).findByText((content) =>
        content.includes(message('en', 'err-month-closed')),
      ),
    ).toBeInTheDocument();
    // Nothing was saved; the second row is still waiting to be saved.
    expect(useListStore.getState().open?.rows.map((view) => view.saved !== null)).toEqual([
      false,
      false,
      false,
    ]);
  });

  // Plan 114 acceptance 3, FR-7.101: a row is a short line, not a form.
  it('draws each row as one short line with its own buttons and no box (plan 114 C4)', async () => {
    await show();
    expect(screen.queryByLabelText(message('en', 'vouchers-field-amount'))).toBeNull();
    const rows = screen.getAllByRole('listitem');
    expect(rows).toHaveLength(3);
    const [first] = rows;
    if (first === undefined) throw new Error('The list has rows.');
    expect(visible(first.textContent)).toContain('1,000');
    // A row keeps only its full form and a small cross with a tip; "save all" is the one press (plan 114 T2 feedback).
    expect(
      within(first).getByRole('button', {
        name: named('assistant-line-full-form-row', { number: '1' }),
      }),
    ).toBeInTheDocument();
    const remove = within(first).getByRole('button', {
      name: named('assistant-draft-list-remove-row', { number: '1' }),
    });
    expect(remove).toHaveAttribute('title', message('en', 'assistant-draft-list-remove'));
    expect(within(first).getAllByRole('button')).toHaveLength(2);
    expect(
      within(first).queryByRole('button', { name: (name) => name.startsWith('Save') }),
    ).toBeNull();
  });

  // Plan 114 S7: a name two accounts have is told apart by the buttons: name, code, city and balance on each.
  it('shows the name, code, city and balance on each button of "which one" (plan 114 S7)', async () => {
    const asking = receipt(1, '', '2000');
    const options = [
      { key: 'a31', code: '0022', city: { ur: 'لاہور', en: 'Lahore' }, paisa: 26726000 },
      { key: 'a32', code: '03050001', city: { ur: 'ملتان', en: 'Multan' }, paisa: 1250000 },
    ].map(({ key, code, city, paisa }) => ({
      key,
      name: { name_ur: 'انس', name_en: 'Anas', tag: null, code },
      city,
      balance: { type: 'balance', paisa, side: 'dr' },
      checked: false,
      dead: false,
    }));
    const row = {
      ...asking,
      state: 'asks',
      card: {
        ...asking.card,
        missing: ['party'],
        question: {
          key: 'party',
          ask: 'assistant-ask-which',
          choices: options.map((option) => ({ value: option.key, option })),
        },
        questions: [
          {
            key: 'party',
            ask: 'assistant-ask-which',
            choices: options.map((option) => ({ value: option.key, option })),
          },
        ],
      },
    };
    useListStore.getState().show(1, { ...LIST, rows: [row] } as unknown as DraftList, Date.now());
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    renderIn(
      'en',
      <QueryClientProvider client={client}>
        <ListCardView />
      </QueryClientProvider>,
    );
    const first = (await screen.findAllByRole('listitem'))[0];
    if (first === undefined) throw new Error('The list has a row.');
    const buttons = within(first)
      .getAllByRole('button')
      .filter((button) => visible(button.textContent).includes('Anas'));
    expect(buttons).toHaveLength(2);
    const [one, two] = buttons.map((button) => visible(button.textContent));
    expect(one).toContain('0022');
    expect(one).toContain('Lahore');
    expect(one).toContain('267,260');
    expect(two).toContain('03050001');
    expect(two).toContain('Multan');
    expect(two).toContain('12,500');
  });

  // Plan 114 L8: a correction two lines could take asks which line, with a button for each, answered as that row.
  it('asks which line a correction is for, with its number and name (plan 114 L8)', async () => {
    const first = receipt(1, 'a21', '1000');
    const second = receipt(2, 'a19', '2000');
    const row = {
      ...first,
      state: 'asks',
      card: {
        ...first.card,
        question: {
          key: 'line',
          ask: 'assistant-ask-which-line',
          typed: '20k karo',
          choices: [
            {
              value: '1',
              option: {
                key: '1',
                name: { name_ur: 'اکرم', name_en: 'Akram', tag: null, code: '0021' },
              },
            },
            { value: '2' },
          ],
        },
        questions: [
          {
            key: 'line',
            ask: 'assistant-ask-which-line',
            typed: '20k karo',
            choices: [
              {
                value: '1',
                option: {
                  key: '1',
                  name: { name_ur: 'اکرم', name_en: 'Akram', tag: null, code: '0021' },
                },
              },
              { value: '2' },
            ],
          },
        ],
      },
    };
    vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue({
      outcome: 'draft',
      list: LIST,
    } as never);
    useListStore
      .getState()
      .show(1, { ...LIST, rows: [row, second] } as unknown as DraftList, Date.now());
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const user = userEvent.setup();
    renderIn(
      'en',
      <QueryClientProvider client={client}>
        <ListCardView />
      </QueryClientProvider>,
    );
    const item = (await screen.findAllByRole('listitem'))[0];
    if (item === undefined) throw new Error('The list has a row.');
    expect(visible(item.textContent)).toContain(
      visible(message('en', 'assistant-ask-which-line', { typed: '20k karo' })),
    );
    const one = within(item).getByRole('button', { name: /Akram/ });
    expect(visible(one.textContent)).toContain('1');
    const two = within(item).getByRole('button', {
      name: named('assistant-draft-list-row', { number: '2' }),
    });
    await user.click(two);
    await waitFor(() => {
      expect(assistantApi.assistantDraftAnswer).toHaveBeenCalledWith(
        expect.objectContaining({ draft_id: 'd1', key: 'line', choice: '2' }),
      );
    });
  });

  // Plan 114 S9, U4: a name in no account is the row's question, with the words he typed and the close names as buttons;
  // the answer goes back as the row's own `party`. The separate "no such name" notice stands only without a question.
  it('a name in no account asks with the words he typed and the close names, in the row (plan 114 S9)', async () => {
    const asking = receipt(1, '', '2000', 'Faraz');
    const close = [
      { key: 'a31', code: '0044', name_ur: 'فراز', name_en: 'Faraaz' },
      { key: 'a32', code: '0045', name_ur: 'فرحان', name_en: 'Farhan' },
    ].map(({ key, code, name_ur, name_en }) => ({
      key,
      name: { name_ur, name_en, tag: null, code },
      city: { ur: 'لاہور', en: 'Lahore' },
      balance: null,
      checked: false,
      dead: false,
    }));
    const row = {
      ...asking,
      card: {
        ...asking.card,
        missing: ['party'],
        question: {
          key: 'party',
          ask: 'assistant-ask-not-found',
          typed: 'Faraz',
          choices: close.map((option) => ({ value: option.key, option })),
        },
        questions: [
          {
            key: 'party',
            ask: 'assistant-ask-not-found',
            typed: 'Faraz',
            choices: close.map((option) => ({ value: option.key, option })),
          },
        ],
      },
    };
    useListStore.getState().show(1, { ...LIST, rows: [row] } as unknown as DraftList, Date.now());
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    renderIn(
      'en',
      <QueryClientProvider client={client}>
        <ListCardView />
      </QueryClientProvider>,
    );
    const first = (await screen.findAllByRole('listitem'))[0];
    if (first === undefined) throw new Error('The list has a row.');
    expect(
      within(first).getByText(
        (content) =>
          visible(content) ===
          visible(message('en', 'assistant-ask-not-found', { typed: 'Faraz' })),
      ),
    ).toBeInTheDocument();
    expect(
      within(first).queryByText((content) =>
        visible(content).startsWith(
          visible(message('en', 'assistant-draft-list-unknown', { name: 'Faraz' })),
        ),
      ),
    ).toBeNull();
    expect(
      within(first)
        .getAllByRole('button')
        .filter((button) => visible(button.textContent).includes('Farhan')),
    ).toHaveLength(1);
  });

  // Plan 114 L4: the same name and amount twice in one list is a warning on the later line, never a block, with the
  // "yes, still" button on that line.
  it('a line that repeats an earlier one says which line, with its own yes (plan 114 L4)', async () => {
    const again = receipt(2, `a${String(AKRAM.id)}`, '1000');
    const row = {
      ...again,
      card: {
        ...again.card,
        warnings: [{ code: 'ERR_SAME_ENTRY_IN_LIST', field: 'amount', values: { row: 1 } }],
      },
    };
    const first = receipt(1, `a${String(AKRAM.id)}`, '1000');
    useListStore
      .getState()
      .show(1, { ...LIST, rows: [first, row] } as unknown as DraftList, Date.now());
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    renderIn(
      'en',
      <QueryClientProvider client={client}>
        <ListCardView />
      </QueryClientProvider>,
    );
    const [one, two] = await screen.findAllByRole('listitem');
    if (one === undefined || two === undefined) throw new Error('The list has two rows.');
    const words = visible(message('en', 'err-same-entry-in-list', { row: '1' }));
    await waitFor(() => {
      expect(within(two).getByText((content) => visible(content) === words)).toBeInTheDocument();
    });
    expect(within(one).queryByText((content) => visible(content) === words)).toBeNull();
    expect(
      within(two).getByRole('button', { name: named('assistant-line-yes') }),
    ).toBeInTheDocument();
  });

  // PRD FR-7.99: "save all" passes over a row that waits for his own yes. The list says so in words, before and after
  // the press, and the row is saved by the next press once he has said yes.
  it('says in words that a row still waits for his yes after "save all", and saves it after the yes', async () => {
    const again = receipt(2, `a${String(AKRAM.id)}`, '1000');
    const waiting = {
      ...again,
      card: {
        ...again.card,
        warnings: [{ code: 'ERR_SAME_ENTRY_IN_LIST', field: 'amount', values: { row: 1 } }],
      },
    };
    const mine = {
      ...LIST,
      rows: [receipt(1, `a${String(AKRAM.id)}`, '1000'), waiting],
    } as unknown as DraftList;
    vi.mocked(listApi.assistantListRefresh).mockResolvedValue({ list: mine } as never);
    useListStore.getState().show(1, mine, Date.now());
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    renderIn(
      'en',
      <QueryClientProvider client={client}>
        <ListCardView />
      </QueryClientProvider>,
    );
    const words = visible(message('en', 'assistant-draft-list-waits-yes', { count: 1 }));
    const saidSo = () =>
      screen.queryByText(
        (_content, element) => element?.tagName === 'P' && visible(element.textContent) === words,
      );
    const saveAll = screen.getByRole('button', { name: named('assistant-draft-list-save-all') });
    await waitFor(() => {
      expect(saveAll).toBeEnabled();
    });
    expect(saidSo(), 'the line stands before the press').not.toBeNull();

    const user = userEvent.setup();
    await user.click(saveAll);
    await waitFor(() => {
      expect(vouchersApi.vouchersSave).toHaveBeenCalledTimes(1);
    });
    expect(vi.mocked(vouchersApi.vouchersSave).mock.calls[0]?.[1]).toEqual({
      kind: 'assistant',
      draft_id: 'd1',
    });
    await waitFor(() => {
      expect(useListStore.getState().open?.rows.map((view) => view.saved !== null)).toEqual([
        true,
        false,
      ]);
    });
    // Only the first row was saved, and the line says the other one waits for his yes.
    expect(saidSo(), 'the line stands after the press').not.toBeNull();

    await user.click(await screen.findByRole('button', { name: named('assistant-line-yes') }));
    await waitFor(() => {
      expect(saidSo()).toBeNull();
    });
    await user.click(screen.getByRole('button', { name: named('assistant-draft-list-save-all') }));
    await waitFor(() => {
      expect(vouchersApi.vouchersSave).toHaveBeenCalledTimes(2);
    });
    expect(vi.mocked(vouchersApi.vouchersSave).mock.calls[1]?.[1]).toEqual({
      kind: 'assistant',
      draft_id: 'd2',
    });
  });

  // Plan 114 17.6 F2: a line above the limit or dated ahead keeps what it holds, says why, asks again, and has no
  // "yes, still": saying yes does not make it savable. An amount above 5 crore comes as ERR_AMOUNT_TOO_LARGE with the
  // largest amount allowed (plan 114 Section 21 point 25 note): it is a stop too.
  it.each([
    [
      'amount',
      'ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT',
      'assistant-ask-amount',
      'err-assistant-amount-above-limit',
      {},
    ],
    ['date', 'ERR_DATE_IN_FUTURE', 'assistant-ask-date', 'err-date-in-future', {}],
    [
      'amount',
      'ERR_AMOUNT_TOO_LARGE',
      'assistant-ask-amount',
      'err-amount-too-large',
      { max: 50_000_000 },
    ],
  ])(
    'a stopped %s (%s) says why and asks again, with no yes (plan 114 17.6)',
    async (box, code, ask, words, extra) => {
      const base = receipt(1, `a${String(AKRAM.id)}`, '1000');
      const row = {
        ...base,
        state: 'asks',
        card: {
          ...base.card,
          missing: [box],
          warnings: [{ code, field: box, values: { today: '10-10-2026', ...extra } }],
          questions: [{ key: box, choices: [], ask }],
        },
      };
      useListStore.getState().show(1, { ...LIST, rows: [row] } as unknown as DraftList, Date.now());
      const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
      renderIn(
        'en',
        <QueryClientProvider client={client}>
          <ListCardView />
        </QueryClientProvider>,
      );
      const [line] = await screen.findAllByRole('listitem');
      if (line === undefined) throw new Error('The list has a row.');
      // The largest amount comes grouped like every number of the app.
      const most = 'max' in extra ? { max: groupDigits(String(extra.max), DEFAULT_GROUPING) } : {};
      const reason = visible(message('en', words, { today: '10-10-2026', reason: '', ...most }));
      await waitFor(() => {
        expect(
          within(line).getByText((content) => visible(content) === reason),
        ).toBeInTheDocument();
      });
      expect(within(line).getByRole('textbox')).toBeInTheDocument();
      expect(within(line).queryByRole('button', { name: named('assistant-line-yes') })).toBeNull();
    },
  );

  // Plan 114 E6, point 13: a line that may change a saved expense asks "new, or change the saved one?" on its own row.
  describe('a row that asks "new, or change the saved one?" (plan 114 E6)', () => {
    const asking = () => {
      const row = receipt(2, `a${String(RAHIM.id)}`, '1200');
      return {
        ...row,
        state: 'asks',
        card: {
          ...row.card,
          missing: ['mode'],
          question: {
            key: 'mode',
            ask: 'assistant-ask-new-or-edit',
            choices: [{ value: 'new' }, { value: 'edit' }],
          },
          questions: [
            {
              key: 'mode',
              ask: 'assistant-ask-new-or-edit',
              choices: [{ value: 'new' }, { value: 'edit' }],
            },
          ],
        },
      };
    };
    const ready = () => receipt(1, `a${String(AKRAM.id)}`, '1000');
    const saved = () => ({ ...receipt(1, `a${String(AKRAM.id)}`, '1000').card, draft_id: 'e1' });
    const draftReply = (rows: unknown[]) =>
      ({
        outcome: 'draft',
        list: { ...LIST, rows },
        draft: saved(),
        answer: null,
      }) as never;

    function showRows(rows: unknown[], afterSave: unknown[] = rows) {
      vi.mocked(listApi.assistantListRefresh).mockResolvedValue({
        list: { ...LIST, rows: afterSave },
      } as never);
      useListStore.getState().show(1, { ...LIST, rows } as unknown as DraftList, Date.now());
      const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
      renderIn(
        'en',
        <QueryClientProvider client={client}>
          <WaitingNotice />
          <ListCardView />
        </QueryClientProvider>,
      );
      return userEvent.setup();
    }
    const press = (id: string) =>
      screen.getByRole('button', { name: (name) => visible(name) === visible(message('en', id)) });

    it('shows its two buttons, and save all passes over it', async () => {
      const user = showRows([ready(), asking()]);
      const saveAll = screen.getByRole('button', { name: named('assistant-draft-list-save-all') });
      await waitFor(() => {
        expect(saveAll).toBeEnabled();
      });
      expect(press('assistant-draft-choice-mode-new')).toBeEnabled();
      expect(press('assistant-draft-choice-mode-edit')).toBeEnabled();
      await user.click(saveAll);
      await waitFor(() => {
        expect(vouchersApi.vouchersSave).toHaveBeenCalledTimes(1);
      });
      expect(useListStore.getState().open?.rows.map((view) => view.saved !== null)).toEqual([
        true,
        false,
      ]);
    });

    it('"change the saved one" takes the row out; the edit waits behind the lines not saved yet', async () => {
      vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue(draftReply([ready()]));
      const user = showRows([ready(), asking()], [ready()]);
      await user.click(press('assistant-draft-choice-mode-edit'));
      await waitFor(() => {
        expect(useCardStore.getState().waiting?.card.draft_id).toBe('e1');
      });
      expect(vi.mocked(assistantApi.assistantDraftAnswer).mock.calls[0]?.[0]).toMatchObject({
        draft_id: 'd2',
        key: 'mode',
        choice: 'edit',
      });
      expect(useListStore.getState().open?.rows).toHaveLength(1);
      // Once the other line is saved nothing can be lost: the notice offers the waiting entry and says nothing else.
      const saveAll = screen.getByRole('button', { name: named('assistant-draft-list-save-all') });
      await waitFor(() => {
        expect(saveAll).toBeEnabled();
      });
      await user.click(saveAll);
      await user.click(
        await screen.findByRole('button', {
          name: (name) => visible(name) === visible(message('en', 'assistant-draft-waiting-open')),
        }),
      );
      expect(useCardStore.getState().open?.card.draft_id).toBe('e1');
      expect(useListStore.getState().open).toBeNull();
    });

    // The entry was locked or cancelled after the question: the row stays, still asking, and says why.
    it('a refused change says why on the row, which goes on asking', async () => {
      vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue({
        outcome: 'draft',
        list: { ...LIST, rows: [asking()] },
        edit_refusal: {
          error: { code: 'ERR_EDIT_NOT_ALLOWED', field: 'entry', values: { rule: 'locked' } },
          entry: null,
        },
        answer: null,
      } as never);
      const user = showRows([asking()]);
      await user.click(press('assistant-draft-choice-mode-edit'));
      const why = visible(message('en', 'assistant-draft-edit-locked'));
      await waitFor(() => {
        expect(screen.getByText((content) => visible(content) === why)).toBeInTheDocument();
      });
      expect(press('assistant-draft-choice-mode-new')).toBeEnabled();
      expect(useListStore.getState().open?.rows).toHaveLength(1);
      expect(useCardStore.getState().open).toBeNull();
    });

    it('with no other line the list closes and the edit card opens', async () => {
      vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue(draftReply([]));
      const user = showRows([asking()]);
      await user.click(press('assistant-draft-choice-mode-edit'));
      await waitFor(() => {
        expect(useCardStore.getState().open?.card.draft_id).toBe('e1');
      });
      expect(useListStore.getState().open).toBeNull();
    });

    it('"a new one" keeps the row, without its question', async () => {
      const row = asking();
      vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue({
        outcome: 'draft',
        list: {
          ...LIST,
          rows: [
            {
              ...row,
              state: 'ready',
              card: { ...row.card, missing: [], question: null, questions: [] },
            },
          ],
        },
        answer: null,
      } as never);
      const user = showRows([row]);
      await user.click(press('assistant-draft-choice-mode-new'));
      await waitFor(() => {
        expect(
          screen.queryByRole('button', {
            name: (name) =>
              visible(name) === visible(message('en', 'assistant-draft-choice-mode-new')),
          }),
        ).toBeNull();
      });
      expect(useListStore.getState().open?.rows).toHaveLength(1);
      expect(useCardStore.getState().open).toBeNull();
    });
  });

  // Plan 114 L3 (some lines with a problem): save all saves the clear ones, passes the one with a problem, and says so.
  it('saves the clear lines and leaves the line with a problem where it is (plan 114 L3)', async () => {
    const { user, saveAll } = await show();
    await user.click(saveAll);
    await waitFor(() => {
      expect(vouchersApi.vouchersSave).toHaveBeenCalledTimes(2);
    });
    const third = screen.getAllByRole('listitem')[2];
    if (third === undefined) throw new Error('The list has three rows.');
    // The row with the name that is in no account is still there, waiting, with its own say.
    expect(visible(third.textContent)).toContain('Faraz');
    expect(useListStore.getState().open?.rows[2]?.saved ?? null).toBeNull();
  });

  // Plan 114 C6: a language switch makes the screen again; the lines are in the list's store and lose nothing.
  it('keeps the lines and draws them again in the other language (plan 114 C6)', async () => {
    await show();
    cleanup();
    useLanguageStore.setState({ language: 'ur' });
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    renderIn(
      'ur',
      <QueryClientProvider client={client}>
        <ListCardView />
      </QueryClientProvider>,
    );
    const rows = await screen.findAllByRole('listitem');
    expect(rows).toHaveLength(3);
    expect(visible(rows[0]?.textContent)).toContain('1,000');
    expect(visible(rows[1]?.textContent)).toContain('2,000');
    expect(
      screen.getByRole('button', {
        name: (name) =>
          visible(name).startsWith(visible(message('ur', 'assistant-draft-list-save-all'))),
      }),
    ).toBeInTheDocument();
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
