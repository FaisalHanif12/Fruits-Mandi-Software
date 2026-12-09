// The one question a card asks when a compulsory input is missing (plan 113 Section 8, PRD FR-7.98): the
// shortest first, with buttons when the answer is a choice ("گاہک یا بیوپاری؟", "کون سا؟") and a small
// box when it is typed (raw text, like a picker or the question box: search takes the letters as typed, PRD FR-7.22). Only a compulsory input is ever asked; an optional one is a box on the card. The
// Owner may also ignore it and type straight into the card. A typed answer is read by the app first
// (`assistant_draft_answer`); only one it cannot read goes to the model.

import { Localized } from '@fluent/react';
import { useState } from 'react';
import type { DraftQuestion as DraftQuestionData } from '../../../bindings/DraftQuestion';
import { displayName, useLanguage } from '../../../shared/i18n';
import { Button, Field, TextInput } from '../../../shared/ui';
import { usePartnerList } from '../../partners';
import { OptionsList } from '../components/OptionsList';
import { askId, choiceId, shareRowOf } from './choice-words';
import { EntryChoices } from './edit/EntryChoices';
import { entryOfChoice } from './edit/model';

interface DraftQuestionProps {
  question: DraftQuestionData;
  /** For a custom share: the record key of the partner whose row is asked (`s4`), as the card holds it. */
  partnerKey?: string | undefined;
  /** Sends the answer: a typed text or the value of a button. */
  onAnswer: (key: string, answer: { text: string } | { choice: string }) => void;
}

/** The id of the words of the question, which the box of the question is named by. */
const TITLE_ID = 'assistant-draft-question-title';

function Prompt({ id, vars }: { id: string; vars?: Record<string, string> }) {
  return (
    <Localized id={id} {...(vars === undefined ? {} : { vars })}>
      <p id={TITLE_ID} className="type-lead text-ink shortest:type-label" />
    </Localized>
  );
}

/** "What percent is the share of الف?": a typed answer goes to one partner's row, so the question names him. */
function SharePrompt({ partnerKey, fallback }: { partnerKey: string; fallback: string }) {
  const language = useLanguage();
  const partners = usePartnerList();
  const partner = partners.data?.find((row) => `s${String(row.id)}` === partnerKey);
  if (partner === undefined) return <Prompt id={fallback} />;
  return (
    <Prompt
      id="assistant-draft-ventures-ask-share"
      vars={{ name: displayName(partner, language) }}
    />
  );
}

export function DraftQuestion({ question, partnerKey, onAnswer }: DraftQuestionProps) {
  const [typed, setTyped] = useState('');
  const prompt = askId(question.key);
  const records = question.choices.flatMap((choice) =>
    choice.option === undefined ? [] : [choice.option],
  );
  // "کون سا؟" of an edit: each choice is a saved entry (plan 113 Section 11 point 2).
  const entries = question.choices.flatMap((choice) => {
    const entry = entryOfChoice(choice);
    return entry === undefined ? [] : [{ value: choice.value, entry }];
  });
  if (entries.length > 0) {
    return (
      <EntryChoices
        choices={entries}
        onPick={(value) => {
          onAnswer(question.key, { choice: value });
        }}
      />
    );
  }
  const words = question.choices.filter((choice) => choice.option === undefined);
  return (
    // In the shortest window (1024 x 600) the question and its answer share a row, so the compulsory boxes under it
    // still fit (PRD FR-7.97).
    <section
      aria-labelledby={TITLE_ID}
      className="flex flex-col gap-2 rounded-3 border border-border bg-surface-sunken p-3 shortest:flex-row shortest:flex-wrap shortest:items-center shortest:gap-x-3 shortest:px-3 shortest:py-0"
    >
      {shareRowOf(question.key) === null || partnerKey === undefined || partnerKey === '' ? (
        <Prompt id={prompt} />
      ) : (
        <SharePrompt partnerKey={partnerKey} fallback={prompt} />
      )}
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
            // A button with no words of its own is not drawn: a raw value is never shown (PRD FR-7.98).
            const id = choiceId(question.key, choice.value);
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
          className="shortest:min-w-0 shortest:flex-1"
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
