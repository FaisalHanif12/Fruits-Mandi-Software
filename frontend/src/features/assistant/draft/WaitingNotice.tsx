// "The first entry is not saved yet. Leave it?" (plan 113 Section 6). It stands above the first card or list, which
// stays on screen so the Owner sees what he would leave. "واپس" keeps it and ends the waiting draft; "چھوڑیں" ends the
// first (finding 12).

import { Localized } from '@fluent/react';
import { Button, Notice } from '../../../shared/ui';
import { keepFirst, leaveFirst, useDraftWaiting } from './open-draft';

export function WaitingNotice() {
  const waiting = useDraftWaiting();
  if (!waiting) return null;
  return (
    <div className="shrink-0 border-t border-border bg-surface px-4 py-3">
      <Notice
        tone="warn"
        action={
          <span className="flex gap-2">
            <Button onClick={leaveFirst}>
              <Localized id="assistant-draft-waiting-yes" />
            </Button>
            <Button variant="secondary" onClick={keepFirst}>
              <Localized id="assistant-draft-waiting-no" />
            </Button>
          </span>
        }
      >
        <Localized id="assistant-draft-waiting">
          <span />
        </Localized>
      </Notice>
    </div>
  );
}
