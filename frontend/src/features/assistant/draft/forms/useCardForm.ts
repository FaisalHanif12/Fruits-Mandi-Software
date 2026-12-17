// What every small form does the same way (plan 113 T3, Code Standards G6): tell the shell whether the card is ready,
// register the save, keep one save at a time (rule W13), and keep what the backend refused in the last save so the form
// can show it under its box. The form passes what its own preview found; this works nothing out.

import { useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import type { UiError } from '../../../../bindings/UiError';
import { uiErrorOf } from '../../../../shared/api';
import { useLatest } from '../../../../shared/hooks';
import { AMOUNT_WARNINGS } from '../model';
import { CardOf } from './card-of';
import { useShort } from './short';
import { DraftNotSaved, type DraftFormState, type DraftSaved, type DraftSaveFn } from './types';

interface CardFormOptions {
  onState: (state: DraftFormState) => void;
  registerSave: (save: DraftSaveFn | null) => void;
  /** Every compulsory box is filled. */
  complete: boolean;
  /** The preview found an error, or is not yet the answer for what is typed now. */
  blocked: boolean;
  /** The codes of the preview's warnings. */
  warnings: readonly string[];
  /** The preview says cash in hand would go below zero (PRD FR-6.7). */
  cashNeedsConfirm: boolean;
  /** Saves with the screen's own command. */
  save: (confirmed: boolean) => Promise<DraftSaved>;
  /** The preview, or another check the save depends on, is still being read. */
  reading?: boolean;
  /** The Fluent id of what only this form knows is missing, or null. */
  needs?: string | null;
}

export function useCardForm(options: CardFormOptions) {
  const { complete, blocked, warnings, cashNeedsConfirm, reading = false, needs = null } = options;
  const of = useContext(CardOf);
  const [error, setError] = useState<UiError | null>(null);
  const [tried, setTried] = useState(false);
  const [saving, setSaving] = useState(false);
  const running = useRef<Promise<DraftSaved> | null>(null);
  const latestSave = useLatest(options.save);
  const latestState = useLatest(options.onState);
  const latestRegister = useLatest(options.registerSave);

  const state = useMemo<DraftFormState>(
    () => ({
      ready: complete && !blocked,
      warnings: [...warnings],
      needsConfirm: warnings.length > 0 || cashNeedsConfirm,
      onlyAboutAmount: !cashNeedsConfirm && warnings.every((code) => AMOUNT_WARNINGS.has(code)),
      saving,
      ...(reading ? { reading } : {}),
      ...(of === undefined ? {} : { of }),
      ...(needs === null ? {} : { needs }),
    }),
    [complete, blocked, warnings, cashNeedsConfirm, saving, reading, of, needs],
  );
  const latestStateValue = useLatest(state);
  // The shell is told when the content of the state changes, not on every drawing of the form.
  const stateKey = JSON.stringify(state);
  useEffect(() => {
    latestState()(latestStateValue());
  }, [stateKey, latestState, latestStateValue]);

  const run = useCallback<DraftSaveFn>(
    ({ confirmed }) => {
      // A second press while a save is on its way gets that same save, so one draft never saves twice.
      if (running.current !== null) return running.current;
      setTried(true);
      setError(null);
      setSaving(true);
      const started = latestSave()(confirmed)
        .catch((failure: unknown) => {
          // The Owner's own "go back" is no refusal: nothing is shown (types.ts).
          if (!(failure instanceof DraftNotSaved)) setError(uiErrorOf(failure));
          throw failure;
        })
        .finally(() => {
          running.current = null;
          setSaving(false);
        });
      running.current = started;
      return started;
    },
    [latestSave],
  );
  useEffect(() => {
    latestRegister()(run);
    return () => {
      latestRegister()(null);
    };
  }, [run, latestRegister]);

  // The short mode draws no box to wait for a first try, so once nothing is missing the screen's own refusals show.
  const short = useShort();
  return { error, tried: tried || (short !== null && complete), saving };
}

/**
 * The same value while its content does not change, so a preview that is asked with it is not asked again for every
 * drawing of the form (the preview compares its input by identity, `usePreviewQuery`).
 */
export function useStable<T>(value: T): T {
  const [held, setHeld] = useState(value);
  if (JSON.stringify(held) !== JSON.stringify(value)) setHeld(value);
  return JSON.stringify(held) === JSON.stringify(value) ? held : value;
}
