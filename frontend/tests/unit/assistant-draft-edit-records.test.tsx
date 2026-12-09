// The edit card of a record with no edit preview (an account, a list record, a rule), "which one?" and the refusals
// (plan 113 D4, PRD FR-7.70, FR-7.95). The old values are the card's `old` texts; a record key shows as its name.

import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { DraftCard } from '../../src/bindings/DraftCard';
import * as cardApi from '../../src/features/assistant/draft/edit/api';
import { EditRefusalView } from '../../src/features/assistant/draft/edit/EditRefusalView';
import { EntryChoices } from '../../src/features/assistant/draft/edit/EntryChoices';
import { EDIT_FORMS } from '../../src/features/assistant/draft/edit/forms';
import { RecordEditFrame } from '../../src/features/assistant/draft/edit/RecordEditFrame';
import { TextBox } from '../../src/features/assistant/draft/forms/boxes';
import { valuesOf } from '../../src/features/assistant/draft/forms/fields';
import type { DraftFormProps } from '../../src/features/assistant/draft/forms/types';
import { LANGUAGES } from '../../src/i18n';
import type { Language } from '../../src/i18n';
import { useLanguageStore } from '../../src/shared/i18n';
import * as searchApi from '../../src/shared/search/api';
import * as urduApi from '../../src/shared/urdu/api';
import { press } from '../helpers/app';
import { CardShell, DRAFT_ID, cardOf, fakeWords, newProbe } from '../helpers/draft-forms';
import { message, renderIn, visible } from '../helpers/render';
import { suggestionsFor } from '../helpers/translit';

vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');
vi.mock('../../src/features/assistant/draft/edit/api');
vi.mock('../../src/features/assistant/draft/forms/api');

const saveSpy = vi.fn();

/** A seller whose phone and city change; his saved city is 3, the new one 4. */
function SellerEdit(props: DraftFormProps) {
  const v = valuesOf(props.card);
  return (
    <RecordEditFrame
      {...props}
      name="Rahim"
      fieldsShown={['phone1']}
      labels={{ phone1: 'accounts-field-phone1', city: 'accounts-field-city' }}
      save={(origin, confirmed) => {
        saveSpy(origin, confirmed);
        return Promise.resolve({
          entityId: 31,
          number: null,
          code: '0010',
          action: props.card.action,
          balanceAfter: null,
          cashAfter: null,
        });
      }}
      boxes={(shown) => [
        {
          key: 'phone1',
          required: false,
          node: (
            <TextBox
              name="phone1"
              labelId="accounts-field-phone1"
              value={v['phone1'] ?? ''}
              onChange={props.onChange}
              error={shown('phone1')}
            />
          ),
        },
      ]}
    />
  );
}

function sellerCard(needsReopen = false): DraftCard {
  const base = cardOf('account', { phone1: '0301', city: 'c4' });
  const old: Record<string, string> = { phone1: '0300', city: 'c3' };
  return {
    ...base,
    mode: 'edit',
    entity_id: 31,
    fields: base.fields.map((field) => ({ ...field, old: old[field.key] })),
    edit: {
      entry: {
        key: 'a31',
        action: 'account',
        id: 31,
        number: null,
        date: '2026-12-01',
        name: null,
        amount: null,
      },
      version: 2,
      needs_reopen: needsReopen,
    },
  } as DraftCard;
}

const signLabel = (language: Language) => (content: string) =>
  visible(content) === visible(message(language, 'assistant-draft-form-sign'));

const CITIES: Record<number, { name_ur: string; name_en: string }> = {
  3: { name_ur: 'قصور', name_en: 'Kasur' },
  4: { name_ur: 'لاہور', name_en: 'Lahore' },
};

beforeEach(() => {
  vi.clearAllMocks();
  fakeWords();
  vi.mocked(urduApi.translitSuggest).mockImplementation(({ text, direction }) =>
    Promise.resolve(suggestionsFor({}, text, direction)),
  );
  vi.mocked(searchApi.findMaster).mockImplementation((_scope, id) =>
    Promise.resolve({ id, code: '', ...CITIES[id] } as Awaited<
      ReturnType<typeof searchApi.findMaster>
    >),
  );
  vi.mocked(cardApi.dayFixOpenFromCard).mockResolvedValue({
    token: 't-2',
    days: ['2026-12-01'],
    closed_up_to: null,
  });
  vi.mocked(cardApi.dayFixCloseFromCard).mockResolvedValue(
    {} as Awaited<ReturnType<typeof cardApi.dayFixCloseFromCard>>,
  );
});

describe.each(LANGUAGES)('the edit card of a record (%s)', (language) => {
  beforeEach(() => {
    useLanguageStore.setState({ language });
  });

  const changes = () => visible(document.querySelector('[data-edit-review]')?.textContent);

  it('shows old and new of each changed box, with a record by its name', async () => {
    renderIn(language, <CardShell Form={SellerEdit} probe={newProbe()} card={sellerCard()} />);
    await waitFor(() => {
      expect(changes()).toContain(language === 'ur' ? 'قصور' : 'Kasur');
      expect(changes()).toContain(language === 'ur' ? 'لاہور' : 'Lahore');
    });
    expect(changes()).toContain('0300');
    expect(changes()).toContain('0301');
    expect(changes()).not.toContain('c4');
    // No effect section on a record: only what was changed.
    expect(screen.queryByText(message(language, 'assistant-draft-form-part-effect'))).toBeNull();
    expect(screen.getByText(message(language, 'edit-review-title'))).toBeInTheDocument();
  });

  it('saves with the reason and the sign in the origin, reopening a closed day', async () => {
    const probe = newProbe();
    const user = userEvent.setup();
    renderIn(language, <CardShell Form={SellerEdit} probe={probe} card={sellerCard(true)} />);
    expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'waiting');
    await user.type(
      screen.getByLabelText(message(language, 'assistant-draft-edit-reason')),
      'naya',
    );
    await user.type(screen.getByLabelText(signLabel(language)), 'adnan');
    await waitFor(() => {
      expect(screen.getByTestId('ready')).toHaveAttribute('data-state', 'ready');
    });
    press('F10');
    await waitFor(() => {
      expect(probe.saved).toHaveLength(1);
    });
    const origin = { kind: 'assistant', draft_id: DRAFT_ID, reason: 'naya', sign: 'adnan' };
    expect(saveSpy).toHaveBeenCalledWith(origin, false);
    expect(cardApi.dayFixOpenFromCard).toHaveBeenCalledWith('2026-12-01', 'naya', 'adnan', origin);
    expect(cardApi.dayFixCloseFromCard).toHaveBeenCalledWith('t-2', origin);
  });

  it('keeps empty boxes of an account behind "more boxes", which Enter reaches and opens', async () => {
    const user = userEvent.setup();
    const base = cardOf('account', {
      name_ur: 'رحیم',
      name_en: 'Rahim',
      tag: '',
      phone1: '0300',
      phone2: '',
      note: '',
    });
    const card: DraftCard = {
      ...sellerCard(),
      // The note had words and is emptied by this change, so its box stays in sight.
      fields: base.fields.map((field) => ({
        ...field,
        source: 'saved' as const,
        old: field.key === 'note' ? 'old' : field.text,
      })),
    };
    const Account = EDIT_FORMS.account;
    if (Account === undefined) throw new Error('The account has an edit form.');
    renderIn(language, <CardShell Form={Account} card={card} probe={newProbe()} />);
    const box = (id: string) => screen.queryByLabelText(message(language, id));
    expect(box('accounts-field-phone1')).not.toBeNull();
    expect(box('accounts-field-note')).not.toBeNull();
    expect(box('accounts-field-phone2')).toBeNull();
    expect(box('accounts-field-tag')).toBeNull();

    const more = screen.getByRole('button', {
      name: message(language, 'assistant-draft-form-more-boxes'),
    });
    await user.click(screen.getByLabelText(message(language, 'accounts-field-phone1')));
    await user.keyboard('{Enter}');
    await user.keyboard('{Enter}');
    await waitFor(() => {
      expect(document.activeElement).toBe(more);
    });
    await user.keyboard('{Enter}');
    expect(box('accounts-field-phone2')).not.toBeNull();
    expect(document.activeElement).toBe(box('accounts-field-tag'));
  });

  it('lists the entries of "which one?" and gives the chosen one', async () => {
    const picked = vi.fn();
    const user = userEvent.setup();
    const entry = (id: number, number: number, amount: string) => ({
      value: `vo${String(id)}`,
      entry: {
        key: `vo${String(id)}`,
        action: 'receipt' as const,
        id,
        number,
        date: '2026-12-07',
        name: { name_ur: 'اکرم', name_en: 'Akram', tag: null, code: '0020' },
        amount,
      },
    });
    renderIn(
      language,
      <EntryChoices choices={[entry(1, 14, '5000'), entry(2, 15, '9000')]} onPick={picked} />,
    );
    const buttons = screen.getAllByRole('button');
    expect(buttons).toHaveLength(2);
    expect(visible(buttons[1]?.textContent)).toContain('15');
    expect(visible(buttons[1]?.textContent)).toContain('07-12-2026');
    expect(visible(buttons[1]?.textContent)).toContain('9000');
    const second = buttons[1];
    if (second !== undefined) await user.click(second);
    expect(picked).toHaveBeenCalledWith('vo2');
  });

  it('says in fixed words that nothing was found, or why an entry cannot change', () => {
    const { unmount } = renderIn(
      language,
      <EditRefusalView
        refusal={{ error: { code: 'ERR_NOT_FOUND', field: '', values: {} }, entry: null }}
      />,
    );
    expect(
      screen.getByText(message(language, 'assistant-draft-edit-not-found')),
    ).toBeInTheDocument();
    unmount();
    renderIn(
      language,
      <EditRefusalView
        refusal={{
          error: { code: 'ERR_EDIT_DATE_FIXED', field: '', values: {} },
          entry: null,
        }}
      />,
    );
    expect(
      visible(document.querySelector('[data-slot="assistant-edit-refusal"]')?.textContent),
    ).toBe(visible(message(language, 'err-edit-date-fixed')));
  });

  it('words every refusal rule of the assistant, with no hole in the message', () => {
    const refusals = [
      { code: 'ERR_EDIT_NOT_ALLOWED', values: { rule: 'default_rule' } },
      { code: 'ERR_EDIT_NOT_ALLOWED', values: { rule: 'system_account' } },
      { code: 'ERR_EDIT_NOT_ALLOWED', values: { rule: 'open_on_screen' } },
      { code: 'ERR_EDIT_NOT_ALLOWED', values: { rule: 'locked' } },
      { code: 'ERR_RETURN_EXCEEDS_OPEN', values: {} },
      { code: 'ERR_GARDEN_CLOSED', values: {} },
    ] as const;
    const said = refusals.map(({ code, values }) => {
      const { unmount } = renderIn(
        language,
        <EditRefusalView refusal={{ error: { code, field: 'id', values }, entry: null }} />,
      );
      const text = visible(
        document.querySelector('[data-slot="assistant-edit-refusal"]')?.textContent,
      );
      unmount();
      return text;
    });
    // Six different refusals, six different sentences, none with an unfilled variable.
    expect(new Set(said).size).toBe(refusals.length);
    for (const text of said) {
      expect(text.length).toBeGreaterThan(10);
      expect(text).not.toContain('{');
    }
    expect(said[0]).toBe(visible(message(language, 'rules-default-notice')));
  });
});
