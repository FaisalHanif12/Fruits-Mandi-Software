// Test helper for the small forms of the entry card (plan 113 T3). `CardShell` stands in for the card shell that
// `frontend` builds: it holds the card, applies each `onChange` to it, keeps the state the form reports, registers the
// save, and presses it on F10 (the shell owns that key). Everything else is the form itself.

import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { useEffect, useRef, useState, type ComponentType } from 'react';
import { vi } from 'vitest';
import type { DraftAction } from '../../src/bindings/DraftAction';
import type { DraftCard } from '../../src/bindings/DraftCard';
import * as formsApi from '../../src/features/assistant/draft/forms/api';
import type {
  DraftFormProps,
  DraftFormState,
  DraftSaved,
  DraftSaveFn,
} from '../../src/features/assistant/draft/forms';
import { SHORTCUTS, useShortcut } from '../../src/shared/keyboard';

/** The part (ضروری, اختیاری, اثر) a box or a heading sits in. */
export function sectionOf(node: HTMLElement): HTMLElement {
  const found = node.closest('section');
  if (found === null) throw new Error('The element is not inside a part of the card.');
  return found;
}

/** The id of the draft in these tests. The save must send it back as the origin. */
export const DRAFT_ID = 'd-test-1';

type Spec = string | { text: string; required?: boolean };

/** A card of an action with the boxes given as `key: text`. A box is optional unless `required` says so. */
export function cardOf(action: DraftAction, fields: Record<string, Spec>): DraftCard {
  const list = Object.entries(fields).map(([key, spec]) => {
    const object = typeof spec === 'string' ? { text: spec } : spec;
    return {
      key,
      text: object.text,
      source: 'question' as const,
      required: object.required ?? false,
    };
  });
  return {
    draft_id: DRAFT_ID,
    action,
    mode: 'new',
    entity_id: null,
    fields: list,
    missing: list.filter((field) => field.required && field.text === '').map((field) => field.key),
    question: null,
    questions: [],
  };
}

/** What the test reads back from the stand-in shell. */
export interface ShellProbe {
  states: DraftFormState[];
  changes: [string, string][];
  saved: DraftSaved[];
  failed: unknown[];
  card: () => DraftCard;
  /** The shell tells the probe how to read the card as it is now. */
  follow: (read: () => DraftCard) => void;
}

export function newProbe(): ShellProbe {
  const probe: ShellProbe = {
    states: [],
    changes: [],
    saved: [],
    failed: [],
    card: () => {
      throw new Error('The shell is not drawn yet.');
    },
    follow: (read) => {
      probe.card = read;
    },
  };
  return probe;
}

interface CardShellProps {
  Form: ComponentType<DraftFormProps>;
  card: DraftCard;
  probe: ShellProbe;
  /** The box the cursor starts in: a box key (a fixed set, so a test writes no word). */
  autoFocusKey?: 'party' | 'amount' | 'head' | 'names' | 'garden' | null;
  client?: QueryClient;
}

export function newClient(): QueryClient {
  return new QueryClient({ defaultOptions: { queries: { retry: false } } });
}

/** The card as the shell keeps it after the Owner typed `text` in `key`: that box, source `card`. */
function withText(card: DraftCard, key: string, text: string): DraftCard {
  const has = card.fields.some((field) => field.key === key);
  const fields = has
    ? card.fields.map((field) =>
        field.key === key ? { ...field, text, source: 'card' as const } : field,
      )
    : [...card.fields, { key, text, source: 'card' as const, required: false }];
  return { ...card, fields };
}

export function CardShell({ Form, card, probe, autoFocusKey = null, client }: CardShellProps) {
  const [current, setCurrent] = useState(card);
  const [state, setState] = useState<DraftFormState | null>(null);
  const save = useRef<DraftSaveFn | null>(null);
  const latest = useRef(current);
  // The test reads the card as the shell holds it now: set after the drawing, not during it.
  useEffect(() => {
    latest.current = current;
    probe.follow(() => latest.current);
  });
  const press = () => {
    save.current?.({ confirmed: state?.needsConfirm === true }).then(
      (saved) => {
        probe.saved.push(saved);
      },
      (failure: unknown) => {
        probe.failed.push(failure);
      },
    );
  };
  useShortcut(SHORTCUTS.save, press);
  return (
    <QueryClientProvider client={client ?? newClient()}>
      <Form
        card={current}
        autoFocusKey={autoFocusKey}
        // The shell applies each change to the card as it is then: a form may tell two changes in one event.
        onChange={(key, text) => {
          probe.changes.push([key, text]);
          setCurrent((card_) => withText(card_, key, text));
        }}
        onState={(next) => {
          probe.states.push(next);
          setState(next);
        }}
        registerSave={(fn) => {
          save.current = fn;
        }}
      />
      {/* What the stand-in shell knows, as attributes for the test to read (no word is drawn). */}
      <output data-testid="ready" data-state={state?.ready === true ? 'ready' : 'waiting'} />
      <output
        data-testid="confirm"
        data-state={state?.needsConfirm === true ? 'confirm' : 'plain'}
      />
      <button type="button" data-testid="shell-save" onClick={press} />
    </QueryClientProvider>
  );
}

/** The amount in words as the backend writes it: a fixed answer for every typed amount, so a test sees it is drawn. */
export function fakeWords(): void {
  vi.mocked(formsApi.amountWords).mockImplementation((_text, language) =>
    Promise.resolve({ words: language === 'ur' ? 'پانچ ہزار روپے' : 'Five thousand rupees only' }),
  );
}

/** The last state the form told the shell. */
export function lastState(probe: ShellProbe): DraftFormState | undefined {
  return probe.states[probe.states.length - 1];
}
