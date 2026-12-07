// The one question a card asks when a compulsory input is missing (plan 113 Section 8, PRD FR-7.98): the
// shortest first, with buttons when the answer is a choice ("گاہک یا بیوپاری؟", "کون سا؟") and a small
// box when it is typed (raw text, like a picker or the question box: search takes the letters as typed, PRD FR-7.22). Only a compulsory input is ever asked; an optional one is a box on the card. The
// Owner may also ignore it and type straight into the card. A typed answer is read by the app first
// (`assistant_draft_answer`); only one it cannot read goes to the model.

import { Localized } from '@fluent/react';
import { useState } from 'react';
import type { DraftQuestion as DraftQuestionData } from '../../../bindings/DraftQuestion';
import { Button, Field, TextInput } from '../../../shared/ui';
import { OptionsList } from '../components/OptionsList';

interface DraftQuestionProps {
  question: DraftQuestionData;
  /** Sends the answer: a typed text or the value of a button. */
  onAnswer: (key: string, answer: { text: string } | { choice: string }) => void;
}

/** The boxes the card asks about with words of their own; any other box is asked in general words ("one more thing"). */
const ASKED = ['party', 'amount', 'kind', 'partner', 'head'] as const;
type Asked = (typeof ASKED)[number];

function askedOf(key: string): Asked | 'other' {
  return ASKED.find((known) => known === key) ?? 'other';
}

/** The choices the card offers in words, by the kind it asks for (plan 113 Section 8.1). */
const KIND_CHOICES = [
  'shop',
  'partner',
  'partner_return',
  'payable_khata',
  'buyer',
  'seller',
  'money_lent_person',
  'khata',
] as const;
type KindChoice = (typeof KIND_CHOICES)[number];

function kindChoiceOf(value: string): KindChoice | null {
  return KIND_CHOICES.find((known) => known === value) ?? null;
}

/** The words that ask, by the key the backend is missing. */
function promptId(key: string): string {
  return `assistant-draft-ask-${askedOf(key)}`;
}

/** The words of one button. A choice the app has no words for is not drawn: a raw value is never shown. */
function choiceId(value: string): string | null {
  const kind = kindChoiceOf(value);
  return kind === null ? null : `assistant-draft-choice-kind-${kind.replaceAll('_', '-')}`;
}

export function DraftQuestion({ question, onAnswer }: DraftQuestionProps) {
  const [typed, setTyped] = useState('');
  const prompt = promptId(question.key);
  const records = question.choices.flatMap((choice) =>
    choice.option === undefined ? [] : [choice.option],
  );
  const words = question.choices.filter((choice) => choice.option === undefined);
  return (
    <section
      aria-labelledby="assistant-draft-question-title"
      className="flex flex-col gap-2 rounded-3 border border-border bg-surface-sunken p-3"
    >
      <Localized id={prompt}>
        <p id="assistant-draft-question-title" className="type-lead text-ink" />
      </Localized>
      {records.length === 0 ? null : (
        <OptionsList
          options={records}
          onPick={(key) => {
            onAnswer(question.key, { choice: key });
          }}
        />
      )}
      {words.length === 0 ? null : (
        <div className="flex flex-wrap gap-2">
          {words.map((choice) => {
            // Only the "kind" question has buttons with words of their own (PRD FR-7.98).
            const id = question.key === 'kind' ? choiceId(choice.value) : null;
            return id === null ? null : (
              <Button
                key={choice.value}
                onClick={() => {
                  onAnswer(question.key, { choice: choice.value });
                }}
              >
                <Localized id={id}>
                  <span />
                </Localized>
              </Button>
            );
          })}
        </div>
      )}
      {question.choices.length > 0 ? null : (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            if (typed.trim() === '') return;
            onAnswer(question.key, { text: typed.trim() });
            setTyped('');
          }}
        >
          <Field label={<Localized id="assistant-draft-answer-label" />} hideLabel>
            {(props) => <TextInput {...props} value={typed} onChange={setTyped} />}
          </Field>
        </form>
      )}
    </section>
  );
}
