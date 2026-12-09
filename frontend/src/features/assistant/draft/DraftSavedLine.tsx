// What the card says after the save (plan 113 S9, PRD FR-7.97): the entry's number (or a new account's code),
// the party's new balance and cash in hand after it, all from the backend's save. "Another one" closes the
// card so the Owner can ask for the next. A saved change says it is a change. Every figure is the backend's
// (CLAUDE.md rule 1).

import { Localized, useLocalization } from '@fluent/react';
import { Balance, Button, Notice, Num, RUNNING_NUMBER } from '../../../shared/ui';
import type { DraftSaved } from './forms/types';
import { savedTitleIdOf } from './model';

interface DraftSavedLineProps {
  saved: DraftSaved;
  onAnother: () => void;
}

export function DraftSavedLine({ saved, onAnother }: DraftSavedLineProps) {
  const { l10n } = useLocalization();
  return (
    <div className="flex flex-col gap-3">
      <Notice tone="info">
        {/* One sentence for each kind of entry, with the right Urdu gender, is in the Fluent file (NFR-URD-6). */}
        {saved.edited === true ? (
          <Localized
            id="assistant-draft-edit-saved"
            vars={{
              kind: l10n.getString(savedTitleIdOf(saved.action)),
              number: saved.number === null ? (saved.code ?? '') : String(saved.number),
            }}
          >
            <span />
          </Localized>
        ) : (
          <Localized
            id="assistant-draft-saved"
            vars={{
              action: saved.action,
              number: saved.number === null ? '' : String(saved.number),
              code: saved.code ?? '',
            }}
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
