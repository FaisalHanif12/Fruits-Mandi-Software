// The small form of a سفر خرچ inside the entry card (plan 113 Section 13.5, PRD FR-12.31, C23, C24, FR-7.94): which trip,
// the amount and why, the day and each partner's source. The effect is the screen's own `trips_cost_preview`: each
// partner's part, how the cost is spread over the purchases that still have goods, and the cash after. The save is the
// screen's own `trips_cost_save` with the origin `assistant`. Nothing here works out money (CLAUDE.md rule 1).

import { Localized, useLocalization } from '@fluent/react';
import { useQueryClient } from '@tanstack/react-query';
import type { TripCostInput } from '../../../../bindings/TripCostInput';
import type { TripCostPreview } from '../../../../bindings/TripCostPreview';
import { assistantOrigin } from '../../../../shared/api';
import { usePreviewQuery } from '../../../../shared/hooks';
import { formNavigationProps } from '../../../../shared/keyboard';
import { CashNote, EntryPartsCard, fieldError } from '../../../../shared/ui';
import { previewRefusal } from '../../../cashbook';
import {
  COST_FIELD_PATHS,
  CostNumbersCard,
  buildEntryCost,
  readAgainAfterTrip,
  tripsCostPreview,
  tripsCostSave,
} from '../../../trips';
import { DateBox, MoneyBox, TextBox } from './boxes';
import { dateShown, isEmpty, recordIdOf, valuesOf } from './fields';
import {
  AmountWords,
  Boxes,
  CardPart,
  CashLine,
  SaveRefusal,
  WarningNotes,
  noteWarnings,
  useStartAt,
  type BoxSpec,
} from './parts';
import type { DraftFormProps } from './types';
import { useCardForm, useStable } from './useCardForm';
import { SourcesBox, VentureBox, sourcesOf, useOpenTrips } from './venture-parts';

export function TripCostCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const { l10n } = useLocalization();
  const v = valuesOf(card);
  const root = useStartAt(autoFocusKey);
  const queryClient = useQueryClient();
  const trips = useOpenTrips();
  const tripId = recordIdOf(v['trip'] ?? '');
  const trip = trips.rows.find((row) => row.id === tripId);

  const inputOf = (confirm: boolean): TripCostInput =>
    buildEntryCost(
      {
        type: 'cost',
        date: dateShown(v['date'] ?? ''),
        amount: v['amount'] ?? '',
        note: '',
        sources: trip === undefined ? {} : sourcesOf(trip.partners, v),
        purchase: { sellDate: '' },
        cost: { reason: v['reason'] ?? '' },
        sale: { shop: '', purchaseId: '', qty: '' },
      },
      tripId ?? 0,
      trip?.partners ?? [],
      confirm,
    );
  const filled = !isEmpty(v['amount']) || !isEmpty(v['reason']);
  const asked = useStable(trip === undefined || !filled ? null : inputOf(false));
  const { query, current } = usePreviewQuery<TripCostInput, TripCostPreview>(
    ['assistant-draft', 'trip-cost-preview'],
    asked,
    tripsCostPreview,
  );
  const preview = asked === null ? undefined : query.data;
  const noted = noteWarnings(preview?.warnings, card);
  const complete =
    card.fields.filter((field) => field.required).every((field) => !isEmpty(field.text)) &&
    trip !== undefined &&
    !isEmpty(v['amount']) &&
    !isEmpty(v['reason']);
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    blocked: !current || (preview?.errors.length ?? 0) > 0,
    warnings: noted.map((warning) => warning.code),
    cashNeedsConfirm: preview?.cash.needs_confirm === true,
    save: async (confirmed) => {
      const saved = await tripsCostSave(inputOf(confirmed), assistantOrigin(card.draft_id));
      await readAgainAfterTrip(queryClient);
      return {
        entityId: saved.id,
        number: saved.number,
        code: null,
        action: card.action,
        balanceAfter: null,
        cashAfter: saved.preview.cash.lowers_cash ? saved.preview.cash.cash_after_paisa : null,
      };
    },
  });
  const problems = previewRefusal(preview?.errors, tried) ?? error;
  const shown = (path: string) => fieldError(problems, path);

  const boxes: BoxSpec[] = [
    {
      key: 'trip',
      required: true,
      node: (
        <VentureBox
          kind="trip"
          value={v['trip'] ?? ''}
          rows={trips.rows}
          pending={trips.pending}
          failed={trips.failed}
          onChange={onChange}
          error={shown('trip_id')}
        />
      ),
    },
    {
      key: 'amount',
      required: true,
      node: (
        <MoneyBox
          name="amount"
          labelId="trips-cost-amount"
          value={v['amount'] ?? ''}
          onChange={onChange}
          error={shown('amount')}
          words={<AmountWords text={v['amount'] ?? ''} />}
        />
      ),
    },
    {
      key: 'reason',
      required: true,
      node: (
        <TextBox
          name="reason"
          labelId="trips-cost-reason"
          value={v['reason'] ?? ''}
          onChange={onChange}
          error={shown('reason')}
        />
      ),
    },
    {
      key: 'date',
      required: true,
      node: (
        <DateBox
          name="date"
          labelId="trips-field-date"
          value={v['date'] ?? ''}
          onChange={onChange}
          error={shown('date')}
        />
      ),
    },
    {
      key: 'sources',
      required: false,
      wide: true,
      node:
        trip === undefined ? null : (
          <SourcesBox partners={trip.partners} v={v} onChange={onChange} />
        ),
    },
  ];

  return (
    <div ref={root} {...formNavigationProps} className="flex shrink-0 flex-col gap-2">
      <Boxes
        card={card}
        boxes={boxes}
        between={
          <CardPart titleId="assistant-draft-form-part-effect">
            {preview?.numbers == null ? (
              <Localized id="assistant-draft-form-effect-wait">
                <p className="type-body text-ink-muted" />
              </Localized>
            ) : (
              <>
                <EntryPartsCard
                  parts={preview.numbers.parts}
                  title={l10n.getString('trips-parts-title')}
                />
                <CostNumbersCard numbers={preview.numbers} empty={false} />
                <CashLine cash={preview.cash} />
                <CashNote cash={preview.cash} />
              </>
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={error} fieldsShown={COST_FIELD_PATHS} />
          </CardPart>
        }
      />
    </div>
  );
}
