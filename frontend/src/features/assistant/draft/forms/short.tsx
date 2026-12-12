// The short line of an entry (plan 114 Section 5, PRD FR-7.97): the panel never shows an entry's form. Each small form
// is still mounted, because it runs the screen's own preview and save, but in the short mode it draws only what the
// Owner reads: what the entry does, the books' warnings and what a save refused, and for an edit the reason and the
// masked sign (PRD FR-7.100). The boxes of the entry itself are not drawn; "مکمل فارم" opens the real screen for them.
// The mode and the Owner's "ہاں، پھر بھی" travel by this context, so no form needs to know about them.

import { createContext, useContext, useEffect, type ReactNode } from 'react';

export interface ShortMode {
  /** The "ہاں، پھر بھی" button of the warning line, or null when it is not to be drawn (already given, or nothing to ask). */
  yes: ReactNode;
  /** A warning line that carries the button itself is on the screen (+1) or gone (-1), so the footer need not draw it. */
  claimYes: (delta: 1 | -1) => void;
}

const ShortContext = createContext<ShortMode | null>(null);

export const ShortProvider = ShortContext.Provider;

/**
 * For a warning line a form draws itself: the "ہاں، پھر بھی" button to put on that line (null while there is none to
 * draw), and the shell is told the line carries it. `drawn`: the warning is on the screen now.
 */
export function useYesLine(drawn: boolean): ReactNode {
  const short = useShort();
  const claim = short?.claimYes;
  useEffect(() => {
    if (claim === undefined || !drawn) return undefined;
    claim(1);
    return () => {
      claim(-1);
    };
  }, [claim, drawn]);
  return drawn && short?.yes != null ? short.yes : null;
}

/** The short mode of the form around this component, or null when the form is drawn whole (the screen's own boxes). */
export function useShort(): ShortMode | null {
  return useContext(ShortContext);
}
