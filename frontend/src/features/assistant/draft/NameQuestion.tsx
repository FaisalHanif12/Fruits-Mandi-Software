// "نام کیا ہے؟" asked once (plan 114 Section 17 W4): a name has an Urdu and an English form (PRD FR-7.24), so the one
// box is the shared name pair. He types one, the app makes the other under it, Enter moves to it to check it, and Enter
// again answers both. The words the spelling rules made alone are marked, and the save asks about them (FR-7.66).
// Leaving the two boxes, or pressing Save, answers them too (plan 114 Section 20): what he typed counts.

import { Localized } from '@fluent/react';
import { useId, type FocusEvent } from 'react';
import type { DraftCard } from '../../../bindings/DraftCard';
import { useFormNavigation } from '../../../shared/keyboard';
import { NamePair, type NamePairValue } from '../../../shared/ui';
import { textOf, type NameStem } from './model';
import {
  afterPress,
  leaveEmptyNames,
  sendNames,
  textSlot,
  useTypedStore,
  type Answered,
} from './typed';

interface NameQuestionProps {
  card: DraftCard;
  /** Which name of the card is asked. */
  stem: NameStem;
  /** Answers one box. `left`: it was sent by leaving the boxes. */
  onAnswer: (key: string, given: { text: string }, left?: boolean) => Promise<Answered>;
  /** The card as it is after an answer. */
  current: () => DraftCard | undefined;
}

export function NameQuestion({ card, stem, onAnswer, current }: NameQuestionProps) {
  const titleId = useId();
  const typed = useTypedStore((state) => state.names[textSlot(card.draft_id, stem)]);
  // A name the app already has in one script fills the other when the box opens.
  const names: NamePairValue = typed ?? {
    urdu: textOf(card, `${stem}_ur`),
    english: textOf(card, `${stem}_en`),
  };
  const setNames = (next: NamePairValue) => {
    useTypedStore.getState().setNames(card.draft_id, stem, next);
  };
  const send = (left: boolean) => {
    void sendNames(
      card,
      stem,
      (key, given) => (left ? onAnswer(key, given, true) : onAnswer(key, given)),
      current,
      left,
    );
  };
  const navigation = useFormNavigation(() => {
    send(false);
  });
  // Leaving both boxes sends the name. The window itself going to the back is not leaving.
  const leftBoxes = (event: FocusEvent<HTMLElement>) => {
    const box = event.target;
    const both = event.currentTarget;
    afterPress(() => {
      if (document.activeElement === box || both.contains(document.activeElement)) return;
      send(true);
      leaveEmptyNames(card.draft_id, stem);
    });
  };
  return (
    <section
      aria-labelledby={titleId}
      data-draft-question=""
      onBlur={leftBoxes}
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
