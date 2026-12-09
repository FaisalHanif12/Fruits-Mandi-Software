// The small form of ادھار رقم دی and ادھار رقم واپسی inside the entry card (plan 113 Section 13.2, PRD 16.5, FR-16.4).
// The boxes are the screen's own; the effect is the screen's own preview, the save is the screen's own
// `saveMoneyLent` or `saveMoneyLentReturn` with the origin `assistant`. His loans keep the link they have (null link,
// as the screen does when the Owner chose none). Nothing here works out money (CLAUDE.md rule 1).

import { Localized } from '@fluent/react';
import type { ReactNode } from 'react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import { formNavigationProps } from '../../../../shared/keyboard';
import { assistantOrigin } from '../../../../shared/api';
import { saveMoneyLent, saveMoneyLentReturn } from '../../../cashbook';
import type { VoucherEntry } from '../../../vouchers';
import { ChoiceBox, ControlBox, DateBox, MasterBox, MoneyBox, TextBox } from './boxes';
import { dateShown, recordIdOf, textOrNull, valuesOf } from './fields';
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

/** The control of the persons who can borrow (PRD FR-10.4). */
const LENT_CONTROL = '0103';
export const LENT_PATHS = [
  'date',
  'person_account_id',
  'amount',
  'reason',
  'return_by',
  'mode',
  'salary_head_id',
  'narration',
];
const MODES = [
  { value: 'cash', labelId: 'cashbook-mode-cash' },
  { value: 'salary', labelId: 'cashbook-mode-salary' },
] as const;

/** The boxes of ادھار رقم دی and واپسی, for the new card and the edit card. */
export function lentBoxes(
  card: DraftCard,
  onChange: DraftFormProps['onChange'],
  shown: (path: string) => ReactNode,
): BoxSpec[] {
  const lent = card.action === 'money_lent';
  const v = valuesOf(card);
  const salary = !lent && v['mode'] === 'salary';
  return [
    {
      key: 'person',
      required: true,
      node: (
        <ControlBox
          name="person"
          labelId="cashbook-field-person"
          controlCode={LENT_CONTROL}
          // A person in the dead amount can still give money back (PRD FR-10.10).
          includeDead={!lent}
          value={v['person'] ?? ''}
          onChange={onChange}
          error={shown('person_account_id')}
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
      node: lent ? (
        <TextBox
          name="reason"
          labelId="cashbook-field-reason"
          value={v['reason'] ?? ''}
          onChange={onChange}
          error={shown('reason')}
        />
      ) : null,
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
      key: 'return_by',
      required: false,
      node: lent ? (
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
      key: 'mode',
      required: false,
      node: lent ? null : (
        <ChoiceBox
          name="mode"
          labelId="cashbook-field-mode"
          options={MODES}
          value={v['mode'] ?? ''}
          onChange={onChange}
          error={shown('mode')}
        />
      ),
    },
    {
      key: 'salary_head',
      required: false,
      node: salary ? (
        <MasterBox
          name="salary_head"
          labelId="cashbook-field-salary-head"
          scope="expense_head"
          value={v['salary_head'] ?? ''}
          onChange={onChange}
          error={shown('salary_head_id')}
        />
      ) : null,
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

export function LentCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const lent = card.action === 'money_lent';
  const v = valuesOf(card);
  const root = useStartAt(autoFocusKey);
  const salary = !lent && v['mode'] === 'salary';
  const mode: 'cash' | 'salary' = salary ? 'salary' : 'cash';

  const date = dateShown(v['date'] ?? '');
  const person = recordIdOf(v['person'] ?? '');
  const amount = (v['amount'] ?? '').trim();
  const lentOf = (confirm: boolean) => ({
    date,
    person_account_id: person,
    amount,
    reason: (v['reason'] ?? '').trim(),
    return_by: textOrNull(v['return_by']),
    narration: textOrNull(v['narration']),
    confirm_cash_below_zero: confirm,
  });
  const returnOf = () => ({
    date,
    person_account_id: person,
    amount,
    mode,
    salary_head_id: salary ? recordIdOf(v['salary_head'] ?? '') : null,
    narration: textOrNull(v['narration']),
  });
  const entry: VoucherEntry | null =
    person === null
      ? null
      : lent
        ? { type: 'money_lent', ...lentOf(false) }
        : { type: 'money_lent_return', ...returnOf() };
  const { preview, noted, error, shown } = useVoucherCard({
    card,
    onState,
    registerSave,
    entry,
    save: (confirmed) =>
      lent
        ? saveMoneyLent({ link: null, ...lentOf(confirmed) }, assistantOrigin(card.draft_id))
        : saveMoneyLentReturn(returnOf(), assistantOrigin(card.draft_id)),
  });

  const boxes = lentBoxes(card, onChange, shown);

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
            <SaveRefusal error={error} fieldsShown={LENT_PATHS} />
          </CardPart>
        }
      />
    </div>
  );
}
