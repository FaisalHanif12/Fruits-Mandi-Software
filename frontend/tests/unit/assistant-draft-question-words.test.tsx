// The questions an entry card asks for the boxes of the later phases (plan 113 T4, PRD FR-7.98): each key has its own
// words, each choice button the words its screen gives it, and a value with no words is never drawn raw.

import { QueryClientProvider } from '@tanstack/react-query';
import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { DraftQuestion as DraftQuestionData } from '../../src/bindings/DraftQuestion';
import { DraftQuestion } from '../../src/features/assistant/draft/DraftQuestion';
import * as partnersApi from '../../src/features/partners/api';
import { LANGUAGES } from '../../src/i18n';
import { useLanguageStore } from '../../src/shared/i18n';
import { newClient } from '../helpers/draft-forms';
import { message, renderIn, visible } from '../helpers/render';

vi.mock('../../src/features/partners/api');

const PARTNER = { id: 4, name_ur: 'بلال', name_en: 'Bilal' } as Awaited<
  ReturnType<typeof partnersApi.partnersList>
>[number];

/** The partner's key as a card holds it. A code, never words, so it is handed over as props. */
const ABOUT = { partnerKey: 's4' };

function question(key: string, values: string[]): DraftQuestionData {
  return { key, choices: values.map((value) => ({ value })) };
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
      renderIn(language, <DraftQuestion question={question(key, values)} onAnswer={onAnswer} />);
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
    renderIn(language, <DraftQuestion question={question(key, [])} onAnswer={vi.fn()} />);
    expect(
      screen.getByText((content) => visible(content) === visible(message(language, ask))),
    ).toBeInTheDocument();
  });

  it('draws no button for a value it has no words for', () => {
    renderIn(
      language,
      <DraftQuestion question={question('charge', ['commission', 'mystery'])} onAnswer={vi.fn()} />,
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
        <DraftQuestion question={question('p1_share', [])} {...ABOUT} onAnswer={vi.fn()} />
      </QueryClientProvider>,
    );
    const name = language === 'ur' ? PARTNER.name_ur : PARTNER.name_en;
    const expected = message(language, 'assistant-draft-ventures-ask-share', { name });
    await waitFor(() => {
      expect(screen.getByText((content) => visible(content) === expected)).toBeInTheDocument();
    });
  });
});
