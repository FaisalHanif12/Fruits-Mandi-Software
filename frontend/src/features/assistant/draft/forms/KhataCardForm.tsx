// The small form of الگ کھاتہ رقم دی and رقم آئی inside the entry card (plan 113 Section 13.2, PRD 16.6, FR-16.6), and of
// the ادائیگی of a payable khata (کرایہ, مزدوری, منشیانہ, کرایہ سٹور, FR-16.15). A separate khata is chosen with the
// screen's own control picker; a payable khata from the four the backend lists, each with what it owes. The effect is the
// screen's own preview, the save is the screen's own save command with the origin `assistant`. Nothing here works out
// money (CLAUDE.md rule 1).

import { Localized } from '@fluent/react';
import { useQuery } from '@tanstack/react-query';
import type { ReactNode } from 'react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import { formNavigationProps } from '../../../../shared/keyboard';
import { assistantOrigin } from '../../../../shared/api';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { Balance, Field, Select } from '../../../../shared/ui';
import { saveKhataIn, saveKhataOut, vouchersPayableKhatas } from '../../../cashbook';
import { vouchersSave, type VoucherEntry } from '../../../vouchers';
import { ControlBox, DateBox, MoneyBox, TextBox } from './boxes';
import { dateShown, recordIdOf, recordKey, textOrNull, valuesOf } from './fields';
import {
  AmountWords,
  BalanceEffect,
  Boxes,
  CardPart,
  SaveRefusal,
  WarningNotes,
  useStartAt,
  type BoxSpec,
} from './parts';
import type { DraftFormProps } from './types';
import { useVoucherCard } from './useVoucherCard';

/** The control of the separate khatas (PRD FR-10.4, 16.6). */
const KHATA_CONTROL = '0305';
export const KHATA_PATHS = [
  'date',
  'khata_account_id',
  'account_id',
  'amount',
  'reason',
  'narration',
];

/** The boxes of الگ کھاتہ رقم دی and آئی, for the new card and the edit card. */
export function khataBoxes(
  card: DraftCard,
  onChange: DraftFormProps['onChange'],
  shown: (path: string) => ReactNode,
): BoxSpec[] {
  const v = valuesOf(card);
  return [
    {
      key: 'khata',
      required: true,
      node: (
        <ControlBox
          name="khata"
          labelId="cashbook-field-khata"
          controlCode={KHATA_CONTROL}
          value={v['khata'] ?? ''}
          onChange={onChange}
          error={shown('khata_account_id')}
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
      node: (
        <TextBox
          name="reason"
          labelId="cashbook-field-reason"
          value={v['reason'] ?? ''}
          onChange={onChange}
          error={shown('reason')}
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

export function KhataCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const out = card.action === 'khata_out';
  const v = valuesOf(card);
  const root = useStartAt(autoFocusKey);
  const input = (confirm: boolean) => ({
    date: dateShown(v['date'] ?? ''),
    khata_account_id: recordIdOf(v['khata'] ?? ''),
    amount: (v['amount'] ?? '').trim(),
    reason: (v['reason'] ?? '').trim(),
    narration: textOrNull(v['narration']),
    confirm_cash_below_zero: confirm,
  });
  const { preview, noted, error, shown } = useVoucherCard({
    card,
    onState,
    registerSave,
    entry:
      input(false).khata_account_id === null
        ? null
        : { type: out ? 'khata_out' : 'khata_in', ...input(false) },
    save: (confirmed) =>
      out
        ? saveKhataOut(input(confirmed), assistantOrigin(card.draft_id))
        : saveKhataIn(input(confirmed), assistantOrigin(card.draft_id)),
  });
  const boxes = khataBoxes(card, onChange, shown);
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
              <BalanceEffect
                now={preview.current_balance}
                after={preview.new_balance}
                cash={preview.cash}
              />
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={error} fieldsShown={KHATA_PATHS} />
          </CardPart>
        }
      />
    </div>
  );
}

/** The boxes of a payable khata's ادائیگی, for the new card and the edit card. The four khatas are read once. */
export function usePayableKhataBoxes(card: DraftCard, onChange: DraftFormProps['onChange']) {
  const language = useLanguage();
  const v = valuesOf(card);
  const chosen = recordIdOf(v['khata'] ?? '') !== null;
  const khatas = useQuery({
    queryKey: ['assistant-draft', 'payable-khatas'],
    queryFn: () => vouchersPayableKhatas(''),
  });
  const boxes = (shown: (path: string) => ReactNode): BoxSpec[] => {
    return [
      {
        key: 'khata',
        required: true,
        node: (
          <div data-box="khata" className="min-w-0">
            <Field
              label={<Localized id="assistant-draft-form-payable-khata" />}
              error={shown('account_id')}
            >
              {(props) => (
                <Select
                  {...props}
                  readOnly={props.readOnly === true || khatas.isPending}
                  value={chosen ? String(recordIdOf(v['khata'] ?? '')) : undefined}
                  onChange={(picked) => {
                    onChange('khata', recordKey('a', Number(picked)));
                  }}
                  options={(khatas.data?.rows ?? []).map((row) => ({
                    value: String(row.account_id),
                    label: (
                      <span className="flex items-baseline gap-2">
                        {displayName(row, language)}
                        <Balance balance={row.owes} />
                      </span>
                    ),
                  }))}
                />
              )}
            </Field>
          </div>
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
  };
  return { boxes, chosen };
}

/** The four payable khatas, each with what it owes (PRD FR-16.15): the box offers them, never a free search. */
export function PayableKhataCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const v = valuesOf(card);
  const root = useStartAt(autoFocusKey);
  const input = (confirm: boolean) => ({
    date: dateShown(v['date'] ?? ''),
    account_id: recordIdOf(v['khata'] ?? '') ?? 0,
    amount: (v['amount'] ?? '').trim(),
    reason: '',
    narration: (v['narration'] ?? '').trim(),
    confirm_cash_below_zero: confirm,
  });
  const payable = usePayableKhataBoxes(card, onChange);
  const { chosen } = payable;
  const entry: VoucherEntry | null = chosen ? { type: 'payment', ...input(false) } : null;
  const { preview, noted, error, shown } = useVoucherCard({
    card,
    onState,
    registerSave,
    entry,
    save: (confirmed) =>
      vouchersSave({ type: 'payment', input: input(confirmed) }, assistantOrigin(card.draft_id)),
  });
  const boxes = payable.boxes(shown);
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
              <BalanceEffect
                now={preview.current_balance}
                after={preview.new_balance}
                words="khata"
                cash={preview.cash}
              />
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={error} fieldsShown={KHATA_PATHS} />
          </CardPart>
        }
      />
    </div>
  );
}
