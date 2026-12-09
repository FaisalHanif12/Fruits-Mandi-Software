// The small form of a garden's قسط, باغ خرچ and دوسری دکان میں فروخت inside the entry card (plan 113 Section 13.4,
// PRD FR-12.35 to FR-12.37, FR-12.41, FR-7.94): which garden, the same boxes as the garden screen, each partner's source
// for a payment, and the screen's own preview (each partner's part, the running balance, the rent still due, the cash).
// The save is the screen's own `gardens_entry_save` with the origin `assistant`. Nothing here works out money.

import { Localized, useLocalization } from '@fluent/react';
import { useQueryClient } from '@tanstack/react-query';
import type { ArrivalRow } from '../../../../bindings/ArrivalRow';
import type { GardenEntryPreview } from '../../../../bindings/GardenEntryPreview';
import { assistantOrigin } from '../../../../shared/api';
import { useLoadRest, usePreviewQuery } from '../../../../shared/hooks';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { formNavigationProps } from '../../../../shared/keyboard';
import { CashNote, EntryPartsCard, Field, Select, fieldError } from '../../../../shared/ui';
import { previewRefusal } from '../../../cashbook';
import {
  ENTRY_FIELD_PATHS,
  GardenEntryNumbersCard,
  arrivalNumberText,
  buildEntry,
  gardensEntryPreview,
  gardensEntrySave,
  readAgainAfterGarden,
  useAllArrivals,
} from '../../../gardens';
import { OtherShopNone, offeredForOtherShop, shopAfterPicking } from '../../../purchases';
import { DateBox, MoneyBox, QtyBox, TextBox } from './boxes';
import { dateShown, isEmpty, recordIdOf, recordKey, valuesOf } from './fields';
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
import { SourcesBox, VentureBox, sourcesOf, useOpenGardens } from './venture-parts';

type EntryKind = 'installment' | 'cost' | 'other_sale';

function kindOf(action: string): EntryKind {
  if (action === 'garden_cost') return 'cost';
  return action === 'garden_other_sale' ? 'other_sale' : 'installment';
}

/** The goods arrived of the garden that still have نگ for another shop (PRD FR-12.41), as the screen offers them. */
export function ArrivalChoice({
  gardenId,
  value,
  shop,
  onChange,
  error,
}: {
  gardenId: number;
  value: string;
  shop: string;
  onChange: (key: string, text: string) => void;
  error: React.ReactNode;
}) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const list = useAllArrivals(gardenId);
  useLoadRest(list, true);
  const arrivals: ArrivalRow[] = list.data?.pages.flatMap((page) => page.rows) ?? [];
  const chosen = recordIdOf(value) === null ? '' : String(recordIdOf(value));
  const offered = offeredForOtherShop(
    arrivals.filter((arrival) => arrival.status === 'saved'),
    chosen,
  );
  if (offered.length === 0) return list.isPending ? null : <OtherShopNone kind="arrival" />;
  return (
    <div data-box="arrival">
      <Field label={<Localized id="gardens-sale-arrival" />} error={error}>
        {(props) => (
          <Select
            {...props}
            value={chosen === '' ? undefined : chosen}
            onChange={(next) => {
              const previous = arrivals.find((arrival) => String(arrival.id) === chosen);
              const picked = arrivals.find((arrival) => String(arrival.id) === next);
              onChange('arrival', recordKey('v', Number(next)));
              // The shop typed on that arrival fills the shop box; a name typed by hand stays.
              onChange('shop', shopAfterPicking(shop, previous?.shop_name, picked?.shop_name));
            }}
            options={offered.map((arrival) => ({
              value: String(arrival.id),
              label: l10n.getString('gardens-sale-arrival-option', {
                number: arrivalNumberText(arrival.number, (id, vars) => l10n.getString(id, vars)),
                item: displayName(arrival.item, language),
                packing: displayName(arrival.packing, language),
                other_left: String(arrival.qty_other_left),
              }),
            }))}
          />
        )}
      </Field>
    </div>
  );
}

export function GardenEntryCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const { l10n } = useLocalization();
  const kind = kindOf(card.action);
  const sale = kind === 'other_sale';
  const v = valuesOf(card);
  const root = useStartAt(autoFocusKey);
  const queryClient = useQueryClient();

  const gardens = useOpenGardens();
  const gardenId = recordIdOf(v['garden'] ?? '');
  const garden = gardens.rows.find((row) => row.id === gardenId);
  const arrivalId = recordIdOf(v['arrival'] ?? '');
  const qty = (v['qty'] ?? '').trim();

  const inputOf = (confirm: boolean) =>
    buildEntry(
      {
        type: kind,
        date: dateShown(v['date'] ?? ''),
        amount: v['amount'] ?? '',
        note: v['note'] ?? '',
        sources: garden === undefined ? {} : sourcesOf(garden.partners, v),
        reason: v['reason'] ?? '',
        shop: v['shop'] ?? '',
        qty: v['qty'] ?? '',
        arrivalId: arrivalId === null ? '' : String(arrivalId),
        sellDate: '',
      },
      gardenId ?? 0,
      garden?.partners ?? [],
      confirm,
    );
  const filled = !isEmpty(v['amount']) || !isEmpty(v['reason']) || !isEmpty(v['qty']);
  const asked = useStable(garden === undefined || !filled ? null : inputOf(false));
  const { query, current } = usePreviewQuery<ReturnType<typeof inputOf>, GardenEntryPreview>(
    ['assistant-draft', 'garden-entry-preview'],
    asked,
    gardensEntryPreview,
  );
  const preview = asked === null ? undefined : query.data;
  const noted = noteWarnings(preview?.warnings, card);
  const complete =
    card.fields.filter((field) => field.required).every((field) => !isEmpty(field.text)) &&
    garden !== undefined &&
    !isEmpty(v['amount']) &&
    (sale ? qty !== '' : !isEmpty(v['reason']));
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    // A quantity above what the line has for another shop comes back from the preview itself (FR-12.41).
    blocked: !current || (preview?.errors.length ?? 0) > 0,
    warnings: noted.map((warning) => warning.code),
    cashNeedsConfirm: preview?.cash.needs_confirm === true,
    save: async (confirmed) => {
      const saved = await gardensEntrySave(inputOf(confirmed), assistantOrigin(card.draft_id));
      await readAgainAfterGarden(queryClient);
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

  const gardenBox: BoxSpec = {
    key: 'garden',
    required: true,
    node: (
      <VentureBox
        kind="garden"
        value={v['garden'] ?? ''}
        rows={gardens.rows}
        pending={gardens.pending}
        failed={gardens.failed}
        onChange={(key, text) => {
          // The goods picked belong to the garden: another garden starts the choice again.
          if (text !== v['garden'] && !isEmpty(v['arrival'])) onChange('arrival', '');
          onChange(key, text);
        }}
        error={shown('garden_id')}
      />
    ),
  };
  const dateBox: BoxSpec = {
    key: 'date',
    required: true,
    node: (
      <DateBox
        name="date"
        labelId="gardens-field-date"
        value={v['date'] ?? ''}
        onChange={onChange}
        error={shown('date')}
      />
    ),
  };
  const amountBox: BoxSpec = {
    key: 'amount',
    required: true,
    node: (
      <MoneyBox
        name="amount"
        labelId={
          sale
            ? 'gardens-sale-amount'
            : kind === 'cost'
              ? 'gardens-cost-amount'
              : 'gardens-installment-amount'
        }
        value={v['amount'] ?? ''}
        onChange={onChange}
        error={shown('amount')}
        words={<AmountWords text={v['amount'] ?? ''} />}
      />
    ),
  };
  const saleBoxes: BoxSpec[] = [
    gardenBox,
    {
      key: 'arrival',
      required: false,
      wide: true,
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
    {
      key: 'qty',
      required: true,
      node: (
        <QtyBox
          name="qty"
          labelId="gardens-sale-qty"
          value={v['qty'] ?? ''}
          onChange={onChange}
          error={shown('qty')}
        />
      ),
    },
    amountBox,
    dateBox,
    {
      key: 'shop',
      required: false,
      node: (
        <TextBox
          name="shop"
          labelId="gardens-sale-shop"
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
          labelId="gardens-field-note"
          value={v['note'] ?? ''}
          onChange={onChange}
          error={shown('note')}
        />
      ),
    },
  ];
  const paymentBoxes: BoxSpec[] = [
    gardenBox,
    amountBox,
    {
      key: 'reason',
      required: true,
      node: (
        <TextBox
          name="reason"
          labelId="gardens-payment-reason"
          value={v['reason'] ?? ''}
          onChange={onChange}
          error={shown('reason')}
        />
      ),
    },
    dateBox,
    {
      key: 'sources',
      required: false,
      wide: true,
      node:
        garden === undefined ? null : (
          <SourcesBox partners={garden.partners} v={v} onChange={onChange} />
        ),
    },
  ];

  return (
    <div ref={root} {...formNavigationProps} className="flex shrink-0 flex-col gap-2">
      <Boxes
        card={card}
        boxes={sale ? saleBoxes : paymentBoxes}
        between={
          <CardPart titleId="assistant-draft-form-part-effect">
            {preview?.numbers == null ? (
              <Localized id="assistant-draft-form-effect-wait">
                <p className="type-body text-ink-muted" />
              </Localized>
            ) : (
              <>
                {preview.numbers.parts === null ? null : (
                  <EntryPartsCard
                    parts={preview.numbers.parts}
                    title={l10n.getString('gardens-parts-title')}
                  />
                )}
                <GardenEntryNumbersCard numbers={preview.numbers} empty={false} plain />
                <CashLine cash={preview.cash} />
                <CashNote cash={preview.cash} />
              </>
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={error} fieldsShown={ENTRY_FIELD_PATHS[kind]} />
          </CardPart>
        }
      />
    </div>
  );
}
