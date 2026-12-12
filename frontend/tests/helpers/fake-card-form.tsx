// A stand-in for the small forms of the entry card (plan 113 T3), so the tests of the card's SHELL do not
// depend on any one form. It has what every form has in the short mode (plan 114): what the entry does, a warning
// line with the Owner's yes, a state it reports (ready, warnings, the need of a yes), and a save it registers. The test says what it reports and
// reads what it was asked to save.

import { useEffect } from 'react';
import { useYesLine } from '../../src/features/assistant/draft/forms/short';
import type { DraftFormProps, DraftSaved } from '../../src/features/assistant/draft/forms/types';
import { Notice } from '../../src/shared/ui';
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
  onlyAboutAmount: false,
  saves: [] as boolean[],
  failNext: false,
};

export function resetFakeForm(): void {
  fakeForm.needsConfirm = false;
  fakeForm.warnings = [];
  fakeForm.onlyAboutAmount = false;
  fakeForm.saves = [];
  fakeForm.failNext = false;
}

export function FakeForm({ card, onState, registerSave }: DraftFormProps) {
  const amount = card.fields.find((field) => field.key === 'amount')?.text ?? '';
  const party = card.fields.find((field) => field.key === 'party')?.text ?? '';
  // A warning line the form draws itself, with the "ہاں، پھر بھی" button of the short mode, as the real forms do.
  const yes = useYesLine(fakeForm.warnings.length > 0);
  useEffect(() => {
    onState({
      ready: amount !== '' && party !== '',
      warnings: fakeForm.warnings,
      needsConfirm: fakeForm.needsConfirm,
      onlyAboutAmount: fakeForm.onlyAboutAmount,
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
  // The short mode draws no box: only the effect and the warning (plan 114 Section 5).
  return (
    <div>
      <p data-testid="fake-party">{party}</p>
      <p data-testid="fake-effect">{amount}</p>
      {fakeForm.warnings.length === 0 ? null : (
        <Notice tone="warn" {...(yes === null ? {} : { action: yes })}>
          <span data-testid="fake-warning">{fakeForm.warnings.join(' ')}</span>
        </Notice>
      )}
    </div>
  );
}
