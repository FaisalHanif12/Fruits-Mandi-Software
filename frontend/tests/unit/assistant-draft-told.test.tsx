// What the short card tells before the one press (plan 114 Section 5.1, PRD FR-7.97, S16): every value that a press
// saves is on the card, read by its name and never by its key. A write-off names its goods and trip, a fruit taken names
// its lot or the other shop's goods, a sale elsewhere names its goods, a purchase and an arrival show each line, and the
// optional boxes the app read (a limit, a note, who is paid) show too. A row of a list always names who or what it is
// about, also when the backend sent no name.

import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { DraftAction } from '../../src/bindings/DraftAction';
import type { DraftList } from '../../src/bindings/DraftList';
import { choiceId } from '../../src/features/assistant/draft/choice-words';
import { useListStore } from '../../src/features/assistant/draft/list/list-store';
import { ListCardView } from '../../src/features/assistant/draft/list/ListCardView';
import { EntryLine } from '../../src/features/assistant/draft/line/EntryLine';
import { CardLines } from '../../src/features/assistant/draft/line/Lines';
import * as fruitApi from '../../src/features/fruit/api';
import * as gardensApi from '../../src/features/gardens/api';
import * as purchasesApi from '../../src/features/purchases/api';
import { LANGUAGES, type Language } from '../../src/i18n';
import * as accountsApi from '../../src/shared/accounts/api';
import { useLanguageStore } from '../../src/shared/i18n';
import * as searchApi from '../../src/shared/search/api';
import { cardOf } from '../helpers/draft-forms';
import { message, renderIn, visible } from '../helpers/render';

vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/features/purchases/api');
vi.mock('../../src/features/fruit/api');
vi.mock('../../src/features/gardens/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/assistant/draft/list/api');
vi.mock('../../src/features/assistant/navigation', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  useAssistantNavigation: () => null,
}));

const MANGO = { id: 7, code: '0007', name_ur: 'آم', name_en: 'Mango' };
const CRATE = { id: 8, code: '0008', name_ur: 'پیٹی', name_en: 'Crate' };

beforeEach(() => {
  vi.clearAllMocks();
  useLanguageStore.setState({ language: 'en' });
  useListStore.getState().close();
  vi.mocked(accountsApi.accountsGet).mockResolvedValue({
    id: 2,
    code: '0020',
    name_ur: 'اکرم',
    name_en: 'Akram',
  } as never);
  // A record of a master list is named "<scope> <id>" in the two scripts, so a test can tell which one was read.
  vi.mocked(searchApi.findMaster).mockImplementation((scope, id) =>
    Promise.resolve({
      id,
      code: '',
      name_ur: `${scope}-${String(id)}-ur`,
      name_en: `${scope}-${String(id)}-en`,
    } as never),
  );
  vi.mocked(purchasesApi.purchasesGet).mockResolvedValue({
    number: 7,
    item: MANGO,
    packing: CRATE,
    trip: { id: 1, number: 70, code: '0070', name_ur: 'ملتان سفر', name_en: 'Multan trip' },
  } as never);
  vi.mocked(gardensApi.gardensArrivalGet).mockResolvedValue({
    number: 3,
    item: MANGO,
    packing: CRATE,
    garden: { id: 1, number: 80, code: '0080', name_ur: 'شاہ پور باغ', name_en: 'Shahpur Garden' },
  } as never);
  vi.mocked(fruitApi.fruitLots).mockResolvedValue({
    rows: [
      {
        lot_id: 1,
        bikri_number: 12,
        lot_no: 2,
        lot_counter: 3,
        item: { name_ur: 'کیلا', name_en: 'Banana' },
        packing: { name_ur: 'ڈبہ', name_en: 'Box' },
        seller: { name_ur: 'رحیم', name_en: 'Rahim' },
      },
    ],
  } as never);
});

function draw(node: React.ReactNode, language: Language) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return renderIn(language, <QueryClientProvider client={client}>{node}</QueryClientProvider>);
}

/** The words of the card's own line and its lines, as the Owner reads them. */
function told(card: ReturnType<typeof cardOf>, language: Language) {
  draw(
    <>
      <EntryLine card={card} />
      <CardLines card={card} />
    </>,
    language,
  );
}

const pick = (language: Language, ur: string, en: string) => (language === 'ur' ? ur : en);

describe.each(LANGUAGES)('what the short card tells (%s)', (language) => {
  beforeEach(() => {
    useLanguageStore.setState({ language });
  });

  /** Each case: a card, and the words that must be on it (the label ids are read from the Fluent files). */
  const CASES: [string, DraftAction, Record<string, string>, () => string[]][] = [
    [
      'a write-off names its goods and its trip',
      'trip_write_off',
      { purchase: 'u7', qty: '5', reason: 'spoiled' },
      () => [
        message(language, 'trips-sale-purchase'),
        visible(message(language, 'purchases-number', { number: '7' })),
        pick(language, 'آم', 'Mango'),
        pick(language, 'پیٹی', 'Crate'),
        pick(language, 'ملتان سفر', 'Multan trip'),
      ],
    ],
    [
      'a fruit taken from a lot names the lot',
      'fruit',
      { for: 'partner', partner: 's1', source: 'shop', lot: 'l1', qty: '2', rate: '500' },
      () => [
        message(language, 'fruit-field-lot'),
        pick(language, 'کیلا-3 ڈبہ', 'Banana-3 Box'),
        '12-2',
      ],
    ],
    [
      'a fruit from another shop names the shop, the goods and the deduction',
      'fruit',
      {
        for: 'partner',
        partner: 's1',
        source: 'other_shop',
        agent: 'a2',
        item: 'i7',
        packing: 'p8',
        qty: '2',
        rate: '500',
        deduction: '50000',
      },
      () => [
        message(language, 'fruit-field-agent'),
        pick(language, 'اکرم', 'Akram'),
        `item-7-${language}`,
        `packing-8-${language}`,
        message(language, 'fruit-field-deduction'),
        '50,000',
      ],
    ],
    [
      'a sale in another shop names the goods it comes from',
      'garden_other_sale',
      { garden: 'g1', arrival: 'v3', qty: '10', amount: '50000', shop: 'Noor' },
      () => [
        message(language, 'gardens-sale-arrival'),
        visible(message(language, 'gardens-arrival-number', { number: '3' })),
        pick(language, 'آم', 'Mango'),
      ],
    ],
    [
      'an expense tells who is paid, a drawing who takes it and when it comes back',
      'personal_expense',
      { partner: 's1', amount: '5000', taken_by: 'Bilal', return_by: '2026-12-31' },
      () => [
        message(language, 'cashbook-field-taken-by'),
        'Bilal',
        message(language, 'cashbook-field-return-by'),
        '31-12-2026',
      ],
    ],
    [
      'a new account tells its credit limit, its advance flag and its city',
      'account',
      {
        name_en: 'Tariq',
        opening_side: 'dr',
        opening_amount: '1000',
        credit_limit: '50000',
        opening_is_advance: 'true',
        city: 'c4',
      },
      () => [
        message(language, 'accounts-field-credit-limit'),
        '50,000',
        message(language, 'accounts-field-opening-advance'),
        message(language, 'common-yes'),
        message(language, 'accounts-field-city'),
        `city-4-${language}`,
      ],
    ],
    [
      'a rule tells the days it holds for and its group of goods',
      'commission_rule',
      {
        side: 'seller',
        charge: 'commission',
        method: 'percent',
        value: '5',
        from_date: '2026-01-05',
        group: 'fruit',
      },
      () => [
        message(language, 'rules-field-from'),
        '05-01-2026',
        message(language, 'rules-field-group'),
      ],
    ],
  ];

  it.each(CASES)('%s', async (_name, action, boxes, words) => {
    told(cardOf(action, boxes), language);
    for (const word of words()) {
      await waitFor(() => {
        expect(visible(document.body.textContent)).toContain(visible(word));
      });
    }
  });

  it('shows every line of a purchase and of an arrival with its goods, quantity and rate', async () => {
    told(
      cardOf('trip_purchase', {
        trip: 'r1',
        l1_item: 'i3',
        l1_packing: 'p4',
        l1_qty: '20',
        l1_rate: '500',
        l2_item: 'i5',
        l2_packing: 'p4',
        l2_qty: '10',
        l2_rate: '800',
      }),
      language,
    );
    const list = await screen.findByRole('list', {
      name: message(language, 'cashbook-general-lines-title'),
    });
    await waitFor(() => {
      expect(visible(list.textContent)).toContain(`item-5-${language}`);
    });
    const rows = Array.from(list.querySelectorAll('li')).map((row) => visible(row.textContent));
    expect(rows).toHaveLength(2);
    expect(rows[0]).toContain(`item-3-${language}`);
    expect(rows[0]).toContain('20');
    expect(rows[0]).toContain('500');
    expect(rows[1]).toContain('10');
    expect(rows[1]).toContain('800');
  });

  // The heading of a changed مال آیا or خریداری names its item; the garden or trip stands under it, and the lines show.
  it.each([
    [
      'garden_arrival',
      { garden: 'g1', l1_item: 'i3', l1_packing: 'p4', l1_qty: '100' },
      'Shahpur Garden',
      'شاہ پور باغ',
    ],
    [
      'trip_purchase',
      { trip: 'r1', l1_item: 'i3', l1_packing: 'p4', l1_qty: '20', l1_rate: '500' },
      'Multan trip',
      'ملتان سفر',
    ],
  ] as const)(
    'an edit card of %s names its venture and shows its lines',
    async (action, boxes, en, ur) => {
      told({ ...cardOf(action, boxes), mode: 'edit', entity_id: 3 }, language);
      await waitFor(() => {
        expect(visible(document.body.textContent)).toContain(pick(language, ur, en));
      });
      await waitFor(() => {
        expect(visible(document.body.textContent)).toContain(`item-3-${language}`);
      });
    },
  );

  // The kind of an expense says the words of the card's title: it is told once, not twice.
  it('does not say the kind of an expense again after the title, but keeps a kind that adds something', async () => {
    const kindWords = (kind: string) => visible(message(language, choiceId('kind', kind) ?? ''));
    told(cardOf('shop_expense', { kind: 'shop', head: 'h3', amount: '3000' }), language);
    await waitFor(() => {
      expect(visible(document.body.textContent)).toContain(`expense_head-3-${language}`);
    });
    expect(visible(document.body.textContent)).not.toContain(kindWords('shop'));
    // A new account's kind (a buyer) is not its title, so it stays.
    cleanup();
    told(
      cardOf('account', {
        kind: 'buyer',
        name_en: 'Tariq',
        opening_side: 'dr',
        opening_amount: '1000',
      }),
      language,
    );
    expect(visible(document.body.textContent)).toContain(kindWords('buyer'));
  });

  it('draws nothing for a card with no lines', () => {
    told(cardOf('receipt', { party: 'a2', amount: '5000' }), language);
    expect(screen.queryByRole('list')).not.toBeInTheDocument();
  });

  // A row of a list names who or what it is about, also when the backend sent no name (S16).
  it('names the head on a row of a list when the backend sent no name', async () => {
    const card = cardOf('shop_expense', { kind: 'shop', head: 'h3', amount: '3000' });
    useListStore.getState().show(
      1,
      {
        list_id: 'l1',
        rows: [
          {
            number: 1,
            card,
            name: null,
            amount: 300000,
            state: 'ready',
            unknown_name: null,
            saved: null,
          },
        ],
        totals: { count: 0, money_in: 0, money_out: 0, cash_after: 0 },
        unread: [],
        too_many: false,
      } as unknown as DraftList,
      Date.now(),
    );
    draw(<ListCardView />, language);
    const row = await screen.findByRole('listitem');
    await waitFor(() => {
      expect(visible(row.textContent)).toContain(`expense_head-3-${language}`);
    });
  });
});
