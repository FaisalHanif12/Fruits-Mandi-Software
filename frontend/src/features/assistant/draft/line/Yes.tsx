// "ہاں، پھر بھی" (plan 114 Section 5.4, PRD FR-7.99): the Owner's own yes to the books' warnings, on the line of the
// warning. An entry with a warning is saved only after it. Once said, the line shows it, and any change of the entry
// takes it back (`isConfirmed`).

import { Localized } from '@fluent/react';
import { Check } from 'lucide-react';
import { Button, StatusChip } from '../../../../shared/ui';

export function Yes({ given, onYes }: { given: boolean; onYes: () => void }) {
  if (given) {
    return (
      <StatusChip tone="primary" icon={Check}>
        <Localized id="assistant-line-yes-given" />
      </StatusChip>
    );
  }
  return (
    <span data-yes="">
      <Button variant="secondary" onClick={onYes}>
        <Localized id="assistant-line-yes" />
      </Button>
    </span>
  );
}
