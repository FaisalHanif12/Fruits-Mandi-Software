// The entry card against the REAL draft commands (plan 113 T3 phase A, PRD FR-7.94, FR-7.98 to FR-7.102): the write
// chips open an empty card with no model, the partner code comes before a سرمایہ card, a message of the chat corrects
// the open card without losing what the Owner typed in it, the card tells the backend what he types so the warnings
// follow, the warnings ask for a yes, a name that matches nothing keeps the card, an old card says it is over, and a
// question that holds the sign or the code is shown nowhere. In the Urdu and the English app.

import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { AskReply } from '../../src/bindings/AskReply';
import type { DraftCard } from '../../src/bindings/DraftCard';
import type { FieldError } from '../../src/bindings/FieldError';
import * as assistantApi from '../../src/features/assistant/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { useAssistantStore } from '../../src/features/assistant/store';
import { PARTNER_CODE_KEY } from '../../src/features/partners';
import { LANGUAGES } from '../../src/i18n';
import * as urduApi from '../../src/shared/urdu/api';
import closed from '../fixtures/assistant_draft_close.json';
import replyReady from '../fixtures/assistant_reply_draft_ready.json';
import { fakeAccountSearch, fakeAccounts } from '../helpers/accounts';
import { press } from '../helpers/app';
import {
  boxOf,
  named,
  newClient,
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

/** The backend's receipt card with the party and the amount filled, as "akram se 5000 wasooli" makes it. */
function receiptCard(change: Partial<DraftCard> = {}, amount = '5000', party = 'a21'): DraftCard {
  const base = (replyReady as unknown as AskReply).draft;
  if (base === undefined) throw new Error('the fixture has no draft');
  return {
    ...base,
    fields: base.fields.map((field) =>
      field.key === 'party'
        ? { ...field, text: party }
        : field.key === 'amount'
          ? { ...field, text: amount }
          : field,
    ),
    missing: [],
    question: null,
    questions: [],
    ...change,
  };
}

/** A reply of the backend around a card (or none). */
function reply(
  outcome: AskReply['outcome'],
  draft?: DraftCard,
  change: Partial<AskReply> = {},
): AskReply {
  // The fixture's own card is replaced by the one given (or by none).
  const base: AskReply = { ...(replyReady as unknown as AskReply), outcome, ...change };
  if (draft === undefined) delete base.draft;
  else base.draft = draft;
  return base;
}

const ABOVE_USUAL: FieldError = {
  code: 'ERR_AMOUNT_FAR_ABOVE_USUAL',
  field: 'amount',
  values: { usual_paisa: 300000, count: 3 },
};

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

function cardOf(language: Parameters<typeof message>[0]): Promise<HTMLElement> {
  return screen.findByRole('region', { name: message(language, 'assistant-draft-label') });
}

describe.each(LANGUAGES)('the write chips (%s)', (language) => {
  beforeEach(() => {
    setLanguage(language);
  });

  it('are a second row of the main entries, with the rest behind a More chip, open an empty card with no model, and wait while a card is open', async () => {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantDraftStart).mockResolvedValue(
      reply('draft', receiptCard({ missing: ['party', 'amount'] }, '')),
    );
    const user = userEvent.setup();
    press('F1');
    const panel = within(panelOf(language));
    const ids = [
      'assistant-write-chip-account',
      'assistant-write-chip-receipt',
      'assistant-write-chip-payment',
      'assistant-write-chip-advance',
      'assistant-write-chip-shop-expense',
      'assistant-write-chip-money-lent',
      'assistant-write-chip-capital',
      'assistant-write-chip-more',
    ];
    const row = panel.getByLabelText(message(language, 'assistant-write-chips-label'));
    expect(
      within(row)
        .getAllByRole('button')
        .map((button) => visible(button.textContent)),
    ).toEqual(ids.map((id) => visible(message(language, id))));

    await user.click(
      panel.getByRole('button', { name: named(language, 'assistant-write-chip-receipt') }),
    );
    await cardOf(language);
    // No model: the start command, not the question command, and the conversation names the chip.
    expect(assistantApi.assistantDraftStart).toHaveBeenCalledWith({
      action: 'receipt',
      conversation_id: null,
    });
    expect(assistantApi.assistantAsk).not.toHaveBeenCalled();
    // One card at a time: every write chip waits. The conversation has begun, so the chips are behind the round
    // quick-question button; opened, the write chips are there and none can be pressed.
    await user.click(
      panel.getByRole('button', { name: message(language, 'assistant-chips-label') }),
    );
    const waiting = within(
      panel.getByLabelText(message(language, 'assistant-write-chips-label')),
    ).getAllByRole('button');
    expect(waiting).toHaveLength(ids.length);
    for (const button of waiting.slice(0, -1)) expect(button).toBeDisabled();
  });

  it('keep the less used entries behind the More chip, each opening its own card', async () => {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantDraftStart).mockResolvedValue(
      reply('draft', receiptCard({ missing: ['party', 'amount'] }, '')),
    );
    const user = userEvent.setup();
    press('F1');
    const panel = within(panelOf(language));
    expect(
      panel.queryByRole('button', { name: named(language, 'masters-item-new') }),
    ).not.toBeInTheDocument();
    await user.click(
      panel.getByRole('button', { name: named(language, 'assistant-write-chip-more') }),
    );
    // The commission rule and the lists are in the second row.
    expect(panel.getByRole('button', { name: named(language, 'rules-title') })).toBeInTheDocument();
    await user.click(panel.getByRole('button', { name: named(language, 'masters-item-new') }));
    await cardOf(language);
    expect(assistantApi.assistantDraftStart).toHaveBeenCalledWith({
      action: 'item',
      conversation_id: null,
    });
  });
});

describe.each(LANGUAGES)('a سرمایہ card behind the partner code (%s)', (language) => {
  beforeEach(() => {
    setLanguage(language);
  });

  it('shows the code box and no card, and after the code the card opens once, not counted again', async () => {
    const partners = await import('../../src/features/partners/api');
    vi.mocked(partners.partnersCodeStatus).mockResolvedValue({
      is_set: true,
      unlocked: false,
      wait_seconds: 0,
    });
    vi.mocked(assistantApi.assistantDraftStart).mockResolvedValue(
      reply('locked', undefined, { locked: true, question_id: 36 }),
    );
    vi.mocked(assistantApi.assistantPick).mockResolvedValue(
      reply('draft', receiptCard({ action: 'capital_in', missing: ['partner'] }, '')),
    );
    const client = newClient();
    await renderShellRouted(client);
    const user = userEvent.setup();
    press('F1');
    await user.click(
      within(panelOf(language)).getByRole('button', {
        name: named(language, 'assistant-write-chip-capital'),
      }),
    );
    expect(assistantApi.assistantDraftStart).toHaveBeenCalledWith({
      action: 'capital_in',
      conversation_id: null,
    });
    expect(
      await within(panelOf(language)).findByRole('button', {
        name: message(language, 'partners-code-enter'),
      }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole('region', { name: message(language, 'assistant-draft-label') }),
    ).toBeNull();
    expect(assistantApi.assistantPick).not.toHaveBeenCalled();
    // The code is given: the question goes on, and the card is the reply.
    act(() => {
      client.setQueryData(PARTNER_CODE_KEY, { is_set: true, unlocked: true, wait_seconds: 0 });
    });
    await waitFor(() => {
      expect(assistantApi.assistantPick).toHaveBeenCalledWith({
        question_id: 36,
        choice: { type: 'partner_code' },
      });
    });
    await cardOf(language);
    expect(useCardStore.getState().open?.card.action).toBe('capital_in');
  });
});

describe.each(LANGUAGES)('a message of the chat that corrects the open card (%s)', (language) => {
  beforeEach(() => {
    setLanguage(language);
  });

  it('changes the card in place: the line shows what the backend changed, the same draft, no note in the chat', async () => {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantAsk)
      .mockResolvedValueOnce(reply('draft', receiptCard()))
      .mockResolvedValueOnce(reply('draft', receiptCard({}, '6000')));
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'akram se 5000 wasooli{Enter}');
    const card = await cardOf(language);
    const line = () => card.querySelector('[data-slot="assistant-draft-line"]');
    expect(visible(line()?.textContent)).toContain('5,000');
    // No box of the entry is drawn: the Owner changes it with a message (plan 114 acceptance 3).
    expect(within(card).queryByRole('textbox')).toBeNull();
    await user.type(boxOf(language), 'raqam 6000 karo{Enter}');
    await waitFor(() => {
      expect(visible(line()?.textContent)).toContain('6,000');
    });
    // The same card (one draft), and the chat adds no line about it (plan 114 D3).
    expect(useCardStore.getState().open?.card.draft_id).toBe('d-7a1f');
    expect(panelOf(language).querySelector('[aria-live="polite"]')).toBeNull();
    expect(
      screen.getAllByRole('region', { name: message(language, 'assistant-draft-label') }),
    ).toHaveLength(1);
  });
});

describe.each(LANGUAGES)(
  'what the Owner types in the card is told to the backend (%s)',
  (language) => {
    beforeEach(() => {
      setLanguage(language);
    });

    // PRD FR-7.99, plan 114 Section 5.4 (C1): the warning is one short line, the yes is on that line, and the save
    // waits for it. A box the Owner changes takes the yes back (tested in assistant-draft-shell).
    it('shows the warning that comes back with the usual amount, and asks for the yes on that line', async () => {
      await renderShellRouted();
      vi.mocked(assistantApi.assistantAsk).mockResolvedValue(
        reply('draft', receiptCard({ warnings: [ABOVE_USUAL] }, '50000')),
      );
      const user = userEvent.setup();
      press('F1');
      await user.type(boxOf(language), 'akram se 50000 wasooli{Enter}');
      const card = await cardOf(language);
      // The warning from the backend, with the usual amount in it.
      const warning = (await within(card).findByText(new RegExp(visible('3,000')))).closest(
        '[role="status"]',
      );
      expect(warning).not.toBeNull();
      // The yes is on the warning's own line, and Save is not given until it is pressed.
      const yes = within(warning as HTMLElement).getByRole('button', {
        name: named(language, 'assistant-line-yes'),
      });
      expect(
        within(card).getByRole('button', {
          name: (name) => visible(name) === `${message(language, 'assistant-draft-save')}F10`,
        }),
      ).toBeDisabled();
      await user.click(yes);
      // The form's own preview comes back, and then the one press that saves is open.
      await waitFor(() => {
        expect(
          within(card).getByRole('button', {
            name: (name) => visible(name) === `${message(language, 'assistant-draft-save')}F10`,
          }),
        ).toBeEnabled();
      });
    });
  },
);

describe.each(LANGUAGES)('the question of the card, and what goes wrong (%s)', (language) => {
  beforeEach(() => {
    setLanguage(language);
  });

  it('keeps the card and says so when a typed name matches nothing', async () => {
    await renderShellRouted();
    const asking = receiptCard(
      {
        missing: ['party'],
        question: { key: 'party', ask: 'assistant-ask-party', choices: [] },
        questions: [{ key: 'party', ask: 'assistant-ask-party', choices: [] }],
      },
      '5000',
      '',
    );
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue(reply('draft', asking));
    vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue(reply('not_found', asking));
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'wasooli{Enter}');
    const card = await cardOf(language);
    await user.type(
      await within(card).findByRole('textbox', {
        name: message(language, 'assistant-draft-answer-label'),
      }),
      'faraz{Enter}',
    );
    expect(
      await within(card).findByText(message(language, 'assistant-not-found')),
    ).toBeInTheDocument();
    expect(useCardStore.getState().open?.stage).toBe('open');
  });

  it('says the card is over when the backend no longer knows it', async () => {
    await renderShellRouted();
    const asking = receiptCard(
      {
        missing: ['party'],
        question: { key: 'party', ask: 'assistant-ask-party', choices: [] },
        questions: [{ key: 'party', ask: 'assistant-ask-party', choices: [] }],
      },
      '5000',
      '',
    );
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue(reply('draft', asking));
    vi.mocked(assistantApi.assistantDraftAnswer).mockRejectedValue({
      ok: false,
      errors: [{ code: 'ERR_DRAFT_NOT_OPEN', field: 'draft_id', values: {} }],
      ref: '',
    });
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'wasooli{Enter}');
    const card = await cardOf(language);
    await user.type(
      await within(card).findByRole('textbox', {
        name: message(language, 'assistant-draft-answer-label'),
      }),
      'akram{Enter}',
    );
    expect(
      await within(card).findByText(message(language, 'assistant-draft-expired')),
    ).toBeInTheDocument();
    expect(useCardStore.getState().open?.stage).toBe('ended');
  });

  it('offers a new account for a name that is in no account, and the button opens that card', async () => {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue(
      reply('not_found', undefined, { entry_route: { screen: 'account', party: null } }),
    );
    vi.mocked(assistantApi.assistantDraftStart).mockResolvedValue(
      reply('draft', receiptCard({ action: 'account', missing: ['name_ur'] }, '')),
    );
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'faraz se 500 wasooli{Enter}');
    await user.click(
      await within(panelOf(language)).findByRole('button', {
        name: message(language, 'assistant-not-found-new-account'),
      }),
    );
    expect(assistantApi.assistantDraftStart).toHaveBeenCalledWith({
      action: 'account',
      conversation_id: 'c-1',
    });
    await cardOf(language);
  });

  it('shows a question that held the sign or the code nowhere, and only says why', async () => {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantAsk).mockRejectedValue({
      ok: false,
      errors: [{ code: 'ERR_SECRET_IN_QUESTION', field: 'text', values: {} }],
      ref: '',
    });
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'my sign is adnan{Enter}');
    expect(
      await within(panelOf(language)).findByText(
        (content) => visible(content) === visible(message(language, 'err-secret-in-question')),
      ),
    ).toBeInTheDocument();
    // Not in the conversation, not in the box, and `↑` brings nothing back.
    expect(visible(panelOf(language).textContent)).not.toContain('adnan');
    expect(useAssistantStore.getState().entries).toHaveLength(0);
    expect(useAssistantStore.getState().asked).toEqual([]);
    expect(boxOf(language)).toHaveValue('');
    await user.keyboard('{ArrowUp}');
    expect(boxOf(language)).toHaveValue('');
  });
});

describe.each(LANGUAGES)('the voucher that waited for a new account (%s)', (language) => {
  beforeEach(() => {
    setLanguage(language);
  });

  /** An account card that was opened because of a voucher: `then` names the voucher. */
  function accountCard(then?: DraftCard['action']): DraftCard {
    return receiptCard(
      { action: 'account', missing: ['name_ur'], ...(then === undefined ? {} : { then }) },
      '',
      '',
    );
  }

  const SAVED = {
    entityId: 22,
    number: null,
    code: '0022',
    named: { name_ur: 'طارق محمود', name_en: 'Tariq Mehmood', tag: null, code: '0022' },
    action: 'account',
    balanceAfter: null,
    cashAfter: null,
  } as const;

  it('comes back with its amount when the account is saved, in the same conversation, and only once', async () => {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue(reply('draft', accountCard('receipt')));
    vi.mocked(assistantApi.assistantDraftStart).mockResolvedValue(
      reply('draft', receiptCard({ draft_id: 'd-voucher' }, '5000', 'a22')),
    );
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'naya khata banao{Enter}');
    await cardOf(language);
    expect(assistantApi.assistantDraftStart).not.toHaveBeenCalled();
    // The account is saved: the voucher card starts again in this conversation.
    act(() => {
      useCardStore.getState().markSaved(SAVED);
    });
    await waitFor(() => {
      expect(assistantApi.assistantDraftStart).toHaveBeenCalledWith({
        action: 'receipt',
        conversation_id: 'c-1',
      });
    });
    await waitFor(() => {
      expect(useCardStore.getState().open?.card.draft_id).toBe('d-voucher');
    });
    const card = await cardOf(language);
    // The amount the Owner typed in the chat is on the card, and the new account is the party.
    await waitFor(() => {
      expect(
        visible(card.querySelector('[data-slot="assistant-draft-line"]')?.textContent),
      ).toContain('5,000');
    });
    expect(useCardStore.getState().open?.stage).toBe('open');
    expect(assistantApi.assistantDraftStart).toHaveBeenCalledTimes(1);
    // The chat first says which account was made: its code and its name in the app language.
    const made = visible(
      `${message(language, 'assistant-account-made')} 0022 ${language === 'ur' ? 'طارق محمود' : 'Tariq Mehmood'}`,
    );
    expect(visible(panelOf(language).textContent)).toContain(made);
  });

  it('does not start the voucher when the Owner leaves the account card: there is no account to book it to', async () => {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue(reply('draft', accountCard('receipt')));
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'naya khata banao{Enter}');
    const card = await cardOf(language);
    await user.click(
      within(card).getByRole('button', { name: message(language, 'assistant-draft-leave') }),
    );
    expect(useCardStore.getState().open).toBeNull();
    expect(assistantApi.assistantDraftStart).not.toHaveBeenCalled();
  });

  it('does not come back when the account card has no voucher waiting', async () => {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantAsk).mockResolvedValue(reply('draft', accountCard()));
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'naya khata banao{Enter}');
    await cardOf(language);
    act(() => {
      useCardStore.getState().markSaved(SAVED);
    });
    expect(assistantApi.assistantDraftStart).not.toHaveBeenCalled();
    // No voucher waited, so the chat says nothing about an account.
    expect(visible(panelOf(language).textContent)).not.toContain(
      visible(message(language, 'assistant-account-made')),
    );
  });
});

// Plan 114 batch 3 (BK-G04): one message with several garden or trip entries makes all the cards at once, and shows
// one at a time. A saved card starts the next one in this conversation (`then`), and each is its own draft.
describe.each(LANGUAGES)(
  'several entries in one message come one card at a time (%s)',
  (language) => {
    beforeEach(() => {
      setLanguage(language);
      // Each test queues its own cards: nothing is left over from one that failed.
      vi.mocked(assistantApi.assistantDraftStart).mockReset();
    });

    const SAVED_COST = {
      entityId: 9,
      number: 41,
      code: null,
      action: 'garden_cost',
      balanceAfter: null,
      cashAfter: null,
    } as const;

    it('brings the next card after each save, even two of the same kind in a row, and stops at the last', async () => {
      await renderShellRouted();
      const first = receiptCard({ action: 'garden_cost', draft_id: 'd-1', then: 'garden_cost' });
      const second = receiptCard({
        action: 'garden_cost',
        draft_id: 'd-2',
        then: 'garden_installment',
      });
      const third = receiptCard({ action: 'garden_installment', draft_id: 'd-3' });
      vi.mocked(assistantApi.assistantAsk).mockResolvedValue(reply('draft', first));
      vi.mocked(assistantApi.assistantDraftStart)
        .mockResolvedValueOnce(reply('draft', second))
        .mockResolvedValueOnce(reply('draft', third));
      const user = userEvent.setup();
      press('F1');
      await user.type(boxOf(language), 'spray 4500 aur qist 5000{Enter}');
      await cardOf(language);
      expect(useCardStore.getState().open?.card.draft_id).toBe('d-1');
      expect(assistantApi.assistantDraftStart).not.toHaveBeenCalled();

      // The first is saved: the second (the same kind) starts in this conversation, and is a new draft.
      act(() => {
        useCardStore.getState().markSaved(SAVED_COST);
      });
      await waitFor(() => {
        expect(useCardStore.getState().open?.card.draft_id).toBe('d-2');
      });
      expect(assistantApi.assistantDraftStart).toHaveBeenNthCalledWith(1, {
        action: 'garden_cost',
        conversation_id: 'c-1',
      });
      expect(useCardStore.getState().open?.stage).toBe('open');

      // The second is saved: the third comes, and it names nothing after it.
      act(() => {
        useCardStore.getState().markSaved(SAVED_COST);
      });
      await waitFor(() => {
        expect(useCardStore.getState().open?.card.draft_id).toBe('d-3');
      });
      expect(assistantApi.assistantDraftStart).toHaveBeenNthCalledWith(2, {
        action: 'garden_installment',
        conversation_id: 'c-1',
      });

      // The last one is saved: nothing more starts, and the chat names no new account.
      act(() => {
        useCardStore.getState().markSaved({ ...SAVED_COST, action: 'garden_installment' });
      });
      expect(assistantApi.assistantDraftStart).toHaveBeenCalledTimes(2);
      expect(useCardStore.getState().open?.stage).toBe('saved');
      expect(visible(panelOf(language).textContent)).not.toContain(
        visible(message(language, 'assistant-account-made')),
      );
    });

    // BK-G04: the entries that wait are drawn under the card, each with its kind and its numbers, so nothing he said is
    // out of sight. They are shown as the backend sent them (nothing is worked out) and only while the card is open.
    it('shows the entries that wait behind the card with their kind and numbers, and nothing when none wait', async () => {
      await renderShellRouted();
      const box = (key: string, text: string) => ({
        key,
        text,
        source: 'question' as const,
        required: true,
      });
      const first = receiptCard({
        action: 'garden_cost',
        draft_id: 'd-1',
        then: 'garden_installment',
        queued: [
          {
            action: 'garden_installment',
            fields: [box('amount', '5000'), box('reason', 'second')],
          },
          { action: 'garden_arrival', fields: [box('qty', '30')] },
        ],
      });
      vi.mocked(assistantApi.assistantAsk).mockResolvedValue(reply('draft', first));
      const user = userEvent.setup();
      press('F1');
      await user.type(boxOf(language), 'spray 4500 aur qist 5000 aur 30 peti aam{Enter}');
      const card = await cardOf(language);
      const waiting = within(card).getByRole('region', {
        name: message(language, 'assistant-draft-queued-label'),
      });
      const rows = within(waiting).getAllByRole('listitem');
      expect(rows).toHaveLength(2);
      // The first: its kind, its amount with group marks, and the reason read from the words.
      expect(visible(rows[0]?.textContent)).toContain(
        visible(message(language, 'gardens-type-installment')),
      );
      expect(visible(rows[0]?.textContent)).toContain('5,000');
      expect(visible(rows[0]?.textContent)).toContain('second');
      // The second: its kind and its quantity, with the words of the box.
      expect(visible(rows[1]?.textContent)).toContain(
        visible(message(language, 'gardens-type-arrival')),
      );
      expect(visible(rows[1]?.textContent)).toContain('30');
      expect(visible(waiting.textContent)).toContain(
        visible(message(language, 'assistant-draft-queued-title')),
      );
      // The card is saved: the strip goes, the next card is on its way.
      act(() => {
        useCardStore.getState().markSaved(SAVED_COST);
      });
      expect(
        within(card).queryByRole('region', {
          name: message(language, 'assistant-draft-queued-label'),
        }),
      ).toBeNull();
    });

    it('draws no strip when the message held one entry', async () => {
      await renderShellRouted();
      vi.mocked(assistantApi.assistantAsk).mockResolvedValue(
        reply('draft', receiptCard({ action: 'garden_cost', draft_id: 'd-1' })),
      );
      const user = userEvent.setup();
      press('F1');
      await user.type(boxOf(language), 'spray 4500{Enter}');
      const card = await cardOf(language);
      expect(
        within(card).queryByRole('region', {
          name: message(language, 'assistant-draft-queued-label'),
        }),
      ).toBeNull();
    });

    it('still brings the next card when the Owner leaves the first one, by the button or by Esc', async () => {
      await renderShellRouted();
      const first = receiptCard({ action: 'garden_cost', draft_id: 'd-1', then: 'garden_cost' });
      const second = receiptCard({
        action: 'garden_cost',
        draft_id: 'd-2',
        then: 'garden_installment',
      });
      const third = receiptCard({ action: 'garden_installment', draft_id: 'd-3' });
      vi.mocked(assistantApi.assistantAsk).mockResolvedValue(reply('draft', first));
      vi.mocked(assistantApi.assistantDraftStart)
        .mockResolvedValueOnce(reply('draft', second))
        .mockResolvedValueOnce(reply('draft', third));
      const user = userEvent.setup();
      press('F1');
      await user.type(boxOf(language), 'spray 4500 aur mazdoori 2500 aur qist 5000{Enter}');
      const card = await cardOf(language);
      // The button: the first card is told it was left, and the second comes.
      await user.click(
        within(card).getByRole('button', { name: message(language, 'assistant-draft-leave') }),
      );
      expect(assistantApi.assistantDraftClose).toHaveBeenCalledWith({
        draft_id: 'd-1',
        outcome: 'left',
      });
      await waitFor(() => {
        expect(useCardStore.getState().open?.card.draft_id).toBe('d-2');
      });
      expect(assistantApi.assistantDraftStart).toHaveBeenNthCalledWith(1, {
        action: 'garden_cost',
        conversation_id: 'c-1',
      });
      // Esc on the second card, with the focus inside it: the third comes.
      within(await cardOf(language))
        .getByRole('button', { name: message(language, 'assistant-draft-leave') })
        .focus();
      await user.keyboard('{Escape}');
      await waitFor(() => {
        expect(useCardStore.getState().open?.card.draft_id).toBe('d-3');
      });
      expect(assistantApi.assistantDraftStart).toHaveBeenNthCalledWith(2, {
        action: 'garden_installment',
        conversation_id: 'c-1',
      });
      // The last card has nothing after it: leaving it starts nothing.
      await user.click(
        within(await cardOf(language)).getByRole('button', {
          name: message(language, 'assistant-draft-leave'),
        }),
      );
      expect(assistantApi.assistantDraftStart).toHaveBeenCalledTimes(2);
      expect(useCardStore.getState().open).toBeNull();
    });
  },
);

describe('the card store merge', () => {
  it('lets the backend win on what it just changed and the Owner on what he typed, and sync never overwrites', () => {
    const store = useCardStore.getState();
    store.openCard(1, receiptCard(), 0);
    store.setField('amount', '7000', 1);
    store.setField('narration', 'abc', 1);
    // The backend only changed the party: his two typed boxes stay.
    useCardStore.getState().updateCard(receiptCard({ missing: [] }), 2, 'reply');
    const texts = () =>
      Object.fromEntries(
        (useCardStore.getState().open?.card.fields ?? []).map((field) => [field.key, field.text]),
      );
    expect(texts()).toMatchObject({ amount: '7000', narration: 'abc' });
    // The backend itself changed the amount (a message said 6000): it wins, the narration stays.
    useCardStore.getState().updateCard(receiptCard({}, '6000'), 3, 'reply');
    expect(texts()).toMatchObject({ amount: '6000', narration: 'abc' });
    // The Owner types again; a sync reply that read an older text does not replace his typing.
    useCardStore.getState().setField('amount', '8000', 4);
    useCardStore.getState().updateCard(receiptCard({}, '9999'), 5, 'sync');
    expect(texts()).toMatchObject({ amount: '8000' });
    // A sync reply does not restart the 30 minutes, a reply does.
    expect(useCardStore.getState().open?.touchedAt).toBe(4);
  });
});
