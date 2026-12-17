// The small form of a new garden inside the entry card (plan 113 Section 13.4, PRD 12.11, FR-12.29, FR-12.30, FR-12.34,
// FR-7.94): the two names, the rent, the shares (default or custom) with each partner's source, then the first
// installment, the items, the end of the season and a note. The form starts from the module's own defaults
// (`gardens_defaults`), the total of the shares is the backend's, and the effect (each partner's part of the first
// installment and the cash after) is the screen's own preview. The save is the screen's own `gardens_create` with the
// origin `assistant`, after the same spelling check (FR-7.66). Nothing here works out money (CLAUDE.md rule 1).

import { Localized, useLocalization } from '@fluent/react';
import { useQueries, useQuery, useQueryClient } from '@tanstack/react-query';
import { type ReactNode } from 'react';
import { pickedOf } from '../../../../shared/accounts';
import { assistantOrigin } from '../../../../shared/api';
import { usePreviewQuery, useSpellingFlow } from '../../../../shared/hooks';
import { useNameMarks } from '../name-marks';
import { formNavigationProps } from '../../../../shared/keyboard';
import { findMaster } from '../../../../shared/search';
import {
  CashNote,
  EntryPartsCard,
  Field,
  MultiPicker,
  NamePair,
  fieldError,
  type NamePairValue,
  type PickerValue,
} from '../../../../shared/ui';
import { previewRefusal } from '../../../cashbook';
import {
  GARDEN_FIELD_PATHS,
  buildGarden,
  gardensCreate,
  gardensCreatePreview,
  gardensDefaults,
  readAgainAfterGarden,
} from '../../../gardens';
import { DateBox, MoneyBox, TextBox } from './boxes';
import { dateShown, isEmpty, recordIdOf, recordKey, valuesOf, type Values } from './fields';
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
import { DraftNotSaved, type DraftFormProps } from './types';
import { useCardForm, useStable } from './useCardForm';
import {
  SharesBlock,
  SourceEffect,
  newShares,
  newVentureFilled,
  useShareTotal,
  ventureStartKey,
} from './venture-parts';

/** The spelling question has its own box on save (PRD FR-7.66), so the preview never shows it. */
const SPELLING = 'ERR_SPELLING_UNCONFIRMED';

/** The card's item boxes (`item1`, `item2`, …) that are filled, in their order. */
export function itemKeysOf(v: Values): string[] {
  return Object.keys(v)
    .filter((key) => /^item\d+$/.test(key) && recordIdOf(v[key] ?? '') !== null)
    .sort((a, b) => Number(a.slice(4)) - Number(b.slice(4)));
}

/** The names of the chosen items, read from the backend, so a language switch redraws them. */
function useItems(ids: readonly number[]): PickerValue[] {
  const found = useQueries({
    queries: ids.map((id) => ({
      queryKey: ['assistant-draft', 'master', 'item', id],
      queryFn: () => findMaster('item', id),
      staleTime: 0,
    })),
  });
  return ids.map((id, index) => {
    const hit = found[index]?.data;
    return hit == null ? pickedOf({ id, code: '', name_ur: '', name_en: '' }) : pickedOf(hit);
  });
}

/** The items of a garden, one or several; the card holds them in `item1`, `item2`, … */
export function ItemsBox({
  v,
  onChange,
  error,
}: {
  v: Values;
  onChange: (key: string, text: string) => void;
  error: ReactNode;
}) {
  const itemKeys = itemKeysOf(v);
  const items = useItems([...new Set(itemKeys.map((key) => recordIdOf(v[key] ?? '') ?? 0))]);
  return (
    <div data-box="items">
      <Field label={<Localized id="glossary-qism-maal" />} error={error}>
        {(props) => (
          <MultiPicker
            {...props}
            compact
            scope="item"
            values={items}
            valueOf={pickedOf}
            onChange={(next) => {
              next.forEach((item, index) => {
                onChange(`item${String(index + 1)}`, recordKey('i', item.id));
              });
              // The boxes after the last chosen item are emptied.
              itemKeys
                .filter((key) => Number(key.slice(4)) > next.length)
                .forEach((key) => {
                  onChange(key, '');
                });
            }}
          />
        )}
      </Field>
    </div>
  );
}

export function GardenCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const { l10n } = useLocalization();
  const v = valuesOf(card);
  const root = useStartAt(ventureStartKey(autoFocusKey));
  const queryClient = useQueryClient();
  const spelling = useSpellingFlow();

  // The marks of the spelling check live beside the text of the names, by card: the name question sets them too.
  const [marks, setMarks] = useNameMarks(card.draft_id);
  const names: NamePairValue = {
    urdu: v['name_ur'] ?? '',
    english: v['name_en'] ?? '',
    spelling: marks,
  };
  const setNames = (next: NamePairValue) => {
    setMarks(next.spelling);
    if (next.urdu !== names.urdu) onChange('name_ur', next.urdu);
    if (next.english !== names.english) onChange('name_en', next.english);
  };

  const defaults = useQuery({
    queryKey: ['assistant-draft', 'garden-defaults'],
    queryFn: gardensDefaults,
    staleTime: 0,
    gcTime: 0,
  });
  const { mode, rows, places } = newShares(v, defaults.data?.partners);
  const total = useShareTotal(rows);
  const itemIds = [...new Set(itemKeysOf(v).map((key) => recordIdOf(v[key] ?? '') ?? 0))];
  const rent = (v['rent'] ?? '').trim();
  const paidNow = (v['paid_now'] ?? '').trim();
  const date = dateShown(v['date'] ?? '');

  const inputOf = (confirm: boolean) =>
    buildGarden(
      {
        partners: rows,
        names: { urdu: names.urdu, english: names.english },
        date,
        items: itemIds.map((id) => pickedOf({ id, code: '', name_ur: '', name_en: '' })),
        rent,
        paidNow,
        seasonEnd: dateShown(v['season_end'] ?? ''),
        note: v['note'] ?? '',
      },
      confirm,
    );
  // As on the screen, the preview is asked once a rent or a first installment is typed.
  const asked = useStable(
    rows.length === 0 || (rent === '' && paidNow === '') ? null : inputOf(false),
  );
  const { query, current, reading } = usePreviewQuery(
    ['assistant-draft', 'garden-preview'],
    asked,
    gardensCreatePreview,
  );
  const preview = asked === null ? undefined : query.data;
  const noted = noteWarnings(preview?.warnings, card, [SPELLING]);
  const found = (preview?.errors ?? []).filter((item) => item.code !== SPELLING);
  const complete =
    mode !== null &&
    newVentureFilled(card) &&
    !isEmpty(names.urdu) &&
    !isEmpty(names.english) &&
    rent !== '';
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    // A total that could not be had does not stop the save: the backend checks it again (as on the screen).
    blocked: !current || found.length > 0 || total.state === 'bad' || total.state === 'checking',
    reading: reading || (rows.length > 0 && total.state === 'checking'),
    warnings: noted.map((warning) => warning.code),
    cashNeedsConfirm: preview?.cash.needs_confirm === true,
    save: async (confirmed) => {
      const saved = await spelling.guard(names, setNames, (confirmedWords) =>
        gardensCreate(
          { ...inputOf(confirmed), confirmed_rules_words: confirmedWords },
          assistantOrigin(card.draft_id),
        ),
      );
      if (saved === undefined) throw new DraftNotSaved();
      await readAgainAfterGarden(queryClient);
      return {
        entityId: saved.row.id,
        number: saved.row.number,
        code: saved.row.code,
        action: card.action,
        balanceAfter: null,
        cashAfter: preview?.cash.lowers_cash === true ? preview.cash.cash_after_paisa : null,
      };
    },
  });
  const rowProblems = total.rowErrors.filter(
    (row) => !found.some((item) => item.field === row.field && item.code === row.code),
  );
  const problems = previewRefusal([...found, ...rowProblems], tried) ?? error;
  const shown = (path: string) => fieldError(problems, path);

  const boxes: BoxSpec[] = [
    {
      key: 'name_ur',
      required: true,
      wide: true,
      // Both names, the rent and the date in one row, so the compulsory part stays short (FR-7.97).
      node: (
        <div className="grid grid-cols-4 items-start gap-x-4">
          <div data-box="name_ur" className="contents">
            <NamePair
              value={names}
              onChange={setNames}
              kind="place"
              urduLabel={<Localized id="gardens-field-name-ur" />}
              englishLabel={<Localized id="gardens-field-name-en" />}
              urduError={shown('name_ur')}
              englishError={shown('name_en')}
            />
          </div>
          <MoneyBox
            name="rent"
            labelId="gardens-field-rent"
            value={v['rent'] ?? ''}
            onChange={onChange}
            error={shown('rent')}
            words={<AmountWords text={v['rent'] ?? ''} />}
          />
          <DateBox
            name="date"
            labelId="gardens-field-date"
            value={v['date'] ?? ''}
            onChange={onChange}
            error={shown('date')}
          />
        </div>
      ),
    },
    {
      key: 'paid_now',
      required: false,
      node: (
        <MoneyBox
          name="paid_now"
          labelId="gardens-field-paid-now"
          value={v['paid_now'] ?? ''}
          onChange={onChange}
          error={shown('paid_now')}
          words={<AmountWords text={v['paid_now'] ?? ''} />}
        />
      ),
    },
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
            <Localized id="gardens-share-default">
              <p className="type-body text-ink-muted" />
            </Localized>
          }
          onChange={onChange}
        />
      ),
    },
    {
      key: 'items',
      required: false,
      node: <ItemsBox v={v} onChange={onChange} error={shown('item_ids') ?? shown('item_id')} />,
    },
    {
      key: 'season_end',
      required: false,
      node: (
        <DateBox
          name="season_end"
          labelId="gardens-field-season-end"
          value={v['season_end'] ?? ''}
          onChange={onChange}
          error={shown('season_end')}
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
            <SourceEffect rows={mode === null ? [] : rows} />
            {paidNow === '' ? null : (
              <>
                <EntryPartsCard
                  parts={preview?.first_installment ?? null}
                  title={l10n.getString('gardens-first-parts-title')}
                />
                {preview === undefined ? null : (
                  <>
                    <CashLine cash={preview.cash} />
                    <CashNote cash={preview.cash} />
                  </>
                )}
              </>
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal
              error={problems}
              fieldsShown={[
                ...GARDEN_FIELD_PATHS.filter((path) => path !== 'partners'),
                ...rows.flatMap((_, index) => [
                  `partners[${String(index)}].share`,
                  `partners[${String(index)}].source`,
                ]),
              ]}
            />
          </CardPart>
        }
      />
      {spelling.dialog}
    </div>
  );
}
