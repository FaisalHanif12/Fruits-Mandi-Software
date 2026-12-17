// Plan 114 Section 20 rules 1 to 6, on Umar's own case: "بجلی: کتنی رقم؟". Typed amounts in several forms, bad ones,
// Enter, leaving the box, double presses, text changed while an answer is on its way, and a card drawn again in the
// other language. In Urdu and in English. The app's reading of a typed text is played by the fake backend.

import { act, cleanup, fireEvent, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as assistantApi from '../../src/features/assistant/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { useAssistantStore } from '../../src/features/assistant/store';
import * as cashbookApi from '../../src/features/cashbook/api';
import * as mastersApi from '../../src/features/masters/api';
import { LANGUAGES, type Language } from '../../src/i18n';
import closed from '../fixtures/assistant_draft_close.json';
import { message, visible } from '../helpers/render';
import {
  askingCard,
  drawCard,
  FakeDraft,
  openCard,
  question,
  questionBox,
  saveButton,
  settle,
  theCard,
  typeAnswer,
  typeNames,
} from './finish-backend';
import type { FinishCase } from './finish-cases';
import { setupWorld } from './finish-run';

vi.mock('../../src/app/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/assistant/draft/forms/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/features/day/api');
vi.mock('../../src/features/fruit/api');
vi.mock('../../src/features/gardens/api');
vi.mock('../../src/features/masters/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/purchases/api');
vi.mock('../../src/features/reports/api');
vi.mock('../../src/features/rules/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/trips/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');

const WORLD = { world: 'money', action: 'shop_expense' } as FinishCase;

/** "add the electricity expense": the head is filled, the amount is asked. */
const umarsCard = () =>
  askingCard(
    'shop_expense',
    {
      head: { text: 'h1', required: true },
      amount: { text: '', required: true },
      date: { text: '2026-10-10', required: true },
      paid_to: '',
      narration: '',
    },
    [{ key: 'amount', ask: 'assistant-ask-amount', choices: [] }],
  );

const save = () => vi.mocked(cashbookApi.saveShopExpense);
const sent = () => JSON.stringify(save().mock.calls);

/** A fake that reads the typed amount as `read` (the app's own reading of "30 hazar"). */
function open(language: Language, read?: string) {
  const draft = new FakeDraft(umarsCard(), (input) => ({
    [input.key]: read ?? (input.text ?? '').replaceAll(',', ''),
  }));
  draft.install();
  openCard(language, draft.card);
  return draft;
}

async function ready(language: Language) {
  await waitFor(
    () => {
      const line = theCard(language).querySelector('[data-slot="assistant-draft-locked"]');
      const said = visible(line?.textContent ?? '') || 'no line says why';
      const words = visible(theCard(language).textContent);
      expect(saveButton(language), `Save is locked: ${said} | card: ${words}`).toBeEnabled();
    },
    { timeout: 4000 },
  );
}

async function savedOnce(amount: string) {
  await waitFor(
    () => {
      expect(save(), 'nothing was saved').toHaveBeenCalled();
    },
    { timeout: 4000 },
  );
  await settle();
  expect(save(), 'saved more than once').toHaveBeenCalledTimes(1);
  expect(sent()).toContain(`"${amount}"`);
}

/** Lets every answer that waits through, and the ones it sends next. */
async function releaseAll(held: { release: () => Promise<void> }) {
  for (let turn = 0; turn < 3; turn += 1) {
    await held.release();
    await settle(400);
  }
}

/** The figure the card shows him, in any box or in its words. */
function shows(language: Language, figure: string): boolean {
  const card = theCard(language);
  // The card may group by lakh (2,50,000) or by thousand (250,000).
  const forms = [
    figure,
    ...['en-US', 'en-IN'].map((place) => Number(figure).toLocaleString(place)),
  ];
  const values = [...card.querySelectorAll('input')].map((input) => input.value);
  const texts = [visible(card.textContent), ...values];
  return texts.some((text) => forms.some((form) => text.includes(form)));
}

describe.each(LANGUAGES)('rules 1 to 6 of plan 114 Section 20 (%s)', (language) => {
  beforeEach(async () => {
    vi.resetAllMocks();
    useCardStore.getState().close();
    useAssistantStore.getState().reset();
    vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue(closed as never);
    await setupWorld(WORLD, language);
  });
  afterEach(() => {
    useCardStore.getState().close();
  });

  it.each([
    ['30 hazar', '30000'],
    ['dhai hazar', '2500'],
    ['۳۰۰۰۰', '30000'],
  ])('rule 3: "%s" is shown as %s first and saved on the second press', async (typed, read) => {
    const user = userEvent.setup();
    const draft = open(language, read);
    await typeAnswer(user, language, 'amount', typed);
    await ready(language);
    await user.click(saveButton(language));
    await settle(600);
    expect(save(), 'saved a figure he has not seen').not.toHaveBeenCalled();
    await waitFor(() => {
      expect(shows(language, read), `the card does not show ${read}`).toBe(true);
    });
    await ready(language);
    await user.click(saveButton(language));
    await savedOnce(read);
    expect(draft.answers).toHaveLength(1);
    expect(draft.answers[0]?.text).toBe(typed);
  });

  it.each(['30,000', '30000'])('rule 2: "%s" saves with one press', async (typed) => {
    const user = userEvent.setup();
    const draft = open(language);
    await typeAnswer(user, language, 'amount', typed);
    await ready(language);
    await user.click(saveButton(language));
    await savedOnce('30000');
    expect(draft.answers).toHaveLength(1);
  });

  it('rule 4: Enter only sends; the next press saves once', async () => {
    const user = userEvent.setup();
    const draft = open(language);
    await typeAnswer(user, language, 'amount', '30000{Enter}');
    await waitFor(() => {
      expect(draft.answers).toHaveLength(1);
    });
    await settle(400);
    expect(save(), 'Enter in the question box saved').not.toHaveBeenCalled();
    await ready(language);
    await user.click(saveButton(language));
    await savedOnce('30000');
    expect(draft.answers).toHaveLength(1);
  });

  it('rule 4: Tab out of the box sends it, once', async () => {
    const user = userEvent.setup();
    const draft = open(language);
    await typeAnswer(user, language, 'amount', '30000');
    await user.tab();
    await waitFor(() => {
      expect(draft.answers).toHaveLength(1);
    });
    await ready(language);
    await user.click(saveButton(language));
    await savedOnce('30000');
    expect(draft.answers).toHaveLength(1);
  });

  it('rule 4: a click elsewhere on the card sends it, once', async () => {
    const user = userEvent.setup();
    const draft = open(language);
    await typeAnswer(user, language, 'amount', '30000');
    await user.click(within(theCard(language)).getByRole('heading', { level: 2 }));
    await waitFor(() => {
      expect(draft.answers).toHaveLength(1);
    });
    await ready(language);
    await user.click(saveButton(language));
    await savedOnce('30000');
    expect(draft.answers).toHaveLength(1);
  });

  it('rule 5: a double click sends once and saves once', async () => {
    const user = userEvent.setup();
    const draft = open(language);
    await typeAnswer(user, language, 'amount', '30000');
    await ready(language);
    await user.dblClick(saveButton(language));
    await savedOnce('30000');
    expect(draft.answers).toHaveLength(1);
  });

  it('rule 5: F10 twice sends once and saves once', async () => {
    const user = userEvent.setup();
    const draft = open(language);
    const box = await typeAnswer(user, language, 'amount', '30000');
    fireEvent.keyDown(box, { key: 'F10', code: 'F10' });
    fireEvent.keyDown(box, { key: 'F10', code: 'F10' });
    await savedOnce('30000');
    expect(draft.answers).toHaveLength(1);
  });

  it.each(['0', '-5', '10.5', 'abc', '60000000'])(
    'a bad amount "%s": a reason, the card stays, and the right one then saves',
    async (bad) => {
      const user = userEvent.setup();
      const draft = open(language);
      // The app refuses what is not a whole amount in range; the right one goes through the plain fake.
      vi.mocked(assistantApi.assistantDraftAnswer).mockRejectedValueOnce({
        ok: false,
        errors: [{ code: 'ERR_DECIMALS_NOT_ALLOWED', field: 'amount', values: {} }],
        ref: '',
      });
      const box = await typeAnswer(user, language, 'amount', bad);
      await ready(language);
      await user.click(saveButton(language));
      await settle(600);
      expect(save(), `"${bad}" was saved`).not.toHaveBeenCalled();
      expect(useCardStore.getState().open?.stage).toBe('open');
      const reason = visible(message(language, 'err-decimals-not-allowed'));
      expect(visible(theCard(language).textContent), 'the card gives no reason').toContain(reason);
      expect(box, 'the box lost what he typed').toHaveValue(bad);
      await user.clear(box);
      await user.type(box, '5000');
      await ready(language);
      await user.click(saveButton(language));
      await savedOnce('5000');
      expect(draft.answers).toHaveLength(1);
    },
  );

  it('rule 1 and 6: an emptied box locks Save again and says why', async () => {
    const user = userEvent.setup();
    open(language);
    const box = await typeAnswer(user, language, 'amount', '3');
    await ready(language);
    await user.clear(box);
    await waitFor(() => {
      expect(saveButton(language)).toBeDisabled();
    });
    const line = theCard(language).querySelector('[data-slot="assistant-draft-locked"]');
    expect(line, 'Save looks dead: no line says why').not.toBeNull();
    expect(visible(line?.textContent ?? '')).toBe(
      visible(message(language, 'assistant-draft-locked-amount')),
    );
  });

  it('rule 5: text changed while an answer is on its way is not lost (Enter)', async () => {
    const user = userEvent.setup();
    const draft = new FakeDraft(umarsCard());
    const held = draft.installHeld();
    openCard(language, draft.card);
    const box = await typeAnswer(user, language, 'amount', '3000{Enter}');
    await user.type(box, '0');
    const seen = box.value;
    await held.release();
    await settle(400);
    await held.release();
    await settle(400);
    expect(shows(language, seen), `the box said ${seen}, the card has lost it`).toBe(true);
  });

  // The lead's rule (17-12-2026): typed text that changes after the Save press and before the save is sent means
  // nothing is saved; he presses again, and what he typed is still there.
  it.each(['a click', 'Enter on Save', 'F10'])(
    'rule 5: typed on after %s: nothing is saved until he presses again',
    async (how) => {
      const user = userEvent.setup();
      const draft = new FakeDraft(umarsCard());
      const held = draft.installHeld();
      openCard(language, draft.card);
      const box = await typeAnswer(user, language, 'amount', '3000');
      await ready(language);
      if (how === 'a click') await user.click(saveButton(language));
      else if (how === 'F10') fireEvent.keyDown(box, { key: 'F10', code: 'F10' });
      else {
        act(() => {
          saveButton(language).focus();
        });
        await user.keyboard('{Enter}');
      }
      await user.click(box);
      await user.type(box, '0');
      // A box locked while sending keeps 3000, and then 3000 is what he sees.
      const seen = box.value;
      await releaseAll(held);
      if (seen !== '3000') {
        expect(save(), 'saved although he typed on after the press').not.toHaveBeenCalled();
      }
      if (save().mock.calls.length === 0) {
        expect(shows(language, seen), `the card has lost ${seen}, which he typed`).toBe(true);
        await ready(language);
        await user.click(saveButton(language));
        await releaseAll(held);
      }
      await savedOnce(seen);
    },
  );

  it('rule 5: a name typed on after the press is not saved unseen', async () => {
    const user = userEvent.setup();
    await setupWorld({ world: 'record', action: 'city' } as FinishCase, language);
    const draft = new FakeDraft(
      askingCard(
        'city',
        {
          name_ur: { text: '', required: true },
          name_en: { text: '', required: true },
          code: 'next_free_code',
        },
        [question('name_ur', 'assistant-ask-name')],
      ),
    );
    const held = draft.installHeld();
    openCard(language, draft.card);
    await typeNames(user, language, 'Test', 'ٹیسٹ');
    await ready(language);
    await user.click(saveButton(language));
    const names = theCard(language).querySelector<HTMLElement>('[data-draft-question=""]');
    const english = within(names ?? theCard(language)).getByLabelText<HTMLInputElement>(
      (content) => visible(content) === message(language, 'accounts-field-name-en'),
    );
    await user.click(english);
    await user.type(english, ' Two');
    const seen = english.value;
    await releaseAll(held);
    const saved = () => vi.mocked(mastersApi.mastersSave);
    if (seen !== 'Test') {
      expect(saved(), 'saved although he typed on after the press').not.toHaveBeenCalled();
    }
    if (saved().mock.calls.length === 0) {
      expect(shows(language, seen), `the card has lost "${seen}", which he typed`).toBe(true);
      await ready(language);
      await user.click(saveButton(language));
      await releaseAll(held);
    }
    await settle(600);
    expect(saved()).toHaveBeenCalledTimes(1);
    expect(JSON.stringify(saved().mock.calls)).toContain(`"${seen}"`);
  });

  it('a card drawn again in the other language keeps what he typed and saves it', async () => {
    const user = userEvent.setup();
    const draft = open(language);
    await typeAnswer(user, language, 'amount', '30000');
    const other: Language = language === 'ur' ? 'en' : 'ur';
    cleanup();
    drawCard(other);
    const box = await waitFor(() => questionBox(other, 'amount'));
    expect(within(box).getByRole('textbox')).toHaveValue('30000');
    await ready(other);
    await user.click(saveButton(other));
    await savedOnce('30000');
    expect(draft.answers).toHaveLength(1);
  });
});
