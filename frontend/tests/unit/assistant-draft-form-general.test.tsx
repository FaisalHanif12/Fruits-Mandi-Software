// The small form of a جنرل inside the entry card (plan 113 T4, PRD 16.4, FR-7.94, A103). The backend is played by the
// partner-money fakes: the screen's own `general_preview` and `general_save`. The totals, the balance after each line and
// the balanced word are what the preview sent back. A جنرل always needs the reason and the Owner's sign: typed in the
// card's own boxes, the sign masked, and sent only in the origin.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { GeneralCardForm } from '../../src/features/assistant/draft/forms/GeneralCardForm';
import { ShortProvider } from '../../src/features/assistant/draft/forms/short';
import type { DraftFormProps } from '../../src/features/assistant/draft/forms/types';
import * as cashbookApi from '../../src/features/cashbook/api';
import { LANGUAGES } from '../../src/i18n';
import { useLanguageStore } from '../../src/shared/i18n';
import { press } from '../helpers/app';
import { CardShell, DRAFT_ID, cardOf, fakeWords, newProbe } from '../helpers/draft-forms';
import { preparePartnerMoney } from '../helpers/partner-money';
import { message, renderIn, visible } from '../helpers/render';
import type { Language } from '../../src/i18n';

vi.mock('../../src/app/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/reports/api');
vi.mock('../../src/features/masters/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/assistant/draft/forms/api');

/** The label of the sign box: its glossary word is wrapped in isolation marks, so it is matched without them. */
function signLabel(language: Language) {
  return (content: string) =>
    visible(content) === visible(message(language, 'assistant-draft-form-sign'));
}

/** Two lines that balance: Akram (21) debit 5,000 against cash (1) credit 5,000. */
function balanced() {
  return cardOf('general', {
    l1_account: { text: 'a21', required: true },
    l1_side: { text: 'dr', required: true },
    l1_amount: { text: '5000', required: true },
    l2_account: { text: 'a1', required: true },
    l2_side: { text: 'cr', required: true },
    l2_amount: { text: '5000', required: true },
    date: { text: '2026-10-10', required: true },
    narration: '',
  });
}

/** The form as the panel draws it: the short card (plan 114 Section 5), not the whole form. */
function ShortGeneral(props: DraftFormProps) {
  return (
    <ShortProvider value={{ yes: null, claimYes: () => undefined }}>
      <GeneralCardForm {...props} />
    </ShortProvider>
  );
}

describe.each(LANGUAGES)('the جنرل card form (%s)', (language) => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLanguageStore.setState({ language });
    preparePartnerMoney(language);
    fakeWords();
  });

  it('shows the lines, the totals and the balanced word from the preview, and needs the reason and the sign', async () => {
    const probe = newProbe();
    renderIn(language, <CardShell Form={GeneralCardForm} probe={probe} card={balanced()} />);
    // The totals and the balanced word are the backend's.
    expect(
      await screen.findByText(message(language, 'assistant-draft-form-general-balanced')),
    ).toBeInTheDocument();
    expect(screen.getAllByText('5,000').length).toBeGreaterThan(0);
    // Two lines and one blank line after them: the third has an empty account box.
    expect(
      screen.getAllByRole('group', { name: message(language, 'cashbook-general-lines-title') }),
    ).toHaveLength(1);
    // Everything is filled but the reason and the sign: not ready.
    expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'waiting');
    // The sign box is masked.
    expect(screen.getByLabelText(signLabel(language))).toHaveAttribute('type', 'password');
  });

  it('saves with the reason and the sign in the origin, never in the entry, and only the backend sees them', async () => {
    const probe = newProbe();
    const user = userEvent.setup();
    renderIn(language, <CardShell Form={GeneralCardForm} probe={probe} card={balanced()} />);
    await screen.findByText(message(language, 'assistant-draft-form-general-balanced'));
    await user.type(screen.getByLabelText(message(language, 'assistant-draft-form-reason')), 'fix');
    await user.type(screen.getByLabelText(signLabel(language)), 'adnan');
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [input, origin] = vi.mocked(cashbookApi.generalSave).mock.calls[0] ?? [];
    expect(input).toMatchObject({
      date: '10-10-2026',
      lines: [
        { account_id: 21, dr: '5000', cr: '' },
        { account_id: 1, dr: '', cr: '5000' },
      ],
    });
    expect(origin).toEqual({
      kind: 'assistant',
      draft_id: DRAFT_ID,
      reason: 'fix',
      sign: 'adnan',
    });
    // The sign is in no field of the card and in no text of the entry.
    expect(JSON.stringify(input)).not.toContain('adnan');
    expect(JSON.stringify(probe.card())).not.toContain('adnan');
  });

  // Plan 114 Section 20: no card can be left unsavable. The reason and the sign are the form's own boxes, so the short
  // card must draw them, and only them.
  it('draws the reason and the masked sign on the short card, and saves with them', async () => {
    const probe = newProbe();
    const user = userEvent.setup();
    renderIn(language, <CardShell Form={ShortGeneral} probe={probe} card={balanced()} />);
    await screen.findByText(message(language, 'assistant-draft-form-general-balanced'));
    expect(screen.getByLabelText(signLabel(language))).toHaveAttribute('type', 'password');
    expect(
      screen.queryByRole('group', { name: message(language, 'cashbook-general-lines-title') }),
    ).not.toBeInTheDocument();
    await user.type(screen.getByLabelText(message(language, 'assistant-draft-form-reason')), 'fix');
    await user.type(screen.getByLabelText(signLabel(language)), 'adnan');
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
  });

  // The short card never hides a line: the account, the side and the amount of each are read-only on it, so a side the
  // model swapped can be seen before the one press (plan 114 Section 20, the lead's point 1).
  it('shows every line on the short card with its account, side and amount', async () => {
    const probe = newProbe();
    renderIn(language, <CardShell Form={ShortGeneral} probe={probe} card={balanced()} />);
    const list = await screen.findByRole('list', {
      name: message(language, 'cashbook-general-lines-title'),
    });
    const rows = within(list).getAllByRole('listitem');
    expect(rows).toHaveLength(2);
    // The accounts are read by their ids, so the names come a moment after the lines.
    const akram = language === 'ur' ? 'اکرم' : 'Akram';
    await waitFor(() => {
      expect(visible(rows[0]?.textContent)).toContain(akram);
    });
    const [first, second] = rows.map((row) => visible(row.textContent));
    const debit = visible(message(language, 'assistant-draft-choice-line-side-dr'));
    const credit = visible(message(language, 'assistant-draft-choice-line-side-cr'));
    expect(first).toContain(debit);
    expect(first).not.toContain(credit);
    expect(first).toContain('5,000');
    expect(second).toContain(credit);
    expect(second).not.toContain(debit);
    expect(second).toContain('5,000');
    // Each line names its own account: Akram on the debit line, the cash account on the credit line.
    expect(first).toContain(akram);
    expect(second).toContain(language === 'ur' ? 'روکڑ' : 'Cash');
  });

  it('shows a swapped side as it is, so the Owner can see it', async () => {
    const probe = newProbe();
    const card = balanced();
    const swapped = {
      ...card,
      fields: card.fields.map((field) =>
        field.key === 'l1_side'
          ? { ...field, text: 'cr' }
          : field.key === 'l2_side'
            ? { ...field, text: 'dr' }
            : field,
      ),
    };
    renderIn(language, <CardShell Form={ShortGeneral} probe={probe} card={swapped} />);
    const list = await screen.findByRole('list', {
      name: message(language, 'cashbook-general-lines-title'),
    });
    const [first, second] = within(list)
      .getAllByRole('listitem')
      .map((row) => visible(row.textContent));
    expect(first).toContain(visible(message(language, 'assistant-draft-choice-line-side-cr')));
    expect(second).toContain(visible(message(language, 'assistant-draft-choice-line-side-dr')));
  });

  // The card opens at its top: the cursor goes to the reason box without scrolling, so the first line is in view even
  // with ten lines (the lead's point 3). A box that scrolls into view moves the card's body down.
  it('shows ten lines and starts the cursor without scrolling the card', async () => {
    const probe = newProbe();
    const card = balanced();
    const more = Array.from({ length: 8 }, (_, index) => {
      const n = index + 3;
      const side = n % 2 === 1 ? 'dr' : 'cr';
      const account = n % 2 === 1 ? 'a21' : 'a1';
      return [
        { key: `l${String(n)}_account`, text: account },
        { key: `l${String(n)}_side`, text: side },
        { key: `l${String(n)}_amount`, text: '100' },
      ].map((field) => ({ ...field, source: 'question' as const, required: false }));
    }).flat();
    const focus = vi.spyOn(HTMLElement.prototype, 'focus');
    renderIn(
      language,
      <CardShell
        Form={ShortGeneral}
        probe={probe}
        card={{ ...card, fields: [...card.fields, ...more] }}
      />,
    );
    const list = await screen.findByRole('list', {
      name: message(language, 'cashbook-general-lines-title'),
    });
    expect(within(list).getAllByRole('listitem')).toHaveLength(10);
    await waitFor(() => {
      expect(focus).toHaveBeenCalled();
    });
    // Every focus the card made on opening kept the body where it was.
    expect(focus.mock.calls.every(([options]) => options?.preventScroll === true)).toBe(true);
    focus.mockRestore();
  });

  it('says the two sides are not equal when they differ, and is not ready', async () => {
    const probe = newProbe();
    const user = userEvent.setup();
    const card = balanced();
    renderIn(
      language,
      <CardShell
        Form={GeneralCardForm}
        probe={probe}
        card={{
          ...card,
          fields: card.fields.map((field) =>
            field.key === 'l2_amount' ? { ...field, text: '4000' } : field,
          ),
        }}
      />,
    );
    await user.type(screen.getByLabelText(message(language, 'assistant-draft-form-reason')), 'fix');
    await user.type(screen.getByLabelText(signLabel(language)), 'adnan');
    expect(
      await screen.findByText(message(language, 'cashbook-general-not-balanced')),
    ).toBeInTheDocument();
    expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'waiting');
  });

  it('adds a line with the button, up to ten', async () => {
    const probe = newProbe();
    const user = userEvent.setup();
    renderIn(language, <CardShell Form={GeneralCardForm} probe={probe} card={balanced()} />);
    await screen.findByText(message(language, 'assistant-draft-form-general-balanced'));
    const group = () =>
      screen.getByRole('group', { name: message(language, 'cashbook-general-lines-title') });
    const amounts = () =>
      within(group()).getAllByLabelText(message(language, 'cashbook-field-amount'));
    expect(amounts()).toHaveLength(2);
    const add = () =>
      screen.queryByRole('button', {
        name: (name) => visible(name) === visible(message(language, 'cashbook-general-add-line')),
      });
    const addLine = async () => {
      const button = add();
      if (button === null) throw new Error('The button to add a line is missing.');
      await user.click(button);
    };
    await addLine();
    expect(amounts()).toHaveLength(3);
    for (let line = 4; line <= 10; line += 1) await addLine();
    expect(amounts()).toHaveLength(10);
    expect(add()).toBeNull();
  });
});
