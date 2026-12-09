// The edit card of a garden or market trip entry that its screen reviews before saving (plan 113 D5, PRD FR-7.70,
// FR-7.95). The saved entry is read as the screen reads it, the card's changed boxes are laid over it, and the changes
// and their effect come from the screen's own edit preview. The save is the screen's own command with the reason, the
// sign and the origin `assistant`. A change the screen saves with no review (the split or the day to sell of goods)
// shows only old and new. A family gives only its saved entry, its input and its boxes.

import { useQueryClient, type QueryClient } from '@tanstack/react-query';
import type { ReactNode } from 'react';
import type { EditPreview } from '../../../../../bindings/EditPreview';
import type { LockedReason } from '../../../../../bindings/LockedReason';
import type { assistantOrigin } from '../../../../../shared/api';
import { lockedMessageId, useEditReview } from '../../../../../shared/edit';
import { EditReviewCard } from '../../../../../shared/ui';
import { isEmpty } from '../../forms/fields';
import { CardPart, noteWarnings, type BoxSpec } from '../../forms/parts';
import type { DraftFormProps, DraftSaved } from '../../forms/types';
import { useStable } from '../../forms/useCardForm';
import { EditFrame } from '../EditFrame';
import { FieldChanges } from '../FieldChanges';
import { editOf, isChanged, oldOf } from '../model';
import { OpenEntry } from '../OpenEntry';
import type { Proof } from '../proof';
import { withDayOpen } from '../reopen';

type Origin = ReturnType<typeof assistantOrigin>;

/** What the preview says only because the reason, the sign or a spelling answer comes with the save. */
const ASKED_AT_SAVE: ReadonlySet<string> = new Set([
  'ERR_REASON_REQUIRED',
  'ERR_SIGN_REQUIRED',
  'ERR_SIGN_WRONG',
  'ERR_SPELLING_UNCONFIRMED',
]);

/** A change saved with no review: the day to sell, or the split between the two shops. */
export interface DirectSave {
  /** The words of each changed box, for the list of old and new. */
  labels: Readonly<Record<string, string>>;
  save: (origin: Origin) => Promise<{ id: number }>;
}

/** The saved entry's own flags: whether it can change, and why not. */
export interface SavedFlags {
  can_edit: boolean;
  locked_reason: LockedReason | null;
}

export interface VentureEditFrameProps<Input> extends Pick<
  DraftFormProps,
  'card' | 'onState' | 'registerSave' | 'autoFocusKey'
> {
  /** What the preview is asked, with no reason; null while the saved entry is being read. */
  input: Input | null;
  preview: (input: Input) => Promise<EditPreview>;
  /** The module's edit command, with the reason (and sign) and the Owner's yes put into the input. */
  save: (
    input: Input,
    proof: Proof,
    confirmed: boolean,
    origin: Origin,
  ) => Promise<{ id: number; number: number | null }>;
  readAgain: (queryClient: QueryClient) => Promise<unknown>;
  saved: SavedFlags | undefined;
  /** This change goes by its own command with no review; `input` is then not asked. */
  direct?: DirectSave | undefined;
  /** The card holds two changes that save by their own commands: one draft saves once, so it waits. */
  oneAtATime?: boolean;
  boxes: (shown: (path: string) => ReactNode) => readonly BoxSpec[];
  /** The paths the boxes show, so a problem is not told twice. */
  fieldsShown: readonly string[];
}

export function VentureEditFrame<Input>(props: VentureEditFrameProps<Input>) {
  const { card, saved } = props;
  const edit = editOf(card);
  const direct = props.direct;
  const asked = useStable(direct === undefined ? props.input : null);
  const review = useEditReview(
    `assistant:${card.action}:${String(card.entity_id)}`,
    asked,
    props.preview,
  );
  const queryClient = useQueryClient();

  const errors = review.errors.filter((item) => !ASKED_AT_SAVE.has(item.code));
  const saveReviewed = async (proof: Proof, confirmed: boolean): Promise<DraftSaved> => {
    if (asked === null || review.review === undefined) {
      throw new Error('The saved entry is not read yet.');
    }
    const { needs_reopen: closed, entry_date: day, effect } = review.review;
    const reopen = closed || edit?.needs_reopen === true ? day : null;
    const done = await withDayOpen(reopen, card.draft_id, proof, (origin) =>
      props.save(asked, proof, confirmed, origin),
    );
    return {
      entityId: done.id,
      number: done.number,
      code: null,
      action: card.action,
      balanceAfter: null,
      cashAfter: effect.cash?.after_paisa ?? null,
      edited: true,
    };
  };
  const saveDirect = async (change: DirectSave, proof: Proof): Promise<DraftSaved> => {
    const reopen = edit?.needs_reopen === true ? (edit.entry?.date ?? null) : null;
    const done = await withDayOpen(reopen, card.draft_id, proof, change.save);
    return {
      entityId: done.id,
      number: edit?.entry?.number ?? null,
      code: null,
      action: card.action,
      balanceAfter: null,
      cashAfter: null,
      edited: true,
    };
  };
  const save = async (proof: Proof, confirmed: boolean): Promise<DraftSaved> => {
    try {
      return await (direct === undefined
        ? saveReviewed(proof, confirmed)
        : saveDirect(direct, proof));
    } finally {
      await props.readAgain(queryClient);
    }
  };
  const locked =
    saved === undefined || saved.can_edit || direct !== undefined
      ? null
      : lockedMessageId(saved.locked_reason);

  return (
    <EditFrame
      card={card}
      onState={props.onState}
      registerSave={props.registerSave}
      autoFocusKey={props.autoFocusKey}
      read={saved !== undefined}
      boxes={props.boxes}
      // The venture, the entry's boxes, the reason and the sign stand in one row (FR-7.97).
      dense
      fieldsShown={props.fieldsShown}
      complete={card.fields.filter((field) => field.required).every((f) => !isEmpty(f.text))}
      effect={
        direct === undefined ? (
          <EditReviewCard review={review.review} pending={review.pending} layout="beside" />
        ) : (
          <CardPart titleId="edit-review-title">
            <FieldChanges card={card} labels={direct.labels} />
          </CardPart>
        )
      }
      changed={
        direct === undefined
          ? (review.review?.changes.length ?? 0) > 0
          : card.fields.some((field) => isChanged(field) && field.text !== oldOf(field))
      }
      waiting={direct === undefined && review.pending}
      cashNeedsConfirm={review.review?.effect.cash?.needs_confirm === true}
      refusal={review.error}
      errors={errors}
      warnings={noteWarnings(undefined, card)}
      save={save}
      openEntry={
        card.entity_id === null ? undefined : (
          <OpenEntry target={{ id: card.entity_id, action: card.action }} />
        )
      }
      lockedId={locked}
      oneAtATime={props.oneAtATime === true}
    />
  );
}
