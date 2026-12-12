// The mark between the parts of a short line (plan 114 Section 5.1). Only for the eye: a screen reader skips it.

import { Localized } from '@fluent/react';
import { Fragment, type ReactNode } from 'react';

export function Sep() {
  return (
    <Localized id="assistant-line-sep">
      <span aria-hidden="true" />
    </Localized>
  );
}

/** The parts of a line, each behind the mark except the first. A part that is null is left out. */
export function Joined({ parts }: { parts: ReactNode[] }) {
  const shown = parts.filter((part) => part !== null && part !== false);
  return (
    <>
      {shown.map((part, index) => (
        <Fragment key={index}>
          {index === 0 ? null : <Sep />}
          {part}
        </Fragment>
      ))}
    </>
  );
}
