// The one Print button of a روکڑ list (plan 112, F12): the same words, icon, key chip and place on all
// seven lists, next to Edit and Cancel. It opens the print box. `useListPrintBox` keeps whether the box is
// open and which entry was chosen when it opened; a screen with its own F9 (the voucher screen) opens it
// itself, the others let this hook take F9.

import { Localized } from '@fluent/react';
import { Printer } from 'lucide-react';
import { useState } from 'react';
import { SHORTCUTS, useShortcut } from '../../../shared/keyboard';
import { Button } from '../../../shared/ui';
import { ListPrintBox } from './ListPrintBox';
import type { ListPrintRequest, ListPrintSource, SelectedEntryPrint } from './list-print';

/**
 * The state of the box of one list. `hotkey` gives F9 to this list; the key does nothing while the box is
 * open or while the list cannot be printed yet.
 */
export function useListPrintBox(selected: SelectedEntryPrint | null, hotkey: boolean) {
  const [request, setRequest] = useState<ListPrintRequest | null>(null);
  const open = () => {
    setRequest({ selected });
  };
  useShortcut(SHORTCUTS.print, open, { enabled: hotkey && request === null });
  return {
    request,
    open,
    close: () => {
      setRequest(null);
    },
  };
}

interface ListPrintButtonProps {
  source: ListPrintSource;
  /** The box that is open, or null. */
  request: ListPrintRequest | null;
  onOpen: () => void;
  onClose: () => void;
  /** The window of the list is not known yet. */
  disabled?: boolean | undefined;
}

export function ListPrintButton({
  source,
  request,
  onOpen,
  onClose,
  disabled = false,
}: ListPrintButtonProps) {
  return (
    <>
      <Button shortcut={SHORTCUTS.print} disabled={disabled} onClick={onOpen}>
        <Printer aria-hidden="true" className="size-icon-md" />
        <Localized id="vouchers-print" />
      </Button>
      {request === null ? null : (
        <ListPrintBox source={source} selected={request.selected} onClose={onClose} />
      )}
    </>
  );
}
