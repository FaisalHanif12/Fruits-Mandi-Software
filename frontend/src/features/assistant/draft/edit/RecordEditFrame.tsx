// The edit card of a record that its screen changes with no preview command: an account (and its opening balance), a
// list record and a commission rule (plan 113 D4, PRD FR-7.70, FR-7.95). The old and new value of each changed box come
// from the card (`old`); the save is the module's own save command with the card's version and the origin `assistant`.
// A change that needs a closed day reopens it for the one save (PRD FR-21.4).

import type { ReactNode } from 'react';
import { isEmpty } from '../forms/fields';
import { CardPart, noteWarnings, type BoxSpec } from '../forms/parts';
import type { DraftFormProps, DraftSaved } from '../forms/types';
import { EditFrame } from './EditFrame';
import { FieldChanges } from './FieldChanges';
import { editOf, isChanged, oldOf } from './model';
import { OpenEntry } from './OpenEntry';
import type { Proof } from './proof';
import { withDayOpen } from './reopen';

type Origin = Parameters<Parameters<typeof withDayOpen>[3]>[0];

export interface RecordEditFrameProps extends Pick<
  DraftFormProps,
  'card' | 'onState' | 'registerSave' | 'autoFocusKey'
> {
  /** The saved record's name in the app language, or null while it is read. */
  name: string | null;
  boxes: (shown: (path: string) => ReactNode) => readonly BoxSpec[];
  fieldsShown: readonly string[];
  /** The label of each box, by its key, for the list of changes. */
  labels: Readonly<Record<string, string>>;
  /** The save of an opening took cash below zero and needs the Owner's yes (PRD FR-6.7). */
  cashNeedsConfirm?: boolean;
  /** The module's own save command, with the origin the day-reopening gives. */
  save: (origin: Origin, confirmed: boolean) => Promise<DraftSaved>;
}

export function RecordEditFrame(props: RecordEditFrameProps) {
  const { card } = props;
  const edit = editOf(card);
  const changed = card.fields.some((field) => isChanged(field) && field.text !== oldOf(field));
  const day = edit?.needs_reopen === true ? (edit.entry?.date ?? null) : null;
  return (
    <EditFrame
      card={card}
      onState={props.onState}
      registerSave={props.registerSave}
      autoFocusKey={props.autoFocusKey}
      read={props.name !== null}
      boxes={props.boxes}
      fieldsShown={props.fieldsShown}
      complete={card.fields.filter((field) => field.required).every((f) => !isEmpty(f.text))}
      // Old and new only: these screens have no edit preview, so no effect is shown (plan 113 Section 24).
      effect={
        <CardPart titleId="edit-review-title">
          <FieldChanges card={card} labels={props.labels} />
        </CardPart>
      }
      changed={changed}
      cashNeedsConfirm={props.cashNeedsConfirm === true}
      warnings={noteWarnings(undefined, card)}
      save={(proof: Proof, confirmed) =>
        withDayOpen(day, card.draft_id, proof, (origin) => props.save(origin, confirmed))
      }
      openEntry={
        card.entity_id === null ? undefined : (
          <OpenEntry target={{ id: card.entity_id, action: card.action }} />
        )
      }
    />
  );
}
