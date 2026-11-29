// The day's entries by type (PRD FR-19.18): one chip for each type that has entries, with how many
// and what they come to, and "All" first. Pointing at a chip of several kinds says how many of each
// ("Shop Expense 1, Personal Drawing 1"). A click (or Enter) keeps only that type in the list; "All"
// brings every type back. The counts and totals are the backend's over the whole filter. One row of
// toggle buttons: ← and → move between them in the reading direction, Home and End jump to the ends.

import { Localized, useLocalization } from '@fluent/react';
import { useMemo, type KeyboardEvent, type ReactNode } from 'react';
import { elementDirection, readingStep } from '../../../shared/keyboard';
import { Num } from '../../../shared/ui';
import { entryMessageId, typeMessageId } from '../kinds';
import type { RoznamchaType, RoznamchaTypeTotal } from '../types';

const CHIP =
  'type-control inline-flex h-control-compact shrink-0 items-center gap-2 whitespace-nowrap rounded-full border px-3 transition-calm';

interface ChipProps {
  pressed: boolean;
  onClick: () => void;
  /** What the type holds, as a tip. */
  tip?: string | undefined;
  children: ReactNode;
}

function Chip({ pressed, onClick, tip, children }: ChipProps) {
  return (
    <button
      type="button"
      aria-pressed={pressed}
      data-chip=""
      title={tip}
      onClick={onClick}
      className={`${CHIP} ${
        pressed
          ? 'border-primary bg-primary text-on-primary'
          : 'border-border-control bg-surface text-ink hover:bg-primary-soft'
      }`}
    >
      {children}
    </button>
  );
}

/** ← and → move along the chips the way the text reads; Home and End jump to the first and last. */
function moveAlong(event: KeyboardEvent<HTMLDivElement>) {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  const chips = Array.from(event.currentTarget.querySelectorAll<HTMLElement>('[data-chip]'));
  const current = chips.findIndex((chip) => chip === event.target);
  if (current === -1) return;
  const step = readingStep(event.key, elementDirection(event.currentTarget));
  let to: number | null = null;
  if (step === 'toEnd') to = Math.min(current + 1, chips.length - 1);
  else if (step === 'toStart') to = Math.max(current - 1, 0);
  else if (event.key === 'Home') to = 0;
  else if (event.key === 'End') to = chips.length - 1;
  if (to === null) return;
  event.preventDefault();
  chips[to]?.focus();
}

interface TypeChipsProps {
  /** The types with entries, in the order they stand. */
  types: readonly RoznamchaTypeTotal[];
  /** The chosen type, or null for every type. */
  chosen: RoznamchaType | null;
  onChoose: (type: RoznamchaType | null) => void;
}

export function TypeChips({ types, chosen, onChoose }: TypeChipsProps) {
  const { l10n } = useLocalization();
  // A chosen type that has no entry any more keeps its chip, so it can be switched off.
  const shown = useMemo(
    () =>
      chosen === null || types.some((type) => type.entry_type === chosen)
        ? types.map((type) => type.entry_type)
        : [...types.map((type) => type.entry_type), chosen],
    [types, chosen],
  );
  const byType = new Map(types.map((type) => [type.entry_type, type]));
  const tipOf = (total: RoznamchaTypeTotal | undefined): string | undefined =>
    total === undefined || total.kinds.length < 2
      ? undefined
      : total.kinds
          .map((one) => `${l10n.getString(entryMessageId(one.kind))} ${String(one.count)}`)
          .join(`${l10n.getString('roznamcha-name-comma')} `);
  return (
    <div
      role="group"
      aria-label={l10n.getString('roznamcha-types-label')}
      onKeyDown={moveAlong}
      className="flex shrink-0 flex-wrap items-center gap-2"
    >
      <Chip
        pressed={chosen === null}
        onClick={() => {
          onChoose(null);
        }}
      >
        <Localized id="roznamcha-types-all" />
      </Chip>
      {shown.map((type) => {
        const total = byType.get(type);
        return (
          <Chip
            key={type}
            pressed={chosen === type}
            tip={tipOf(total)}
            onClick={() => {
              onChoose(chosen === type ? null : type);
            }}
          >
            <Localized id={typeMessageId(type)} />
            {total === undefined ? null : (
              <>
                <Num inherit>{String(total.count)}</Num>
                {/* A thin rule between how many and how much. */}
                <span
                  aria-hidden="true"
                  className="self-stretch border-s border-current opacity-40"
                />
                <Num inherit paisa={total.total_paisa} />
              </>
            )}
          </Chip>
        );
      })}
    </div>
  );
}
