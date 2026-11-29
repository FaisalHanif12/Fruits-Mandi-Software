// What a copy that waits for the cloud says in its row (plan 104): its tries and why, and under them
// "Try again", which sends the waiting copies now instead of at the next turn. A damaged file has no
// button, because it cannot be sent.

import { Localized } from '@fluent/react';
import { RotateCw } from 'lucide-react';
import { Button, ScriptText } from '../../../shared/ui';

interface WaitingCellProps {
  /** "3 tries · No internet", already in words. */
  text: string;
  /** Null for a damaged file. */
  onRetry: (() => void) | null;
}

export function WaitingCell({ text, onRetry }: WaitingCellProps) {
  return (
    <span className="flex flex-col items-start gap-1 py-1">
      <ScriptText>{text}</ScriptText>
      {/* The button's words stay on one line. */}
      {onRetry === null ? null : (
        <span className="whitespace-nowrap">
          <Button small onClick={onRetry}>
            <RotateCw aria-hidden="true" className="size-icon-sm" />
            <Localized id="backup-retry" />
          </Button>
        </span>
      )}
    </span>
  );
}
