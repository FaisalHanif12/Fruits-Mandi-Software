// The small form of a مال آیا inside the entry card (plan 113 Section 13.4, PRD FR-12.40, FR-12.41, FR-7.94): which garden,
// the date, the date to sell, a note, and the item lines (with the part for another shop). The check is the screen's own
// `gardens_arrival_entry_preview`; it gives what stays for our shop. The save is the screen's own
// `gardens_arrival_entry_save` with the origin `assistant`. No money is posted.

import { Localized, useLocalization } from '@fluent/react';
import { useQueryClient } from '@tanstack/react-query';
import type { ArrivalEntryInput } from '../../../../bindings/ArrivalEntryInput';
import type { ArrivalEntryPreview } from '../../../../bindings/ArrivalEntryPreview';
import { assistantOrigin } from '../../../../shared/api';
import { usePreviewQuery } from '../../../../shared/hooks';
import { formNavigationProps } from '../../../../shared/keyboard';
import { Num, fieldError } from '../../../../shared/ui';
import { previewRefusal } from '../../../cashbook';
import {
  ENTRY_FIELD_PATHS,
  gardensArrivalEntryPreview,
  gardensArrivalEntrySave,
  readAgainAfterGarden,
} from '../../../gardens';
import { DateBox, TextBox } from './boxes';
import { dateShown, isEmpty, recordIdOf, textOrNull, valuesOf } from './fields';
import { GoodsCardLines, arrivalLinesOf, filledLineNumbers } from './GoodsCardLines';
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
import { useCardForm, useStable } from './useCardForm';
import { VentureBox, useOpenGardens } from './venture-parts';

export function ArrivalCardForm({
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
  const gardens = useOpenGardens();
  const gardenId = recordIdOf(v['garden'] ?? '');
  const lines = arrivalLinesOf(v);

  const inputOf = (): ArrivalEntryInput => ({
    garden_id: gardenId,
    date: dateShown(v['date'] ?? ''),
    sell_date: textOrNull(dateShown(v['sell_date'] ?? '')),
    lines,
  });
  const asked = useStable(gardenId === null || lines.length === 0 ? null : inputOf());
  const { query, current, reading } = usePreviewQuery<ArrivalEntryInput, ArrivalEntryPreview>(
    ['assistant-draft', 'arrival-preview'],
    asked,
    gardensArrivalEntryPreview,
  );
  const preview = asked === null ? undefined : query.data;
  const noted = noteWarnings(preview?.warnings, card);
  const complete =
    card.fields.filter((field) => field.required).every((field) => !isEmpty(field.text)) &&
    gardenId !== null &&
    lines.length > 0;
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    blocked: !current || (preview?.errors.length ?? 0) > 0,
    reading,
    warnings: noted.map((warning) => warning.code),
    cashNeedsConfirm: false,
    save: async () => {
      const saved = await gardensArrivalEntrySave(inputOf(), assistantOrigin(card.draft_id));
      await readAgainAfterGarden(queryClient);
      const first = saved.rows[0];
      return {
        entityId: first?.id ?? null,
        number: first?.number ?? null,
        code: null,
        action: card.action,
        balanceAfter: null,
        cashAfter: null,
      };
    },
  });
  const problems = previewRefusal(preview?.errors, tried) ?? error;
  const shown = (path: string) => fieldError(problems, path);
  const sent = filledLineNumbers(v);
  const lineError = (n: number, field: string) => {
    const at = sent.indexOf(n);
    return at < 0 ? undefined : shown(`lines[${String(at)}].${field}`);
  };

  const boxes: BoxSpec[] = [
    {
      key: 'garden',
      required: true,
      node: (
        <VentureBox
          kind="garden"
          value={v['garden'] ?? ''}
          rows={gardens.rows}
          pending={gardens.pending}
          failed={gardens.failed}
          onChange={onChange}
          error={shown('garden_id')}
        />
      ),
    },
    {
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
    },
    {
      key: 'lines',
      required: true,
      wide: true,
      node: (
        <GoodsCardLines
          kind="arrival"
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
          kind="arrival"
          part="optional"
          v={v}
          onChange={onChange}
          errorOf={lineError}
        />
      ),
    },
    {
      key: 'sell_date',
      required: false,
      node: (
        <DateBox
          name="sell_date"
          labelId="glossary-sell-date"
          // The box shows the day of the arrival until another is typed (NFR-USE-27).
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
          labelId="gardens-field-note"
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
            <Localized id="assistant-draft-ventures-no-money">
              <p className="type-body text-ink" />
            </Localized>
            {preview === undefined ? null : (
              <ul
                aria-label={l10n.getString('assistant-draft-ventures-our-shop')}
                className="flex flex-col"
              >
                {preview.lines.map((line, index) =>
                  line.qty_our === null ? null : (
                    <li key={line.key} className="flex items-baseline gap-2 type-body text-ink">
                      <Localized
                        id="assistant-draft-ventures-our-line"
                        vars={{ line: String(sent[index] ?? index + 1) }}
                      />
                      <Num>{String(line.qty_our)}</Num>
                    </li>
                  ),
                )}
              </ul>
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={problems} fieldsShown={ENTRY_FIELD_PATHS.arrival} />
          </CardPart>
        }
      />
    </div>
  );
}
