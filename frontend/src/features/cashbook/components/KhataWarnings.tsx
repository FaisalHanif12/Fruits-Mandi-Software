// The warnings of a khata payment (PRD FR-16.15, FR-15.7, plan 101): paying more than the khata owes
// is a warning, and the save is still allowed. Its words speak of the khata; every other warning has
// the app's own words. The figures are the backend's, written by the shared formatter.

import { Localized } from '@fluent/react';
import type { FieldError } from '../../../bindings/FieldError';
import { messageVars } from '../../../shared/api';
import { useGrouping } from '../../../shared/format';
import { ErrorMessage, Notice } from '../../../shared/ui';

export function KhataWarnings({ warnings }: { warnings: readonly FieldError[] }) {
  const grouping = useGrouping();
  return (
    <>
      {warnings.map((warning, index) => (
        <Notice key={`${warning.code}-${String(index)}`} tone="warn">
          {warning.code === 'ERR_PAYMENT_ABOVE_PAYABLE' ? (
            <Localized id="cashbook-khata-above" vars={messageVars(warning.values, grouping)}>
              <span />
            </Localized>
          ) : (
            <ErrorMessage item={warning}>
              <span />
            </ErrorMessage>
          )}
        </Notice>
      ))}
    </>
  );
}
