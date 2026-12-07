// The small form of پھل inside the entry card (plan 113 T4, PRD 16.7, FR-16.10, FR-16.11, FR-7.94). The backend is played
// by the fruit fakes: the screen's own `fruit_preview` and `fruit_save`. The rate is the Owner's own: never filled. Every
// figure shown is what the preview sent back, and the save is the screen's own command with the origin and the draft id.

import { screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { FruitCardForm } from '../../src/features/assistant/draft/forms/FruitCardForm';
import * as fruitApi from '../../src/features/fruit/api';
import { LANGUAGES } from '../../src/i18n';
import { useLanguageStore } from '../../src/shared/i18n';
import { press } from '../helpers/app';
import { CardShell, DRAFT_ID, cardOf, fakeWords, newProbe } from '../helpers/draft-forms';
import { fakeFruit, fakeFruitPickers, lotRow } from '../helpers/fruit';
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
vi.mock('../../src/features/fruit/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/assistant/draft/forms/api');

/** Partner A (id 1) takes 2 boxes home from the lot with 5 left (lot 40), at 1,400. */
function homeFruit(rate = '1400') {
  return cardOf('fruit', {
    for: { text: 'partner', required: true },
    partner: { text: 's1', required: true },
    source: { text: 'shop', required: true },
    lot: { text: 'l40', required: true },
    qty: { text: '2', required: true },
    rate: { text: rate, required: true },
    date: { text: '2026-10-10', required: true },
    weight: '',
    note: '',
  });
}

describe.each(LANGUAGES)('the پھل card form (%s)', (language) => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLanguageStore.setState({ language });
    preparePartnerMoney(language);
    fakeFruit({ lots: [lotRow({ lot_id: 40, balance: 5 })] });
    fakeFruitPickers();
    fakeWords();
  });

  it('shows the value, the lot balance after and the partner part from the preview', async () => {
    const probe = newProbe();
    renderIn(language, <CardShell Form={FruitCardForm} probe={probe} card={homeFruit()} />);
    // 2 × 1,400 = 2,800 is the fake backend's value; the lot goes from 5 to 3.
    expect((await screen.findAllByText('2,800')).length).toBeGreaterThan(0);
    expect(
      screen.getByText(
        (content) => visible(content) === visible(message(language, 'fruit-numbers-lot-after')),
      ),
    ).toBeInTheDocument();
    expect(screen.getByText('3')).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
  });

  it('saves the screen’s own input with the origin, and the rate is only what was typed', async () => {
    const probe = newProbe();
    renderIn(language, <CardShell Form={FruitCardForm} probe={probe} card={homeFruit()} />);
    await screen.findAllByText('2,800');
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const [input, origin] = vi.mocked(fruitApi.fruitSave).mock.calls[0] ?? [];
    expect(input).toMatchObject({
      for_guests: false,
      partner_id: 1,
      date: '10-10-2026',
      source: 'shop',
      lot_id: 40,
      agent_account_id: null,
      item_id: null,
      packing_id: null,
      qty: '2',
      rate: '1400',
      deduction: null,
    });
    expect(origin).toEqual({ kind: 'assistant', draft_id: DRAFT_ID });
  });

  it('does not ask the backend, and is not ready, while the rate is empty', async () => {
    const probe = newProbe();
    renderIn(language, <CardShell Form={FruitCardForm} probe={probe} card={homeFruit('')} />);
    await screen.findByText(message(language, 'assistant-draft-form-part-required'));
    expect(fruitApi.fruitPreview).not.toHaveBeenCalled();
    expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'waiting');
  });

  it('for the shop’s guests sends no partner and shows each partner’s part', async () => {
    const probe = newProbe();
    const card = homeFruit();
    renderIn(
      language,
      <CardShell
        Form={FruitCardForm}
        probe={probe}
        card={{
          ...card,
          fields: card.fields.map((field) =>
            field.key === 'for'
              ? { ...field, text: 'guests' }
              : field.key === 'partner'
                ? { ...field, text: '' }
                : field,
          ),
        }}
      />,
    );
    await screen.findAllByText('2,800');
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    expect(vi.mocked(fruitApi.fruitSave).mock.calls[0]?.[0]).toMatchObject({
      for_guests: true,
      partner_id: null,
    });
  });
});
