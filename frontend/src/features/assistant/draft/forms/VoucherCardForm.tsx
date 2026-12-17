// The small form of a وصولی, an ادائیگی and a پیشگی inside the entry card (plan 113 Section 13.2, PRD FR-7.94).
// The boxes are the voucher screen's own (the shared account picker, money, date and text boxes). What the entry
// would do comes from the screen's own preview command, and the save is the screen's own save command with the
// origin `assistant` (plan 113 Section 17). The form builds the entry with the voucher module's own `build`, so the
// card and the screen can never send different things. Nothing here works out money (CLAUDE.md rule 1).

import { Localized } from '@fluent/react';
import type { ReactNode } from 'react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import { formNavigationProps } from '../../../../shared/keyboard';
import { assistantOrigin } from '../../../../shared/api';
import { isPositivePaisa } from '../../../../shared/format';
import { usePreviewQuery } from '../../../../shared/hooks';
import { Balance, CashNote, Notice, Num } from '../../../../shared/ui';
import { previewRefusal, useReadAgain } from '../../../cashbook';
import {
  buildVoucher,
  newVoucherDraft,
  vouchersPreview,
  vouchersSave,
  type VoucherDraft,
  type VoucherEntry,
  type VoucherPreview,
  type VoucherScreenType,
} from '../../../vouchers';
import { fieldError } from '../../../../shared/ui';
import { MasterBox, MoneyBox, DateBox, PartyBox, TextBox, TickBox, useAccountRow } from './boxes';
import { dateShown, isEmpty, isTicked, recordIdOf, valuesOf } from './fields';
import {
  AmountWords,
  Boxes,
  CardPart,
  CashLine,
  SaveRefusal,
  noteWarnings,
  WarningNotes,
  useStartAt,
  type BoxSpec,
} from './parts';
import { EXTRA_CREDIT } from '../model';
import { useYesLine } from './short';
import type { DraftFormProps } from './types';
import { useCardForm, useStable } from './useCardForm';

/** The paths of the fields this form shows, so the notice does not tell a problem twice. */
export const VOUCHER_PATHS = [
  'date',
  'account_id',
  'seller_account_id',
  'amount',
  'collector_staff_id',
  'reason',
  'expected_goods',
  'take_off_balance',
  'narration',
];

/** The code the form gives the warning "more than he owes" (PRD FR-15.5, X3). The words are the form's own. */

function screenTypeOf(action: string): VoucherScreenType {
  return action === 'payment' ? 'payment' : action === 'advance' ? 'advance' : 'receipt';
}

/** The tagged entry the preview takes, from what `build` made. */
function entryOf(built: NonNullable<ReturnType<typeof buildVoucher>>): VoucherEntry {
  switch (built.type) {
    case 'receipt':
      return { type: 'receipt', ...built.input };
    case 'payment':
      return { type: 'payment', ...built.input };
    case 'advance':
      return { type: 'advance', ...built.input };
  }
}

/** The boxes of a وصولی, ادائیگی and پیشگی, for the new card and the edit card, and the party they are about. */
export function useVoucherBoxes(card: DraftCard, onChange: DraftFormProps['onChange']) {
  const type = screenTypeOf(card.action);
  const v = valuesOf(card);
  const row = useAccountRow(v['party'] ?? '');
  const accountType = row?.account_type ?? null;
  const cashLent = (type === 'payment' || type === 'advance') && accountType === 'buyer';
  const boxes = (shown: (path: string) => ReactNode): BoxSpec[] => {
    const partyLabel =
      type === 'payment'
        ? 'vouchers-field-paid-to'
        : type === 'advance'
          ? 'vouchers-field-party'
          : accountType === 'seller'
            ? 'vouchers-field-seller'
            : 'vouchers-field-buyer';
    const scope =
      type === 'advance'
        ? 'seller_buyer'
        : type === 'payment'
          ? 'any'
          : accountType === 'seller'
            ? 'seller'
            : 'buyer';
    return [
      {
        key: 'party',
        required: true,
        node: (
          <PartyBox
            name="party"
            labelId={partyLabel}
            scope={scope}
            value={v['party'] ?? ''}
            onChange={onChange}
            error={shown(type === 'advance' ? 'seller_account_id' : 'account_id')}
            includeDead={type === 'receipt'}
          />
        ),
      },
      {
        key: 'amount',
        required: true,
        node: (
          <MoneyBox
            name="amount"
            labelId="vouchers-field-amount"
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
            labelId="vouchers-field-date"
            value={v['date'] ?? ''}
            onChange={onChange}
            error={shown('date')}
          />
        ),
      },
      {
        key: 'collector',
        required: false,
        node:
          type === 'receipt' ? (
            <MasterBox
              name="collector"
              labelId="vouchers-field-collector"
              scope="collector"
              value={v['collector'] ?? ''}
              onChange={onChange}
              error={shown('collector_staff_id')}
            />
          ) : null,
      },
      {
        key: 'reason',
        required: false,
        node: cashLent ? (
          <TextBox
            name="reason"
            labelId="vouchers-field-reason-lent"
            value={v['reason'] ?? ''}
            onChange={onChange}
            error={shown('reason')}
          />
        ) : null,
      },
      {
        key: 'expected_goods',
        required: false,
        node:
          type === 'advance' && !cashLent ? (
            <TextBox
              name="expected_goods"
              labelId="vouchers-field-expected"
              value={v['expected_goods'] ?? ''}
              onChange={onChange}
              error={shown('expected_goods')}
            />
          ) : null,
      },
      {
        key: 'take_off_balance',
        required: false,
        node:
          type === 'advance' && accountType === 'seller' ? (
            <TickBox
              name="take_off_balance"
              labelId="vouchers-field-take-off"
              checked={isTicked(v['take_off_balance'])}
              onChange={onChange}
            />
          ) : null,
      },
      {
        key: 'narration',
        required: false,
        node: (
          <TextBox
            name="narration"
            labelId="vouchers-field-narration"
            value={v['narration'] ?? ''}
            onChange={onChange}
            error={shown('narration')}
          />
        ),
      },
    ];
  };
  return { type, row, boxes };
}

export function VoucherCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const voucher = useVoucherBoxes(card, onChange);
  const { type, row } = voucher;
  const v = valuesOf(card);
  const readAgain = useReadAgain();
  const root = useStartAt(autoFocusKey);

  const collectorId = recordIdOf(v['collector'] ?? '');
  const draft: VoucherDraft | null =
    row === undefined
      ? null
      : {
          ...newVoucherDraft(type, ''),
          date: dateShown(v['date'] ?? ''),
          account: { id: row.id, code: row.code, name_ur: row.name_ur, name_en: row.name_en },
          accountType: row.account_type,
          from: row.account_type === 'seller' ? 'seller' : 'buyer',
          amount: v['amount'] ?? '',
          collector:
            type === 'receipt' && collectorId !== null
              ? { id: collectorId, name_ur: '', name_en: '' }
              : null,
          reason: v['reason'] ?? '',
          expected_goods: v['expected_goods'] ?? '',
          take_off_balance: isTicked(v['take_off_balance']),
          narration: v['narration'] ?? '',
        };
  const built = draft === null ? null : buildVoucher(draft, false);
  const entry = useStable(built === null ? null : entryOf(built));
  const { query, current, reading } = usePreviewQuery<VoucherEntry, VoucherPreview>(
    ['assistant-draft', 'voucher-preview'],
    entry,
    (asked) => vouchersPreview(asked, null),
  );
  const preview = query.data;

  const extraCredit =
    type === 'receipt' && preview !== undefined && isPositivePaisa(preview.extra_credit_paisa);
  // The form draws "more than he owes" itself, from its own preview, so the backend's note of it is left out.
  const noted = noteWarnings(preview?.warnings, card, ['ERR_RECEIPT_ABOVE_DUES']);
  const warnings = [
    ...noted.map((warning) => warning.code),
    ...(extraCredit ? [EXTRA_CREDIT] : []),
  ];
  const complete = card.fields
    .filter((field) => field.required)
    .every((field) => !isEmpty(field.text));
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    blocked: !current || (preview?.errors.length ?? 0) > 0,
    reading,
    warnings,
    cashNeedsConfirm: preview?.cash.needs_confirm === true,
    save: async (confirmed) => {
      const toSave = draft === null ? null : buildVoucher(draft, confirmed);
      if (toSave === null) throw new Error('The party is not chosen.');
      const saved = await vouchersSave(toSave, assistantOrigin(card.draft_id));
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
  // What the preview and the last save refused shows under its box. A box left empty waits for the first try.
  const problems = previewRefusal(preview?.errors, tried) ?? error;
  const shown = (path: string) => fieldError(problems, path);

  const boxes = voucher.boxes(shown);

  return (
    <div ref={root} {...formNavigationProps} className="flex shrink-0 flex-col gap-2">
      <Boxes
        card={card}
        boxes={boxes}
        between={
          <CardPart titleId="assistant-draft-form-part-effect">
            <VoucherEffect type={type} preview={preview} />
            <WarningNotes warnings={noted} />
            <SaveRefusal error={problems} fieldsShown={VOUCHER_PATHS} />
          </CardPart>
        }
      />
    </div>
  );
}

/** What the backend says the entry does: the party's balance before and after, and cash when it goes below zero. */
function VoucherEffect({
  type,
  preview,
}: {
  type: VoucherScreenType;
  preview: VoucherPreview | undefined;
}) {
  const extraCredit =
    type === 'receipt' && preview !== undefined && isPositivePaisa(preview.extra_credit_paisa);
  const yes = useYesLine(extraCredit);
  if (preview === undefined) {
    return null;
  }
  return (
    <div className="flex flex-col gap-2">
      <p className="flex flex-wrap items-baseline gap-x-6 gap-y-1 type-body">
        <span className="flex items-baseline gap-2">
          <Localized id="vouchers-current-balance" />
          <Balance balance={preview.current_balance} />
        </span>
        <span className="flex items-baseline gap-2">
          <Localized id="vouchers-new-balance" />
          <Balance balance={preview.new_balance} />
        </span>
      </p>
      {extraCredit ? (
        <Notice tone="warn" {...(yes === null ? {} : { action: yes })}>
          <Localized id="assistant-draft-form-extra-credit" />
          &nbsp;
          <Num paisa={preview.extra_credit_paisa} />
        </Notice>
      ) : null}
      <CashLine cash={preview.cash} />
      <CashNote cash={preview.cash} />
    </div>
  );
}
