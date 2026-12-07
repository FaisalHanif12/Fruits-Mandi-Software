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

  it('changes the card in place: what the backend changed wins, what the Owner typed elsewhere stays', async () => {
    await renderShellRouted();
    vi.mocked(assistantApi.assistantAsk)
      .mockResolvedValueOnce(reply('draft', receiptCard()))
      .mockResolvedValueOnce(reply('draft', receiptCard({}, '6000')));
    const user = userEvent.setup();
    press('F1');
    await user.type(boxOf(language), 'akram se 5000 wasooli{Enter}');
    const card = await cardOf(language);
    // The Owner types a narration straight into the card.
    const narration = await within(card).findByLabelText(
      message(language, 'vouchers-field-narration'),
    );
    await user.type(narration, 'abc');
    await user.type(boxOf(language), 'raqam 6000 karo{Enter}');
    await waitFor(() => {
      expect(within(card).getByLabelText(message(language, 'vouchers-field-amount'))).toHaveValue(
        '6,000',
      );
    });
    // The same card (one draft), his narration kept, and the chat says that the card was changed.
    expect(useCardStore.getState().open?.card.draft_id).toBe('d-7a1f');
    expect(within(card).getByLabelText(message(language, 'vouchers-field-narration'))).toHaveValue(
      'abc',
    );
    expect(visible(panelOf(language).textContent)).toContain(
      visible(message(language, 'assistant-draft-chat-updated')),
    );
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

    it('sends the amount after he stops typing, shows the warning that comes back, and asks for a yes', async () => {
      await renderShellRouted();
      vi.mocked(assistantApi.assistantAsk).mockResolvedValue(reply('draft', receiptCard()));
      vi.mocked(assistantApi.assistantDraftAnswer).mockResolvedValue(
        reply('draft', receiptCard({ warnings: [ABOVE_USUAL] }, '50000')),
      );
      const user = userEvent.setup();
      press('F1');
      await user.type(boxOf(language), 'akram se 5000 wasooli{Enter}');
      const card = await cardOf(language);
      const amount = await within(card).findByLabelText(message(language, 'vouchers-field-amount'));
      await user.clear(amount);
      await user.type(amount, '50000');
      await waitFor(
        () => {
          expect(assistantApi.assistantDraftAnswer).toHaveBeenCalled();
        },
        { timeout: 3000 },
      );
      const calls = vi.mocked(assistantApi.assistantDraftAnswer).mock.calls.map(([input]) => input);
      expect(calls.at(-1)).toMatchObject({ draft_id: 'd-7a1f', key: 'amount', choice: null });
      expect(calls.at(-1)?.text).toMatch(/^50,?000$/);
      // The warning from the backend, with the usual amount in it; the save then needs his yes.
      expect(await within(card).findByText(new RegExp(visible('3,000')))).toBeInTheDocument();
      expect(
        within(card).getByRole('button', {
          name: (name) =>
            visible(name) === `${message(language, 'assistant-draft-save-anyway')}F10`,
        }),
      ).toBeInTheDocument();
      // His own typing was not replaced by the backend's reading of it.
      expect(within(card).getByLabelText(message(language, 'vouchers-field-amount'))).toHaveValue(
        '50,000',
      );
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
      { missing: ['party'], question: { key: 'party', choices: [] } },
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
      { missing: ['party'], question: { key: 'party', choices: [] } },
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
    expect(
      await within(card).findByLabelText(message(language, 'vouchers-field-amount')),
    ).toHaveValue('5,000');
    expect(useCardStore.getState().open?.stage).toBe('open');
    expect(assistantApi.assistantDraftStart).toHaveBeenCalledTimes(1);
    // The chat first says which account was made: its code and its name in the app language.
    const made = visible(
      `${message(language, 'assistant-account-made')} 0022 ${language === 'ur' ? 'طارق محمود' : 'Tariq Mehmood'}`,
    );
    expect(visible(panelOf(language).textContent)).toContain(made);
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
