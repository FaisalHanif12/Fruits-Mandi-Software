// The edit cards of a garden's header (names, items, rent, season end, note) and of a trip's header (market, note),
// plan 113 D5. The day and the partners' shares stay as saved: the card has no box for them (PRD FR-7.70, FR-7.95).

import { Localized } from '@fluent/react';
import { useQuery } from '@tanstack/react-query';
import { pickedOf } from '../../../../../shared/accounts';
import { useGrouping } from '../../../../../shared/format';
import { useSpellingFlow } from '../../../../../shared/hooks';
import { NamePair } from '../../../../../shared/ui';
import {
  GARDEN_FIELD_PATHS,
  buildGarden,
  gardenHeaderDraftOf,
  gardensGet,
  gardensHeaderEditPreview,
  readAgainAfterGarden,
} from '../../../../gardens';
import {
  TRIP_FIELD_PATHS,
  readAgainAfterTrip,
  tripHeaderInput,
  tripsGet,
  tripsHeaderEditPreview,
} from '../../../../trips';
import { DateBox, MoneyBox, TextBox } from '../../forms/boxes';
import { recordIdOf, valuesOf } from '../../forms/fields';
import { ItemsBox, itemKeysOf } from '../../forms/GardenCardForm';
import { AmountWords, type BoxSpec } from '../../forms/parts';
import { DraftNotSaved, type DraftFormProps } from '../../forms/types';
import { gardenHeaderEditFromCard, tripHeaderEditFromCard } from '../api';
import { changedText, editOf, over } from '../model';
import { useEditNames } from '../useEditNames';
import { dayTyped, typed } from './over';
import { VentureEditFrame } from './VentureEditFrame';

/** A header has no flags of its own: a closed venture is refused by the preview. */
const OPEN = { can_edit: true, locked_reason: null };

type Shown = (path: string) => React.ReactNode;

export function GardenHeaderEdit(props: DraftFormProps) {
  const { card, onChange } = props;
  const grouping = useGrouping();
  const v = valuesOf(card);
  const id = card.entity_id;
  const names = useEditNames(props);
  const spelling = useSpellingFlow();
  const row = useQuery({
    queryKey: ['assistant-draft', 'edit-garden-header', id],
    queryFn: () => gardensGet({ id: id ?? 0, history_offset: 0, history_limit: 1 }),
    enabled: id !== null,
    staleTime: 0,
    gcTime: 0,
  }).data?.row;
  const version = editOf(card)?.version ?? row?.version;
  const itemsChanged = card.fields.some(
    (field) => /^item\d+$/.test(field.key) && changedText(card, field.key) !== undefined,
  );

  const gardenOf = (confirm: boolean) => {
    if (row === undefined) return null;
    const saved = gardenHeaderDraftOf(row, grouping);
    return buildGarden(
      {
        ...saved,
        names: {
          urdu: over(card, 'name_ur', saved.names.urdu, typed),
          english: over(card, 'name_en', saved.names.english, typed),
        },
        items: itemsChanged
          ? itemKeysOf(v).map((key) =>
              pickedOf({ id: recordIdOf(v[key] ?? '') ?? 0, code: '', name_ur: '', name_en: '' }),
            )
          : saved.items,
        rent: over(card, 'rent', saved.rent, typed),
        seasonEnd: over(card, 'season_end', saved.seasonEnd, dayTyped),
        note: over(card, 'note', saved.note, typed),
      },
      confirm,
    );
  };
  const garden = gardenOf(false);
  const input =
    garden === null || id === null || version === undefined
      ? null
      : { id, version, garden, reason: '' };
  const rentChanged = changedText(card, 'rent') !== undefined;

  const boxes = (shown: Shown): BoxSpec[] => {
    const rent = v['rent'] ?? '';
    const all: (BoxSpec & { holds: readonly string[] })[] = [
      {
        key: 'names',
        holds: ['name_ur', 'name_en'],
        required: true,
        pair: true,
        node: (
          <div data-box="name_ur" className="grid grid-cols-2 items-start gap-x-4">
            <NamePair
              value={names.value}
              onChange={names.onChange}
              kind="place"
              urduLabel={<Localized id="gardens-field-name-ur" />}
              englishLabel={<Localized id="gardens-field-name-en" />}
              urduError={shown('name_ur')}
              englishError={shown('name_en')}
            />
          </div>
        ),
      },
      {
        key: 'rent',
        holds: ['rent'],
        required: true,
        node: (
          <MoneyBox
            name="rent"
            labelId="gardens-field-rent"
            value={rent}
            onChange={onChange}
            error={shown('rent')}
            words={<AmountWords text={rent} />}
          />
        ),
      },
      {
        key: 'items',
        holds: card.fields.map((field) => field.key).filter((key) => /^item\d+$/.test(key)),
        required: false,
        pair: true,
        node: <ItemsBox v={v} onChange={onChange} error={shown('item_ids') ?? shown('item_id')} />,
      },
      {
        key: 'season_end',
        holds: ['season_end'],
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
        holds: ['note'],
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
    return all.filter((box) => box.holds.some((key) => card.fields.some((f) => f.key === key)));
  };

  return (
    <>
      <VentureEditFrame
        {...props}
        input={input}
        preview={gardensHeaderEditPreview}
        save={async (asked, proof, confirmed, origin) => {
          const done = await spelling.guard(names.value, names.onChange, (confirmedWords) =>
            gardenHeaderEditFromCard(
              {
                ...asked,
                garden: {
                  ...(gardenOf(confirmed) ?? asked.garden),
                  confirmed_rules_words: confirmedWords,
                },
                reason: proof.reason,
                // A change of the rent is signed (plan 78 D3).
                ...(rentChanged ? { sign: proof.sign } : {}),
              },
              origin,
            ),
          );
          if (done === undefined) throw new DraftNotSaved();
          return done;
        }}
        readAgain={readAgainAfterGarden}
        saved={row === undefined ? undefined : OPEN}
        boxes={boxes}
        fieldsShown={GARDEN_FIELD_PATHS.filter(
          (path) => path !== 'date' && path !== 'partners' && path !== 'paid_now',
        )}
      />
      {spelling.dialog}
    </>
  );
}

export function TripHeaderEdit(props: DraftFormProps) {
  const { card, onChange } = props;
  const v = valuesOf(card);
  const id = card.entity_id;
  const row = useQuery({
    queryKey: ['assistant-draft', 'edit-trip-header', id],
    queryFn: () => tripsGet({ id: id ?? 0, entries_offset: 0, entries_limit: 1 }),
    enabled: id !== null,
    staleTime: 0,
    gcTime: 0,
  }).data?.row;
  const version = editOf(card)?.version ?? row?.version;
  const input =
    row === undefined || id === null || version === undefined
      ? null
      : {
          id,
          version,
          trip: tripHeaderInput(row, {
            market: over(card, 'market', row.market ?? '', typed),
            note: over(card, 'note', row.note ?? '', typed),
          }),
          reason: '',
        };

  const textBox = (key: 'market' | 'note', labelId: string, shown: Shown): BoxSpec => ({
    key,
    required: false,
    node: (
      <TextBox
        name={key}
        labelId={labelId}
        value={v[key] ?? ''}
        onChange={onChange}
        error={shown(key)}
      />
    ),
  });

  return (
    <VentureEditFrame
      {...props}
      input={input}
      preview={tripsHeaderEditPreview}
      save={(asked, proof, _confirmed, origin) =>
        tripHeaderEditFromCard({ ...asked, reason: proof.reason }, origin)
      }
      readAgain={readAgainAfterTrip}
      saved={row === undefined ? undefined : OPEN}
      boxes={(shown) =>
        [
          textBox('market', 'trips-field-market', shown),
          textBox('note', 'trips-field-note', shown),
        ].filter((box) => card.fields.some((field) => field.key === box.key))
      }
      fieldsShown={TRIP_FIELD_PATHS.filter((path) => path !== 'date' && path !== 'partners')}
    />
  );
}
