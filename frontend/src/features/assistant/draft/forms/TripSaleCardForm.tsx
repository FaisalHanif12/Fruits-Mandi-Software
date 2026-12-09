// The small form of a دوسری دکان میں فروخت of a trip inside the entry card (plan 113 Section 13.5, PRD FR-12.32, FR-12.41,
// C21, C25, FR-7.94): which trip, which purchase with goods left for another shop, the نگ sold, the money received, the
// shop (filled from the purchase) and a note. The effect is the screen's own `trips_other_sale_preview`; the save is the
// screen's own `trips_other_sale_save` with the origin `assistant`. Nothing here works out money (CLAUDE.md rule 1).

import { Localized, useLocalization } from '@fluent/react';
import { useQueryClient } from '@tanstack/react-query';
import type { OtherSaleInput } from '../../../../bindings/OtherSaleInput';
import type { OtherSalePreview } from '../../../../bindings/OtherSalePreview';
import { assistantOrigin } from '../../../../shared/api';
import { usePreviewQuery } from '../../../../shared/hooks';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { formNavigationProps } from '../../../../shared/keyboard';
import { Field, Select, fieldError } from '../../../../shared/ui';
import { previewRefusal } from '../../../cashbook';
import {
  OtherShopNone,
  offeredForOtherShop,
  purchaseNumberText,
  shopAfterPicking,
  useTripStockPurchases,
} from '../../../purchases';
import {
  OtherSaleNumbersCard,
  SALE_FIELD_PATHS,
  buildEntrySale,
  readAgainAfterTrip,
  tripsOtherSalePreview,
  tripsOtherSaleSave,
} from '../../../trips';
import { DateBox, MoneyBox, QtyBox, TextBox } from './boxes';
import { dateShown, isEmpty, recordIdOf, recordKey, valuesOf } from './fields';
import {
  AmountWords,
  Boxes,
  CardPart,
  SaveRefusal,
  WarningNotes,
  noteWarnings,
  useStartAt,
  type BoxSpec,
} from './parts';
import type { DraftFormProps } from './types';
import { useCardForm, useStable } from './useCardForm';
import { VentureBox, useOpenTrips } from './venture-parts';

/** The purchases of the trip that still have نگ for another shop (PRD FR-12.41), as the trip screen offers them. */
export function PurchaseChoice({
  tripId,
  value,
  shop,
  onChange,
  error,
}: {
  tripId: number;
  value: string;
  shop: string;
  onChange: (key: string, text: string) => void;
  error: React.ReactNode;
}) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const list = useTripStockPurchases(tripId);
  const purchases = list.data?.pages.flatMap((page) => page.rows) ?? [];
  const id = recordIdOf(value);
  const chosen = id === null ? '' : String(id);
  const offered = offeredForOtherShop(purchases, chosen);
  if (offered.length === 0) return list.isPending ? null : <OtherShopNone kind="purchase" />;
  return (
    <div data-box="purchase">
      <Field label={<Localized id="trips-sale-purchase" />} error={error}>
        {(props) => (
          <Select
            {...props}
            value={chosen === '' ? undefined : chosen}
            onChange={(next) => {
              const previous = purchases.find((row) => String(row.id) === chosen);
              const picked = purchases.find((row) => String(row.id) === next);
              onChange('purchase', recordKey('u', Number(next)));
              onChange('shop', shopAfterPicking(shop, previous?.shop_name, picked?.shop_name));
            }}
            options={offered.map((row) => ({
              value: String(row.id),
              label: l10n.getString('trips-sale-purchase-option', {
                number: purchaseNumberText(row.number, (key, vars) => l10n.getString(key, vars)),
                item: displayName(row.item, language),
                packing: displayName(row.packing, language),
                other_left: String(row.qty_other_left),
              }),
            }))}
          />
        )}
      </Field>
    </div>
  );
}

export function TripSaleCardForm({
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
  const tripId = recordIdOf(v['trip'] ?? '');
  const purchaseId = recordIdOf(v['purchase'] ?? '');

  const inputOf = (): OtherSaleInput =>
    buildEntrySale(
      {
        type: 'other_sale',
        date: dateShown(v['date'] ?? ''),
        amount: v['amount'] ?? '',
        note: v['note'] ?? '',
        sources: {},
        purchase: { sellDate: '' },
        cost: { reason: '' },
        sale: {
          shop: v['shop'] ?? '',
          purchaseId: purchaseId === null ? '' : String(purchaseId),
          qty: v['qty'] ?? '',
        },
      },
      tripId ?? 0,
    );
  const filled = !isEmpty(v['amount']) || !isEmpty(v['qty']);
  const asked = useStable(tripId === null || !filled ? null : inputOf());
  const { query, current } = usePreviewQuery<OtherSaleInput, OtherSalePreview>(
    ['assistant-draft', 'trip-sale-preview'],
    asked,
    tripsOtherSalePreview,
  );
  const preview = asked === null ? undefined : query.data;
  const noted = noteWarnings(preview?.warnings, card);
  const complete =
    card.fields.filter((field) => field.required).every((field) => !isEmpty(field.text)) &&
    tripId !== null &&
    purchaseId !== null &&
    !isEmpty(v['qty']) &&
    !isEmpty(v['amount']);
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    blocked: !current || (preview?.errors.length ?? 0) > 0,
    warnings: noted.map((warning) => warning.code),
    cashNeedsConfirm: false,
    save: async () => {
      const saved = await tripsOtherSaleSave(inputOf(), assistantOrigin(card.draft_id));
      await readAgainAfterTrip(queryClient);
      return {
        entityId: saved.id,
        number: saved.number,
        code: null,
        action: card.action,
        balanceAfter: null,
        cashAfter: null,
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
          onChange={(key, text) => {
            // The goods picked belong to the trip: another trip starts the choice again.
            if (text !== v['trip'] && !isEmpty(v['purchase'])) onChange('purchase', '');
            onChange(key, text);
          }}
          error={shown('trip_id')}
        />
      ),
    },
    {
      key: 'purchase',
      required: true,
      wide: true,
      node:
        tripId === null ? null : (
          <PurchaseChoice
            tripId={tripId}
            value={v['purchase'] ?? ''}
            shop={v['shop'] ?? ''}
            onChange={onChange}
            error={shown('purchase_id')}
          />
        ),
    },
    {
      key: 'qty',
      required: true,
      node: (
        <QtyBox
          name="qty"
          labelId="trips-sale-qty"
          value={v['qty'] ?? ''}
          onChange={onChange}
          error={shown('qty')}
        />
      ),
    },
    {
      key: 'amount',
      required: true,
      node: (
        <MoneyBox
          name="amount"
          labelId="trips-sale-amount"
          value={v['amount'] ?? ''}
          onChange={onChange}
          error={shown('amount')}
          words={<AmountWords text={v['amount'] ?? ''} />}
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
      key: 'shop',
      required: false,
      node: (
        <TextBox
          name="shop"
          labelId="trips-sale-shop"
          value={v['shop'] ?? ''}
          onChange={onChange}
          error={shown('shop')}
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
            {preview?.numbers == null ? (
              <Localized id="assistant-draft-form-effect-wait">
                <p className="type-body text-ink-muted" />
              </Localized>
            ) : (
              <OtherSaleNumbersCard numbers={preview.numbers} empty={false} />
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={error} fieldsShown={SALE_FIELD_PATHS} />
          </CardPart>
        }
      />
    </div>
  );
}
