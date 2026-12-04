// A lot of trip goods (PRD 12.3, FR-12.26). When the seller of a lot is اپنا مال, the goods come
// from one purchase of an open trip with stock left. This panel is for the selected lot and holds:
// the mark "Trip goods", the choice of the purchase with its trip, what the purchase has (bought,
// sold, written off, left, cost left), and, once the backend can work the lot out, what the lot
// gives: the commission (firm income), the seller credit that goes to the trip's partners with
// each one's part (C25), the cost of the goods sold (C21) and the result. Every number is the
// backend's, with the working behind its ⓘ (Code Standards F42).
//
// - It sits UNDER the sale lines, never between the lots and the lines, so entry is not broken
//   by it (plan 111 I5, Umar 04-12-2026). Only a new lot that has no purchase yet shows the
//   choice (`OwnPurchaseCard`) under the lots grid, because it is the next thing to enter there.
// - Choosing a purchase fills the item and packing of the lot from it and the quantity with what
//   the purchase has left, like values typed, in the visible cells (NFR-USE-27, Code Standards F43).
//   The item and packing follow the purchase, so they are shown and not typed on this lot.
// - The lot must sell exactly the quantity it takes from the purchase (ERR_OWN_LOT_NOT_FULLY_SOLD,
//   shown at the quantity cell); the rest of the purchase stays in stock for another بکری.
// - A saved lot (an edit) keeps its purchase: the choice is shown and not changed.
// - Cash paid and the advance tick are hidden on this lot, and freight starts at 0 (FR-12.26).
//
// The value is text on the lot's row (the id of the purchase), so a language switch keeps it (F39).

import { Localized, useLocalization } from '@fluent/react';
import { PackageOpen, TriangleAlert } from 'lucide-react';
import { useMemo } from 'react';
import type { LotPreview } from '../../../bindings/LotPreview';
import type { UiError } from '../../../bindings/UiError';
import { pickedOf } from '../../../shared/accounts';
import type { EntryRow } from '../../../shared/grid';
import { displayName, useLanguage } from '../../../shared/i18n';
import { isNegativePaisa } from '../../../shared/format';
import {
  CalcInfo,
  Card,
  Fact,
  Field,
  Num,
  Select,
  ShareAmounts,
  TimedNote,
  fieldError,
} from '../../../shared/ui';
import {
  purchaseNumberText,
  usePurchase,
  usePurchasesList,
  type PurchaseRow,
} from '../../purchases';
import { useBikriDraft } from '../draft-store';
import { LOT } from '../types';

interface OwnLotPanelProps {
  row: EntryRow;
  lotIndex: number;
  error: UiError | null;
  /** The backend's answer for this lot, or undefined while it cannot be worked out. */
  lot: LotPreview | undefined;
}

/** How many tries (one for each frame, about 16 ms) the purchase choice gets to appear. */
const FOCUS_TRIES = 40;

/** Puts focus on the purchase choice of a lot, if it is on screen. */
export function focusOwnPurchase(rowId: string): boolean {
  const trigger = document.querySelector<HTMLElement>(
    `[data-own-lot-for="${CSS.escape(rowId)}"] button[role="combobox"]`,
  );
  trigger?.focus();
  return trigger !== null && document.activeElement === trigger;
}

/**
 * Like `focusOwnPurchase`, for the moment right after اپنا مال was chosen as the seller: the panel
 * is drawn a moment later, so it tries again for each frame until it is there.
 */
export function focusOwnPurchaseSoon(rowId: string): void {
  let tries = 0;
  const attempt = () => {
    if (focusOwnPurchase(rowId)) return;
    tries += 1;
    if (tries < FOCUS_TRIES) window.requestAnimationFrame(attempt);
  };
  window.setTimeout(attempt, 0);
}

interface PurchaseChoiceProps {
  row: EntryRow;
  lotIndex: number;
  error: UiError | null;
}

/** The purchases of this lot's choice: those with goods left, and the one chosen. */
function useOwnPurchases(row: EntryRow) {
  const chosenText = row.typed[LOT.purchase] ?? '';
  const chosenId =
    Number.isSafeInteger(Number(chosenText)) && Number(chosenText) > 0 ? Number(chosenText) : null;
  // The purchases with goods left, and the one chosen (which may have nothing left: an edit).
  const inStock = usePurchasesList({
    trip_id: null,
    from: null,
    to: null,
    item_id: null,
    state: 'in_stock',
    offset: 0,
    limit: 0,
    show_finished: false,
    search: null,
    sort: null,
    group_by_month: false,
  });
  const chosen = usePurchase(chosenId);
  const options = useMemo(() => {
    const rows = inStock.data?.rows ?? [];
    const found = chosen.data;
    return found !== undefined && !rows.some((candidate) => candidate.id === found.id)
      ? [found, ...rows]
      : rows;
  }, [inStock.data, chosen.data]);
  const current = options.find((candidate) => candidate.id === chosenId) ?? null;
  return { inStock, options, current };
}

/** The choice of the purchase the goods of this lot come from, with what to know about the list. */
function PurchaseChoice({
  row,
  lotIndex,
  error,
  purchases,
}: PurchaseChoiceProps & { purchases: ReturnType<typeof useOwnPurchases> }) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const stores = useBikriDraft();
  const { inStock, options, current } = purchases;
  // A saved lot of an edit keeps its purchase.
  const locked = (row.typed[LOT.lotId] ?? '') !== '';

  const say = (id: string, vars?: Record<string, string>) => l10n.getString(id, vars);
  const label = (purchase: PurchaseRow) =>
    l10n.getString('bikri-own-option', {
      number: purchaseNumberText(purchase.number, say),
      trip: purchase.trip.code,
      item: displayName(purchase.item, language),
      packing: displayName(purchase.packing, language),
      qty_left: String(purchase.qty_left),
    });

  const choose = (value: string) => {
    const purchase = options.find((candidate) => String(candidate.id) === value);
    if (purchase === undefined) return;
    stores.lots.getState().patchRow(row.rowId, {
      typed: { [LOT.purchase]: value, [LOT.qty]: String(purchase.qty_left) },
      picked: {
        [LOT.item]: pickedOf(purchase.item),
        [LOT.packing]: pickedOf(purchase.packing),
      },
    });
  };
  // The quantity is filled, so it is the next stop (PRD FR-7.14). It is asked for once the list has
  // closed: the list would otherwise give focus back to the purchase choice afterwards.
  const focusQty = () => {
    stores.lots.getState().setPendingFocus({ rowIndex: lotIndex, field: LOT.qty });
  };

  return (
    <div
      data-own-lot-for={row.rowId}
      className="grid grid-cols-1 gap-x-4 gap-y-3 normal:grid-cols-2"
    >
      <Field
        label={<Localized id="bikri-own-purchase" />}
        hint={<Localized id="bikri-own-purchase-hint" />}
        readOnly={locked}
        error={fieldError(error, `lots[${String(lotIndex)}].purchase_id`)}
        fadeError
      >
        {(control) => (
          <Select
            {...control}
            value={current === null ? undefined : String(current.id)}
            onChange={choose}
            afterChoose={focusQty}
            options={options.map((purchase) => ({
              value: String(purchase.id),
              label: label(purchase),
            }))}
          />
        )}
      </Field>
      {inStock.isError && options.length === 0 ? (
        <TimedNote>
          <Localized id="bikri-own-load-failed">
            <p className="type-body text-due" role="alert" />
          </Localized>
        </TimedNote>
      ) : !inStock.isPending && options.length === 0 ? (
        <Localized id="bikri-own-none">
          <p className="type-body text-ink-muted" role="status" />
        </Localized>
      ) : null}
    </div>
  );
}

/** The title of a card of trip goods. */
function OwnTitle() {
  return (
    <span className="inline-flex items-center gap-2">
      <PackageOpen aria-hidden="true" className="size-icon-md" />
      <Localized id="bikri-own-title" />
    </span>
  );
}

/**
 * Only the choice of the purchase, for a new lot that has none yet: it is entered before the sale
 * lines, so it is under the lots grid. Once chosen, the whole panel is under the lines (I5).
 */
export function OwnPurchaseCard({ row, lotIndex, error }: PurchaseChoiceProps) {
  const purchases = useOwnPurchases(row);
  return (
    <Card compact title={<OwnTitle />}>
      <PurchaseChoice row={row} lotIndex={lotIndex} error={error} purchases={purchases} />
    </Card>
  );
}

export function OwnLotPanel({ row, lotIndex, error, lot }: OwnLotPanelProps) {
  const purchases = useOwnPurchases(row);
  const { current } = purchases;
  return (
    <Card compact title={<OwnTitle />}>
      <PurchaseChoice row={row} lotIndex={lotIndex} error={error} purchases={purchases} />
      {current === null ? null : (
        <dl className="grid grid-cols-3 gap-x-4 gap-y-3 normal:grid-cols-6">
          <Fact label={<Localized id="bikri-stock-own-trip" />}>{current.trip.code}</Fact>
          <Fact label={<Localized id="purchases-col-qty" />}>
            <Num>{String(current.qty)}</Num>
          </Fact>
          <Fact label={<Localized id="purchases-lot-qty-sold" />}>
            <Num>{String(current.qty_sold)}</Num>
          </Fact>
          <Fact label={<Localized id="purchases-detail-written-off" />}>
            <Num>{String(current.qty_written_off)}</Num>
          </Fact>
          <Fact label={<Localized id="purchases-col-left" />}>
            <Num>{String(current.qty_left)}</Num>
          </Fact>
          <Fact label={<Localized id="purchases-col-cost-left" />}>
            <Num paisa={current.cost_left_paisa} />
          </Fact>
        </dl>
      )}
      <OwnResult lot={lot} />
    </Card>
  );
}

/** What the lot gives, from the backend's preview (PRD FR-12.26, C25, C21, FR-12.27). */
function OwnResult({ lot }: { lot: LotPreview | undefined }) {
  const { l10n } = useLocalization();
  const own = lot?.own ?? null;
  if (own === null) {
    return (
      <Localized id="bikri-own-numbers-pending">
        <p className="type-body text-ink-muted" />
      </Localized>
    );
  }
  const loss = isNegativePaisa(own.result_paisa);
  const totals = lot?.totals ?? null;
  return (
    <div className="flex flex-col gap-1">
      <dl className="flex flex-col">
        {totals === null ? null : (
          <div className="flex items-center justify-between gap-3 border-b border-border py-1 type-body text-ink">
            <Localized id="bikri-own-commission">
              <dt />
            </Localized>
            <dd className="value-col">
              <Num paisa={totals.seller_comm} />
              <CalcInfo working={totals.workings.seller_comm} inCell />
            </dd>
          </div>
        )}
        <div className="flex items-center justify-between gap-3 border-b border-border py-1 type-label text-ink">
          <Localized id="bikri-own-credit">
            <dt />
          </Localized>
          <dd className="value-col">
            <Num paisa={own.credit_paisa} />
          </dd>
        </div>
      </dl>
      <ShareAmounts credits={own.credits} label={l10n.getString('bikri-own-credit')} />
      <dl className="flex flex-col">
        <div className="flex items-center justify-between gap-3 border-b border-border py-1 type-body text-ink">
          <Localized id="purchases-detail-cost-sold">
            <dt />
          </Localized>
          <dd className="value-col">
            <Num paisa={own.cost_paisa} />
            <CalcInfo working={own.cost_working} inCell />
          </dd>
        </div>
        <div
          className={`flex items-center justify-between gap-3 border-b border-border py-1 type-label ${loss ? 'text-due' : 'text-ink'}`}
        >
          <Localized id={loss ? 'glossary-tijarati-nuqsan' : 'glossary-tijarati-munafa'}>
            <dt />
          </Localized>
          <dd className="value-col">
            <Num paisa={own.result_paisa} />
            <CalcInfo working={own.result_working} inCell />
          </dd>
        </div>
      </dl>
      {loss ? (
        <TimedNote>
          <p className="flex items-center gap-2 type-body text-due">
            <TriangleAlert aria-hidden="true" className="size-icon-sm shrink-0" />
            <Localized id="purchases-loss-note">
              <span />
            </Localized>
          </p>
        </TimedNote>
      ) : null}
    </div>
  );
}
