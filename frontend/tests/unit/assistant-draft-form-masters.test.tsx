// The small form of a new list record inside the entry card (plan 113 T4, PRD 10.3, FR-7.69, FR-7.94): an item, a narration,
// a person who can borrow, a الگ کھاتہ and another shop. One form drives them all. The backend is played by the masters
// and cashbook fakes; each save is the screen's own command with the origin `assistant` and the draft id, and each saved
// card tells the shell the names it made (for the line "Added: 0001 Mango").

import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { MasterCardForm } from '../../src/features/assistant/draft/forms/MasterCardForm';
import * as mastersApi from '../../src/features/masters/api';
import * as cashbookApi from '../../src/features/cashbook/api';
import * as accountsApi from '../../src/shared/accounts/api';
import { LANGUAGES } from '../../src/i18n';
import { useLanguageStore } from '../../src/shared/i18n';
import { account } from '../helpers/accounts';
import { press } from '../helpers/app';
import { CardShell, DRAFT_ID, cardOf, fakeWords, newProbe } from '../helpers/draft-forms';
import { fakeMasters } from '../helpers/masters';
import { preparePartnerMoney } from '../helpers/partner-money';
import { message, renderIn, visible } from '../helpers/render';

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

const ORIGIN = { kind: 'assistant', draft_id: DRAFT_ID };

describe.each(LANGUAGES)('the new record card form (%s)', (language) => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLanguageStore.setState({ language });
    preparePartnerMoney(language);
    fakeMasters();
    fakeWords();
  });

  it('makes an item with the next free code and the origin, and tells the shell what it made', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={MasterCardForm}
        probe={probe}
        card={cardOf('item', {
          name_ur: { text: 'آم', required: true },
          name_en: { text: 'Mango', required: true },
          item_group: { text: 'fruit', required: true },
          sold_by: '',
          default_packing: '',
          code: 'next_free_code',
        })}
      />,
    );
    // The code the backend would give next is shown.
    await screen.findByText((content) => visible(content).includes('0001'));
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [kind, draft, words, origin] = vi.mocked(mastersApi.mastersSave).mock.calls[0] ?? [];
    expect(kind).toBe('item');
    expect(draft).toMatchObject({
      code: '0001',
      names: { urdu: 'آم', english: 'Mango' },
      text: { item_group: 'fruit', sold_by: 'unit' },
    });
    expect(words).toEqual([]);
    expect(origin).toEqual(ORIGIN);
    expect(probe.saved[0]).toMatchObject({
      action: 'item',
      code: '0001',
      named: { name_ur: 'آم', name_en: 'Mango', code: '0001' },
    });
  });

  it('a narration has no code and sends the vouchers the Owner ticked', async () => {
    const probe = newProbe();
    const user = userEvent.setup();
    renderIn(
      language,
      <CardShell
        Form={MasterCardForm}
        probe={probe}
        card={cardOf('narration', {
          text_ur: { text: 'کرایہ', required: true },
          text_en: { text: 'Freight', required: true },
          used_in: '',
        })}
      />,
    );
    await user.click(
      await screen.findByRole('checkbox', {
        name: (name) => visible(name) === visible(message(language, 'masters-used-in-receipt')),
      }),
    );
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [kind, draft, , origin] = vi.mocked(mastersApi.mastersSave).mock.calls[0] ?? [];
    expect(kind).toBe('narration');
    expect(draft).toMatchObject({
      names: { urdu: 'کرایہ', english: 'Freight' },
      lists: { used_in: ['receipt'] },
    });
    expect(origin).toEqual(ORIGIN);
    expect(mastersApi.mastersNextCode).not.toHaveBeenCalled();
  });

  it('makes a person who can borrow, linked to the shop unless the Owner chose a partner', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={MasterCardForm}
        probe={probe}
        card={cardOf('money_lent_person', {
          name_ur: { text: 'اسلم', required: true },
          name_en: { text: 'Aslam', required: true },
          person_type: { text: 'staff', required: true },
          link: 'shop',
          phone: '',
          staff: '',
        })}
      />,
    );
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [input, origin] = vi.mocked(cashbookApi.lentPersonCreate).mock.calls[0] ?? [];
    expect(input).toMatchObject({
      person_type: 'staff',
      link: { kind: 'shop', partner_id: null },
      name_ur: 'اسلم',
      name_en: 'Aslam',
      phone: null,
      staff_id: null,
      confirmed_rules_words: [],
    });
    expect(origin).toEqual(ORIGIN);
  });

  it('makes a الگ کھاتہ with no link by default', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={MasterCardForm}
        probe={probe}
        card={cardOf('khata', {
          name_ur: { text: 'خاندانی کھاتہ', required: true },
          name_en: { text: 'Family Khata', required: true },
          link: 'none',
          note: '',
        })}
      />,
    );
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [input, origin] = vi.mocked(cashbookApi.khataCreate).mock.calls[0] ?? [];
    expect(input).toMatchObject({ link: { kind: 'none', partner_id: null }, note: null });
    expect(origin).toEqual(ORIGIN);
  });

  it('adds another shop (آڑھتی دکان) with its phone and the origin', async () => {
    const probe = newProbe();
    vi.mocked(accountsApi.agentShopAdd).mockResolvedValue(
      account(40, 'seller', '0014', 'حاجی نذیر', 'Haji Nazir', { is_agent_shop: true }),
    );
    renderIn(
      language,
      <CardShell
        Form={MasterCardForm}
        probe={probe}
        card={cardOf('agent_shop', {
          name_ur: { text: 'حاجی نذیر', required: true },
          name_en: { text: 'Haji Nazir', required: true },
          phone: '',
        })}
      />,
    );
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [input, origin] = vi.mocked(accountsApi.agentShopAdd).mock.calls[0] ?? [];
    expect(input).toMatchObject({ name_ur: 'حاجی نذیر', name_en: 'Haji Nazir', phone: '' });
    expect(origin).toEqual(ORIGIN);
    expect(probe.saved[0]).toMatchObject({ named: { name_en: 'Haji Nazir', code: '0014' } });
  });
});
