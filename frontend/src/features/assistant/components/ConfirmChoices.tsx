// The answer buttons of "Do you mean ...?" (plan 107 2b): when the app cannot tell which of two
// readings was meant, it asks before showing any figure. With two readings the buttons are Yes (the
// first) and No (the second); with more, each button names its reading. A click goes on with the same
// question, like a "which one?" button, and counts nothing more (FR-7.77, FR-7.81).

import { useLocalization } from '@fluent/react';

interface ConfirmChoicesProps {
  /** The readings, in the backend's order. */
  options: readonly { key: string; label_id: string }[];
  onPick: (key: string) => void;
}

export function ConfirmChoices({ options, onPick }: ConfirmChoicesProps) {
  const { l10n } = useLocalization();
  const yesNo = options.length === 2 ? ['assistant-confirm-yes', 'assistant-confirm-no'] : null;
  return (
    <ul className="flex list-none flex-wrap gap-2">
      {options.map((option, index) => (
        <li key={option.key}>
          <button
            type="button"
            onClick={() => {
              onPick(option.key);
            }}
            className="type-label flex min-h-control min-w-target items-center justify-center rounded-2 border border-border-control bg-surface px-5 py-2 text-ink transition-calm"
          >
            {l10n.getString(yesNo?.[index] ?? option.label_id)}
          </button>
        </li>
      ))}
    </ul>
  );
}
