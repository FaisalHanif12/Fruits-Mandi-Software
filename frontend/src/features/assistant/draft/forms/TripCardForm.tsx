// The small form of a new مارکیٹ سفر inside the entry card (plan 113 Section 13.5, PRD 12.10, FR-12.29, FR-12.30, A56,
// FR-7.94): the shares (default or custom) with each partner's source, the date, the market and a note. The form starts
// from the module's own defaults (`trips_defaults`: the last trip, or the firm's shares), and the total of the shares is
// the backend's. A new trip posts no money, so there is no preview command: the effect says in words what each source
// will do to a partner's کل رقم. The save is the screen's own `trips_create` with the origin `assistant`.

import { Localized } from '@fluent/react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { assistantOrigin } from '../../../../shared/api';
import { formNavigationProps } from '../../../../shared/keyboard';
import { fieldError } from '../../../../shared/ui';
import { previewRefusal } from '../../../cashbook';
import {
  TRIP_FIELD_PATHS,
  buildTrip,
  readAgainAfterTrip,
  tripsCreate,
  tripsDefaults,
} from '../../../trips';
import { DateBox, TextBox } from './boxes';
import { dateShown, valuesOf } from './fields';
import {
  Boxes,
  CardPart,
  SaveRefusal,
  WarningNotes,
  noteWarnings,
  useStartAt,
  type BoxSpec,
} from './parts';
import type { DraftFormProps } from './types';
import { useCardForm } from './useCardForm';
import {
  SharesBlock,
  SourceEffect,
  newShares,
  newVentureFilled,
  useShareTotal,
  ventureStartKey,
} from './venture-parts';

export function TripCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const v = valuesOf(card);
  const root = useStartAt(ventureStartKey(autoFocusKey));
  const queryClient = useQueryClient();
  const defaults = useQuery({
    queryKey: ['assistant-draft', 'trip-defaults'],
    queryFn: tripsDefaults,
    staleTime: 0,
    gcTime: 0,
  });
  const { mode, rows, places } = newShares(v, defaults.data?.partners);
  const total = useShareTotal(rows);
  const date = dateShown(v['date'] ?? '');
  const noted = noteWarnings(undefined, card);
  // The shares are never taken for him: until he chooses عام or اپنے they are not shown, so nothing can be saved.
  const complete = mode !== null && newVentureFilled(card) && date !== '' && rows.length > 0;
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    // A total that could not be had does not stop the save: the backend checks it again (as on the screen).
    blocked: total.state === 'bad' || total.state === 'checking',
    reading: defaults.isFetching || (rows.length > 0 && total.state === 'checking'),
    warnings: noted.map((warning) => warning.code),
    cashNeedsConfirm: false,
    save: async () => {
      const saved = await tripsCreate(
        buildTrip({ partners: rows, date, market: v['market'] ?? '', note: v['note'] ?? '' }),
        assistantOrigin(card.draft_id),
      );
      await readAgainAfterTrip(queryClient);
      return {
        entityId: saved.id,
        number: saved.number,
        code: saved.code,
        action: card.action,
        balanceAfter: null,
        cashAfter: null,
      };
    },
  });
  const problems = previewRefusal(total.rowErrors, tried) ?? error;
  const shown = (path: string) => fieldError(problems, path);

  const boxes: BoxSpec[] = [
    {
      key: 'shares',
      required: true,
      wide: true,
      node: (
        <SharesBlock
          mode={mode}
          rows={rows}
          places={places}
          total={total}
          error={problems}
          defaultHelp={
            <Localized
              id={
                defaults.data?.from_last_trip === true
                  ? 'trips-share-default-last'
                  : 'trips-share-default-firm'
              }
            >
              <p className="type-body text-ink-muted" />
            </Localized>
          }
          onChange={onChange}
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
      key: 'market',
      required: false,
      node: (
        <TextBox
          name="market"
          labelId="trips-field-market"
          value={v['market'] ?? ''}
          onChange={onChange}
          error={shown('market')}
        />
      ),
    },
    {
      key: 'note',
      required: false,
      node: (
        <TextBox
          name="note"
          labelId="trips-field-note"
          value={v['note'] ?? ''}
          onChange={onChange}
          error={shown('note')}
        />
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
            <Localized id="assistant-draft-ventures-new-trip-no-money">
              <p className="type-body text-ink" />
            </Localized>
            <SourceEffect rows={mode === null ? [] : rows} />
            <WarningNotes warnings={noted} />
            <SaveRefusal
              error={problems}
              fieldsShown={[
                ...TRIP_FIELD_PATHS.filter((path) => path !== 'partners'),
                ...rows.flatMap((_, index) => [
                  `partners[${String(index)}].share`,
                  `partners[${String(index)}].source`,
                ]),
              ]}
            />
          </CardPart>
        }
      />
    </div>
  );
}
