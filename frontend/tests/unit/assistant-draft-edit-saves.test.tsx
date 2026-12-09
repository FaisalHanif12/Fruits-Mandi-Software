// The save of each kind of edit card that is not a voucher (plan 113 D4, PRD FR-7.70, FR-7.95): the screen's own
// command gets the saved record with only the changed box on it, the card's version, and the origin `assistant` with
// the reason and the sign.

import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { ReactNode } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { DraftAction } from '../../src/bindings/DraftAction';
import type { DraftCard } from '../../src/bindings/DraftCard';
import * as cardApi from '../../src/features/assistant/draft/edit/api';
import { AccountEditFrame } from '../../src/features/assistant/draft/edit/AccountEditFrame';
import { FruitEditFrame } from '../../src/features/assistant/draft/edit/FruitEditFrame';
import { MasterEditFrame } from '../../src/features/assistant/draft/edit/MasterEditFrame';
import { RuleEditFrame } from '../../src/features/assistant/draft/edit/RuleEditFrame';
import type { DraftFormProps } from '../../src/features/assistant/draft/forms/types';
import * as fruitApi from '../../src/features/fruit/api';
import * as mastersApi from '../../src/features/masters/api';
import * as rulesApi from '../../src/features/rules/api';
import * as accountsApi from '../../src/shared/accounts/api';
import { useLanguageStore } from '../../src/shared/i18n';
import * as urduApi from '../../src/shared/urdu/api';
import { press } from '../helpers/app';
import { CardShell, DRAFT_ID, cardOf, fakeWords, newProbe } from '../helpers/draft-forms';
import { paisaForTest } from '../helpers/paisa';
import { message, renderIn, visible } from '../helpers/render';
import { suggestionsFor } from '../helpers/translit';

vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/masters/api');
vi.mock('../../src/features/rules/api');
vi.mock('../../src/features/fruit/api');
vi.mock('../../src/features/assistant/draft/edit/api');
vi.mock('../../src/features/assistant/draft/forms/api');

const NONE = { boxes: () => [], fieldsShown: [], labels: {} };
const money = (rupees: number) => paisaForTest(rupees * 100);

/** An edit card of `action`: record 5 at version 4, one box changed from its saved text. */
function editCard(action: DraftAction, key: string, old: string, now: string): DraftCard {
  const base = cardOf(action, { [key]: now });
  return {
    ...base,
    mode: 'edit',
    entity_id: 5,
    fields: base.fields.map((field) => ({ ...field, old })),
    edit: { entry: null, version: 4, needs_reopen: false },
  } as DraftCard;
}

const ORIGIN = { kind: 'assistant', draft_id: DRAFT_ID, reason: 'ghalti', sign: 'adnan' };

async function signAndSave(Form: (props: DraftFormProps) => ReactNode, card: DraftCard) {
  const probe = newProbe();
  const user = userEvent.setup();
  renderIn('en', <CardShell Form={Form} probe={probe} card={card} />);
  await user.type(screen.getByLabelText(message('en', 'assistant-draft-edit-reason')), 'ghalti');
  await user.type(
    screen.getByLabelText(
      (content) => visible(content) === visible(message('en', 'assistant-draft-form-sign')),
    ),
    'adnan',
  );
  await waitFor(() => {
    expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
  });
  press('F10');
  await waitFor(() => {
    expect(probe.saved).toHaveLength(1);
  });
  expect(probe.saved[0]).toMatchObject({ edited: true });
}

beforeEach(() => {
  vi.clearAllMocks();
  useLanguageStore.setState({ language: 'en' });
  fakeWords();
  vi.mocked(urduApi.translitSuggest).mockImplementation(({ text, direction }) =>
    Promise.resolve(suggestionsFor({}, text, direction)),
  );
});

describe('the save of an edit card', () => {
  it('changes an account with the screen’s own save', async () => {
    const row = {
      id: 5,
      version: 4,
      account_type: 'buyer',
      control: { id: 3 },
      code: '0020',
      name_ur: 'اکرم',
      name_en: 'Akram',
      tag: null,
      father_or_firm_ur: '',
      father_or_firm_en: '',
      city: null,
      adda: null,
      phone1: '0300',
      phone2: '',
      address: '',
      linked_account: null,
      opening_date: null,
      opening_dr_paisa: money(0),
      opening_cr_paisa: money(0),
      opening_is_advance: false,
      credit_allowed: true,
      credit_limit_paisa: null,
      default_marka: null,
      collector: null,
      is_active: true,
      note: '',
      balance: null,
    } as unknown as Awaited<ReturnType<typeof accountsApi.accountsGet>>;
    vi.mocked(accountsApi.accountsGet).mockResolvedValue(row);
    vi.mocked(accountsApi.accountsSave).mockResolvedValue(row);
    await signAndSave(
      (props) => <AccountEditFrame {...props} {...NONE} />,
      editCard('account', 'phone1', '0300', '0301'),
    );
    expect(accountsApi.accountsSave).toHaveBeenCalledWith(
      expect.objectContaining({ id: 5, version: 4, code: '0020', phone1: '0301' }),
      [],
      false,
      ORIGIN,
    );
  });

  it('changes a list record with masters_save', async () => {
    const record = {
      kind: 'city',
      id: 5,
      version: 4,
      code: '3',
      is_active: true,
      names: { name_ur: 'قصور', name_en: 'Kasur' },
      text: {},
      refs: {},
      shown: {},
      lists: {},
    } as unknown as NonNullable<Awaited<ReturnType<typeof mastersApi.mastersGetOne>>>;
    vi.mocked(mastersApi.mastersGetOne).mockResolvedValue(record);
    vi.mocked(mastersApi.mastersSave).mockResolvedValue(record);
    await signAndSave(
      (props) => <MasterEditFrame {...props} {...NONE} kind="city" />,
      editCard('city', 'name_en', 'Kasur', 'Qasur'),
    );
    expect(mastersApi.mastersSave).toHaveBeenCalledWith(
      'city',
      expect.objectContaining({ id: 5, version: 4, names: { urdu: 'قصور', english: 'Qasur' } }),
      [],
      ORIGIN,
    );
  });

  it('changes a commission rule with rules_save', async () => {
    vi.mocked(rulesApi.rulesGet).mockResolvedValue({
      id: 5,
      version: 4,
      side: 'seller',
      charge_type: 'commission',
      account: null,
      item: null,
      item_group: null,
      method: 'percent',
      value_bps: 600,
      value_paisa: null,
      from_date: '2026-12-01',
      to_date: null,
      is_active: true,
      note: '',
    } as unknown as Awaited<ReturnType<typeof rulesApi.rulesGet>>);
    vi.mocked(rulesApi.rulesSave).mockResolvedValue(
      {} as Awaited<ReturnType<typeof rulesApi.rulesSave>>,
    );
    await signAndSave(
      (props) => <RuleEditFrame {...props} {...NONE} />,
      editCard('commission_rule', 'to_date', '', '2026-12-31'),
    );
    expect(rulesApi.rulesSave).toHaveBeenCalledWith(
      expect.objectContaining({ id: 5, version: 4, to_date: '31-12-2026' }),
      ORIGIN,
    );
  });

  it('changes پھل with fruit_edit, the reason in the input too', async () => {
    const ref = (id: number) => ({ id, code: String(id), name_ur: 'x', name_en: 'x' });
    vi.mocked(fruitApi.fruitGet).mockResolvedValue({
      id: 5,
      version: 4,
      number: 2,
      entry_date: '2026-12-07',
      partner: ref(1),
      source: 'other_shop',
      lot: null,
      credit_account: ref(44),
      item: ref(2),
      packing: ref(3),
      qty: 2,
      weight_grams: null,
      rate_paisa: money(600),
      value_paisa: money(1200),
      deduction_paisa: money(0),
      gross_paisa: money(1200),
      note: null,
      status: 'posted',
      can_edit: true,
      locked_reason: null,
    } as unknown as Awaited<ReturnType<typeof fruitApi.fruitGet>>);
    vi.mocked(fruitApi.fruitEditPreview).mockResolvedValue({
      errors: [],
      review: {
        entry_date: '2026-12-07',
        changes: [
          {
            place: {
              kind: 'entry',
              lot_no: null,
              lot_counter: null,
              item_ur: null,
              item_en: null,
              line_no: null,
              label_ur: null,
              label_en: null,
            },
            field: 'qty',
            before: { type: 'text', text: '2' },
            after: { type: 'text', text: '3' },
          },
        ],
        effect: { parties: [], cash: null, partners: [], partners_locked: false },
        reason_required: false,
        needs_reopen: false,
      },
    } as unknown as Awaited<ReturnType<typeof fruitApi.fruitEditPreview>>);
    vi.mocked(cardApi.fruitEditFromCard).mockResolvedValue({
      id: 5,
      number: 2,
    } as Awaited<ReturnType<typeof cardApi.fruitEditFromCard>>);
    await signAndSave(
      (props) => <FruitEditFrame {...props} {...NONE} />,
      editCard('fruit', 'qty', '2', '3'),
    );
    expect(cardApi.fruitEditFromCard).toHaveBeenCalledWith(
      {
        id: 5,
        version: 4,
        entry: expect.objectContaining({ qty: '3', agent_account_id: 44 }) as unknown,
        reason: 'ghalti',
      },
      ORIGIN,
    );
  });
});
