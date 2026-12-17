// The small form of a خریداری inside the entry card (plan 113 Section 13.5, PRD 12.10, FR-12.24, FR-12.41, FR-7.94): which
// trip, the day, the item lines (with freight, labour, other cost and the part for another shop), the date to sell, a
// note and each partner's source. The effect is the screen's own `purchases_entry_preview`: what is paid now by each
// partner, each line's money and the cash after. The save is the screen's own `purchases_entry_save` with the origin
// `assistant`. Nothing here works out money (CLAUDE.md rule 1).

import { useLocalization } from '@fluent/react';
import { useQueries, useQueryClient } from '@tanstack/react-query';
import type { PurchaseEntryInput } from '../../../../bindings/PurchaseEntryInput';
import type { PurchaseEntryPreview } from '../../../../bindings/PurchaseEntryPreview';
import { assistantOrigin } from '../../../../shared/api';
import { usePreviewQuery } from '../../../../shared/hooks';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { formNavigationProps } from '../../../../shared/keyboard';
import { findMaster } from '../../../../shared/search';
import { CashNote, EntryPartsCard, fieldError } from '../../../../shared/ui';
import { previewRefusal } from '../../../cashbook';
import {
  PURCHASE_FIELD_PATHS,
  PurchaseEntryNumbersCard,
  purchasesEntryPreview,
  purchasesEntrySave,
  readAgainAfterPurchase,
} from '../../../purchases';
import { DateBox, TextBox } from './boxes';
import { dateShown, isEmpty, recordIdOf, textOrNull, valuesOf } from './fields';
import { GoodsCardLines, filledLineNumbers, lineKey, purchaseLinesOf } from './GoodsCardLines';
import {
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

export function PurchaseCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const v = valuesOf(card);
  const root = useStartAt(autoFocusKey);
  const queryClient = useQueryClient();
  const trips = useOpenTrips();
  const tripId = recordIdOf(v['trip'] ?? '');
  const trip = trips.rows.find((row) => row.id === tripId);
  const lines = purchaseLinesOf(v);
  const sent = filledLineNumbers(v);

  const inputOf = (confirm: boolean): PurchaseEntryInput => {
    const chosen = trip === undefined ? {} : sourcesOf(trip.partners, v);
    return {
      trip_id: tripId,
      date: dateShown(v['date'] ?? ''),
      sell_date: textOrNull(dateShown(v['sell_date'] ?? '')),
      supplier: null,
      parts: (trip?.partners ?? []).map((row) => ({
        partner_id: row.partner.id,
        source: chosen[row.partner.id] ?? row.source,
      })),
      confirm_cash_below_zero: confirm,
      lines,
    };
  };
  const asked = useStable(trip === undefined || lines.length === 0 ? null : inputOf(false));
  const { query, current, reading } = usePreviewQuery<PurchaseEntryInput, PurchaseEntryPreview>(
    ['assistant-draft', 'purchase-preview'],
    asked,
    purchasesEntryPreview,
  );
  const preview = asked === null ? undefined : query.data;
  const noted = noteWarnings(preview?.warnings, card);
  const complete =
    card.fields.filter((field) => field.required).every((field) => !isEmpty(field.text)) &&
    trip !== undefined &&
    lines.length > 0;
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    blocked: !current || (preview?.errors.length ?? 0) > 0,
    reading,
    warnings: noted.map((warning) => warning.code),
    cashNeedsConfirm: preview?.cash.needs_confirm === true,
    save: async (confirmed) => {
      const saved = await purchasesEntrySave(inputOf(confirmed), assistantOrigin(card.draft_id));
      await readAgainAfterPurchase(queryClient);
      const first = saved.saved[0];
      return {
        entityId: first?.id ?? null,
        number: first?.number ?? null,
        code: null,
        action: card.action,
        balanceAfter: null,
        cashAfter: preview?.cash.lowers_cash === true ? preview.cash.cash_after_paisa : null,
      };
    },
  });
  const problems = previewRefusal(preview?.errors, tried) ?? error;
  const shown = (path: string) => fieldError(problems, path);
  const lineError = (n: number, field: string) => {
    const at = sent.indexOf(n);
    return at < 0 ? undefined : shown(`lines[${String(at)}].${field}`);
  };
  // The names of the lines, for the table of what each line costs.
  const names = useQueries({
    queries: sent.flatMap((n) =>
      (['item', 'packing'] as const).map((scope) => {
        const id = recordIdOf(v[lineKey(n, scope)] ?? '');
        return {
          queryKey: ['assistant-draft', 'master', scope, id],
          queryFn: () => findMaster(scope, id ?? 0),
          enabled: id !== null,
        };
      }),
    ),
  });
  const nameOfLine = (index: number) =>
    [names[index * 2]?.data, names[index * 2 + 1]?.data]
      .map((hit) => (hit == null ? '' : displayName(hit, language)))
      .join(' ')
      .trim();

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
      key: 'lines',
      required: true,
      wide: true,
      node: (
        <GoodsCardLines
          kind="purchase"
          part="required"
          v={v}
          onChange={onChange}
          errorOf={lineError}
        />
      ),
    },
    {
      key: 'line_extras',
      required: false,
      wide: true,
      node: (
        <GoodsCardLines
          kind="purchase"
          part="optional"
          v={v}
          onChange={onChange}
          errorOf={lineError}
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
    {
      key: 'sell_date',
      required: false,
      node: (
        <DateBox
          name="sell_date"
          labelId="glossary-sell-date"
          // The box shows the day of the purchase until another is typed (NFR-USE-27).
          value={isEmpty(v['sell_date']) ? (v['date'] ?? '') : (v['sell_date'] ?? '')}
          onChange={onChange}
          error={shown('sell_date')}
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
            {preview === undefined ? null : (
              <>
                {/* The cost of each line (freight, labour and the total cost) stands right under the lines, above the
                    partners' parts, so it is in view at 1024 x 600 without scrolling (FR-7.97). */}
                <PurchaseEntryNumbersCard
                  lines={preview.lines.map((line, index) => ({
                    key: line.key,
                    name: nameOfLine(index),
                    numbers: line.numbers,
                  }))}
                  total={preview.paid_now_total}
                  empty={false}
                />
                <EntryPartsCard parts={preview.parts} title={l10n.getString('trips-parts-title')} />
                <CashLine cash={preview.cash} />
                <CashNote cash={preview.cash} />
              </>
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={problems} fieldsShown={PURCHASE_FIELD_PATHS} />
          </CardPart>
        }
      />
    </div>
  );
}
