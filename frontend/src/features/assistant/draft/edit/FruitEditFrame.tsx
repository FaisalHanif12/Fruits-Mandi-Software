// The edit card of پھل taken (plan 113 D4, PRD FR-7.70, FR-7.95, FR-16.12). The saved entry is read as its screen reads
// it (`fruit_get`), the card's changed boxes are laid over it, the changes and their effect come from
// `fruit_edit_preview`, and the save is `fruit_edit` with the reason and the origin `assistant`.

import { useQueryClient } from '@tanstack/react-query';
import type { ReactNode } from 'react';
import { lockedMessageId, useEditReview } from '../../../../shared/edit';
import { useGrouping } from '../../../../shared/format';
import { EditReviewCard } from '../../../../shared/ui';
import { readAgainAfterFruit } from '../../../fruit';
import { fruitEditPreview } from '../../../fruit/api';
import { buildFruit, draftFromRow } from '../../../fruit/draft';
import { useFruitEntry } from '../../../fruit/hooks';
import { isEmpty } from '../forms/fields';
import { noteWarnings, type BoxSpec } from '../forms/parts';
import type { DraftFormProps, DraftSaved } from '../forms/types';
import { useStable } from '../forms/useCardForm';
import { fruitEditFromCard } from './api';
import { EditFrame } from './EditFrame';
import { editOf } from './model';
import { fruitOver } from './over-voucher';
import type { Proof } from './proof';
import { withDayOpen } from './reopen';

export interface FruitEditFrameProps extends Pick<
  DraftFormProps,
  'card' | 'onState' | 'registerSave' | 'autoFocusKey'
> {
  boxes: (shown: (path: string) => ReactNode) => readonly BoxSpec[];
  /** The paths the boxes show, so a problem is not told twice. */
  fieldsShown: readonly string[];
}

export function FruitEditFrame(props: FruitEditFrameProps) {
  const { card } = props;
  const edit = editOf(card);
  const grouping = useGrouping();
  const row = useFruitEntry(card.entity_id).data;
  const entry = useStable(
    row === undefined ? null : fruitOver(buildFruit(draftFromRow(row, grouping), row.id), card),
  );
  const version = edit?.version ?? row?.version;
  // The review is asked with no reason: the reason and the sign go only to the save (PRD FR-7.100).
  const asked = useStable(
    row === undefined || entry === null || version === undefined
      ? null
      : { id: row.id, version, entry, reason: '' },
  );
  const review = useEditReview(
    `assistant:fruit:${String(card.entity_id)}`,
    asked,
    fruitEditPreview,
  );
  const queryClient = useQueryClient();

  const save = async (proof: Proof): Promise<DraftSaved> => {
    if (asked === null || review.review === undefined) {
      throw new Error('The saved entry is not read yet.');
    }
    const { needs_reopen: closed, entry_date: day } = review.review;
    const reopen = closed || edit?.needs_reopen === true ? day : null;
    try {
      const done = await withDayOpen(reopen, card.draft_id, proof, (origin) =>
        fruitEditFromCard({ ...asked, reason: proof.reason }, origin),
      );
      const result: DraftSaved & { edited: true } = {
        entityId: done.id,
        number: done.number,
        code: null,
        action: card.action,
        balanceAfter: null,
        cashAfter: null,
        edited: true,
      };
      return result;
    } finally {
      await readAgainAfterFruit(queryClient);
    }
  };

  return (
    <EditFrame
      card={card}
      onState={props.onState}
      registerSave={props.registerSave}
      autoFocusKey={props.autoFocusKey}
      read={row !== undefined}
      boxes={props.boxes}
      fieldsShown={props.fieldsShown}
      complete={card.fields.filter((field) => field.required).every((f) => !isEmpty(f.text))}
      effect={<EditReviewCard review={review.review} pending={review.pending} layout="beside" />}
      changed={(review.review?.changes.length ?? 0) > 0}
      waiting={review.pending}
      refusal={review.error}
      errors={review.errors}
      warnings={noteWarnings(undefined, card)}
      save={save}
      lockedId={row === undefined || row.can_edit ? null : lockedMessageId(row.locked_reason)}
    />
  );
}
