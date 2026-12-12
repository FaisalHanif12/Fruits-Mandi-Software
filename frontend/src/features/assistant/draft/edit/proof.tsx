// The boxes every edit card has (plan 113 Section 10, 11 and 24, PRD FR-7.95, FR-7.100): why the entry is changed and
// the Owner's sign, and on a سرمایہ edit the partner code too (W6: always, also while the section is open). All are
// compulsory on any day. They live in this form's own state and nowhere else: not in the card store, the chat, a log
// or any call but the save itself. The sign and code boxes are masked and can never be revealed.

import { Localized } from '@fluent/react';
import { useState, type ReactNode } from 'react';
import { Field, FreeTextInput, PasswordInput } from '../../../../shared/ui';
import type { BoxSpec } from '../forms/parts';

/** What the Owner typed as the proof of an edit. */
export interface Proof {
  reason: string;
  sign: string;
  /** The partner code, only on an edit that asks it. */
  code?: string;
}

export interface ProofState {
  reason: string;
  sign: string;
  code: string;
  needsCode: boolean;
  setReason: (text: string) => void;
  setSign: (text: string) => void;
  setCode: (text: string) => void;
  /** Every box this card has is filled. */
  complete: boolean;
  /** What the save is given: the code only when the card asks it. */
  typed: () => Proof;
}

export function useProof(needsCode = false): ProofState {
  const [reason, setReason] = useState('');
  const [sign, setSign] = useState('');
  const [code, setCode] = useState('');
  return {
    reason,
    sign,
    code,
    needsCode,
    setReason,
    setSign,
    setCode,
    complete: reason.trim() !== '' && sign.trim() !== '' && (!needsCode || code.trim() !== ''),
    typed: () => {
      const proof = { reason: reason.trim(), sign: sign.trim() };
      return needsCode ? { ...proof, code: code.trim() } : proof;
    },
  };
}

/** A masked box that is never revealed and never filled by the browser. */
function MaskedBox({
  name,
  labelId,
  info,
  value,
  onChange,
  error,
}: {
  name: string;
  labelId: string;
  info?: ReactNode;
  value: string;
  onChange: (text: string) => void;
  error: ReactNode;
}) {
  return (
    <div className="min-w-0" data-box={name}>
      <Field label={<Localized id={labelId} />} info={info} error={error}>
        {(props) => (
          <PasswordInput
            {...props}
            value={value}
            onChange={onChange}
            autoComplete="new-password"
            canReveal={false}
          />
        )}
      </Field>
    </div>
  );
}

/**
 * The proof as compulsory boxes of the card. Their keys are `edit_code`, `edit_reason` and `edit_sign`, so they never
 * clash with an entry's own "reason" box (money lent, a personal expense). `errors` is what the save refused at the
 * code or the sign ("دستخط درست نہیں").
 */
export function proofBoxes(
  proof: ProofState,
  errors: { sign: ReactNode; code?: ReactNode },
): BoxSpec[] {
  const code: BoxSpec = {
    key: 'edit_code',
    required: true,
    proof: true,
    node: (
      <MaskedBox
        name="edit_code"
        labelId="partners-code-title"
        value={proof.code}
        onChange={proof.setCode}
        error={errors.code}
      />
    ),
  };
  return [
    ...(proof.needsCode ? [code] : []),
    {
      key: 'edit_reason',
      required: true,
      proof: true,
      node: (
        <div className="min-w-0" data-box="edit_reason">
          <Field label={<Localized id="assistant-draft-edit-reason" />}>
            {(props) => (
              <FreeTextInput {...props} value={proof.reason} onChange={proof.setReason} />
            )}
          </Field>
        </div>
      ),
    },
    {
      key: 'edit_sign',
      required: true,
      proof: true,
      node: (
        <MaskedBox
          name="edit_sign"
          labelId="assistant-draft-form-sign"
          info={
            <Localized id="assistant-draft-form-sign-hint">
              <p />
            </Localized>
          }
          value={proof.sign}
          onChange={proof.setSign}
          error={errors.sign}
        />
      ),
    },
  ];
}
