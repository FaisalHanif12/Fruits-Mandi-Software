// A stand-in for the small forms of the entry card (plan 113 T3), so the tests of the card's SHELL do not
// depend on any one form. It has what every form has: a box bound to `card.fields` (the amount), a state it
// reports (ready, warnings, the need of a yes), and a save it registers. The test says what it reports and
// reads what it was asked to save.

import { Localized } from '@fluent/react';
import { useEffect } from 'react';
import type { DraftFormProps, DraftSaved } from '../../src/features/assistant/draft/forms/types';
import { money } from './accounts';

export const SAVED: DraftSaved = {
  entityId: 14,
  number: 14,
  code: null,
  action: 'receipt',
  balanceAfter: { amount_paisa: money(2120), side: 'cr' },
  cashAfter: money(63484),
};

/** What the fake form reports and what it was asked to save; the test resets it. */
export const fakeForm = {
  needsConfirm: false,
  warnings: [] as string[],
  saves: [] as boolean[],
  failNext: false,
};

export function resetFakeForm(): void {
  fakeForm.needsConfirm = false;
  fakeForm.warnings = [];
  fakeForm.saves = [];
  fakeForm.failNext = false;
}

export function FakeForm({ card, onChange, onState, registerSave }: DraftFormProps) {
  const amount = card.fields.find((field) => field.key === 'amount')?.text ?? '';
  const party = card.fields.find((field) => field.key === 'party')?.text ?? '';
  useEffect(() => {
    onState({
      ready: amount !== '' && party !== '',
      warnings: fakeForm.warnings,
      needsConfirm: fakeForm.needsConfirm,
      saving: false,
    });
  });
  useEffect(() => {
    registerSave(({ confirmed }) => {
      fakeForm.saves.push(confirmed);
      if (fakeForm.failNext) {
        fakeForm.failNext = false;
        return Promise.reject(new Error('refused'));
      }
      return Promise.resolve(SAVED);
    });
    return () => {
      registerSave(null);
    };
  }, [registerSave]);
  return (
    <div>
      <p data-testid="fake-party">{party}</p>
      <label>
        <Localized id="vouchers-field-amount">
          <span />
        </Localized>
        <input
          value={amount}
          onChange={(event) => {
            onChange('amount', event.target.value);
          }}
        />
      </label>
    </div>
  );
}
