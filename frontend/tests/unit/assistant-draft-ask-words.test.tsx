// Plan 114 Section 17 W4: every question says what it needs. The name is one box that gives both spellings, the side of a
// new account's opening says the amount, and no box falls back to a general "one more thing".

import { cleanup, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { DraftCard } from '../../src/bindings/DraftCard';
import askBoxes from '../fixtures/assistant_draft_ask_boxes.json';
import { answerName } from '../../src/features/assistant/draft/answer-in-turn';
import { askId, choiceId, promptOf } from '../../src/features/assistant/draft/choice-words';
import { drawnQuestions } from '../../src/features/assistant/draft/model';
import { NameQuestion } from '../../src/features/assistant/draft/NameQuestion';
import { useLanguageStore } from '../../src/shared/i18n';
import * as urduApi from '../../src/shared/urdu/api';
import { message, renderIn } from '../helpers/render';
import { suggestionsFor } from '../helpers/translit';

vi.mock('../../src/shared/urdu/api');

/** The boxes asked by name, each with an id of its own from the backend. */
const NAMED = ['amount', 'date', 'party', 'head', 'type', 'kind', 'name_ur', 'text_ur'];
const OPENING = ['opening_side', 'opening_amount'];

const CARD = {
  draft_id: 'd-name',
  action: 'account',
  mode: 'new',
  entity_id: null,
  fields: [
    { key: 'name_ur', text: '', source: 'app_default', required: true },
    { key: 'name_en', text: '', source: 'app_default', required: true },
  ],
  missing: ['name_ur', 'name_en'],
  question: null,
  questions: [],
} as unknown as DraftCard;

beforeEach(() => {
  // The English app: the English name is the one typed, and the Urdu one is made from it.
  useLanguageStore.setState({ language: 'en' });
  vi.mocked(urduApi.translitSuggest).mockImplementation(({ text, direction }) =>
    Promise.resolve(suggestionsFor({ toUrdu: { boon: ['بون'] } }, text, direction)),
  );
});
afterEach(cleanup);

describe('the words of a question', () => {
  it('has words of its own for every box the app can ask for', () => {
    // The backend writes the list of the boxes it asks with "the panel's own words for this box".
    const boxes = [...askBoxes, ...NAMED, ...OPENING, 'p1_partner'];
    expect(boxes.filter((box) => askId(box) === 'assistant-ask-box')).toEqual([]);
  });

  // Plan 114 18 (R-T2): the type question also offers the kinds of an ادھار رقم person and of an الگ کھاتہ.
  it('draws every type button the app can offer, with the screens words', () => {
    const types = [
      'receipt',
      'payment',
      'advance',
      'money_lent',
      'money_lent_return',
      'khata_out',
      'khata_in',
      'capital_in',
      'personal_expense',
      'trip_purchase',
      'trip_sale',
      'trip_write_off',
    ];
    expect(types.filter((type) => choiceId('type', type) === null)).toEqual([]);
  });

  // Plan 114 18: a head that is in no account says the words he typed, and the close heads are the buttons.
  it('says the head he typed when it is in no account', () => {
    const question = { key: 'head', ask: 'assistant-ask-not-found-head', typed: 'bijli' };
    expect(promptOf(question, '')).toEqual({
      id: 'assistant-ask-not-found-head',
      vars: { typed: 'bijli' },
    });
  });

  it('puts the amount into the question about the side, when the card has it', () => {
    const question = { key: 'opening_side', ask: 'assistant-ask-opening-side' };
    expect(promptOf(question, '', undefined, '20,000')).toEqual({
      id: 'assistant-ask-opening-side-amount',
      vars: { amount: '20,000' },
    });
    expect(promptOf(question, '', undefined, '')).toEqual({ id: 'assistant-ask-opening-side' });
  });

  it('asks a name once, whichever spellings are missing', () => {
    const ask = (key: string) => ({ key, ask: 'assistant-ask-name', choices: [] });
    expect(
      drawnQuestions([ask('kind'), ask('name_ur'), ask('name_en'), ask('opening_side')]).map(
        (question) => question.key,
      ),
    ).toEqual(['kind', 'name_ur', 'opening_side']);
  });

  // One answer fills both spellings on the backend: the second goes only when his spelling is not the one it made.
  it('sends one name answer, and a second only for a spelling he changed', async () => {
    const answers = [
      { key: 'name_ur', text: 'بون' },
      { key: 'name_en', text: 'Boon' },
    ];
    const made = (english: string) =>
      ({
        ...CARD,
        fields: [
          { key: 'name_ur', text: 'بون', source: 'question', required: true },
          { key: 'name_en', text: english, source: 'app_default', required: true },
        ],
      }) as unknown as DraftCard;
    const send = vi.fn(() => Promise.resolve({ error: null }));
    await answerName(answers, send, () => made('Boon'));
    expect(send.mock.calls).toEqual([['name_ur', { text: 'بون' }]]);
    send.mockClear();
    await answerName(answers, send, () => made('Bon'));
    expect(send.mock.calls).toEqual([
      ['name_ur', { text: 'بون' }],
      ['name_en', { text: 'Boon' }],
    ]);
  });

  it('takes one typed name, shows the other spelling under it, and answers both on Enter', async () => {
    const user = userEvent.setup();
    const answered = vi.fn(() => Promise.resolve({ reply: null, error: null }));
    renderIn(
      'en',
      <NameQuestion card={CARD} stem="name" onAnswer={answered} current={() => CARD} />,
    );
    const english = screen.getByLabelText(message('en', 'accounts-field-name-en'));
    const urdu = screen.getByLabelText(message('en', 'accounts-field-name-ur'));
    await user.type(english, 'Boon');
    await waitFor(() => {
      expect(urdu).toHaveValue('بون');
    });
    // Enter stops on the made spelling, and Enter there answers (PRD 7.2).
    await user.type(english, '{Enter}');
    expect(urdu).toHaveFocus();
    expect(answered).not.toHaveBeenCalled();
    await user.keyboard('{Enter}');
    await waitFor(() => {
      expect(answered.mock.calls).toEqual([
        ['name_ur', { text: 'بون' }],
        ['name_en', { text: 'Boon' }],
      ]);
    });
  });
});
