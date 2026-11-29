// Saving outside the shop hours (PRD FR-21.5, plan 102). The backend refuses such a save with
// ERR_OUTSIDE_HOURS before anything is written. The command client then asks the one after-hours box for a
// reason and the Owner's sign and sends the same command again with them (`afterHours`). The pass covers
// that one save only: nothing here is stored beyond it.
//
// One save may still need a yes after the pass was taken, for example "cash goes below zero" (FR-6.7).
// The screen then sends the same entry again with only that confirmation changed, so the same pass goes
// with it and the Owner signs once. Any other next call drops the held pass.
//
// The sign is a secret: it is kept only in memory, goes only to the command and is never logged.

import type { InvokeArgs } from '@tauri-apps/api/core';
import type { AfterHoursPass } from '../../bindings/AfterHoursPass';
import type { UiError } from '../../bindings/UiError';

/** What the after-hours box is asked to do for one refused save. */
export interface AfterHoursRequest {
  /** The shop hours the backend names, `HH:MM`. */
  opening: string;
  closing: string;
  /** The reason an edit's own box already took, to start the box with; else empty. */
  reason: string;
  /**
   * Sends the same save with the pass. Resolves with the problems of the reason or the sign, so the box
   * stays open and shows them; null when the box should close (saved, or refused for another reason,
   * which the screen shows).
   */
  submit: (pass: AfterHoursPass) => Promise<UiError | null>;
  /** The user left the box without saving: the screen gets the refusal. */
  cancel: () => void;
}

type Prompt = (request: AfterHoursRequest) => void;

let prompt: Prompt | null = null;

/** Registers the box that asks for the pass. Returns how to take it away again. */
export function setAfterHoursPrompt(next: Prompt): () => void {
  prompt = next;
  return () => {
    if (prompt === next) prompt = null;
  };
}

export function afterHoursPrompt(): Prompt | null {
  return prompt;
}

/** The hours of an `ERR_OUTSIDE_HOURS` refusal, or null when it is not one. */
export function outsideHoursOf(error: UiError): { opening: string; closing: string } | null {
  const refusal = error.errors.find((item) => item.code === 'ERR_OUTSIDE_HOURS');
  if (refusal === undefined) return null;
  const { opening, closing } = refusal.values;
  return {
    opening: typeof opening === 'string' ? opening : '',
    closing: typeof closing === 'string' ? closing : '',
  };
}

/** True when the refusal is about the reason or the sign of the pass, so the box stays open. */
export function isPassProblem(error: UiError): boolean {
  return error.errors.some((item) => (item.field ?? '').startsWith('after_hours.'));
}

type Record_ = Record<string, unknown>;

function isRecord(value: unknown): value is Record_ {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** The arguments with the pass beside them, as the commands take it. */
export function withPass(args: InvokeArgs | undefined, pass: AfterHoursPass): InvokeArgs {
  return { ...(isRecord(args) ? args : {}), afterHours: pass };
}

/** The reason an edit's own box took (`input.reason`), to start the after-hours box with. */
export function editReasonOf(command: string, args: InvokeArgs | undefined): string {
  if (!command.includes('edit') || !isRecord(args)) return '';
  const input = args['input'];
  if (!isRecord(input)) return '';
  const reason = input['reason'];
  return typeof reason === 'string' ? reason.trim() : '';
}

/** The input names by which a screen sends a confirmation the user gave. */
const CONFIRM_KEYS = new Set([
  'confirm_cash_below_zero',
  'confirm_owner_owes',
  'confirmed_rules_words',
  'confirmed',
]);

/** The arguments as two texts: the entry without its confirmations, and the confirmations. */
function shapeOf(args: InvokeArgs | undefined): { entry: string; confirms: string } {
  const confirms: string[] = [];
  const entry = JSON.stringify(args ?? null, (key, value: unknown) => {
    if (!CONFIRM_KEYS.has(key)) return value;
    confirms.push(`${key}=${JSON.stringify(value)}`);
    return undefined;
  });
  return { entry, confirms: confirms.join('&') };
}

interface Held {
  command: string;
  entry: string;
  confirms: string;
  pass: AfterHoursPass;
}

let held: Held | null = null;

/** Keeps the pass of a save that still needs a yes, for that same save sent again. */
export function holdPass(
  command: string,
  args: InvokeArgs | undefined,
  pass: AfterHoursPass,
): void {
  held = { command, ...shapeOf(args), pass };
}

/** The held pass when this call is the same save with a new confirmation; any call of the command drops it. */
export function takeHeldPass(command: string, args: InvokeArgs | undefined): AfterHoursPass | null {
  if (held?.command !== command) return null;
  const was = held;
  held = null;
  const now = shapeOf(args);
  return now.entry === was.entry && now.confirms !== was.confirms ? was.pass : null;
}

/** Forgets the held pass (the app locked or the user left). */
export function forgetHeldPass(): void {
  held = null;
}
