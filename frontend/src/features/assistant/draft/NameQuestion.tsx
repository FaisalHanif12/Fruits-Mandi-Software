// "نام کیا ہے؟" asked once (plan 114 Section 17 W4): a name has an Urdu and an English form (PRD FR-7.24), so the one
// box is the shared name pair. He types one, the app makes the other under it, Enter moves to it to check it, and Enter
// again answers both. The words the spelling rules made alone are marked, and the save asks about them (FR-7.66).

import { Localized } from '@fluent/react';
import { useId, useState } from 'react';
import type { DraftCard } from '../../../bindings/DraftCard';
import { useFormNavigation } from '../../../shared/keyboard';
import { NamePair, type NamePairValue } from '../../../shared/ui';
import { useNameMarks } from './name-marks';
import { textOf, type NameStem } from './model';

/** One typed answer to one box. */
export interface NameAnswer {
  key: string;
  text: string;
}

interface NameQuestionProps {
  card: DraftCard;
  /** Which name of the card is asked. */
  stem: NameStem;
  /** Answers the boxes still empty, one after the other. */
  onAnswer: (answers: NameAnswer[]) => void;
}

export function NameQuestion({ card, stem, onAnswer }: NameQuestionProps) {
  const titleId = useId();
  const urduKey = `${stem}_ur`;
  const englishKey = `${stem}_en`;
  const [, keepMarks] = useNameMarks(card.draft_id);
  // A name the app already has in one script fills the other when the box opens.
  const [names, setNames] = useState<NamePairValue>(() => ({
    urdu: textOf(card, urduKey),
    english: textOf(card, englishKey),
  }));
  const submit = () => {
    const answers = [
      { key: urduKey, text: names.urdu.trim() },
      { key: englishKey, text: names.english.trim() },
    ].filter((answer) => answer.text !== '' && textOf(card, answer.key) === '');
    if (answers.length === 0) return;
    keepMarks(names.spelling);
    onAnswer(answers);
  };
  const navigation = useFormNavigation(submit);
  return (
    <section
      aria-labelledby={titleId}
      data-draft-question=""
      className="flex flex-col gap-1 rounded-3 border border-border bg-surface-sunken px-3 py-2 shortest:py-1"
    >
      <Localized id="assistant-draft-ask-name">
        <p id={titleId} className="type-lead text-ink shortest:type-label" />
      </Localized>
      <form
        {...navigation}
        onSubmit={(event) => {
          event.preventDefault();
        }}
        className="flex w-full max-w-dialog min-w-0 flex-col gap-2 shortest:gap-1 [&_label]:min-w-name-label"
      >
        <NamePair
          inline
          value={names}
          onChange={setNames}
          fillOnOpen
          urduLabel={<Localized id="accounts-field-name-ur" />}
          englishLabel={<Localized id="accounts-field-name-en" />}
        />
      </form>
    </section>
  );
}
