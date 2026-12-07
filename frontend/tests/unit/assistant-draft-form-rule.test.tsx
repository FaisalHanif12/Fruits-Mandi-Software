// The small form of a commission rule inside the entry card (plan 113 T4, PRD 11.1, 11.2, FR-11.5, FR-7.94). The backend
// is played by the rules fakes: the screen's own `rules_save`. The card offers only what PRD 11.2 allows, shuts the group
// when a party or an item is chosen (as the screen does), shows the backend's overlap warning, and saves with the origin.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { RuleCardForm } from '../../src/features/assistant/draft/forms/RuleCardForm';
import * as rulesApi from '../../src/features/rules/api';
import { LANGUAGES } from '../../src/i18n';
import { useLanguageStore } from '../../src/shared/i18n';
import { press } from '../helpers/app';
import { CardShell, DRAFT_ID, cardOf, fakeWords, newProbe } from '../helpers/draft-forms';
import { preparePartnerMoney } from '../helpers/partner-money';
import { message, renderIn, visible } from '../helpers/render';
import { fakeRules } from '../helpers/rules';

vi.mock('../../src/app/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/reports/api');
vi.mock('../../src/features/masters/api');
vi.mock('../../src/features/rules/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/assistant/draft/forms/api');

/** A seller commission of 5 percent from 10-10-2026, nothing else. */
function sellerFive() {
  return cardOf('commission_rule', {
    side: { text: 'seller', required: true },
    charge: { text: 'commission', required: true },
    method: { text: 'percent', required: true },
    value: { text: '5', required: true },
    from_date: { text: '2026-10-10', required: true },
    party: '',
    item: '',
    group: '',
    to_date: '',
    note: '',
  });
}

describe.each(LANGUAGES)('the commission rule card form (%s)', (language) => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLanguageStore.setState({ language });
    preparePartnerMoney(language);
    fakeRules();
    fakeWords();
  });

  it('says in words what the rule will be, and offers only the charges the side has', async () => {
    const probe = newProbe();
    const user = userEvent.setup();
    renderIn(language, <CardShell Form={RuleCardForm} probe={probe} card={sellerFive()} />);
    const words = visible(message(language, 'rules-value-percent', { value: '5' }));
    const effect = await screen.findByText((content) => visible(content).includes(words));
    expect(effect).toBeInTheDocument();
    // The seller side has four charges and no لاگا; the buyer side has commission and لاگا.
    const charge = screen.getByRole('combobox', {
      name: (name) => visible(name) === visible(message(language, 'rules-field-charge')),
    });
    await user.click(charge);
    const listbox = await screen.findByRole('listbox');
    expect(within(listbox).getAllByRole('option')).toHaveLength(4);
    expect(
      within(listbox).queryByText(
        (content) => visible(content) === visible(message(language, 'rules-charge-laga')),
      ),
    ).toBeNull();
  });

  it('moves the charge and the method to ones the new side allows', async () => {
    const probe = newProbe();
    const user = userEvent.setup();
    const card = sellerFive();
    renderIn(
      language,
      <CardShell
        Form={RuleCardForm}
        probe={probe}
        card={{
          ...card,
          fields: card.fields.map((field) =>
            field.key === 'charge'
              ? { ...field, text: 'labour' }
              : field.key === 'method'
                ? { ...field, text: 'per_lot' }
                : field,
          ),
        }}
      />,
    );
    await user.click(
      await screen.findByRole('combobox', {
        name: (name) => visible(name) === visible(message(language, 'rules-field-side')),
      }),
    );
    await user.click(
      await screen.findByRole('option', {
        name: (name) => visible(name) === visible(message(language, 'rules-side-buyer')),
      }),
    );
    // The buyer side has no labour and no per-lot method: the card moves to the first allowed ones.
    await waitFor(() => {
      expect(probe.changes).toEqual([
        ['side', 'buyer'],
        ['charge', 'commission'],
        ['method', 'percent'],
      ]);
    });
  });

  it('shuts the group when a party or an item is chosen', async () => {
    const probe = newProbe();
    const card = sellerFive();
    renderIn(
      language,
      <CardShell
        Form={RuleCardForm}
        probe={probe}
        card={{
          ...card,
          fields: card.fields.map((field) =>
            field.key === 'item' ? { ...field, text: 'i5' } : field,
          ),
        }}
      />,
    );
    await screen.findByText(message(language, 'assistant-draft-form-part-optional'));
    expect(
      screen.queryByRole('combobox', {
        name: (name) => visible(name) === visible(message(language, 'rules-field-group')),
      }),
    ).toBeNull();
  });

  it('saves with the origin and sends the value and the date as typed', async () => {
    const probe = newProbe();
    renderIn(language, <CardShell Form={RuleCardForm} probe={probe} card={sellerFive()} />);
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [draft, origin] = vi.mocked(rulesApi.rulesSave).mock.calls[0] ?? [];
    expect(draft).toMatchObject({
      side: 'seller',
      charge_type: 'commission',
      method: 'percent',
      value: '5',
      from_date: '10-10-2026',
      to_date: '',
      account: null,
      item: null,
      item_group: '',
    });
    expect(origin).toEqual({ kind: 'assistant', draft_id: DRAFT_ID });
  });

  it('shows the overlap warning from the backend and asks the Owner to confirm', async () => {
    const probe = newProbe();
    const card = sellerFive();
    renderIn(
      language,
      <CardShell
        Form={RuleCardForm}
        probe={probe}
        card={{
          ...card,
          warnings: [
            {
              code: 'ERR_RULE_OVERLAP',
              field: 'from_date',
              values: { count: 1, from_date: '01-09-2026' },
            },
          ],
        }}
      />,
    );
    expect(
      await screen.findByText((content) => content.includes('01-09-2026')),
    ).toBeInTheDocument();
    await waitFor(() => {
      expect(probe.states.at(-1)).toMatchObject({ ready: true, needsConfirm: true });
    });
  });
});
