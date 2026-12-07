// Writing trip goods off inside the entry card (plan 113 Section 13.5, PRD FR-12.28, FR-7.94): which trip, which purchase
// with goods left, the نگ and why. The card keeps the purchase; the trip is that purchase's, or the one picked to find it. There is no preview command for a write-off, so the effect is what the backend says
// now: the نگ and the cost left in the purchase and the trip's result, with the words that nothing is posted. The save is
// the screen's own `purchases_write_off` with the origin `assistant`. Nothing here works out money (CLAUDE.md rule 1).

import { Localized, useLocalization } from '@fluent/react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { assistantOrigin } from '../../../../shared/api';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { formNavigationProps } from '../../../../shared/keyboard';
import { CalcInfo, Field, Notice, Num, Select, fieldError } from '../../../../shared/ui';
import {
  purchaseNumberText,
  purchasesGet,
  purchasesWriteOff,
  readAgainAfterPurchase,
  useTripStockPurchases,
} from '../../../purchases';
import { QtyBox, TextBox } from './boxes';
import { isEmpty, recordIdOf, recordKey, valuesOf } from './fields';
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
import { VentureBox, useOpenTrips } from './venture-parts';

const FIELD_PATHS = ['purchase_id', 'qty', 'reason'];

/** The purchase choice and, once chosen, what is left in it now (the backend's figures). */
function Purchases({
  tripId,
  value,
  onChange,
  error,
}: {
  tripId: number;
  value: string;
  onChange: (key: string, text: string) => void;
  error: React.ReactNode;
}) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const list = useTripStockPurchases(tripId);
  const purchases = list.data?.pages.flatMap((page) => page.rows) ?? [];
  const id = recordIdOf(value);
  const chosen = purchases.find((row) => row.id === id);
  if (purchases.length === 0) {
    return list.isPending ? null : (
      <Notice tone="info">
        <Localized id="assistant-draft-ventures-no-stock" />
      </Notice>
    );
  }
  return (
    <div className="flex flex-col gap-1" data-box="purchase">
      <Field label={<Localized id="trips-sale-purchase" />} error={error}>
        {(props) => (
          <Select
            {...props}
            value={id === null ? undefined : String(id)}
            onChange={(next) => {
              onChange('purchase', recordKey('u', Number(next)));
            }}
            options={purchases.map((row) => ({
              value: String(row.id),
              label: l10n.getString('assistant-draft-ventures-write-off-option', {
                number: purchaseNumberText(row.number, (key, vars) => l10n.getString(key, vars)),
                item: displayName(row.item, language),
                packing: displayName(row.packing, language),
                remaining: String(row.qty_left),
              }),
            }))}
          />
        )}
      </Field>
      {chosen === undefined ? null : (
        <p className="flex flex-wrap items-baseline gap-x-6 gap-y-1 type-body text-ink">
          <span className="flex items-baseline gap-2">
            <Localized id="assistant-draft-ventures-cost-left" />
            <Num paisa={chosen.cost_left_paisa} />
          </span>
        </p>
      )}
    </div>
  );
}

export function TripWriteOffCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const v = valuesOf(card);
  const root = useStartAt(autoFocusKey);
  const queryClient = useQueryClient();
  const trips = useOpenTrips();
  const purchaseId = recordIdOf(v['purchase'] ?? '');
  const picked = useQuery({
    queryKey: ['assistant-draft', 'purchase', purchaseId],
    queryFn: () => purchasesGet(purchaseId ?? 0),
    enabled: purchaseId !== null,
    staleTime: 0,
  });
  const tripId = recordIdOf(v['trip'] ?? '') ?? picked.data?.trip.id ?? null;
  const trip = trips.rows.find((row) => row.id === tripId);
  const noted = noteWarnings(undefined, card);
  const complete =
    card.fields.filter((field) => field.required).every((field) => !isEmpty(field.text)) &&
    purchaseId !== null &&
    !isEmpty(v['qty']) &&
    !isEmpty(v['reason']);
  const { error } = useCardForm({
    onState,
    registerSave,
    complete,
    blocked: false,
    warnings: noted.map((warning) => warning.code),
    cashNeedsConfirm: false,
    save: async () => {
      const done = await purchasesWriteOff(
        purchaseId ?? 0,
        (v['qty'] ?? '').trim(),
        (v['reason'] ?? '').trim(),
        assistantOrigin(card.draft_id),
      );
      await readAgainAfterPurchase(queryClient);
      // The saved line names the purchase the goods were taken from, by its number.
      const purchase = await purchasesGet(done.purchase_id);
      return {
        entityId: done.move_id,
        number: purchase.number,
        code: null,
        action: card.action,
        balanceAfter: null,
        cashAfter: null,
      };
    },
  });
  const shown = (path: string) => fieldError(error, path);

  const boxes: BoxSpec[] = [
    {
      key: 'trip',
      required: true,
      wide: true,
      // The trip and its goods on one row, so the card needs no scrolling at 1366 x 768 (FR-7.97).
      node: (
        <div className="grid grid-cols-3 items-start gap-x-4">
          <VentureBox
            kind="trip"
            value={tripId === null ? '' : recordKey('r', tripId)}
            rows={trips.rows}
            pending={trips.pending}
            failed={trips.failed}
            onChange={(key, text) => {
              // The goods picked belong to the trip: another trip starts the choice again.
              if (purchaseId !== null) onChange('purchase', '');
              onChange(key, text);
            }}
          />
          {tripId === null ? null : (
            <div className="col-span-2 min-w-0">
              <Purchases
                tripId={tripId}
                value={v['purchase'] ?? ''}
                onChange={onChange}
                error={shown('purchase_id')}
              />
            </div>
          )}
        </div>
      ),
    },
    {
      key: 'qty',
      required: true,
      node: (
        <QtyBox
          name="qty"
          labelId="purchases-write-off-qty"
          value={v['qty'] ?? ''}
          onChange={onChange}
          error={shown('qty')}
        />
      ),
    },
    {
      key: 'reason',
      required: true,
      node: (
        <TextBox
          name="reason"
          labelId="purchases-write-off-reason"
          value={v['reason'] ?? ''}
          onChange={onChange}
          error={shown('reason')}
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
            <Notice tone="info">
              <Localized id="assistant-draft-ventures-write-off-effect" />
            </Notice>
            {trip === undefined ? null : (
              <p className="flex flex-wrap items-baseline gap-2 type-body text-ink">
                {/* Nothing previews a write-off, so the label says plainly that this is the result before it. */}
                <Localized id="assistant-draft-ventures-trip-result-before" />
                <Num paisa={trip.result_paisa} />
                <CalcInfo working={trip.result_working} inCell />
              </p>
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={error} fieldsShown={FIELD_PATHS} />
          </CardPart>
        }
      />
    </div>
  );
}
