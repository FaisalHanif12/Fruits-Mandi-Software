// The one question a card asks when a compulsory input is missing (plan 113 Section 8, PRD FR-7.98): the
// shortest first, with buttons when the answer is a choice ("گاہک یا بیوپاری؟", "کون سا؟") and a small
// box when it is typed (raw text, like a picker or the question box: search takes the letters as typed, PRD FR-7.22). Only a compulsory input is ever asked; an optional one is a box on the card. The
// Owner may also ignore it and type straight into the card. A typed answer is read by the app first
// (`assistant_draft_answer`); only one it cannot read goes to the model.
//
// What he typed counts (plan 114 Section 20): `Enter` sends it, leaving the box sends it, and Save sends it before it
// saves. The words live in `typed.ts`, not in this component.

import { Localized, useLocalization } from '@fluent/react';
import { useId, type FocusEvent } from 'react';
import type { AnswerName } from '../../../bindings/AnswerName';
import type { AnswerOption } from '../../../bindings/AnswerOption';
import type { DraftAction } from '../../../bindings/DraftAction';
import type { DraftQuestion as DraftQuestionData } from '../../../bindings/DraftQuestion';
import { groupDigits, useGrouping } from '../../../shared/format';
import { displayName, useLanguage } from '../../../shared/i18n';
import { Button, Field, TextInput } from '../../../shared/ui';
import { usePartnerList } from '../../partners';
import { OptionsList } from '../components/OptionsList';
import { askId, choiceId, promptOf, shareRowOf } from './choice-words';
import { EntryChoices } from './edit/EntryChoices';
import { entryOfChoice } from './edit/model';
import {
  afterPress,
  leaveEmpty,
  sendTyped,
  textSlot,
  typedText,
  useTypedStore,
  type Answered,
} from './typed';

interface DraftQuestionProps {
  draftId: string;
  question: DraftQuestionData;
  /** For a custom share: the record key of the partner whose row is asked (`s4`), as the card holds it. */
  partnerKey?: string | undefined;
  /** Who the entry is about and its kind, for the words of "how much?" (plan 114 Section 5.2). */
  about?: { name: AnswerName | null | undefined; action: DraftAction } | undefined;
  /** The figure the card holds for this question ("20,000: بنام یا جمع؟"). */
  figure?: string | undefined;
  /** In a list row the question and its answers share one row, so a few lines still fit the panel (plan 114 C3). */
  compact?: boolean;
  /** One of several on a card: less space around it. */
  dense?: boolean;
  /** Sends the answer: a typed text or the value of a button. `left`: it was sent by leaving the box. */
  onAnswer: (
    key: string,
    answer: { text: string } | { choice: string },
    left?: boolean,
  ) => Promise<Answered>;
}

/** The boxes whose typed answer is a figure or a date. */
const SHORT_ANSWERS: ReadonlySet<string> = new Set([
  'amount',
  'opening_amount',
  'qty',
  'rate',
  'weight',
  'date',
]);

interface PromptProps {
  /** The id of the words on the screen, which the box of the question is named by: a card may ask several. */
  titleId: string;
  id: string;
  vars?: Record<string, string> | undefined;
}

function Prompt({ titleId, id, vars }: PromptProps) {
  return (
    <Localized id={id} {...(vars === undefined ? {} : { vars })}>
      <p id={titleId} className="type-lead text-ink shortest:type-label" />
    </Localized>
  );
}

/** "What percent is the share of الف?": a typed answer goes to one partner's row, so the question names him. */
function SharePrompt({
  titleId,
  partnerKey,
  fallback,
}: {
  titleId: string;
  partnerKey: string;
  fallback: string;
}) {
  const language = useLanguage();
  const partners = usePartnerList();
  const partner = partners.data?.find((row) => `s${String(row.id)}` === partnerKey);
  if (partner === undefined) return <Prompt titleId={titleId} id={fallback} />;
  return (
    <Prompt
      titleId={titleId}
      id="assistant-draft-ventures-ask-share"
      vars={{ name: displayName(partner, language) }}
    />
  );
}

/** The name the app thinks he meant, with its code and its kind: "ہارون (0021، گاہک)" (plan 114 S18). */
function meantWho(
  option: AnswerOption,
  language: ReturnType<typeof useLanguage>,
  l10n: ReturnType<typeof useLocalization>['l10n'],
): string {
  const name = displayName(option.name, language);
  const code = option.name.code ?? '';
  const role =
    option.role === undefined ? '' : l10n.getString(`assistant-option-role-${option.role}`);
  if (code === '' && role === '') return name;
  const which = code === '' ? 'role' : role === '' ? 'code' : 'both';
  return l10n.getString(`assistant-meant-who-${which}`, { name, code, role });
}

export function DraftQuestion({
  draftId,
  question,
  partnerKey,
  about,
  figure = '',
  compact,
  dense,
  onAnswer,
}: DraftQuestionProps) {
  const titleId = useId();
  const { l10n } = useLocalization();
  const language = useLanguage();
  const grouping = useGrouping();
  const typed = useTypedStore((state) => state.texts[textSlot(draftId, question.key)] ?? '');
  const setTyped = (text: string) => {
    useTypedStore.getState().setText(draftId, question, text);
  };
  const send = (left: boolean) => {
    void sendTyped(
      draftId,
      question.key,
      (given) => (left ? onAnswer(question.key, given, true) : onAnswer(question.key, given)),
      left,
    );
  };
  // Leaving the box sends what is in it (rule 4). The window itself going to the back is not leaving: the box is then
  // still the one with the focus. The look is later, when the focus has gone where it goes and any click is over.
  const leftBox = (event: FocusEvent<HTMLElement>) => {
    const box = event.target;
    afterPress(() => {
      if (document.activeElement === box) return;
      if (typedText(draftId, question.key).trim() === '') leaveEmpty(draftId, question.key);
      else send(true);
    });
  };
  // A share row keeps its own question (it names the partner); every other one is the id the backend names.
  const fallback = askId(question.key);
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
          void onAnswer(question.key, { choice: value });
        }}
      />
    );
  }
  // "Which line?" of a list: a button for each line, by its number and its name (plan 114 L8).
  const lines = question.ask === 'assistant-ask-which-line';
  const words = lines ? [] : question.choices.filter((choice) => choice.option === undefined);
  const [close] = records;
  const prompt = promptOf(
    question,
    // "کیا مطلب ہارون (0021، گاہک)؟": the closest name, with its code and its kind, is the one the question names.
    close === undefined ? '' : meantWho(close, language, l10n),
    about === undefined
      ? undefined
      : {
          name:
            about.name === null || about.name === undefined
              ? ''
              : displayName(about.name, language),
          kind: about.action,
        },
    // Shown as the text it came as, with the group marks (display only).
    /^\d+$/.test(figure) ? groupDigits(figure, grouping) : figure,
  );
  // "Which of these is the amount?": each button is a number he said, shown with the app's group marks.
  const numbers = question.ask === 'assistant-ask-which-amount';
  return (
    // In the shortest window (1024 x 600) the question and its answer share a row, so the compulsory boxes under it
    // still fit (PRD FR-7.97).
    <section
      aria-labelledby={titleId}
      data-draft-question={question.key}
      className={
        compact === true
          ? 'flex flex-row flex-wrap items-center gap-x-3 gap-y-1 rounded-3 border border-border bg-surface-sunken px-3 py-1'
          : dense === true
            ? 'flex flex-col gap-1 rounded-3 border border-border bg-surface-sunken px-3 py-2 shortest:py-1'
            : 'flex flex-col gap-2 rounded-3 border border-border bg-surface-sunken p-3 shortest:flex-row shortest:flex-wrap shortest:items-center shortest:gap-x-3 shortest:px-3 shortest:py-0'
      }
    >
      {shareRowOf(question.key) === null || partnerKey === undefined || partnerKey === '' ? (
        <Prompt titleId={titleId} id={prompt.id} vars={prompt.vars} />
      ) : (
        <SharePrompt titleId={titleId} partnerKey={partnerKey} fallback={fallback} />
      )}
      {lines ? (
        <div className="flex flex-wrap gap-2">
          {question.choices.map((choice) => (
            <Button
              key={choice.value}
              onClick={() => {
                void onAnswer(question.key, { choice: choice.value });
              }}
            >
              <Localized id="assistant-draft-list-row" vars={{ number: choice.value }}>
                <span />
              </Localized>
              {choice.option === undefined ? null : (
                <span>{displayName(choice.option.name, language)}</span>
              )}
            </Button>
          ))}
        </div>
      ) : null}
      {lines || records.length === 0 ? null : (
        <OptionsList
          mainFirst={question.ask === 'assistant-ask-meant'}
          options={records}
          onPick={(key) => {
            void onAnswer(question.key, { choice: key });
          }}
        />
      )}
      {words.length === 0 ? null : (
        <div className="flex flex-wrap gap-2">
          {words.map((choice) => {
            // A button with no words of its own is not drawn: a raw value is never shown (PRD FR-7.98). A number he
            // said is not a raw value: it is shown as the text it came as, with the group marks.
            const id = numbers ? null : choiceId(question.key, choice.value);
            if (numbers) {
              return /^\d+$/.test(choice.value) ? (
                <Button
                  key={choice.value}
                  onClick={() => {
                    void onAnswer(question.key, { choice: choice.value });
                  }}
                >
                  <bdi dir="ltr" className="type-number">
                    {groupDigits(choice.value, grouping)}
                  </bdi>
                </Button>
              ) : null;
            }
            return id === null ? null : (
              <Button
                key={choice.value}
                onClick={() => {
                  void onAnswer(question.key, { choice: choice.value });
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
        // The box is as wide as what goes into it (plan 114 Section 16 D5): short for a figure or a date, a name's
        // width for a name; never the whole card.
        <form
          className={`w-full min-w-0 ${SHORT_ANSWERS.has(question.key) ? 'max-w-date' : 'max-w-field'}`}
          onSubmit={(event) => {
            event.preventDefault();
            send(false);
          }}
          onBlur={leftBox}
        >
          <Field label={<Localized id="assistant-draft-answer-label" />} hideLabel>
            {(props) => <TextInput {...props} value={typed} onChange={setTyped} />}
          </Field>
        </form>
      )}
    </section>
  );
}
