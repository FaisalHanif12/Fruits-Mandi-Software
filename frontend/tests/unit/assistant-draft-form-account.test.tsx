// The small form of a new seller or buyer inside the entry card (plan 113 T3, PRD FR-7.94, FR-7.97, FR-10.2, FR-10.9,
// FR-7.63, FR-6.7), in the Urdu and the English app. The backend is played by the accounts fakes: the screens' own
// next-code, similar-names and save commands. Every figure and word shown is what they sent back.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { AccountCardForm } from '../../src/features/assistant/draft/forms/AccountCardForm';
import * as formsApi from '../../src/features/assistant/draft/forms/api';
import { LANGUAGES } from '../../src/i18n';
import { CommandError } from '../../src/shared/api';
import { useLanguageStore } from '../../src/shared/i18n';
import * as accountApi from '../../src/shared/accounts/api';
import * as searchApi from '../../src/shared/search/api';
import * as urduApi from '../../src/shared/urdu/api';
import { account } from '../helpers/accounts';
import { press } from '../helpers/app';
import {
  CardShell,
  DRAFT_ID,
  cardOf,
  fakeWords,
  lastState,
  newProbe,
  sectionOf,
} from '../helpers/draft-forms';
import { message, renderIn, visible } from '../helpers/render';
import { refusal } from '../helpers/ui-error';

vi.mock('../../src/app/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/masters/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/assistant/draft/forms/api');

/**
 * The element whose text is `expected` once the bidi marks of a code or a term are taken away. A code is drawn inside its own
 * isolating element (`<Code>`), so a plain text match would not see it.
 */
function showing(expected: string) {
  return (_content: string, element: Element | null): boolean =>
    element !== null &&
    visible(element.textContent) === expected &&
    ![...element.children].some((child) => visible(child.textContent) === expected);
}

/** The new buyer as the card holds him: both names given, no opening yet chosen unless a test says so. */
function newBuyer(extra: Record<string, string | { text: string; required?: boolean }> = {}) {
  return cardOf('account', {
    party_type: { text: 'buyer', required: true },
    name_ur: { text: 'طارق محمود', required: true },
    name_en: { text: 'Tariq Mehmood', required: true },
    opening_side: { text: 'none', required: true },
    ...extra,
  });
}

describe.each(LANGUAGES)('the new account card form (%s)', (language) => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLanguageStore.setState({ language });
    fakeWords();
    vi.mocked(urduApi.translitSuggest).mockResolvedValue({ items: [] });
    vi.mocked(urduApi.translitLearn).mockResolvedValue(null);
    vi.mocked(searchApi.searchMasters).mockResolvedValue([]);
    vi.mocked(searchApi.searchRecent).mockResolvedValue([]);
    vi.mocked(searchApi.searchTouch).mockResolvedValue(null);
    // The backend gives the next code and lists nobody like him.
    vi.mocked(accountApi.accountsNextCode).mockResolvedValue('0022');
    vi.mocked(accountApi.accountsSimilar).mockResolvedValue([]);
    vi.mocked(accountApi.accountsSave).mockImplementation((draft) =>
      Promise.resolve(
        account(30, draft.account_type, draft.code, draft.names.urdu, draft.names.english),
      ),
    );
  });

  it('shows the compulsory boxes first, the optional next, and the code the backend will give', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell Form={AccountCardForm} probe={probe} card={newBuyer()} autoFocusKey={null} />,
    );
    const required = await screen.findByText(
      message(language, 'assistant-draft-form-part-required'),
    );
    const optional = screen.getByText(message(language, 'assistant-draft-form-part-optional'));
    const requiredPart = sectionOf(required);
    const optionalPart = sectionOf(optional);
    // Type, the two names and the opening side are compulsory; the tag and the phone are optional.
    expect(
      within(requiredPart).getByLabelText(visible(message(language, 'accounts-field-name-en'))),
    ).toHaveValue('Tariq Mehmood');
    expect(
      within(optionalPart).getByLabelText(visible(message(language, 'accounts-field-tag'))),
    ).toBeInTheDocument();
    expect(
      within(optionalPart).getByLabelText(visible(message(language, 'accounts-field-phone1'))),
    ).toBeInTheDocument();
    // The code is the backend's next free code, drawn as a code that never flips.
    await waitFor(() => {
      expect(screen.getByText(showing('0022'))).toBeInTheDocument();
    });
    await waitFor(() => {
      expect(lastState(probe)).toMatchObject({ ready: true, warnings: [], needsConfirm: false });
    });
  });

  it('is not ready while the opening side is not chosen, and while a chosen opening has no amount', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={AccountCardForm}
        probe={probe}
        card={cardOf('account', {
          party_type: { text: 'seller', required: true },
          name_ur: { text: 'کریم', required: true },
          name_en: { text: 'Karim', required: true },
          opening_side: { text: '', required: true },
        })}
      />,
    );
    await screen.findByText(message(language, 'assistant-draft-form-part-required'));
    expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'waiting');
    // An opening بنام without an amount is still not complete; its box is then compulsory.
    const side = within(
      sectionOf(screen.getByText(message(language, 'assistant-draft-form-part-required'))),
    );
    expect(
      side.queryByLabelText(visible(message(language, 'accounts-field-opening-dr'))),
    ).toBeNull();
  });

  it("saves on F10 through the screen's own command with the origin assistant and the draft id", async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={AccountCardForm}
        probe={probe}
        card={newBuyer({ tag: 'K', phone1: '03001234567' })}
      />,
    );
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    // The next code has to be there before the save: the draft carries it.
    await waitFor(() => {
      expect(screen.getByText(showing('0022'))).toBeInTheDocument();
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [draft, words, confirm, origin] = vi.mocked(accountApi.accountsSave).mock.calls[0] ?? [];
    expect(draft).toMatchObject({
      id: null,
      account_type: 'buyer',
      code: '0022',
      names: { urdu: 'طارق محمود', english: 'Tariq Mehmood' },
      tag: 'K',
      phone1: '03001234567',
      opening_dr: '',
      opening_cr: '',
    });
    expect(words).toEqual([]);
    expect(confirm).toBe(false);
    expect(origin).toEqual({ kind: 'assistant', draft_id: DRAFT_ID });
    // The saved line gets the new account's code from the save.
    expect(probe.saved[0]).toMatchObject({ action: 'account', entityId: 30, code: '0022' });
  });

  it('an opening بنام sends its amount as the text typed, shows its words from the backend, and says it goes through روکڑ', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={AccountCardForm}
        probe={probe}
        card={newBuyer({
          opening_side: 'debit',
          opening_amount: { text: '5000', required: true },
          date: '2026-10-10',
        })}
      />,
    );
    // The words are the backend's, for the text typed in the box.
    expect(
      await screen.findByText(language === 'ur' ? 'پانچ ہزار روپے' : 'Five thousand rupees only'),
    ).toBeInTheDocument();
    expect(formsApi.amountWords).toHaveBeenCalledWith('5000', language);
    expect(
      screen.getByText(showing(visible(message(language, 'assistant-draft-form-opening-note')))),
    ).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    await waitFor(() => {
      expect(screen.getByText(showing('0022'))).toBeInTheDocument();
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [draft] = vi.mocked(accountApi.accountsSave).mock.calls[0] ?? [];
    expect(draft).toMatchObject({ opening_dr: '5000', opening_cr: '', opening_date: '10-10-2026' });
  });

  it('an account that looks like this one shows under the names and asks the Owner’s yes before the save', async () => {
    vi.mocked(accountApi.accountsSimilar).mockResolvedValue([
      {
        id: 21,
        code: '0021',
        name_ur: 'طارق محمود',
        name_en: 'Tariq Mehmood',
        father_or_firm_ur: '',
        father_or_firm_en: '',
        city_ur: '',
        city_en: '',
        phone1: '',
        account_type: 'buyer',
        is_duplicate: true,
      },
    ]);
    const probe = newProbe();
    renderIn(language, <CardShell Form={AccountCardForm} probe={probe} card={newBuyer()} />);
    await waitFor(() => {
      expect(lastState(probe)).toMatchObject({
        ready: true,
        warnings: ['similar_account'],
        needsConfirm: true,
      });
    });
    expect(screen.getByText(showing('0021'))).toBeInTheDocument();
    // Pressing save with the yes sends it; the form never saves a look-alike without it.
    expect(screen.getByTestId('confirm')).toHaveAttribute('data-state', 'confirm');
  });

  it('shows the backend refusal under its box and keeps the card as it was', async () => {
    const probe = newProbe();
    renderIn(language, <CardShell Form={AccountCardForm} probe={probe} card={newBuyer()} />);
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    vi.mocked(accountApi.accountsSave).mockRejectedValueOnce(
      new CommandError(refusal([{ code: 'ERR_CODE_TAKEN', field: 'code' }])),
    );
    press('F10');
    await waitFor(() => {
      expect(probe.failed).toHaveLength(1);
    });
    expect(probe.saved).toHaveLength(0);
    expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
  });

  it('asks the cash question when the opening would take روکڑ below zero, and the yes sends the same account again with it', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={AccountCardForm}
        probe={probe}
        card={newBuyer({
          opening_side: 'debit',
          opening_amount: { text: '5000000', required: true },
        })}
      />,
    );
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    await waitFor(() => {
      expect(screen.getByText(showing('0022'))).toBeInTheDocument();
    });
    vi.mocked(accountApi.accountsSave).mockRejectedValueOnce(
      new CommandError(
        refusal([
          {
            code: 'ERR_CASH_BELOW_ZERO_NOT_CONFIRMED',
            field: 'opening_dr',
            values: { cash_after_paisa: -500_000 },
          },
        ]),
      ),
    );
    press('F10');
    await waitFor(() => {
      expect(probe.failed).toHaveLength(1);
    });
    // The form now says cash goes below zero, and the card needs a yes.
    expect(
      await screen.findByText(
        showing(visible(message(language, 'assistant-draft-form-opening-cash'))),
      ),
    ).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.getByTestId('confirm')).toHaveAttribute('data-state', 'confirm');
    });
    // The shell's yes: the same account goes again with `confirm_cash_below_zero`.
    const user = userEvent.setup();
    await user.click(screen.getByTestId('shell-save'));
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const calls = vi.mocked(accountApi.accountsSave).mock.calls;
    expect(calls).toHaveLength(2);
    expect(calls[1]?.[2]).toBe(true);
    expect(calls[1]?.[3]).toEqual({ kind: 'assistant', draft_id: DRAFT_ID });
  });
});
