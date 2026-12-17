// The shell of an edit card (plan 113 Section 11, task D4, PRD FR-7.70, FR-7.95, FR-7.97). Every family (vouchers,
// خرچہ, ادھار رقم, الگ کھاتہ, جنرل, سرمایہ, پھل, accounts, lists, commission rules, and D5's gardens and trips) draws its
// edit card with this frame. The family gives its own boxes, what the edit does (its changes and effect) and its own
// edit save; the frame adds what every edit has:
//   - no date box (the day of a saved entry cannot change); which entry changes is said in the card's fixed header;
//   - the reason and the Owner's sign as compulsory boxes (the sign masked, kept in this form only);
//   - the old and new value of each change and its effect;
//   - what the backend refuses (a locked entry, a used rule), with a button that opens the entry.
// Nothing here works out money (CLAUDE.md rule 1).

import { Localized } from '@fluent/react';
import { type ReactNode } from 'react';
import type { FieldError } from '../../../../bindings/FieldError';
import type { UiError } from '../../../../bindings/UiError';
import { formNavigationProps } from '../../../../shared/keyboard';
import {
  ErrorMessage,
  ErrorNotice,
  Notice,
  PartnerLockedBox,
  fieldError,
} from '../../../../shared/ui';
import { previewRefusal } from '../../../cashbook';
import { Boxes, SaveRefusal, WarningNotes, useStartAt, type BoxSpec } from '../forms/parts';
import type { DraftFormProps, DraftSaved } from '../forms/types';
import { useCardForm } from '../forms/useCardForm';
import { editOf } from './model';
import { proofBoxes, useProof, type Proof, type ProofState } from './proof';

/** The date box is left out of every edit card: the day of a saved entry never changes (PRD FR-7.70, E76). */
const NEVER_EDITED = new Set(['date']);

export interface EditFrameProps extends Pick<
  DraftFormProps,
  'card' | 'onState' | 'registerSave' | 'autoFocusKey'
> {
  /** The saved entry is read: until then the card says so and the save waits. */
  read: boolean;
  /** The family's own boxes, as its new card has them; `shown` gives what the backend refused at a path. */
  boxes: (shown: (path: string) => ReactNode) => readonly BoxSpec[];
  /** The paths the boxes show, so a problem is not told twice. */
  fieldsShown: readonly string[];
  /** Every compulsory box of the entry itself is filled. */
  complete: boolean;
  /** The old and new values and their effect, with its own heading. */
  effect: ReactNode;
  /** Something is different from what is saved: an edit that changes nothing is never saved. */
  changed: boolean;
  /** The effect is not yet the one for what is typed: the save waits. */
  waiting?: boolean;
  /** The edit takes cash in hand below zero, so the save needs a yes (PRD FR-6.7). */
  cashNeedsConfirm?: boolean;
  /** The whole edit was refused by the preview (it was changed meanwhile, goods moved on). */
  refusal?: UiError | null;
  /** The mistakes of the preview, each at its field (a field of '' is the whole edit). */
  errors?: readonly FieldError[];
  /** The backend's amber warnings (X5, X6 ...): they ask and never block. */
  warnings?: readonly FieldError[];
  /** The module's own edit command, with the proof. `confirmed` is the Owner's yes. */
  save: (proof: Proof, confirmed: boolean) => Promise<DraftSaved>;
  /** The button that opens the saved entry: the way out of a refusal. */
  openEntry?: ReactNode;
  /** The Fluent id of why the saved entry itself cannot be changed (a locked entry), or null. */
  lockedId?: string | null;
  /** One box column more (`Boxes`). */
  dense?: boolean;
  /** Two changes that save by their own commands (goods: the day to sell and the split): one draft saves once. */
  oneAtATime?: boolean;
  /** A سرمایہ edit while the partner section is locked: only the code box is drawn (PRD FR-7.95). */
  locked?: boolean;
}

/** What the edit still waits for, for the line under Save (plan 114 Section 20): the proof first, then a change. */
function proofNeeds(proof: ProofState, changed: boolean, locked: boolean): string | null {
  // A locked entry says why in the card itself.
  if (locked) return null;
  if (!proof.complete) {
    return proof.needsCode ? 'assistant-draft-locked-proof-code' : 'assistant-draft-locked-proof';
  }
  return changed ? null : 'assistant-draft-locked-unchanged';
}

export function EditFrame(props: EditFrameProps) {
  const { locked = false, waiting = false, cashNeedsConfirm = false, oneAtATime = false } = props;
  const errors = props.errors ?? [];
  const warnings = props.warnings ?? [];
  const refusal = props.refusal ?? null;
  const lockedId = props.lockedId ?? null;
  // A سرمایہ edit asks the partner code with the reason and the sign (plan 113 W6).
  const needsCode = editOf(props.card)?.needs_partner_code === true;
  // With nothing else to fill, the cursor starts in the first box of the proof.
  const root = useStartAt(props.autoFocusKey ?? (needsCode ? 'edit_code' : 'edit_reason'));
  const proof = useProof(needsCode);
  const { error, tried } = useCardForm({
    onState: props.onState,
    registerSave: props.registerSave,
    complete: props.complete && proof.complete && !locked,
    blocked:
      !props.read ||
      waiting ||
      refusal !== null ||
      lockedId !== null ||
      oneAtATime ||
      errors.length > 0 ||
      !props.changed,
    warnings: warnings.map((warning) => warning.code),
    cashNeedsConfirm,
    reading: !props.read || waiting,
    needs: proofNeeds(proof, props.changed, lockedId !== null || locked),
    save: (confirmed) => props.save(proof.typed(), confirmed),
  });

  // A refusal of the whole edit has no box of its own (a locked entry, goods that moved on, a used rule, a changed
  // version): it is told in the notice, so a save that waits always says why.
  const atBox = (field: string) => props.fieldsShown.includes(field) || field.startsWith('lines[');
  const whole = errors.filter((item) => !atBox(item.field));
  const refused = whole.length > 0 || refusal !== null || lockedId !== null || oneAtATime;
  const problems =
    previewRefusal(
      errors.filter((item) => atBox(item.field)),
      tried,
    ) ?? error;
  const shown = (path: string) => fieldError(problems, path);

  if (locked) {
    return (
      <div ref={root} className="flex shrink-0 flex-col gap-2">
        <PartnerLockedBox />
      </div>
    );
  }

  const boxes = [
    ...props.boxes(shown).filter((box) => !NEVER_EDITED.has(box.key)),
    ...proofBoxes(proof, {
      sign: fieldError(error, 'sign'),
      code: fieldError(error, 'code'),
    }),
  ];

  return (
    <div
      ref={root}
      {...formNavigationProps}
      className="flex shrink-0 flex-col gap-2 shortest:gap-0"
    >
      {props.read ? null : (
        <Localized id="assistant-draft-edit-reading">
          <p className="type-body text-ink-muted" />
        </Localized>
      )}
      {refused ? (
        <Notice tone="warn" action={props.openEntry}>
          <span className="flex flex-col gap-1" data-slot="assistant-edit-refused">
            {oneAtATime ? (
              <Localized id="assistant-draft-edit-one-at-a-time">
                <span />
              </Localized>
            ) : null}
            {lockedId === null ? null : (
              <Localized id={lockedId}>
                <span />
              </Localized>
            )}
            {whole.map((item, index) => (
              <ErrorMessage key={`${item.code}-${String(index)}`} item={item}>
                <span />
              </ErrorMessage>
            ))}
            {refusal === null ? null : <ErrorNotice error={refusal} fieldsShown={[]} />}
          </span>
        </Notice>
      ) : null}
      <Boxes
        card={props.card}
        boxes={boxes}
        dense={props.dense === true}
        between={
          // The effect brings its own heading: an entry's review has its titles, a record has only old and new.
          <div className="flex shrink-0 flex-col gap-1">
            {props.effect}
            <WarningNotes warnings={warnings} />
            <SaveRefusal error={error} fieldsShown={[...props.fieldsShown, 'sign', 'code']} />
          </div>
        }
      />
    </div>
  );
}
