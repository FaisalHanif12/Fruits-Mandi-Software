// The one box for saving outside the shop hours (PRD FR-21.5, plan 102): the notice "the shop hours are
// over" with the hours, then the reason and the Owner's sign, and "Save with the reason and sign". The
// command client opens it for any save the backend refuses with ERR_OUTSIDE_HOURS, so every entry screen
// has it without its own code. The pass covers that one save; the box starts empty each time (an edit's
// own reason is put in, so it is typed once). F10 saves, Esc goes back with nothing saved.

import { Localized } from '@fluent/react';
import { useEffect, useState } from 'react';
import type { UiError } from '../../bindings/UiError';
import { forgetHeldPass, setAfterHoursPrompt, type AfterHoursRequest } from '../api';
import { ReasonDialog } from './ReasonDialog';
import { useShopTimeText } from './shop-time';

/** The box draws `reason` and `sign`; the backend names them under `after_hours`. */
function boxError(error: UiError | null): UiError | null {
  if (error === null) return null;
  return {
    ...error,
    errors: error.errors.map((item) => ({
      ...item,
      field: item.field?.replace(/^after_hours\./, '') ?? null,
    })),
  };
}

export function AfterHoursBox() {
  const [request, setRequest] = useState<(AfterHoursRequest & { id: number }) | null>(null);
  const [error, setError] = useState<UiError | null>(null);
  const [busy, setBusy] = useState(false);
  const shopTime = useShopTimeText();

  useEffect(() => {
    let current: AfterHoursRequest | null = null;
    let count = 0;
    const remove = setAfterHoursPrompt((next) => {
      // One box at a time: a second save refused while it is open goes back to its screen.
      if (current !== null) {
        next.cancel();
        return;
      }
      count += 1;
      const mine: AfterHoursRequest = {
        ...next,
        submit: async (pass) => {
          const problem = await next.submit(pass);
          if (problem === null) current = null;
          return problem;
        },
        cancel: () => {
          current = null;
          next.cancel();
        },
      };
      current = mine;
      setError(null);
      setBusy(false);
      setRequest({ ...mine, id: count });
    });
    return () => {
      remove();
      forgetHeldPass();
      current?.cancel();
    };
  }, []);

  const confirm = (reason: string, sign: string) => {
    if (request === null || busy) return;
    setBusy(true);
    setError(null);
    void request.submit({ reason, sign }).then((problem) => {
      setBusy(false);
      if (problem === null) setRequest(null);
      else setError(problem);
    });
  };

  return (
    <ReasonDialog
      key={request?.id ?? 0}
      open={request !== null}
      onOpenChange={(open) => {
        if (open || request === null || busy) return;
        request.cancel();
        setRequest(null);
      }}
      title={
        request === null ? null : (
          <Localized
            id="common-after-hours-title"
            vars={{ opening: shopTime(request.opening), closing: shopTime(request.closing) }}
          >
            <span />
          </Localized>
        )
      }
      description={<Localized id="common-after-hours-text" />}
      reasonLabel={<Localized id="common-after-hours-reason" />}
      signLabel={<Localized id="edit-fix-sign-label" />}
      confirmLabel={<Localized id="common-after-hours-confirm" />}
      confirmVariant="primary"
      initialReason={request?.reason ?? ''}
      error={boxError(error)}
      busy={busy}
      saveKey
      onConfirm={(reason, sign) => {
        confirm(reason, sign ?? '');
      }}
    />
  );
}
