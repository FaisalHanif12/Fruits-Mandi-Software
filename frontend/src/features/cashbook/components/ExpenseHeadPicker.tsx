// The خرچہ مد box of دکان خرچہ (PRD 16.2, FR-16.15, plan 101): the shared picker over the expense
// heads, then the four payable khatas, each with what it owes (the backend's balance and side) and an
// "ادائیگی" mark, so a khata is never taken for an expense head. A missing head is added from the list
// (FR-7.69); a khata is never added here, they are the shop's own accounts. With `withKhatas` false (a
// saved shop expense open for edit) the box offers the heads only: a saved entry never changes kind.

import { Localized } from '@fluent/react';
import { useMemo } from 'react';
import type { PayableKhata } from '../../../bindings/PayableKhata';
import { findMaster } from '../../../shared/search';
import {
  Balance,
  PickerBase,
  useAddRecord,
  type FieldControlProps,
  type PickerValue,
} from '../../../shared/ui';
import { expensePayeeSource, khataValue, type PayeeHit } from '../expense-payee';

interface ExpenseHeadPickerProps extends FieldControlProps {
  head: PickerValue | null;
  khata: PayableKhata | null;
  /** An expense head (or nothing) was chosen, or a payable khata. */
  onChange: (choice: { head: PayeeHit | null } | { khata: PayableKhata }) => void;
  withKhatas: boolean;
}

export function ExpenseHeadPicker({
  head,
  khata,
  onChange,
  withKhatas,
  ...field
}: ExpenseHeadPickerProps) {
  const source = useMemo(() => expensePayeeSource(withKhatas), [withKhatas]);
  const addRecord = useAddRecord();
  return (
    <PickerBase<PayeeHit>
      {...field}
      source={source}
      value={khata === null ? head : khataValue(khata)}
      onChange={(hit) => {
        onChange(hit?.khata === undefined ? { head: hit } : { khata: hit.khata });
      }}
      addNoun="expense-head"
      onAddRecord={
        addRecord === null
          ? undefined
          : (text, done) => {
              addRecord({
                kind: 'expense_head',
                text,
                onClosed: (added) => {
                  if (added === null) {
                    done(null);
                    return;
                  }
                  findMaster('expense_head', added.id).then(done, () => {
                    done(null);
                  });
                },
              });
            }
      }
      renderMark={(hit) =>
        hit.khata === undefined ? null : (
          <Localized id="cashbook-khata-mark">
            <span className="type-chip rounded-1 bg-surface-sunken px-2 text-ink-muted" />
          </Localized>
        )
      }
      renderEnd={(hit) => (hit.khata === undefined ? null : <Balance balance={hit.khata.owes} />)}
    />
  );
}
