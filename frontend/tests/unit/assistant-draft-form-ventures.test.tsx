// The small forms of باغات and مارکیٹ سفر inside the entry card (plan 113 T5, Sections 13.4 and 13.5, PRD FR-7.94, FR-7.97),
// in the Urdu and the English app. The backend is played by the gardens, trips and partner fakes: the screens' own preview
// and save commands. Every figure shown is what the preview sent back, and every save sends the origin with the draft id.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ArrivalCardForm } from '../../src/features/assistant/draft/forms/ArrivalCardForm';
import { GardenCardForm } from '../../src/features/assistant/draft/forms/GardenCardForm';
import { GardenCloseCardForm } from '../../src/features/assistant/draft/forms/GardenCloseCardForm';
import { GardenEntryCardForm } from '../../src/features/assistant/draft/forms/GardenEntryCardForm';
import { PurchaseCardForm } from '../../src/features/assistant/draft/forms/PurchaseCardForm';
import { ShortProvider } from '../../src/features/assistant/draft/forms/short';
import type { DraftFormProps } from '../../src/features/assistant/draft/forms/types';
import { TripCardForm } from '../../src/features/assistant/draft/forms/TripCardForm';
import { TripCostCardForm } from '../../src/features/assistant/draft/forms/TripCostCardForm';
import { TripSaleCardForm } from '../../src/features/assistant/draft/forms/TripSaleCardForm';
import { TripWriteOffCardForm } from '../../src/features/assistant/draft/forms/TripWriteOffCardForm';
import * as gardensApi from '../../src/features/gardens/api';
import * as purchasesApi from '../../src/features/purchases/api';
import * as tripsApi from '../../src/features/trips/api';
import { LANGUAGES } from '../../src/i18n';
import { CommandError } from '../../src/shared/api';
import { useLanguageStore } from '../../src/shared/i18n';
import * as searchApi from '../../src/shared/search/api';
import * as urduApi from '../../src/shared/urdu/api';
import { press } from '../helpers/app';
import { CardShell, DRAFT_ID, cardOf, fakeWords, newProbe } from '../helpers/draft-forms';
import { fakeGardens } from '../helpers/gardens';
import { EMPTY_PAIRS } from '../helpers/paged';
import { fakePartners, THREE_PARTNERS } from '../helpers/partners';
import { message, renderIn, visible } from '../helpers/render';
import { fakeItemPickers, fakeTrips, e34Purchase } from '../helpers/trips';
import { refusal } from '../helpers/ui-error';

vi.mock('../../src/app/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/gardens/api');
vi.mock('../../src/features/trips/api');
vi.mock('../../src/features/purchases/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/masters/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/assistant/draft/forms/api');

const ORIGIN = { kind: 'assistant', draft_id: DRAFT_ID };
const said = (text: string) => (content: string) => visible(content) === text;

const ready = async () => {
  await waitFor(() => {
    expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
  });
};

const saved = async (probe: ReturnType<typeof newProbe>) => {
  press('F10');
  await waitFor(() => {
    expect(probe.saved).toHaveLength(1);
  });
};

const TODAY = '2026-10-10';
const SHOWN_TODAY = '10-10-2026';

describe.each(LANGUAGES)('the garden card forms (%s)', (language) => {
  beforeEach(() => {
    vi.resetAllMocks();
    useLanguageStore.setState({ language });
    fakeWords();
    fakePartners(THREE_PARTNERS);
    fakeGardens();
    fakeItemPickers();
    vi.mocked(searchApi.findMaster).mockResolvedValue(null);
    vi.mocked(urduApi.translitSuggest).mockResolvedValue({ items: [] });
    vi.mocked(urduApi.translitPairsList).mockResolvedValue(EMPTY_PAIRS);
  });

  it('new garden: the default shares, each partner effect, the first installment parts and the save with the origin', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={GardenCardForm}
        probe={probe}
        card={cardOf('garden_new', {
          name_ur: { text: 'شاہ پور', required: true },
          name_en: { text: 'Shahpur', required: true },
          rent: { text: '50000', required: true },
          shares: { text: 'default', required: true },
          date: { text: TODAY, required: true },
          paid_now: '30000',
          item1: 'i61',
          note: '',
        })}
      />,
    );
    // The effect in words, one line for each partner in the garden (PRD FR-12.30).
    const shopLine = message(language, 'assistant-draft-ventures-part-shop', {
      name: language === 'ur' ? 'الف' : 'Partner A',
    });
    expect(await screen.findByText(said(shopLine))).toBeInTheDocument();
    // The parts of the first installment are the preview's (18,000 and 12,000).
    expect((await screen.findAllByText('18,000')).length).toBeGreaterThan(0);
    expect(screen.getAllByText('12,000').length).toBeGreaterThan(0);
    await ready();
    await saved(probe);
    const [input, origin] = vi.mocked(gardensApi.gardensCreate).mock.calls[0] ?? [];
    expect(origin).toEqual(ORIGIN);
    expect(input).toMatchObject({
      name_ur: 'شاہ پور',
      name_en: 'Shahpur',
      date: SHOWN_TODAY,
      rent: '50000',
      paid_now: '30000',
      item_ids: [61],
      note: null,
    });
    expect(input?.partners.map((row) => row.source)).toEqual(['shop', 'shop', 'shop']);
    expect(probe.saved[0]).toMatchObject({ action: 'garden_new', number: 2 });
  });

  it('new garden: custom shares from the card are sent as typed', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={GardenCardForm}
        probe={probe}
        card={cardOf('garden_new', {
          name_ur: { text: 'شاہ پور', required: true },
          name_en: { text: 'Shahpur', required: true },
          rent: { text: '50000', required: true },
          date: { text: TODAY, required: true },
          shares: { text: 'custom', required: true },
          // The rows say who they are: the second partner is named on the first row.
          p1_partner: 's2',
          p1_share: '30',
          p1_source: 'pocket',
          p2_partner: 's1',
          p2_share: '70',
        })}
      />,
    );
    await ready();
    await saved(probe);
    const [input] = vi.mocked(gardensApi.gardensCreate).mock.calls[0] ?? [];
    expect(input?.partners).toEqual([
      { partner_id: 1, share: '70', source: 'shop' },
      { partner_id: 2, share: '30', source: 'pocket' },
      // A partner who is not in it goes with 0, as the screen sends him; no share is guessed.
      { partner_id: 3, share: '0', source: 'shop' },
    ]);
  });

  it('قسط: the parts of the preview, Enter moves on, and F10 saves with the origin', async () => {
    const probe = newProbe();
    const user = userEvent.setup();
    renderIn(
      language,
      <CardShell
        Form={GardenEntryCardForm}
        probe={probe}
        card={cardOf('garden_installment', {
          garden: { text: 'g1', required: true },
          amount: { text: '30000', required: true },
          reason: { text: 'second', required: true },
          date: { text: TODAY, required: true },
        })}
      />,
    );
    await ready();
    const amount = screen.getByRole('textbox', {
      name: (name) => visible(name) === message(language, 'gardens-installment-amount'),
    });
    amount.focus();
    await user.keyboard('{Enter}');
    expect(amount).not.toHaveFocus();
    expect(
      screen.getByText(said(message(language, 'gardens-numbers-balance-after'))),
    ).toBeInTheDocument();
    await saved(probe);
    const [input, origin] = vi.mocked(gardensApi.gardensEntrySave).mock.calls[0] ?? [];
    expect(origin).toEqual(ORIGIN);
    expect(input).toMatchObject({
      type: 'installment',
      garden_id: 1,
      amount: '30000',
      reason: 'second',
      date: SHOWN_TODAY,
    });
  });

  it('starts the cursor in the garden choice when the garden is the missing box', async () => {
    renderIn(
      language,
      <CardShell
        Form={GardenEntryCardForm}
        probe={newProbe()}
        autoFocusKey="garden"
        card={cardOf('garden_installment', {
          garden: { text: '', required: true },
          amount: { text: '30000', required: true },
          reason: { text: 'second', required: true },
          date: { text: TODAY, required: true },
        })}
      />,
    );
    await waitFor(() => {
      expect(
        screen.getByRole('combobox', {
          name: (name) => visible(name) === message(language, 'glossary-bagh'),
        }),
      ).toHaveFocus();
    });
  });

  it('دوسری دکان میں فروخت of a garden saves the sale with the origin', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={GardenEntryCardForm}
        probe={probe}
        card={cardOf('garden_other_sale', {
          garden: { text: 'g1', required: true },
          qty: { text: '10', required: true },
          amount: { text: '10000', required: true },
          shop: 'Noor',
          date: { text: TODAY, required: true },
        })}
      />,
    );
    await ready();
    await saved(probe);
    const [input, origin] = vi.mocked(gardensApi.gardensEntrySave).mock.calls[0] ?? [];
    expect(origin).toEqual(ORIGIN);
    expect(input).toMatchObject({ type: 'other_sale', qty: '10', amount: '10000', shop: 'Noor' });
  });

  it('مال آیا: the lines go to the preview and the save, and no money is said', async () => {
    vi.mocked(gardensApi.gardensArrivalEntryPreview).mockResolvedValue({
      lines: [{ key: 'l1', qty: 40, qty_our: 30 }],
      errors: [],
      warnings: [],
    });
    vi.mocked(gardensApi.gardensArrivalEntrySave).mockResolvedValue({ rows: [], warnings: [] });
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={ArrivalCardForm}
        probe={probe}
        card={cardOf('garden_arrival', {
          garden: { text: 'g1', required: true },
          date: { text: TODAY, required: true },
          l1_item: { text: 'i61', required: true },
          l1_packing: { text: 'p71', required: true },
          l1_qty: { text: '40', required: true },
          l1_other_qty: '10',
          l1_shop_name: 'Noor',
        })}
      />,
    );
    expect(
      await screen.findByText(said(message(language, 'assistant-draft-ventures-no-money'))),
    ).toBeInTheDocument();
    await ready();
    // What stays for our shop is the backend's.
    expect(await screen.findByText('30')).toBeInTheDocument();
    await saved(probe);
    const [input, origin] = vi.mocked(gardensApi.gardensArrivalEntrySave).mock.calls[0] ?? [];
    expect(origin).toEqual(ORIGIN);
    expect(input).toMatchObject({
      garden_id: 1,
      sell_date: null,
      lines: [{ item_id: 61, packing_id: 71, qty: '40', other_qty: '10', shop_name: 'Noor' }],
    });
  });

  it('closing a garden asks the confirm box with Back focused, then the owner-owes box', async () => {
    vi.mocked(gardensApi.gardensClose).mockRejectedValueOnce(
      new CommandError(
        refusal([
          { code: 'ERR_OWNER_OWES_NOT_CONFIRMED', field: 'id', values: { owes_paisa: 500000 } },
        ]),
      ),
    );
    const probe = newProbe();
    const user = userEvent.setup();
    renderIn(
      language,
      <CardShell
        Form={GardenCloseCardForm}
        probe={probe}
        card={cardOf('garden_close', {
          garden: { text: 'g1', required: true },
          date: { text: TODAY, required: true },
        })}
      />,
    );
    await ready();
    press('F10');
    const first = await screen.findByRole('alertdialog');
    expect(
      within(first).getByRole('button', { name: new RegExp(message(language, 'common-back')) }),
    ).toHaveFocus();
    await user.click(
      within(first).getByRole('button', { name: message(language, 'gardens-close-confirm') }),
    );
    const second = await screen.findByRole('alertdialog');
    expect(within(second).getByText(/5,000/)).toBeInTheDocument();
    await user.click(
      within(second).getByRole('button', {
        name: message(language, 'gardens-close-owes-confirm'),
      }),
    );
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const calls = vi.mocked(gardensApi.gardensClose).mock.calls;
    expect(calls[0]?.[1]).toBe(false);
    expect(calls[1]?.[1]).toBe(true);
    expect(calls[1]?.[2]).toEqual(ORIGIN);
    expect(calls[1]?.[0]).toMatchObject({ id: 1, date: SHOWN_TODAY });
  });

  it('closing a garden: Back saves nothing and shows no error', async () => {
    const probe = newProbe();
    const user = userEvent.setup();
    renderIn(
      language,
      <CardShell
        Form={GardenCloseCardForm}
        probe={probe}
        card={cardOf('garden_close', {
          garden: { text: 'g1', required: true },
          date: { text: TODAY, required: true },
        })}
      />,
    );
    await ready();
    press('F10');
    const dialog = await screen.findByRole('alertdialog');
    await user.click(
      within(dialog).getByRole('button', { name: new RegExp(message(language, 'common-back')) }),
    );
    await waitFor(() => {
      expect(probe.failed).toHaveLength(1);
    });
    expect(gardensApi.gardensClose).not.toHaveBeenCalled();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});

describe.each(LANGUAGES)('the market trip card forms (%s)', (language) => {
  beforeEach(() => {
    vi.resetAllMocks();
    useLanguageStore.setState({ language });
    fakeWords();
    fakePartners(THREE_PARTNERS);
    fakeTrips({ purchases: [e34Purchase({ qty_other_left: 15, shop_name: 'Noor' })] });
    fakeItemPickers();
    vi.mocked(searchApi.findMaster).mockResolvedValue(null);
    vi.mocked(urduApi.translitSuggest).mockResolvedValue({ items: [] });
    vi.mocked(urduApi.translitPairsList).mockResolvedValue(EMPTY_PAIRS);
  });

  it('new trip: waits for the shares to be chosen, says no money, saves with the origin', async () => {
    // `shares` is compulsory: until he chooses, the shares are not shown, so nothing can be saved.
    const user = userEvent.setup();
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={TripCardForm}
        probe={probe}
        card={cardOf('trip_new', {
          shares: { text: '', required: true },
          date: { text: TODAY, required: true },
          market: 'Lahore',
        })}
      />,
    );
    expect(
      await screen.findByText(
        said(message(language, 'assistant-draft-ventures-new-trip-no-money')),
      ),
    ).toBeInTheDocument();
    expect(screen.getByTestId('ready')).not.toHaveAttribute('data-state', 'ready');
    // The button of the choice is named by the screen's own words.
    await user.click(screen.getByText(said(message(language, 'ventures-share-mode-default'))));
    await ready();
    await saved(probe);
    const [input, origin] = vi.mocked(tripsApi.tripsCreate).mock.calls[0] ?? [];
    expect(origin).toEqual(ORIGIN);
    expect(input).toMatchObject({ date: SHOWN_TODAY, market: 'Lahore', note: null });
    expect(input?.partners.length).toBeGreaterThan(0);
  });

  it('خریداری: the lines with freight and labour, the partners parts, saved with the origin', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={PurchaseCardForm}
        probe={probe}
        card={cardOf('trip_purchase', {
          trip: { text: 'r1', required: true },
          date: { text: TODAY, required: true },
          l1_item: { text: 'i61', required: true },
          l1_packing: { text: 'p71', required: true },
          l1_qty: { text: '20', required: true },
          l1_rate: { text: '500', required: true },
          l1_freight: '300',
          l1_labour: '100',
          p1_partner: 's2',
          p1_source: 'pocket',
        })}
      />,
    );
    // The compulsory boxes of a line stand in ضروری and its optional ones in اختیاری (PRD FR-7.97).
    const partOf = (box: string) =>
      document
        .querySelector(`[data-box="${box}"]`)
        ?.closest('[data-part]')
        ?.getAttribute('data-part');
    for (const box of ['l1_item', 'l1_packing', 'l1_qty', 'l1_weight', 'l1_rate']) {
      expect(partOf(box)).toBe('assistant-draft-form-part-required');
    }
    for (const box of [
      'l1_freight',
      'l1_labour',
      'l1_other_cost',
      'l1_other_qty',
      'l1_shop_name',
    ]) {
      expect(partOf(box)).toBe('assistant-draft-form-part-optional');
    }
    await ready();
    expect(
      await screen.findByText(said(message(language, 'ventures-parts-shop-total'))),
    ).toBeInTheDocument();
    await saved(probe);
    const [input, origin] = vi.mocked(purchasesApi.purchasesEntrySave).mock.calls[0] ?? [];
    expect(origin).toEqual(ORIGIN);
    expect(input).toMatchObject({
      trip_id: 1,
      date: SHOWN_TODAY,
      lines: [{ item_id: 61, packing_id: 71, qty: '20', rate: '500', freight: '300' }],
    });
    expect(input?.parts[1]?.source).toBe('pocket');
  });

  // The short card at 1024 x 600 shows the cost of the purchase before the partners' parts: the freight he typed on its
  // line, and the total cost of each line (the backend's figure) right under the lines, so he need not scroll (FR-7.97).
  it('خریداری on the short card: freight on its line, the total cost above the partners parts', async () => {
    const probe = newProbe();
    const Short = (props: DraftFormProps) => (
      <ShortProvider value={{ yes: null, claimYes: () => undefined }}>
        <PurchaseCardForm {...props} />
      </ShortProvider>
    );
    renderIn(
      language,
      <CardShell
        Form={Short}
        probe={probe}
        card={cardOf('trip_purchase', {
          trip: { text: 'r1', required: true },
          date: { text: TODAY, required: true },
          l1_item: { text: 'i61', required: true },
          l1_packing: { text: 'p71', required: true },
          l1_qty: { text: '20', required: true },
          l1_rate: { text: '500', required: true },
          l1_freight: '300',
          l1_labour: '100',
          p1_partner: 's2',
          p1_source: 'pocket',
        })}
      />,
    );
    await ready();
    const list = await screen.findByRole('list', {
      name: message(language, 'cashbook-general-lines-title'),
    });
    const line = within(list).getByRole('listitem');
    expect(visible(line.textContent)).toContain(visible(message(language, 'glossary-kiraya')));
    expect(visible(line.textContent)).toContain('300');
    const cost = await screen.findByText(said(message(language, 'purchases-line-total-cost')));
    const parts = await screen.findByText(said(message(language, 'trips-parts-title')));
    // The cost stands before the partners' parts in the card.
    expect(cost.compareDocumentPosition(parts) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
  });

  it('سفر خرچ saves with the origin', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={TripCostCardForm}
        probe={probe}
        card={cardOf('trip_cost', {
          trip: { text: 'r1', required: true },
          amount: { text: '3000', required: true },
          reason: { text: 'truck', required: true },
          date: { text: TODAY, required: true },
        })}
      />,
    );
    await ready();
    // The trip's name already holds its code, so the box never says it twice.
    await waitFor(() => {
      expect(visible(document.body.textContent)).toContain('0070 10-10-2026');
    });
    expect(visible(document.body.textContent)).not.toContain('0070 0070');
    await saved(probe);
    const [input, origin] = vi.mocked(tripsApi.tripsCostSave).mock.calls[0] ?? [];
    expect(origin).toEqual(ORIGIN);
    expect(input).toMatchObject({ trip_id: 1, amount: '3000', reason: 'truck' });
  });

  it('دوسری دکان میں فروخت of a trip: the purchase line, the preview figures, the origin', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={TripSaleCardForm}
        probe={probe}
        card={cardOf('trip_other_sale', {
          trip: { text: 'r1', required: true },
          purchase: { text: 'u7', required: true },
          qty: { text: '15', required: true },
          amount: { text: '8460', required: true },
          shop: 'Noor',
          date: { text: TODAY, required: true },
        })}
      />,
    );
    await ready();
    expect((await screen.findAllByText('7,800')).length).toBeGreaterThan(0);
    await saved(probe);
    const [input, origin] = vi.mocked(tripsApi.tripsOtherSaleSave).mock.calls[0] ?? [];
    expect(origin).toEqual(ORIGIN);
    expect(input).toMatchObject({ purchase_id: 7, qty: '15', amount: '8460', shop: 'Noor' });
  });

  it('a write-off needs a qty and a reason, and saves with the origin', async () => {
    const probe = newProbe();
    renderIn(
      language,
      <CardShell
        Form={TripWriteOffCardForm}
        probe={probe}
        card={cardOf('trip_write_off', {
          purchase: { text: 'u7', required: true },
          qty: { text: '5', required: true },
          reason: { text: 'spoiled', required: true },
        })}
      />,
    );
    expect(
      await screen.findByText(said(message(language, 'assistant-draft-ventures-write-off-effect'))),
    ).toBeInTheDocument();
    // The card has no trip box of its own: the trip is read from the purchase, and its goods are shown.
    expect(
      await screen.findByText(said(message(language, 'assistant-draft-ventures-cost-left'))),
    ).toBeInTheDocument();
    // No preview exists, so the result shown is the one before the write-off, and its label says so.
    await waitFor(() => {
      expect(visible(document.body.textContent)).toContain(
        message(language, 'assistant-draft-ventures-trip-result-before'),
      );
    });
    await ready();
    await saved(probe);
    expect(purchasesApi.purchasesWriteOff).toHaveBeenCalledWith(7, '5', 'spoiled', ORIGIN);
  });
});
