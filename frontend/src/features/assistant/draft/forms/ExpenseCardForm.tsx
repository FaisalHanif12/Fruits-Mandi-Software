// The small form of a دکان خرچہ inside the entry card (plan 113 Section 13.2, PRD 16.2, FR-16.8). The effect is the
// screen's own: each partner's share, from the same function as the save (Code Standards B5). The save is the
// screen's own `saveShopExpense` with the origin `assistant`. Nothing here works out money (CLAUDE.md rule 1).

import { Localized, useLocalization } from '@fluent/react';
import { formNavigationProps } from '../../../../shared/keyboard';
import { assistantOrigin } from '../../../../shared/api';
import { usePreviewQuery } from '../../../../shared/hooks';
import { CashNote, ShareAmounts, fieldError } from '../../../../shared/ui';
import { expensePreview, previewRefusal, saveShopExpense, useReadAgain } from '../../../cashbook';
import { DateBox, MasterBox, MoneyBox, TextBox } from './boxes';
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
import type { ExpenseEntry, ShopExpenseInput } from './wire';

const FIELD_PATHS = ['date', 'expense_head_id', 'amount', 'paid_to', 'narration'];

export function ExpenseCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const { l10n } = useLocalization();
  const v = valuesOf(card);
  const readAgain = useReadAgain();
  const root = useStartAt(autoFocusKey);

  const inputOf = (confirm: boolean): ShopExpenseInput => ({
    date: dateShown(v['date'] ?? ''),
    expense_head_id: recordIdOf(v['head'] ?? ''),
    amount: (v['amount'] ?? '').trim(),
    paid_to: textOrNull(v['paid_to']),
    narration: textOrNull(v['narration']),
    confirm_cash_below_zero: confirm,
  });
  const entry = useStable<ExpenseEntry | null>(
    isEmpty(v['head']) ? null : { type: 'shop_expense', ...inputOf(false) },
  );
  const { query, current } = usePreviewQuery<
    ExpenseEntry,
    Awaited<ReturnType<typeof expensePreview>>
  >(['assistant-draft', 'expense-preview'], entry, (asked) => expensePreview(asked, null));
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
      const saved = await saveShopExpense(inputOf(confirmed), assistantOrigin(card.draft_id));
      await readAgain();
      return {
        entityId: saved.voucher_id,
        number: saved.number,
        code: null,
        action: card.action,
        balanceAfter: null,
        cashAfter: preview?.cash.lowers_cash === true ? preview.cash.cash_after_paisa : null,
      };
    },
  });
  const problems = previewRefusal(preview?.errors, tried) ?? error;
  const shown = (path: string) => fieldError(problems, path);

  const boxes: BoxSpec[] = [
    {
      key: 'head',
      required: true,
      node: (
        <MasterBox
          name="head"
          labelId="cashbook-field-head"
          scope="expense_head"
          value={v['head'] ?? ''}
          onChange={onChange}
          error={shown('expense_head_id')}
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
      key: 'paid_to',
      required: false,
      node: (
        <TextBox
          name="paid_to"
          labelId="cashbook-field-paid-to"
          value={v['paid_to'] ?? ''}
          onChange={onChange}
          error={shown('paid_to')}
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

  return (
    <div ref={root} {...formNavigationProps} className="flex min-h-0 flex-1 flex-col gap-2">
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
                <ShareAmounts
                  credits={preview.shares}
                  label={l10n.getString('cashbook-shares-title')}
                />
                <CashLine cash={preview.cash} />
                <CashNote cash={preview.cash} />
              </>
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={error} fieldsShown={FIELD_PATHS} />
          </CardPart>
        }
      />
    </div>
  );
}
