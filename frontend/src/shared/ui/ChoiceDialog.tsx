// A warning with a few ways on, when two buttons are not enough: for example another shop's copies found
// in the cloud (plan 105). Built on Radix AlertDialog like ConfirmDialog: the focus stays inside, Esc
// closes it without choosing, and a click outside does nothing. One choice, the safe one, has the focus
// when it opens, so a stray Enter never takes a risky way. Each choice closes it.

import { AlertDialog } from 'radix-ui';
import { useRef, type ReactNode } from 'react';
import { useUiLanguage } from '../i18n';
import { Button, type ButtonVariant } from './Button';

export interface DialogChoice {
  id: string;
  label: ReactNode;
  onChoose: () => void;
  variant?: ButtonVariant;
  /** The one with the focus when the box opens: the safe way. */
  focused?: boolean;
}

interface ChoiceDialogProps {
  open: boolean;
  /** Called with false when the box closes: after a choice, or with Esc. */
  onOpenChange: (open: boolean) => void;
  title: ReactNode;
  /** What was found and what each way does, in plain words. */
  description: ReactNode;
  choices: readonly DialogChoice[];
  /**
   * Called when the box has closed, before the focus goes back to where it was. A screen that wants it
   * somewhere else moves it there and calls `event.preventDefault()`.
   */
  onCloseFocus?: ((event: Event) => void) | undefined;
}

export function ChoiceDialog({
  open,
  onOpenChange,
  title,
  description,
  choices,
  onCloseFocus,
}: ChoiceDialogProps) {
  const { language, direction } = useUiLanguage();
  const focusRef = useRef<HTMLButtonElement>(null);
  const returnFocusRef = useRef<HTMLElement | null>(null);
  return (
    <AlertDialog.Root open={open} onOpenChange={onOpenChange}>
      <AlertDialog.Portal>
        <AlertDialog.Overlay className="fixed inset-0 z-40 bg-scrim" />
        <AlertDialog.Content
          lang={language}
          dir={direction}
          onOpenAutoFocus={(event) => {
            event.preventDefault();
            const before = document.activeElement;
            returnFocusRef.current = before instanceof HTMLElement ? before : null;
            focusRef.current?.focus();
          }}
          onCloseAutoFocus={(event) => {
            onCloseFocus?.(event);
            if (event.defaultPrevented) return;
            const target = returnFocusRef.current;
            if (!target?.isConnected) return;
            event.preventDefault();
            target.focus();
          }}
          className="fixed inset-0 z-50 m-auto flex h-fit max-h-screen w-full max-w-form flex-col gap-3 overflow-y-auto rounded-3 bg-surface p-6 text-ink shadow-overlay"
        >
          <AlertDialog.Title className="type-section">{title}</AlertDialog.Title>
          <AlertDialog.Description asChild>
            <div className="type-body flex flex-col gap-2 text-ink-muted">{description}</div>
          </AlertDialog.Description>
          {/* One under the other: the words of each way can be long, in either language. */}
          <div className="mt-2 flex flex-col items-stretch gap-2">
            {choices.map((choice) => (
              <Button
                key={choice.id}
                {...(choice.focused === true ? { ref: focusRef } : {})}
                {...(choice.variant === undefined ? {} : { variant: choice.variant })}
                onClick={() => {
                  choice.onChoose();
                  onOpenChange(false);
                }}
              >
                {choice.label}
              </Button>
            ))}
          </div>
        </AlertDialog.Content>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  );
}
