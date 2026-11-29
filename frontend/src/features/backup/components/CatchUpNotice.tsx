// While the app makes the copy of an earlier day before today's first save (PRD FR-20.3, plan 104), a
// save waits a few seconds and then goes on by itself. This notice says why, over any screen, without
// taking the keys. The backend sends `backup-catch-up` with `running`, then `done` or `failed`; when the
// copy could not be made, the save still goes on and a message says the copy is tried again.

import { Localized } from '@fluent/react';
import { CloudUpload } from 'lucide-react';
import { useEffect, useState } from 'react';
import { listenEvent } from '../../../shared/api';
import { showToast } from '../../../shared/ui';
import { useBackupStatus } from '../hooks';

export const CATCH_UP_EVENT = 'backup-catch-up';

type Phase = 'running' | 'done' | 'failed';

function phaseOf(payload: unknown): Phase | null {
  if (typeof payload !== 'object' || payload === null || !('phase' in payload)) return null;
  const { phase } = payload;
  return phase === 'running' || phase === 'done' || phase === 'failed' ? phase : null;
}

export function CatchUpNotice() {
  const [phase, setPhase] = useState<Phase | null>(null);
  // The state also says it, for a catch-up that began before this screen was listening.
  const status = useBackupStatus();
  useEffect(() => {
    let stop: (() => void) | null = null;
    let gone = false;
    void listenEvent(CATCH_UP_EVENT, (payload) => {
      const next = phaseOf(payload);
      if (next === null) return;
      setPhase(next);
      if (next === 'failed') showToast('error', <Localized id="backup-catch-up-failed" />);
    }).then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, []);

  const running = phase === 'running' || (phase === null && status.data?.catch_up_running === true);
  if (!running) return null;
  return (
    <div className="pointer-events-none fixed inset-x-0 bottom-statusbar z-30 flex justify-center px-4 pb-3">
      <div
        role="status"
        data-catch-up=""
        className="flex items-center gap-3 rounded-2 border border-border bg-surface px-4 py-2 text-ink shadow-overlay"
      >
        <CloudUpload aria-hidden="true" className="size-icon-md shrink-0 text-primary" />
        <span className="flex flex-col">
          <Localized id="backup-catch-up">
            <span className="type-label" />
          </Localized>
          <Localized id="backup-catch-up-help">
            <span className="type-body text-ink-muted" />
          </Localized>
        </span>
      </div>
    </div>
  );
}
