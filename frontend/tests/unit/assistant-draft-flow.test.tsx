// The entry card from the question panel to the saved line, with the REAL small form (plan 113 T3, PRD FR-7.94,
// FR-7.97, FR-15.4): a reply of outcome `draft` opens a receipt card; the Owner types in its amount box; the preview
// figures are the voucher screen's own preview from the fake backend; F10 saves through the screen's own save with the
// origin `assistant` and the draft id; the card turns into the saved line with the number the backend gave. The shell
// hosts the form through `draftFormFor` and the form props (nothing is stood in), in the Urdu and the English app.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { AskReply } from '../../src/bindings/AskReply';
import * as assistantApi from '../../src/features/assistant/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { useAssistantStore } from '../../src/features/assistant/store';
import * as vouchersApi from '../../src/features/vouchers/api';
import { LANGUAGES } from '../../src/i18n';
import * as urduApi from '../../src/shared/urdu/api';
import closed from '../fixtures/assistant_draft_close.json';
import replyReady from '../fixtures/assistant_reply_draft_ready.json';
import { fakeAccountSearch, fakeAccounts } from '../helpers/accounts';
import { press } from '../helpers/app';
import {
  boxOf,
  named,
  panelOf,
  renderShellRouted,
  resetAssistantFakes,
  setLanguage,
} from '../helpers/assistant-shell';
import { fakeWords } from '../helpers/draft-forms';
import { message, visible } from '../helpers/render';
import { suggestionsFor } from '../helpers/translit';
import { AKRAM, RAHIM, fakeVouchers } from '../helpers/vouchers';

vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/assistant/draft/forms/api');

const ROWS = [AKRAM, RAHIM];

/** The backend's receipt card, said about Akram's account (id 21) with an amount the Owner will change. */
const RECEIPT: AskReply = (() => {
  const reply = replyReady as unknown as AskReply;
  if (reply.draft === undefined) throw new Error('the fixture has no draft');
  return {
    ...reply,
    draft: {
      ...reply.draft,
      fields: reply.draft.fields.map((field) =>
        field.key === 'party' ? { ...field, text: 'a21' } : field,
      ),
    },
  };
})();

beforeEach(() => {
  resetAssistantFakes();
  useCardStore.getState().close();
  fakeAccounts(ROWS);
  fakeAccountSearch(ROWS);
  fakeVouchers();
  fakeWords();
  vi.mocked(urduApi.translitSuggest).mockImplementation(({ text, direction }) =>
    Promise.resolve(suggestionsFor({}, text, direction)),
  );
  vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue(closed as never);
});

afterEach(() => {
  useCardStore.getState().close();
  useAssistantStore.getState().reset();
});

describe.each(LANGUAGES)('the entry card with its real form (%s)', (language) => {
  beforeEach(() => {
    setLanguage(language);
  });

  it('opens, takes a typed amount, shows the preview figures, and F10 saves with the origin assistant', async () => {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue(RECEIPT);
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'akram se 5000 wasooli{Enter}');
    const card = await screen.findByRole('region', {
      name: message(language, 'assistant-draft-label'),
    });
    expect(panelOf(language).dataset['size']).toBe('form');

    // The amount box is the voucher screen's own box, filled from the card: 5,000 in, 7,880 left (E2E-71).
    const amount = await within(card).findByLabelText(message(language, 'vouchers-field-amount'));
    await waitFor(() => {
      // The box shows the amount grouped; the card holds the text as it came ('5000').
      expect(amount).toHaveValue('5,000');
    });
    await waitFor(() => {
      expect(within(card).getByText('12,880')).toBeInTheDocument();
      expect(within(card).getByText('7,880')).toBeInTheDocument();
    });

    // The Owner types another amount: the card keeps his text and asks the backend's preview again.
    await user.clear(amount);
    await user.type(amount, '6000');
    const typed = useCardStore.getState().open?.card.fields.find((f) => f.key === 'amount');
    expect(typed).toMatchObject({ source: 'card' });
    expect(typed?.text).toMatch(/^6,?000$/);
    await waitFor(() => {
      expect(within(card).getByText('6,880')).toBeInTheDocument();
    });

    // F10 anywhere in the card saves through the screen's own command.
    press('F10');
    await waitFor(() => {
      expect(vouchersApi.vouchersSave).toHaveBeenCalledTimes(1);
    });
    const [built, origin] = vi.mocked(vouchersApi.vouchersSave).mock.calls[0] ?? [];
    expect(built).toMatchObject({ type: 'receipt', input: { account_id: 21 } });
    // The amount goes as the text typed; the backend reads the commas (Code Standards M8).
    expect((built as { input: { amount: string } }).input.amount).toMatch(/^6,?000$/);
    expect(origin).toEqual({ kind: 'assistant', draft_id: 'd-7a1f' });

    // The saved line: the voucher's number, from the save.
    const kind = message(language, 'vouchers-type-receipt');
    await waitFor(() => {
      expect(visible(card.textContent)).toContain(
        visible(message(language, 'assistant-draft-saved', { kind, number: '1' })),
      );
    });
    expect(
      within(card).getByRole('button', { name: named(language, 'assistant-draft-another') }),
    ).toBeInTheDocument();
    expect(useCardStore.getState().open?.stage).toBe('saved');
    // A second F10 saves nothing more: a draft saves once.
    press('F10');
    expect(vouchersApi.vouchersSave).toHaveBeenCalledTimes(1);
  });
});
