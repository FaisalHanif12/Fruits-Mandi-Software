// The questions an entry card asks for the boxes of the later phases (plan 113 T4, PRD FR-7.98): each key has its own
// words, each choice button the words its screen gives it, and a value with no words is never drawn raw.

import { QueryClientProvider } from '@tanstack/react-query';
import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { DraftQuestion as DraftQuestionData } from '../../src/bindings/DraftQuestion';
import { DraftQuestion } from '../../src/features/assistant/draft/DraftQuestion';
import { ValueText } from '../../src/features/assistant/draft/line/ValueText';
import * as partnersApi from '../../src/features/partners/api';
import { LANGUAGES } from '../../src/i18n';
import { useLanguageStore } from '../../src/shared/i18n';
import type { AnswerOption } from '../../src/bindings/AnswerOption';
import { newClient } from '../helpers/draft-forms';
import { message, renderIn, visible } from '../helpers/render';

/** The card the question box belongs to. */
const DRAFT = 'd1';

vi.mock('../../src/features/partners/api');

const PARTNER = { id: 4, name_ur: 'بلال', name_en: 'Bilal' } as Awaited<
  ReturnType<typeof partnersApi.partnersList>
>[number];

/** A card's party box holding a partner (the props are spread: they are a code, not words). */
const PARTNER_IN_PARTY_BOX = { fieldKey: 'party', text: 's4' };

/** The partner's key as a card holds it. A code, never words, so it is handed over as props. */
const ABOUT = { partnerKey: 's4' };

function question(key: string, values: string[]): DraftQuestionData {
  return { key, ask: 'assistant-ask-field', choices: values.map((value) => ({ value })) };
}

describe.each(LANGUAGES)('the card questions of the later phases (%s)', (language) => {
  it.each([
    [
      'person_type',
      ['staff', 'garden_owner'],
      'assistant-draft-ask-person-type',
      'cashbook-person-type-garden-owner',
    ],
    ['link', ['none', 'shop', 'partner'], 'assistant-draft-ask-link', 'cashbook-link-kind-shop'],
    [
      'item_group',
      ['fruit', 'vegetable'],
      'assistant-draft-ask-item-group',
      'masters-item-group-vegetable',
    ],
    ['charge', ['commission', 'laga'], 'assistant-draft-ask-charge', 'rules-charge-laga'],
    ['method', ['percent', 'per_lot'], 'assistant-draft-ask-method', 'rules-method-per_lot'],
    ['source', ['shop', 'other_shop'], 'assistant-draft-ask-source', 'fruit-source-other'],
    ['l3_side', ['dr', 'cr'], 'assistant-draft-ask-side', 'assistant-draft-choice-line-side-cr'],
    [
      'shares',
      ['default', 'custom'],
      'assistant-draft-ventures-ask-shares',
      'ventures-share-mode-custom',
    ],
  ])(
    '%s asks in its own words and its buttons use the screen’s words',
    async (key, values, ask, button) => {
      const user = userEvent.setup();
      const onAnswer = vi.fn();
      renderIn(
        language,
        <DraftQuestion draftId={DRAFT} question={question(key, values)} onAnswer={onAnswer} />,
      );
      expect(
        screen.getByText((content) => visible(content) === visible(message(language, ask))),
      ).toBeInTheDocument();
      await user.click(
        screen.getByRole('button', {
          name: (name) => visible(name) === visible(message(language, button)),
        }),
      );
      // The value that goes back is the fixed value, never the words.
      expect(onAnswer).toHaveBeenCalledTimes(1);
      expect(values).toContain((onAnswer.mock.calls[0] as [string, { choice: string }])[1].choice);
    },
  );

  // Every compulsory box of a garden or trip card (plan 113 Sections 13.4 and 13.5) is asked in words of its own,
  // never the general "one more thing".
  it.each([
    ['name_ur', 'assistant-draft-ask-name'],
    ['rent', 'assistant-draft-ventures-ask-rent'],
    ['shares', 'assistant-draft-ventures-ask-shares'],
    ['p2_share', 'assistant-draft-ventures-ask-share-table'],
    ['garden', 'assistant-draft-ventures-ask-garden'],
    ['trip', 'assistant-draft-ventures-ask-trip'],
    ['arrival', 'assistant-draft-ventures-ask-arrival'],
    ['purchase', 'assistant-draft-ventures-ask-purchase'],
    ['amount', 'assistant-draft-ask-amount'],
    ['reason', 'assistant-draft-ask-reason'],
    ['qty', 'assistant-draft-ask-qty'],
    ['l1_item', 'assistant-draft-ask-item'],
    ['l2_packing', 'assistant-draft-ask-packing'],
    ['l10_qty', 'assistant-draft-ask-qty'],
    ['l1_weight', 'assistant-draft-ventures-ask-weight'],
    ['l1_rate', 'assistant-draft-ask-rate'],
  ])('the garden or trip box %s has its own question', (key, ask) => {
    renderIn(
      language,
      <DraftQuestion draftId={DRAFT} question={question(key, [])} onAnswer={vi.fn()} />,
    );
    expect(
      screen.getByText((content) => visible(content) === visible(message(language, ask))),
    ).toBeInTheDocument();
  });

  it('draws no button for a value it has no words for', () => {
    renderIn(
      language,
      <DraftQuestion
        draftId={DRAFT}
        question={question('charge', ['commission', 'mystery'])}
        onAnswer={vi.fn()}
      />,
    );
    expect(screen.getAllByRole('button')).toHaveLength(1);
    expect(screen.queryByText('mystery')).toBeNull();
  });
});

describe.each(LANGUAGES)('a custom share question names its partner (%s)', (language) => {
  it('says whose share a typed answer is', async () => {
    useLanguageStore.setState({ language });
    vi.mocked(partnersApi.partnersList).mockResolvedValue([PARTNER]);
    renderIn(
      language,
      <QueryClientProvider client={newClient()}>
        <DraftQuestion
          draftId={DRAFT}
          question={question('p1_share', [])}
          {...ABOUT}
          onAnswer={vi.fn()}
        />
      </QueryClientProvider>,
    );
    const name = language === 'ur' ? PARTNER.name_ur : PARTNER.name_en;
    const expected = message(language, 'assistant-draft-ventures-ask-share', { name });
    await waitFor(() => {
      expect(screen.getByText((content) => visible(content) === expected)).toBeInTheDocument();
    });
  });
});

// Plan 114 C2: the backend names the question as the id of a message and gives the words he typed; the panel writes it.
describe.each(LANGUAGES)('the question is the id the backend names (%s)', (language) => {
  beforeEach(() => {
    useLanguageStore.setState({ language });
  });
  const NEAR = (key: string, code: string, name_ur: string, name_en: string): AnswerOption =>
    ({
      key,
      name: { name_ur, name_en, code, tag: null },
      city: { name_ur: 'لاہور', name_en: 'Lahore' },
      balance: null,
      checked: false,
      dead: false,
    }) as unknown as AnswerOption;
  const said = (ask: string, typed?: string, choices: DraftQuestionData['choices'] = []) => ({
    key: 'party',
    ask,
    ...(typed === undefined ? {} : { typed }),
    choices,
  });
  const shown = (text: string) => screen.getByText((content) => visible(content) === visible(text));

  it.each([
    ['assistant-ask-amount', 'amount', undefined, {}],
    ['assistant-ask-party', 'party', undefined, {}],
    ['assistant-ask-date', 'date', undefined, {}],
    ['assistant-ask-head', 'head', undefined, {}],
    ['assistant-ask-type', 'type', undefined, {}],
    ['assistant-ask-new-or-edit', 'mode', undefined, {}],
    ['assistant-ask-which', 'party', undefined, {}],
    ['assistant-ask-which-named', 'party', 'انس', { typed: 'انس' }],
    ['assistant-ask-narrow', 'party', 'انس', { typed: 'انس' }],
    ['assistant-ask-not-found', 'party', 'فراز', { typed: 'فراز' }],
  ])('%s is written with its own words', (id, key, _typed, vars) => {
    const ask = id === 'assistant-ask-which-named' ? 'assistant-ask-which' : id;
    renderIn(
      language,
      <DraftQuestion
        draftId={DRAFT}
        question={{ key, ask, ...vars, choices: [] }}
        onAnswer={vi.fn()}
      />,
    );
    expect(shown(message(language, id, vars))).toBeInTheDocument();
  });

  it('a name not found says the words he typed and offers the close names as buttons (plan 114 S9)', async () => {
    const user = userEvent.setup();
    const onAnswer = vi.fn();
    const close = [NEAR('a44', '0044', 'مانی', 'Maani'), NEAR('a45', '0045', 'ماہی', 'Mahi')];
    renderIn(
      language,
      <DraftQuestion
        draftId={DRAFT}
        question={said(
          'assistant-ask-not-found',
          'مانے',
          close.map((option) => ({ value: option.key, option })),
        )}
        onAnswer={onAnswer}
      />,
    );
    expect(
      shown(message(language, 'assistant-ask-not-found', { typed: 'مانے' })),
    ).toBeInTheDocument();
    await user.click(
      screen.getByRole('button', { name: (name) => visible(name).includes('0044') }),
    );
    expect(onAnswer).toHaveBeenCalledWith('party', { choice: 'a44' });
  });

  it('with no close names the answer is a typed box, and typing sends the words', async () => {
    const user = userEvent.setup();
    const onAnswer = vi.fn(() => Promise.resolve({ reply: null, error: null }));
    renderIn(
      language,
      <DraftQuestion
        draftId={DRAFT}
        question={said('assistant-ask-not-found', 'فراز')}
        onAnswer={onAnswer}
      />,
    );
    await user.type(screen.getByRole('textbox'), 'faraz{Enter}');
    expect(onAnswer).toHaveBeenCalledWith('party', { text: 'faraz' });
  });

  it('one close name asks "did you mean ... ?" and names it (plan 114 S18)', () => {
    renderIn(
      language,
      <DraftQuestion
        draftId={DRAFT}
        question={said('assistant-ask-meant', 'مانے', [
          { value: 'a44', option: NEAR('a44', '0044', 'مانی', 'Maani') },
        ])}
        onAnswer={vi.fn()}
      />,
    );
    // The name comes with its code (plan 114 S18).
    const name = language === 'ur' ? 'مانی (0044)' : 'Maani (0044)';
    expect(
      shown(message(language, 'assistant-ask-meant', { typed: 'مانے', name })),
    ).toBeInTheDocument();
  });

  it('"which of these is the amount?" draws each number with group marks and sends it as the text it came', async () => {
    const user = userEvent.setup();
    const onAnswer = vi.fn();
    renderIn(
      language,
      <DraftQuestion
        draftId={DRAFT}
        question={{
          key: 'amount',
          ask: 'assistant-ask-which-amount',
          choices: [{ value: '5000' }, { value: '12000' }],
        }}
        onAnswer={onAnswer}
      />,
    );
    expect(screen.getAllByRole('button')).toHaveLength(2);
    await user.click(screen.getByRole('button', { name: (name) => visible(name) === '12,000' }));
    expect(onAnswer).toHaveBeenCalledWith('amount', { choice: '12000' });
  });

  it('"a new expense, or the saved one?" has its two buttons (plan 114 E6)', async () => {
    const user = userEvent.setup();
    const onAnswer = vi.fn();
    renderIn(
      language,
      <DraftQuestion
        draftId={DRAFT}
        question={{
          key: 'mode',
          ask: 'assistant-ask-new-or-edit',
          choices: [{ value: 'new' }, { value: 'edit' }],
        }}
        onAnswer={onAnswer}
      />,
    );
    await user.click(
      screen.getByRole('button', {
        name: (name) =>
          visible(name) === visible(message(language, 'assistant-draft-choice-mode-edit')),
      }),
    );
    expect(onAnswer).toHaveBeenCalledWith('mode', { choice: 'edit' });
  });

  // Plan 114 S18: "کیا مطلب ... ہے؟" comes with one to four close names, the closest first and the main button.
  it('names the closest name with its code and draws it as the main button', () => {
    const options = [
      NEAR('a21', '0021', 'ہارون', 'Haroon'),
      NEAR('a22', '0022', 'ہارون شاہ', 'Haroon Shah'),
      NEAR('s4', '', 'بلال', 'Bilal'),
    ];
    const onAnswer = vi.fn();
    renderIn(
      language,
      <DraftQuestion
        draftId={DRAFT}
        question={{
          key: 'party',
          ask: 'assistant-ask-meant',
          typed: 'haroon',
          choices: options.map((option) => ({ value: option.key, option })),
        }}
        onAnswer={onAnswer}
      />,
    );
    const first = language === 'ur' ? 'ہارون (0021)' : 'Haroon (0021)';
    expect(shown(message(language, 'assistant-ask-meant', { name: first }))).toBeInTheDocument();
    const buttons = screen.getAllByRole('button');
    expect(buttons).toHaveLength(3);
    expect(buttons[0]).toHaveAttribute('data-main');
    expect(buttons[1]).not.toHaveAttribute('data-main');
  });

  // Plan 114 S18 (lead, 12-12-2026): the closest name is said with its code and its kind, "ہارون (0021، گاہک)".
  it.each([
    ['buyer', 'assistant-option-role-buyer'],
    ['seller', 'assistant-option-role-seller'],
    ['chukta', 'assistant-option-role-chukta'],
    ['money_lent', 'assistant-option-role-money_lent'],
    ['khata', 'assistant-option-role-khata'],
    ['partner', 'assistant-option-role-partner'],
  ] as const)('says the kind %s after the code of the name it asks about', (role, roleId) => {
    const option = { ...NEAR('a21', '0021', 'ہارون', 'Haroon'), role };
    renderIn(
      language,
      <DraftQuestion
        draftId={DRAFT}
        question={said('assistant-ask-meant', 'haroon', [{ value: 'a21', option }])}
        onAnswer={vi.fn()}
      />,
    );
    const who = message(language, 'assistant-meant-who-both', {
      name: language === 'ur' ? 'ہارون' : 'Haroon',
      code: '0021',
      role: message(language, roleId),
    });
    expect(
      shown(message(language, 'assistant-ask-meant', { typed: 'haroon', name: who })),
    ).toBeInTheDocument();
    // The button of the same name says the kind too.
    expect(screen.getByRole('button').textContent).toContain(visible(message(language, roleId)));
  });

  it('says only the kind when the record has no code (a partner)', () => {
    const option = { ...NEAR('s4', '', 'بلال', 'Bilal'), role: 'partner' as const };
    renderIn(
      language,
      <DraftQuestion
        draftId={DRAFT}
        question={said('assistant-ask-meant', 'bilal', [{ value: 's4', option }])}
        onAnswer={vi.fn()}
      />,
    );
    const who = message(language, 'assistant-meant-who-role', {
      name: language === 'ur' ? 'بلال' : 'Bilal',
      role: message(language, 'assistant-option-role-partner'),
    });
    expect(
      shown(message(language, 'assistant-ask-meant', { typed: 'bilal', name: who })),
    ).toBeInTheDocument();
  });

  // Plan 114 18: a card that has not chosen its kind may hold a partner in its party box (`s4`); the line names him,
  // and never the account that has the same number.
  it('names a partner held in the party box, not an account with his number', async () => {
    vi.mocked(partnersApi.partnersList).mockResolvedValue([PARTNER]);
    renderIn(
      language,
      <QueryClientProvider client={newClient()}>
        <ValueText {...PARTNER_IN_PARTY_BOX} />
      </QueryClientProvider>,
    );
    const name = language === 'ur' ? PARTNER.name_ur : PARTNER.name_en;
    expect(await screen.findByText(name)).toBeInTheDocument();
  });

  // Plan 114 18: a partner can put capital in or take money for himself.
  it("the two kinds of a partner's own money have the screens' words", () => {
    renderIn(
      language,
      <DraftQuestion
        draftId={DRAFT}
        question={question('type', ['capital_in', 'personal_expense'])}
        onAnswer={vi.fn()}
      />,
    );
    for (const id of ['cashbook-type-capital-in', 'cashbook-type-personal-expense']) {
      expect(
        screen.getByRole('button', {
          name: (name) => visible(name) === visible(message(language, id)),
        }),
      ).toBeInTheDocument();
    }
  });

  it("the kind of an entry not said has the three screens' own words", () => {
    renderIn(
      language,
      <DraftQuestion
        draftId={DRAFT}
        question={{
          key: 'type',
          ask: 'assistant-ask-type',
          choices: [{ value: 'receipt' }, { value: 'payment' }, { value: 'advance' }],
        }}
        onAnswer={vi.fn()}
      />,
    );
    for (const id of ['vouchers-type-receipt', 'vouchers-type-payment', 'vouchers-type-advance']) {
      expect(
        screen.getByRole('button', {
          name: (name) => visible(name) === visible(message(language, id)),
        }),
      ).toBeInTheDocument();
    }
  });

  // Plan 114 Section 5.2: the card knows who the entry is for, so "how much?" says it ("ہارون کی وصولی کتنی؟").
  it.each(['receipt', 'payment', 'advance', 'shop_expense'] as const)(
    '"how much?" names the person and the kind of a %s',
    (action) => {
      const name = { name_ur: 'ہارون', name_en: 'Haroon', code: '0021', tag: null };
      renderIn(
        language,
        <DraftQuestion
          draftId={DRAFT}
          question={{ key: 'amount', ask: 'assistant-ask-amount', choices: [] }}
          about={{ name, action }}
          onAnswer={vi.fn()}
        />,
      );
      const vars = { name: language === 'ur' ? name.name_ur : name.name_en, kind: action };
      expect(shown(message(language, 'assistant-ask-amount-named', vars))).toBeInTheDocument();
    },
  );

  it('"how much?" stays short when no name is on the card', () => {
    renderIn(
      language,
      <DraftQuestion
        draftId={DRAFT}
        question={{ key: 'amount', ask: 'assistant-ask-amount', choices: [] }}
        about={{ name: null, action: 'receipt' }}
        onAnswer={vi.fn()}
      />,
    );
    expect(shown(message(language, 'assistant-ask-amount'))).toBeInTheDocument();
  });

  // Plan 114 Section 14 (Umar 10-12-2026): a receipt is only from a buyer, a payment only to a seller.
  it.each(['receipt', 'payment'] as const)(
    'a name of the other side says why, for a %s (plan 114 R3, R4)',
    async (action) => {
      const user = userEvent.setup();
      const onAnswer = vi.fn();
      renderIn(
        language,
        <DraftQuestion
          draftId={DRAFT}
          question={{
            key: 'party',
            ask: 'assistant-ask-wrong-side',
            typed: 'ہارون',
            choices: [
              { value: 'a44', option: NEAR('a44', '0044', 'مانی', 'Maani') },
              ...(action === 'payment' ? [{ value: 'advance' }] : []),
            ],
          }}
          about={{ name: null, action }}
          onAnswer={onAnswer}
        />,
      );
      expect(
        shown(message(language, 'assistant-ask-wrong-side', { typed: 'ہارون', kind: action })),
      ).toBeInTheDocument();
      const advance = screen.queryByRole('button', {
        name: (name) =>
          visible(name) === visible(message(language, 'assistant-draft-choice-make-advance')),
      });
      if (action === 'receipt') {
        expect(advance).toBeNull();
        return;
      }
      if (advance === null) throw new Error('A payment offers an advance.');
      await user.click(advance);
      expect(onAnswer).toHaveBeenCalledWith('party', { choice: 'advance' });
    },
  );

  it('an id the app does not know falls back to the words of the box, never an empty line', () => {
    renderIn(
      language,
      <DraftQuestion
        draftId={DRAFT}
        question={{ key: 'amount', ask: 'assistant-ask-unheard', choices: [] }}
        onAnswer={vi.fn()}
      />,
    );
    expect(shown(message(language, 'assistant-draft-ask-amount'))).toBeInTheDocument();
  });
});
