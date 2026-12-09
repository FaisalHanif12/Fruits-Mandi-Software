// The small form of سرمایہ جمع and سرمایہ واپسی inside the entry card (plan 113 Section 13.3, PRD 17.4, FR-17.7). The
// shell asks the partner code before it opens this card (plan 113 Section 10); a locked section is shown here as the
// backend's own refusal. The effect is the screen's own preview (the same function as the save); the save is the
// screen's own `saveCapitalIn` or `saveCapitalOut` with the origin `assistant`. Nothing here works out money.

import { Localized } from '@fluent/react';
import type { ReactNode } from 'react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import { formNavigationProps } from '../../../../shared/keyboard';
import { assistantOrigin } from '../../../../shared/api';
import { usePreviewQuery } from '../../../../shared/hooks';
import { Balance, CashNote, fieldError } from '../../../../shared/ui';
import { previewRefusal, useReadAgain } from '../../../cashbook';
import { saveCapitalIn, saveCapitalOut } from '../../../partners';
import { vouchersPreview, type VoucherEntry, type VoucherPreview } from '../../../vouchers';
import { DateBox, MoneyBox, PartnerBox, TextBox } from './boxes';
import { dateShown, isEmpty, recordIdOf, textOrNull, valuesOf } from './fields';
import {
  AmountWords,
  Boxes,
  CardPart,
  CashLine,
  SaveRefusal,
  WarningNotes,
  noteWarnings,
  useStartAt,
  type BoxSpec,
} from './parts';
import type { DraftFormProps } from './types';
import { useCardForm, useStable } from './useCardForm';
import type { CapitalInput } from './wire';

export const CAPITAL_PATHS = ['date', 'partner_id', 'amount', 'narration'];

/** The boxes of سرمایہ, for the new card and the edit card. */
export function capitalBoxes(
  card: DraftCard,
  onChange: DraftFormProps['onChange'],
  shown: (path: string) => ReactNode,
): BoxSpec[] {
  const v = valuesOf(card);
  return [
    {
      key: 'partner',
      required: true,
      node: (
        <PartnerBox
          name="partner"
          labelId="cashbook-field-partner"
          value={v['partner'] ?? ''}
          onChange={onChange}
          error={shown('partner_id')}
        />
      ),
    },
    {
      key: 'amount',
      required: true,
      node: (
        <MoneyBox
          name="amount"
          labelId="cashbook-field-amount"
          value={v['amount'] ?? ''}
          onChange={onChange}
          error={shown('amount')}
          words={<AmountWords text={v['amount'] ?? ''} />}
        />
      ),
    },
    {
      key: 'date',
      required: true,
      node: (
        <DateBox
          name="date"
          labelId="cashbook-field-date"
          value={v['date'] ?? ''}
          onChange={onChange}
          error={shown('date')}
        />
      ),
    },
    {
      key: 'narration',
      required: false,
      node: (
        <TextBox
          name="narration"
          labelId="cashbook-field-narration"
          value={v['narration'] ?? ''}
          onChange={onChange}
          error={shown('narration')}
        />
      ),
    },
  ];
}

export function CapitalCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const type = card.action === 'capital_out' ? 'capital_out' : 'capital_in';
  const v = valuesOf(card);
  const readAgain = useReadAgain();
  const root = useStartAt(autoFocusKey);

  const inputOf = (confirm: boolean): CapitalInput => ({
    date: dateShown(v['date'] ?? ''),
    partner_id: recordIdOf(v['partner'] ?? ''),
    amount: (v['amount'] ?? '').trim(),
    narration: textOrNull(v['narration']),
    confirm_cash_below_zero: confirm,
  });
  const entry = useStable<VoucherEntry | null>(
    isEmpty(v['partner']) ? null : { type, ...inputOf(false) },
  );
  const { query, current } = usePreviewQuery<VoucherEntry, VoucherPreview>(
    ['assistant-draft', 'capital-preview'],
    entry,
    (asked) => vouchersPreview(asked, null),
  );
  const preview = query.data;
  const noted = noteWarnings(preview?.warnings, card);
  const complete = card.fields
    .filter((field) => field.required)
    .every((field) => !isEmpty(field.text));
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    blocked: !current || (preview?.errors.length ?? 0) > 0,
    warnings: noted.map((warning) => warning.code),
    cashNeedsConfirm: preview?.cash.needs_confirm === true,
    save: async (confirmed) => {
      const origin = assistantOrigin(card.draft_id);
      const saved =
        type === 'capital_in'
          ? await saveCapitalIn(inputOf(confirmed), origin)
          : await saveCapitalOut(inputOf(confirmed), origin);
      await readAgain();
      return {
        entityId: saved.voucher_id,
        number: saved.number,
        code: null,
        action: card.action,
        balanceAfter: saved.new_balance,
        cashAfter: preview?.cash.lowers_cash === true ? preview.cash.cash_after_paisa : null,
      };
    },
  });
  const problems = previewRefusal(preview?.errors, tried) ?? error;
  const shown = (path: string) => fieldError(problems, path);

  const boxes = capitalBoxes(card, onChange, shown);

  return (
    <div ref={root} {...formNavigationProps} className="flex shrink-0 flex-col gap-2">
      <Boxes
        card={card}
        boxes={boxes}
        between={
          <CardPart titleId="assistant-draft-form-part-effect">
            {preview === undefined ? (
              <Localized id="assistant-draft-form-effect-wait">
                <p className="type-body text-ink-muted" />
              </Localized>
            ) : (
              <>
                <p className="flex flex-wrap items-baseline gap-x-6 gap-y-1 type-body">
                  <span className="flex items-baseline gap-2">
                    <Localized id="assistant-draft-form-capital-now" />
                    <Balance balance={preview.current_balance} />
                  </span>
                  <span className="flex items-baseline gap-2">
                    <Localized id="assistant-draft-form-capital-after" />
                    <Balance balance={preview.new_balance} />
                  </span>
                </p>
                <CashLine cash={preview.cash} />
                <CashNote cash={preview.cash} />
              </>
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={error} fieldsShown={CAPITAL_PATHS} />
          </CardPart>
        }
      />
    </div>
  );
}
