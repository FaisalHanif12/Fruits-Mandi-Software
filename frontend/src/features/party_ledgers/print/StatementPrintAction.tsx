// The button "اسٹیٹمنٹ پرنٹ" for the top of a party's statement (plan 74 T3, PRD FR-12.47), and its box. The
// page of the statement places this one component among its actions and gives it the party and the period on
// screen (plan 109): the box starts on that period, so by default the print holds the rows on the page. The
// box and the preview ask their own commands. F9 opens it too.

import { Localized } from '@fluent/react';
import { Printer } from 'lucide-react';
import { useState } from 'react';
import { SHORTCUTS, useShortcut } from '../../../shared/keyboard';
import { Button } from '../../../shared/ui';
import { StatementPrintBox } from './StatementPrintBox';
import type { StatementPage } from './statement-period';

interface StatementPrintActionProps {
  accountId: number;
  /** The period on the screen now; nothing while it is not known yet. */
  page?: StatementPage | undefined;
}

export function StatementPrintAction({ accountId, page }: StatementPrintActionProps) {
  const [open, setOpen] = useState(false);
  useShortcut(SHORTCUTS.print, () => {
    setOpen(true);
  });
  return (
    <>
      <Button
        shortcut={SHORTCUTS.print}
        onClick={() => {
          setOpen(true);
        }}
      >
        <Printer aria-hidden="true" className="size-icon-md" />
        <Localized id="statement-print-button" />
      </Button>
      <StatementPrintBox open={open} onOpenChange={setOpen} accountId={accountId} page={page} />
    </>
  );
}
