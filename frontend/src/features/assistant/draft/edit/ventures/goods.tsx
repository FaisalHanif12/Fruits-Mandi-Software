// The edit cards of goods that arrived from a garden and of a purchase on a trip (plan 113 D5, PRD FR-7.70, FR-7.95).
// The card is one line (`l1_…`). Goods that have moved on take only the day to sell and the split between the two
// shops, each by its own command; one draft saves once, so two such changes are made one at a time.

import { useQuery } from '@tanstack/react-query';
import { pickedOf } from '../../../../../shared/accounts';
import { isoToDisplayDate, useGrouping } from '../../../../../shared/format';
import {
  ARRIVAL_EDIT_FIELD_PATHS,
  arrivalEditDraftOf,
  buildArrivalEdit,
  gardensArrivalEditPreview,
  gardensArrivalGet,
  readAgainAfterGarden,
} from '../../../../gardens';
import {
  PURCHASE_EDIT_FIELD_PATHS,
  buildPurchaseEdit,
  purchaseEditDraftOf,
  purchasesEditPreview,
  readAgainAfterPurchase,
  usePurchase,
} from '../../../../purchases';
import { tripsGet } from '../../../../trips';
import { DateBox, MasterBox, MoneyBox, QtyBox, TextBox } from '../../forms/boxes';
import { recordIdOf, recordKey, textOrNull, valuesOf } from '../../forms/fields';
import type { BoxSpec } from '../../forms/parts';
import type { DraftFormProps } from '../../forms/types';
import { SourcesBox } from '../../forms/venture-parts';
import {
  arrivalEditFromCard,
  arrivalSellDateFromCard,
  arrivalSplitFromCard,
  purchaseEditFromCard,
  purchaseSellDateFromCard,
  purchaseSplitFromCard,
} from '../api';
import { changedText, editOf, over } from '../model';
import { dayTyped, goodsOver, sourcesOver, typed } from './over';
import { VentureName } from './parts';
import { VentureEditFrame, type DirectSave } from './VentureEditFrame';

type Shown = (path: string) => React.ReactNode;

const DIRECT_LABELS: Readonly<Record<string, string>> = {
  sell_date: 'glossary-sell-date',
  l1_other_qty: 'goods-line-col-other-qty',
  l1_shop_name: 'goods-line-col-shop',
};

const picked = (id: number) => pickedOf({ id, code: '', name_ur: '', name_en: '' });

/** Which of the three kinds of change the card now holds. */
function changesOf(props: DraftFormProps) {
  const { card } = props;
  const changed = (key: string) => {
    const text = changedText(card, key);
    return text !== undefined && text !== card.fields.find((field) => field.key === key)?.old;
  };
  return {
    /** The goods have moved on: the card has no box for the goods themselves. */
    locked: !card.fields.some((field) => field.key === 'l1_qty'),
    split: changed('l1_other_qty') || changed('l1_shop_name'),
    sell: changed('sell_date'),
    goods: ['l1_item', 'l1_packing', 'l1_qty', 'l1_weight'].some(changed),
  };
}

/** The boxes of the one line, those the card has, in the order the screens ask them. */
function lineBoxes(props: DraftFormProps, shown: Shown, purchase: boolean): BoxSpec[] {
  const { card, onChange } = props;
  const v = valuesOf(card);
  const record = (letter: 'i' | 'p') => (key: string, chosen: string) => {
    const id = recordIdOf(chosen);
    onChange(key, id === null ? '' : recordKey(letter, id));
  };
  const money = (key: string, labelId: string, path: string, required: boolean): BoxSpec => ({
    key,
    required,
    node: (
      <MoneyBox
        name={key}
        labelId={labelId}
        value={v[key] ?? ''}
        onChange={onChange}
        error={shown(path)}
      />
    ),
  });
  const qty = (key: string, labelId: string, path: string, required: boolean): BoxSpec => ({
    key,
    required,
    node: (
      <QtyBox
        name={key}
        labelId={labelId}
        value={v[key] ?? ''}
        onChange={onChange}
        error={shown(path)}
      />
    ),
  });
  const boxes: BoxSpec[] = [
    {
      key: 'l1_item',
      required: true,
      node: (
        <MasterBox
          name="l1_item"
          labelId="glossary-qism-maal"
          scope="item"
          value={v['l1_item'] ?? ''}
          onChange={record('i')}
          error={shown('item_id')}
        />
      ),
    },
    {
      key: 'l1_packing',
      required: true,
      node: (
        <MasterBox
          name="l1_packing"
          labelId="glossary-packing"
          scope="packing"
          value={v['l1_packing'] ?? ''}
          onChange={record('p')}
          error={shown('packing_id')}
        />
      ),
    },
    qty('l1_qty', 'goods-line-col-qty', 'qty', true),
    qty('l1_weight', 'goods-line-col-weight', 'weight', false),
    ...(purchase
      ? [
          money('l1_rate', 'goods-line-col-rate', 'rate', true),
          money('l1_freight', 'glossary-kiraya', 'freight', false),
          money('l1_labour', 'glossary-mazdoori', 'labour', false),
          money('l1_other_cost', 'purchases-field-other-cost', 'other_cost', false),
        ]
      : []),
    {
      key: 'sell_date',
      required: false,
      node: (
        <DateBox
          name="sell_date"
          labelId="glossary-sell-date"
          value={v['sell_date'] ?? ''}
          onChange={onChange}
          error={shown('sell_date')}
        />
      ),
    },
    qty('l1_other_qty', 'goods-line-col-other-qty', 'other_qty', false),
    {
      key: 'l1_shop_name',
      required: false,
      node: (
        <TextBox
          name="l1_shop_name"
          labelId="goods-line-col-shop"
          value={v['l1_shop_name'] ?? ''}
          onChange={onChange}
          error={shown('shop_name')}
        />
      ),
    },
  ];
  return boxes.filter((box) => card.fields.some((field) => field.key === box.key));
}

export function ArrivalEdit(props: DraftFormProps) {
  const { card } = props;
  const id = card.entity_id;
  const row = useQuery({
    queryKey: ['assistant-draft', 'edit-arrival', id],
    queryFn: () => gardensArrivalGet(id ?? 0),
    enabled: id !== null,
    staleTime: 0,
    gcTime: 0,
  }).data;
  const version = editOf(card)?.version ?? row?.version;
  const change = changesOf(props);
  const arrival =
    row === undefined
      ? null
      : buildArrivalEdit(goodsOver(arrivalEditDraftOf(row), card, picked), row.garden.id);
  const input =
    arrival === null || id === null || version === undefined
      ? null
      : { id, version, arrival, reason: '' };

  // The split is not saved by the arrival's own edit: it, and a locked arrival's day, have their own commands.
  const directly = (): DirectSave | undefined => {
    if (row === undefined || version === undefined) return undefined;
    if (change.split && (change.locked || (!change.sell && !change.goods))) {
      return {
        labels: DIRECT_LABELS,
        save: (origin) =>
          arrivalSplitFromCard(
            {
              id: row.id,
              version,
              other_qty: over(card, 'l1_other_qty', String(row.qty_other), typed),
              shop_name: over(card, 'l1_shop_name', row.shop_name, textOrNull),
            },
            origin,
          ),
      };
    }
    if (!change.locked) return undefined;
    return {
      labels: DIRECT_LABELS,
      save: (origin) =>
        arrivalSellDateFromCard(
          {
            id: row.id,
            version,
            sell_date: over(card, 'sell_date', isoToDisplayDate(row.sell_date), dayTyped),
          },
          origin,
        ),
    };
  };
  const two = change.split && (change.sell || (!change.locked && change.goods));

  return (
    <VentureEditFrame
      {...props}
      input={input}
      preview={gardensArrivalEditPreview}
      save={(asked, proof, _confirmed, origin) =>
        arrivalEditFromCard({ ...asked, reason: proof.reason }, origin)
      }
      readAgain={readAgainAfterGarden}
      saved={row}
      direct={directly()}
      oneAtATime={two}
      boxes={(shown) => [
        {
          key: 'garden',
          required: true,
          pair: true,
          node: <VentureName kind="garden" venture={row?.garden} />,
        },
        ...lineBoxes(props, shown, false),
      ]}
      fieldsShown={[
        ...ARRIVAL_EDIT_FIELD_PATHS.filter((path) => path !== 'date' && path !== 'note'),
        'other_qty',
        'shop_name',
      ]}
    />
  );
}

export function PurchaseEdit(props: DraftFormProps) {
  const { card, onChange } = props;
  const grouping = useGrouping();
  const id = card.entity_id;
  const row = usePurchase(id).data;
  const tripId = row?.trip.id ?? null;
  // The partners of the trip, for the sources of the money.
  const trip = useQuery({
    queryKey: ['assistant-draft', 'edit-purchase-trip', tripId],
    queryFn: () => tripsGet({ id: tripId ?? 0, entries_offset: 0, entries_limit: 1 }),
    enabled: tripId !== null,
    staleTime: 0,
    gcTime: 0,
  }).data?.row;
  const version = editOf(card)?.version ?? row?.version;
  const change = changesOf(props);

  const purchaseOf = (confirm: boolean) => {
    if (row === undefined || trip === undefined) return null;
    const saved = goodsOver(purchaseEditDraftOf(row, row.parts, grouping), card, picked);
    return buildPurchaseEdit(
      {
        ...saved,
        rate: over(card, 'l1_rate', saved.rate, typed),
        freight: over(card, 'l1_freight', saved.freight, typed),
        labour: over(card, 'l1_labour', saved.labour, typed),
        otherCost: over(card, 'l1_other_cost', saved.otherCost, typed),
        otherQty: over(card, 'l1_other_qty', saved.otherQty, typed),
        shopName: over(card, 'l1_shop_name', saved.shopName, typed),
        sources: sourcesOver(saved.sources, card, trip.partners),
      },
      trip.id,
      trip.partners,
      confirm,
    );
  };
  const purchase = purchaseOf(false);
  const input =
    purchase === null || id === null || version === undefined
      ? null
      : { id, version, purchase, reason: '' };

  const directly = (): DirectSave | undefined => {
    if (!change.locked || row === undefined || version === undefined) return undefined;
    return {
      labels: DIRECT_LABELS,
      save: (origin) =>
        change.split
          ? purchaseSplitFromCard(
              {
                id: row.id,
                version,
                other_qty: over(card, 'l1_other_qty', String(row.qty_other), typed),
                shop_name: over(card, 'l1_shop_name', row.shop_name, textOrNull),
              },
              origin,
            )
          : purchaseSellDateFromCard(
              {
                id: row.id,
                version,
                sell_date: over(card, 'sell_date', isoToDisplayDate(row.sell_date), dayTyped),
              },
              origin,
            ),
    };
  };
  const two = change.locked && change.split && change.sell;

  return (
    <VentureEditFrame
      {...props}
      input={input}
      preview={purchasesEditPreview}
      save={(asked, proof, confirmed, origin) =>
        purchaseEditFromCard(
          { ...asked, purchase: purchaseOf(confirmed) ?? asked.purchase, reason: proof.reason },
          origin,
        )
      }
      readAgain={readAgainAfterPurchase}
      saved={row}
      direct={directly()}
      oneAtATime={two}
      boxes={(shown) => [
        {
          key: 'trip',
          required: true,
          pair: true,
          node: <VentureName kind="trip" venture={row?.trip} />,
        },
        ...lineBoxes(props, shown, true),
        {
          key: 'sources',
          required: false,
          wide: true,
          node:
            trip === undefined || change.locked ? null : (
              <SourcesBox partners={trip.partners} v={valuesOf(card)} onChange={onChange} />
            ),
        },
      ]}
      fieldsShown={PURCHASE_EDIT_FIELD_PATHS.filter((path) => path !== 'date' && path !== 'note')}
    />
  );
}
