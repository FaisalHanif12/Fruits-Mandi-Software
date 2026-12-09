// The edit cards of the money entries of a garden (installment, cost, sale in another shop) and of a market trip (cost,
// sale in another shop), plan 113 D5. Each lays the card over the screen's own draft of the saved entry and asks the
// screen's own edit preview (PRD FR-7.70, FR-7.95).

import { useLocalization } from '@fluent/react';
import { useGrouping } from '../../../../../shared/format';
import {
  ENTRY_FIELD_PATHS,
  buildEntry,
  draftOfGardenEntry,
  gardensEntryEditPreview,
  readAgainAfterGarden,
} from '../../../../gardens';
import {
  COST_FIELD_PATHS,
  SALE_FIELD_PATHS,
  buildEntryCost,
  buildEntrySale,
  draftOfEntry,
  readAgainAfterTrip,
  tripsCostEditPreview,
  tripsOtherSaleEditPreview,
} from '../../../../trips';
import { MoneyBox, QtyBox, TextBox } from '../../forms/boxes';
import { recordIdOf, valuesOf } from '../../forms/fields';
import { ArrivalChoice } from '../../forms/GardenEntryCardForm';
import { AmountWords, type BoxSpec } from '../../forms/parts';
import { PurchaseChoice } from '../../forms/TripSaleCardForm';
import type { DraftFormProps } from '../../forms/types';
import { SourcesBox } from '../../forms/venture-parts';
import { gardenEntryEditFromCard, tripCostEditFromCard, tripSaleEditFromCard } from '../api';
import { editOf, over } from '../model';
import { chosenId, sourcesOver, typed } from './over';
import { useGardenEntry, useTripEntry } from './parts';
import { VentureEditFrame } from './VentureEditFrame';

type Shown = (path: string) => React.ReactNode;

/** An amount with its words under it. */
function amountBox(props: DraftFormProps, labelId: string, shown: Shown): BoxSpec {
  const value = valuesOf(props.card)['amount'] ?? '';
  return {
    key: 'amount',
    required: true,
    node: (
      <MoneyBox
        name="amount"
        labelId={labelId}
        value={value}
        onChange={props.onChange}
        error={shown('amount')}
        words={<AmountWords text={value} />}
      />
    ),
  };
}

function textBox(
  props: DraftFormProps,
  key: 'reason' | 'shop' | 'note',
  labelId: string,
  required: boolean,
  shown: Shown,
): BoxSpec {
  return {
    key,
    required,
    node: (
      <TextBox
        name={key}
        labelId={labelId}
        value={valuesOf(props.card)[key] ?? ''}
        onChange={props.onChange}
        error={shown(key)}
      />
    ),
  };
}

function qtyBox(props: DraftFormProps, labelId: string, shown: Shown): BoxSpec {
  return {
    key: 'qty',
    required: true,
    node: (
      <QtyBox
        name="qty"
        labelId={labelId}
        value={valuesOf(props.card)['qty'] ?? ''}
        onChange={props.onChange}
        error={shown('qty')}
      />
    ),
  };
}

type GardenMoneyKind = 'installment' | 'cost' | 'other_sale';

export function GardenEntryEdit(props: DraftFormProps) {
  const { card, onChange } = props;
  const { l10n } = useLocalization();
  const grouping = useGrouping();
  const v = valuesOf(card);
  const kind: GardenMoneyKind =
    card.action === 'garden_cost'
      ? 'cost'
      : card.action === 'garden_other_sale'
        ? 'other_sale'
        : 'installment';
  const gardenId = recordIdOf(v['garden'] ?? '');
  const { garden, row } = useGardenEntry(gardenId, card.entity_id, kind);
  const version = editOf(card)?.version ?? row?.version ?? null;

  const entryOf = (confirm: boolean) => {
    if (garden === undefined || row === undefined) return null;
    const saved = draftOfGardenEntry(row, grouping, (id) => l10n.getString(id));
    return buildEntry(
      {
        ...saved,
        amount: over(card, 'amount', saved.amount, typed),
        reason: over(card, 'reason', saved.reason, typed),
        note: over(card, 'note', saved.note, typed),
        shop: over(card, 'shop', saved.shop, typed),
        qty: over(card, 'qty', saved.qty, typed),
        arrivalId: over(card, 'arrival', saved.arrivalId, chosenId),
        sources: sourcesOver(saved.sources, card, garden.partners),
      },
      garden.id,
      garden.partners,
      confirm,
    );
  };
  const entry = entryOf(false);
  const input =
    entry === null || card.entity_id === null || version === null
      ? null
      : {
          id: card.entity_id,
          version,
          entry,
          reason: '',
          confirm_cash_below_zero: false,
        };

  const sale = kind === 'other_sale';
  const boxes = (shown: Shown): BoxSpec[] => [
    ...(sale
      ? [
          {
            key: 'arrival',
            required: false,
            pair: true,
            node:
              gardenId === null ? null : (
                <ArrivalChoice
                  gardenId={gardenId}
                  value={v['arrival'] ?? ''}
                  shop={v['shop'] ?? ''}
                  onChange={onChange}
                  error={shown('arrival_id')}
                />
              ),
          },
          qtyBox(props, 'gardens-sale-qty', shown),
          amountBox(props, 'gardens-sale-amount', shown),
          textBox(props, 'shop', 'gardens-sale-shop', false, shown),
          textBox(props, 'note', 'gardens-field-note', false, shown),
        ]
      : [
          amountBox(
            props,
            kind === 'cost' ? 'gardens-cost-amount' : 'gardens-installment-amount',
            shown,
          ),
          textBox(props, 'reason', 'gardens-payment-reason', true, shown),
          {
            key: 'sources',
            required: false,
            wide: true,
            node:
              garden === undefined ? null : (
                <SourcesBox partners={garden.partners} v={v} onChange={onChange} />
              ),
          },
        ]),
  ];

  return (
    <VentureEditFrame
      {...props}
      input={input}
      preview={gardensEntryEditPreview}
      save={(asked, proof, confirmed, origin) =>
        gardenEntryEditFromCard(
          {
            ...asked,
            entry: entryOf(confirmed) ?? asked.entry,
            reason: proof.reason,
            confirm_cash_below_zero: confirmed,
          },
          origin,
        )
      }
      readAgain={readAgainAfterGarden}
      saved={row}
      boxes={boxes}
      fieldsShown={ENTRY_FIELD_PATHS[kind].filter((path) => path !== 'date')}
    />
  );
}

export function TripCostEdit(props: DraftFormProps) {
  const { card, onChange } = props;
  const grouping = useGrouping();
  const v = valuesOf(card);
  const { trip, row } = useTripEntry(recordIdOf(v['trip'] ?? ''), card.entity_id, 'cost');
  const version = editOf(card)?.version ?? row?.version ?? null;

  const costOf = (confirm: boolean) => {
    if (trip === undefined || row === undefined) return null;
    const saved = draftOfEntry(row, grouping);
    return buildEntryCost(
      {
        ...saved,
        amount: over(card, 'amount', saved.amount, typed),
        cost: { reason: over(card, 'reason', saved.cost.reason, typed) },
        sources: sourcesOver(saved.sources, card, trip.partners),
      },
      trip.id,
      trip.partners,
      confirm,
    );
  };
  const cost = costOf(false);
  const input =
    cost === null || card.entity_id === null || version === null
      ? null
      : { id: card.entity_id, version, cost, reason: '' };

  return (
    <VentureEditFrame
      {...props}
      input={input}
      preview={tripsCostEditPreview}
      save={(asked, proof, confirmed, origin) =>
        tripCostEditFromCard(
          { ...asked, cost: costOf(confirmed) ?? asked.cost, reason: proof.reason },
          origin,
        )
      }
      readAgain={readAgainAfterTrip}
      saved={row}
      boxes={(shown) => [
        amountBox(props, 'trips-cost-amount', shown),
        textBox(props, 'reason', 'trips-cost-reason', true, shown),
        {
          key: 'sources',
          required: false,
          wide: true,
          node:
            trip === undefined ? null : (
              <SourcesBox partners={trip.partners} v={v} onChange={onChange} />
            ),
        },
      ]}
      fieldsShown={COST_FIELD_PATHS.filter((path) => path !== 'date')}
    />
  );
}

export function TripSaleEdit(props: DraftFormProps) {
  const { card, onChange } = props;
  const grouping = useGrouping();
  const v = valuesOf(card);
  const tripId = recordIdOf(v['trip'] ?? '');
  const { trip, row } = useTripEntry(tripId, card.entity_id, 'other_sale');
  const version = editOf(card)?.version ?? row?.version ?? null;

  const saleOf = () => {
    if (trip === undefined || row === undefined) return null;
    const saved = draftOfEntry(row, grouping);
    return buildEntrySale(
      {
        ...saved,
        amount: over(card, 'amount', saved.amount, typed),
        sale: {
          shop: over(card, 'shop', saved.sale.shop, typed),
          purchaseId: over(card, 'purchase', saved.sale.purchaseId, chosenId),
          qty: over(card, 'qty', saved.sale.qty, typed),
        },
      },
      trip.id,
    );
  };
  const sale = saleOf();
  const input =
    sale === null || card.entity_id === null || version === null
      ? null
      : { id: card.entity_id, version, sale, reason: '', confirm_cash_below_zero: false };

  return (
    <VentureEditFrame
      {...props}
      input={input}
      preview={tripsOtherSaleEditPreview}
      save={(asked, proof, confirmed, origin) =>
        tripSaleEditFromCard(
          { ...asked, reason: proof.reason, confirm_cash_below_zero: confirmed },
          origin,
        )
      }
      readAgain={readAgainAfterTrip}
      saved={row}
      boxes={(shown) => [
        {
          key: 'purchase',
          required: false,
          pair: true,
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
        qtyBox(props, 'trips-sale-qty', shown),
        amountBox(props, 'trips-sale-amount', shown),
        textBox(props, 'shop', 'trips-sale-shop', false, shown),
      ]}
      fieldsShown={SALE_FIELD_PATHS.filter((path) => path !== 'date' && path !== 'note')}
    />
  );
}
