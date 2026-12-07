// What the card says after the save (plan 113 S9, PRD FR-7.97): the entry's number (or a new account's code),
// the party's new balance and cash in hand after it, all from the backend's save. "Another one" closes the
// card so the Owner can ask for the next. Every figure is the backend's (CLAUDE.md rule 1).

import { Localized } from '@fluent/react';
import { Balance, Button, Notice, Num, RUNNING_NUMBER } from '../../../shared/ui';
import type { DraftSaved } from './forms/types';

interface DraftSavedLineProps {
  saved: DraftSaved;
  /** The name of the kind of entry, already in the app language ("وصولی"). */
  kind: string;
  onAnother: () => void;
}

export function DraftSavedLine({ saved, kind, onAnother }: DraftSavedLineProps) {
  return (
    <div className="flex flex-col gap-3">
      <Notice tone="info">
        {saved.number !== null ? (
          <Localized
            id="assistant-draft-saved"
            vars={{ kind, number: String(saved.number) }}
            elems={RUNNING_NUMBER}
          >
            <span />
          </Localized>
        ) : (
          <Localized
            id="assistant-draft-saved-code"
            vars={{ code: saved.code ?? '' }}
            elems={RUNNING_NUMBER}
          >
            <span />
          </Localized>
        )}
      </Notice>
      {saved.balanceAfter === null && saved.cashAfter === null ? null : (
        <p className="flex flex-wrap items-baseline gap-x-6 gap-y-1 type-body">
          {saved.balanceAfter === null ? null : (
            <span className="flex items-baseline gap-2">
              <Localized id="assistant-draft-saved-balance" />
              <Balance balance={saved.balanceAfter} />
            </span>
          )}
          {saved.cashAfter === null ? null : (
            <span className="flex items-baseline gap-2">
              <Localized id="assistant-draft-saved-cash" />
              <Num paisa={saved.cashAfter} />
            </span>
          )}
        </p>
      )}
      <div className="flex justify-end">
        <Button onClick={onAnother}>
          <Localized id="assistant-draft-another" />
        </Button>
      </div>
    </div>
  );
}
