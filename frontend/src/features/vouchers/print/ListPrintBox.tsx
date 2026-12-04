// The print box of a روکڑ list (plan 112, PRD FR-19.10, FR-19.3, F12): the same box on all seven lists.
// It asks what to print: the selected entry (its slip, exactly as before), every entry of the list on
// screen (the window and filters; the default when nothing is selected), or the days he chooses. The
// "selected entry" choice is dimmed while no row is selected. Esc closes the box.

import { Localized, useLocalization } from '@fluent/react';
import { useState } from 'react';
import { useDayStatus } from '../../../app/use-day-status';
import type { PeriodRange } from '../../../shared/format';
import { FormDialog, SegmentedControl } from '../../../shared/ui';
import { ListPrintForm } from './ListPrintForm';
import type { ListPrintSource, SelectedEntryPrint } from './list-print';
import { VoucherSlipPanel } from './VoucherSlipPanel';

type Choice = 'selected' | 'list' | 'dates';

interface ListPrintBoxProps {
  source: ListPrintSource;
  selected: SelectedEntryPrint | null;
  onClose: () => void;
}

function Choices({
  choice,
  canSelected,
  onChange,
}: {
  choice: Choice;
  canSelected: boolean;
  onChange: (next: Choice) => void;
}) {
  const { l10n } = useLocalization();
  return (
    <div className="flex flex-col gap-1">
      <div>
        <SegmentedControl<Choice>
          groupLabel={l10n.getString('vouchers-list-print-what')}
          value={choice}
          onChange={onChange}
          options={[
            {
              value: 'selected',
              disabled: !canSelected,
              label: <Localized id="vouchers-list-print-selected" />,
            },
            { value: 'list', label: <Localized id="vouchers-list-print-all" /> },
            { value: 'dates', label: <Localized id="vouchers-list-print-dates" /> },
          ]}
        />
      </div>
      {canSelected ? null : (
        <Localized id="vouchers-list-print-no-selection">
          <p className="type-body text-ink-muted" />
        </Localized>
      )}
    </div>
  );
}

export function ListPrintBox({ source, selected, onClose }: ListPrintBoxProps) {
  const { l10n } = useLocalization();
  const day = useDayStatus();
  const [choice, setChoice] = useState<Choice>(selected === null ? 'list' : 'selected');
  // The days of "choose dates" start as the window on screen and are kept while the box is open.
  const [dates, setDates] = useState<PeriodRange>(source.range);
  const title =
    choice === 'selected' && selected !== null ? (
      <Localized id="vouchers-print-title" vars={{ number: selected.numberText }} />
    ) : (
      <Localized id="vouchers-list-print-title" vars={{ list: l10n.getString(source.titleId) }} />
    );
  return (
    <FormDialog
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      title={title}
    >
      <Choices choice={choice} canSelected={selected !== null} onChange={setChoice} />
      {choice === 'selected' && selected !== null ? (
        <VoucherSlipPanel
          target={selected}
          afterSaveTick={selected.afterSaveTick}
          onClose={onClose}
        />
      ) : (
        <ListPrintForm
          key={choice}
          source={source}
          dates={
            choice === 'dates' ? { value: dates, onChange: setDates, today: day.data?.today } : null
          }
          onClose={onClose}
        />
      )}
    </FormDialog>
  );
}
