// The edit card of a voucher: وصولی, ادائیگی, پیشگی, خرچہ, ادھار رقم, الگ کھاتہ, جنرل and سرمایہ are all vouchers, and
// all are changed with the screens' own commands (plan 113 D4, PRD FR-7.70, FR-7.95). The saved voucher is read as the
// screen reads it (`vouchers_open_for_edit`), the card's changed boxes are laid over it, and the changes and their
// effect come from `vouchers_edit_preview`, shown as the screens show them. The save is `vouchers_edit` with the reason
// and the sign, and the origin `assistant`. A family gives only its boxes.

import type { ReactNode } from 'react';
import type { VoucherEntry } from '../../../../bindings/VoucherEntry';
import { lockedMessageId, useEditReview } from '../../../../shared/edit';
import { EditReviewCard } from '../../../../shared/ui';
import { useReadAgain } from '../../../cashbook';
import { usePartnerCodeStatus } from '../../../partners';
import { useVoucherEditable, vouchersEditPreview } from '../../../vouchers';
import { isEmpty } from '../forms/fields';
import { noteWarnings, type BoxSpec } from '../forms/parts';
import type { DraftFormProps, DraftSaved } from '../forms/types';
import { useStable } from '../forms/useCardForm';
import { vouchersEditFromCard } from './api';
import { EditFrame } from './EditFrame';
import { editOf } from './model';
import { OpenEntry } from './OpenEntry';
import { voucherOver } from './over-voucher';
import type { Proof } from './proof';
import { withDayOpen } from './reopen';

export interface VoucherEditFrameProps extends Pick<
  DraftFormProps,
  'card' | 'onState' | 'registerSave' | 'autoFocusKey'
> {
  boxes: (shown: (path: string) => ReactNode) => readonly BoxSpec[];
  /** The paths the boxes show, so a problem is not told twice. */
  fieldsShown: readonly string[];
}

/** The entry with the Owner's answer to "cash goes below zero?", for the types that ask it (PRD FR-6.7). */
function answered(entry: VoucherEntry, confirmed: boolean): VoucherEntry {
  return 'confirm_cash_below_zero' in entry
    ? { ...entry, confirm_cash_below_zero: confirmed }
    : entry;
}

const CAPITAL = new Set(['capital_in', 'capital_out']);

export function VoucherEditFrame(props: VoucherEditFrameProps) {
  const { card } = props;
  const edit = editOf(card);
  const saved = useVoucherEditable(card.entity_id);
  const row = saved.data?.row;
  const entry = useStable(saved.data === undefined ? null : voucherOver(saved.data.entry, card));
  // The version of the card: a voucher changed since the card was made is refused, not overwritten.
  const version = edit?.version ?? row?.version;
  // The review is asked with no reason: the reason and the sign go only to the save (PRD FR-7.100).
  const asked = useStable(
    row === undefined || entry === null || version === undefined
      ? null
      : { id: row.id, version, entry, reason: '' },
  );
  const review = useEditReview(
    `assistant:voucher:${String(card.entity_id)}`,
    asked,
    vouchersEditPreview,
  );
  const readAgain = useReadAgain();
  // A سرمایہ edit needs the partner code first, while the section is locked (PRD FR-7.95).
  const code = usePartnerCodeStatus();
  const locked = CAPITAL.has(card.action) && code.data?.unlocked !== true;

  const save = async (proof: Proof, confirmed: boolean): Promise<DraftSaved> => {
    if (asked === null || review.review === undefined) {
      throw new Error('The saved entry is not read yet.');
    }
    const { needs_reopen: closed, entry_date: day, effect } = review.review;
    const reopen = closed || edit?.needs_reopen === true ? day : null;
    try {
      const done = await withDayOpen(reopen, card.draft_id, proof, (origin) =>
        vouchersEditFromCard(
          {
            id: asked.id,
            version: asked.version,
            entry: answered(asked.entry, confirmed),
            reason: proof.reason,
            sign: proof.sign,
            confirm: confirmed,
          },
          origin,
        ),
      );
      // `edited` makes the saved line say "change saved" rather than "saved".
      const result: DraftSaved & { edited: true } = {
        entityId: done.voucher_id,
        number: done.number,
        code: null,
        action: card.action,
        balanceAfter: done.new_balance,
        cashAfter: effect.cash?.after_paisa ?? null,
        edited: true,
      };
      return result;
    } finally {
      await readAgain();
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
      cashNeedsConfirm={review.review?.effect.cash?.needs_confirm === true}
      refusal={review.error}
      errors={review.errors}
      warnings={noteWarnings(undefined, card)}
      save={save}
      openEntry={
        row === undefined ? undefined : <OpenEntry target={{ id: row.id, action: card.action }} />
      }
      lockedId={row === undefined || row.can_edit ? null : lockedMessageId(row.locked_reason)}
      locked={locked}
    />
  );
}
