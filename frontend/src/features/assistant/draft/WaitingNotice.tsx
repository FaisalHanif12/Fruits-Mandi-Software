// "The first entry is not saved yet. Leave it?" (plan 113 Section 6). It stands above the first card or list, which
// stays on screen so the Owner sees what he would leave. "واپس" keeps it and ends the waiting draft; "چھوڑیں" ends the
// first (finding 12).

import { Localized } from '@fluent/react';
import { Button, Notice } from '../../../shared/ui';
import { keepFirst, leaveFirst, useDraftWaiting, useFirstUnsaved } from './open-draft';

export function WaitingNotice() {
  const waiting = useDraftWaiting();
  const unsaved = useFirstUnsaved();
  if (!waiting) return null;
  // Everything of the first one is saved by now: nothing is left to lose, so the waiting one is simply offered.
  if (!unsaved) {
    return (
      <div className="w-full max-w-dialog shrink-0 rounded-3 bg-surface shadow-overlay">
        <Notice
          tone="info"
          action={
            <Button onClick={leaveFirst}>
              <Localized id="assistant-draft-waiting-open" />
            </Button>
          }
        >
          <Localized id="assistant-draft-waiting-next">
            <span />
          </Localized>
        </Notice>
      </div>
    );
  }
  return (
    <div className="w-full max-w-dialog shrink-0 rounded-3 bg-surface shadow-overlay">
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
