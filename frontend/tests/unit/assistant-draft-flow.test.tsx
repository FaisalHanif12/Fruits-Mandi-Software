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
import * as reportsApi from '../../src/features/reports/api';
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
vi.mock('../../src/features/reports/api');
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

  /** Asks for the receipt and waits until its Save is under the focus (the one press, plan 114 item 10). */
  async function open(language: (typeof LANGUAGES)[number]) {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue(RECEIPT);
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'akram se 5000 wasooli{Enter}');
    const card = await screen.findByRole('region', {
      name: message(language, 'assistant-draft-label'),
    });
    return { user, card };
  }

  const saveButton = (card: HTMLElement, language: (typeof LANGUAGES)[number]) =>
    within(card).getByRole('button', {
      name: (name) => visible(name) === `${message(language, 'assistant-draft-save')}F10`,
    });

  // PRD FR-7.97, plan 114 acceptance 3, C4: the card is one line and what the entry does. The voucher screen's own
  // form still runs under it (hidden), so its preview and its save are the screen's own.
  it('opens as one line with what the entry does, no box, and F10 saves with the origin assistant, once', async () => {
    const { user, card } = await open(language);
    // The panel is only widened a little while he writes; the card stands in its middle (plan 114 Section 16 D2).
    expect(panelOf(language).dataset['writing']).toBe('');
    const line = card.querySelector('[data-slot="assistant-draft-line"]');
    expect(visible(line?.textContent)).toContain('5,000');
    // No box of the entry is drawn, not even the amount.
    expect(within(card).queryByRole('textbox')).toBeNull();
    expect(within(card).queryByLabelText(message(language, 'vouchers-field-amount'))).toBeNull();
    // What the entry does is the screen's own preview: 5,000 in, 7,880 left (E2E-71).
    await waitFor(() => {
      expect(within(card).getByText('12,880')).toBeInTheDocument();
      expect(within(card).getByText('7,880')).toBeInTheDocument();
    });
    await waitFor(() => {
      expect(saveButton(card, language)).toHaveFocus();
    });

    // F10 saves through the screen's own command; a second F10 at once saves nothing more (C4).
    press('F10');
    press('F10');
    await waitFor(() => {
      expect(vouchersApi.vouchersSave).toHaveBeenCalledTimes(1);
    });
    const [built, origin] = vi.mocked(vouchersApi.vouchersSave).mock.calls[0] ?? [];
    expect(built).toMatchObject({ type: 'receipt', input: { account_id: 21 } });
    // The amount goes as the text the card holds; the backend reads it (Code Standards M8).
    expect((built as { input: { amount: string } }).input.amount).toMatch(/^5,?000$/);
    expect(origin).toEqual({ kind: 'assistant', draft_id: 'd-7a1f' });

    // The saved line: the voucher's number, from the save.
    await waitFor(() => {
      expect(visible(card.textContent)).toContain(
        visible(message(language, 'assistant-draft-saved', { action: 'receipt', number: '1' })),
      );
    });
    expect(useCardStore.getState().open?.stage).toBe('saved');
    press('F10');
    expect(vouchersApi.vouchersSave).toHaveBeenCalledTimes(1);
    // The saved entry can be opened and its slip printed from the card (PRD FR-7.97).
    expect(
      within(card).getByRole('button', { name: message(language, 'assistant-draft-saved-open') }),
    ).toBeEnabled();
    vi.mocked(reportsApi.reportsPrintVoucher).mockResolvedValue({ printed: [] } as never);
    await user.click(
      within(card).getByRole('button', { name: message(language, 'assistant-print') }),
    );
    await waitFor(() => {
      expect(reportsApi.reportsPrintVoucher).toHaveBeenCalledWith(
        expect.objectContaining({ voucher_id: expect.any(Number) as number, to: 'printer' }),
      );
    });
    // "Another one" takes the card away and the panel goes back to its size (plan 114 Section 5.7).
    await user.click(
      within(card).getByRole('button', { name: named(language, 'assistant-draft-another') }),
    );
    expect(panelOf(language).dataset['size']).toBe('normal');
  });

  // Plan 114 C10: the backend refuses on save (a closed month). The screen's own error is a line on the card, the card
  // stays filled, and nothing was saved.
  it('shows the screen’s own error when the backend refuses the save, and keeps the card (plan 114 C10)', async () => {
    vi.mocked(vouchersApi.vouchersSave).mockRejectedValueOnce({
      ok: false,
      errors: [{ code: 'ERR_MONTH_CLOSED', field: 'date', values: {} }],
      ref: '',
    });
    const { card } = await open(language);
    await waitFor(() => {
      expect(saveButton(card, language)).toHaveFocus();
    });
    press('F10');
    expect(
      await within(card).findByText((content) =>
        content.includes(message(language, 'err-month-closed')),
      ),
    ).toBeInTheDocument();
    expect(useCardStore.getState().open?.stage).toBe('open');
    expect(useCardStore.getState().open?.saved ?? null).toBeNull();
    // The line is still there, and a second press can save.
    expect(
      visible(card.querySelector('[data-slot="assistant-draft-line"]')?.textContent),
    ).toContain('5,000');
    press('F10');
    await waitFor(() => {
      expect(vouchersApi.vouchersSave).toHaveBeenCalledTimes(2);
    });
  });
});
