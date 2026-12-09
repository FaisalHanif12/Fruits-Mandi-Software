// The small form of a دکان خرچہ, a ذاتی خرچہ and its واپسی inside the entry card (plan 113 Section 13.2, PRD 16.2, 16.3,
// FR-16.8). The effect is the screen's own: each partner's share of a shop expense, or the partner's total now and after
// for his own spending, from the same function as the save (Code Standards B5). The save is the screen's own save
// command of the type, with the origin `assistant`. Nothing here works out money (CLAUDE.md rule 1).

import { Localized, useLocalization } from '@fluent/react';
import type { ReactNode } from 'react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import { formNavigationProps } from '../../../../shared/keyboard';
import { assistantOrigin } from '../../../../shared/api';
import { usePreviewQuery } from '../../../../shared/hooks';
import {
  CashNote,
  Notice,
  Num,
  PartnerLockedBox,
  ShareAmounts,
  fieldError,
} from '../../../../shared/ui';
import {
  SignedNum,
  expensePreview,
  previewRefusal,
  savePersonalExpense,
  savePersonalReturn,
  saveShopExpense,
  useReadAgain,
} from '../../../cashbook';
import { DateBox, MasterBox, MoneyBox, PartnerBox, TextBox } from './boxes';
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
import type { ExpenseEntry } from './wire';

type ExpenseType = 'shop_expense' | 'personal_expense' | 'personal_return';

/** The paths of the boxes each type draws, so the notice does not tell a problem twice. */
export const EXPENSE_PATHS: Record<ExpenseType, readonly string[]> = {
  shop_expense: ['date', 'expense_head_id', 'amount', 'paid_to', 'narration'],
  personal_expense: [
    'date',
    'partner_id',
    'amount',
    'reason',
    'return_by',
    'taken_by',
    'narration',
  ],
  personal_return: ['date', 'partner_id', 'amount', 'narration'],
};

export function expenseTypeOf(action: string): ExpenseType {
  return action === 'personal_expense' || action === 'personal_return' ? action : 'shop_expense';
}

/** The boxes of a خرچہ, for its new card and its edit card. */
export function expenseBoxes(
  card: DraftCard,
  onChange: DraftFormProps['onChange'],
  shown: (path: string) => ReactNode,
): BoxSpec[] {
  const type = expenseTypeOf(card.action);
  const v = valuesOf(card);
  const text = (key: string, labelId: string, path: string): BoxSpec => ({
    key,
    required: key === 'reason',
    node: (
      <TextBox
        name={key}
        labelId={labelId}
        value={v[key] ?? ''}
        onChange={onChange}
        error={shown(path)}
      />
    ),
  });

  return [
    {
      key: 'head',
      required: true,
      node:
        type === 'shop_expense' ? (
          <MasterBox
            name="head"
            labelId="cashbook-field-head"
            scope="expense_head"
            value={v['head'] ?? ''}
            onChange={onChange}
            error={shown('expense_head_id')}
          />
        ) : null,
    },
    {
      key: 'partner',
      required: true,
      node:
        type === 'shop_expense' ? null : (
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
      key: 'reason',
      required: true,
      node:
        type === 'personal_expense' ? text('reason', 'cashbook-field-reason', 'reason').node : null,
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
      node:
        type === 'shop_expense' ? text('paid_to', 'cashbook-field-paid-to', 'paid_to').node : null,
    },
    {
      key: 'return_by',
      required: false,
      node:
        type === 'personal_expense' ? (
          <DateBox
            name="return_by"
            labelId="cashbook-field-return-by"
            value={v['return_by'] ?? ''}
            onChange={onChange}
            error={shown('return_by')}
          />
        ) : null,
    },
    {
      key: 'taken_by',
      required: false,
      node:
        type === 'personal_expense'
          ? text('taken_by', 'cashbook-field-taken-by', 'taken_by').node
          : null,
    },
    text('narration', 'cashbook-field-narration', 'narration'),
  ];
}

export function ExpenseCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const { l10n } = useLocalization();
  const type = expenseTypeOf(card.action);
  const v = valuesOf(card);
  const readAgain = useReadAgain();
  const root = useStartAt(autoFocusKey);

  const date = dateShown(v['date'] ?? '');
  const amount = (v['amount'] ?? '').trim();
  const partnerId = recordIdOf(v['partner'] ?? '');
  const entryOf = (confirm: boolean): ExpenseEntry => {
    switch (type) {
      case 'shop_expense':
        return {
          type,
          date,
          expense_head_id: recordIdOf(v['head'] ?? ''),
          amount,
          paid_to: textOrNull(v['paid_to']),
          narration: textOrNull(v['narration']),
          confirm_cash_below_zero: confirm,
        };
      case 'personal_expense':
        return {
          type,
          date,
          partner_id: partnerId,
          amount,
          reason: (v['reason'] ?? '').trim(),
          return_by: textOrNull(v['return_by']),
          taken_by: textOrNull(v['taken_by']),
          narration: textOrNull(v['narration']),
          confirm_cash_below_zero: confirm,
        };
      case 'personal_return':
        return {
          type,
          date,
          partner_id: partnerId,
          amount,
          narration: textOrNull(v['narration']),
        };
    }
  };
  const chosen = type === 'shop_expense' ? !isEmpty(v['head']) : partnerId !== null;
  const entry = useStable<ExpenseEntry | null>(chosen ? entryOf(false) : null);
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
      const sent = entryOf(confirmed);
      const origin = assistantOrigin(card.draft_id);
      const saved =
        sent.type === 'shop_expense'
          ? await saveShopExpense(sent, origin)
          : sent.type === 'personal_expense'
            ? await savePersonalExpense(sent, origin)
            : await savePersonalReturn(sent, origin);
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

  const boxes = expenseBoxes(card, onChange, shown);
  const effect = preview?.partner_effect ?? null;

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
                {type === 'shop_expense' ? (
                  <ShareAmounts
                    tight
                    credits={preview.shares}
                    label={l10n.getString('cashbook-shares-title')}
                  />
                ) : preview.partners_locked ? (
                  <PartnerLockedBox />
                ) : effect === null ? null : (
                  <p className="flex flex-wrap items-baseline gap-x-6 gap-y-1 type-body">
                    <span className="flex items-baseline gap-2">
                      <Localized id="cashbook-effect-total-now" />
                      <SignedNum paisa={effect.total_before_paisa} />
                    </span>
                    <span className="flex items-baseline gap-2">
                      <Localized id="cashbook-effect-total-after" />
                      <SignedNum paisa={effect.total_after_paisa} />
                    </span>
                    <span className="flex items-baseline gap-2">
                      <Localized id="cashbook-effect-open-after" />
                      <Num paisa={effect.open_after_paisa} />
                    </span>
                  </p>
                )}
                {type !== 'shop_expense' && preview.others_not_affected ? (
                  <Notice tone="info">
                    <Localized id="cashbook-others-not-affected" />
                  </Notice>
                ) : null}
                <CashLine cash={preview.cash} />
                <CashNote cash={preview.cash} />
              </>
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={error} fieldsShown={EXPENSE_PATHS[type]} />
          </CardPart>
        }
      />
    </div>
  );
}
