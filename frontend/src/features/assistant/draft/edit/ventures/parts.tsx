// What the garden and trip edit cards share (plan 113 D5): the venture an entry belongs to, shown and never changed,
// and the saved entry read page by page until it is found.

import { Localized } from '@fluent/react';
import { gardensGet } from '../../../../gardens';
import { tripsGet } from '../../../../trips';
import { useAllPagesQuery, useLoadRest } from '../../../../../shared/hooks';
import { displayName, useLanguage } from '../../../../../shared/i18n';
import { Field, TextInput } from '../../../../../shared/ui';

/**
 * Which garden or trip the goods are of. An edit never moves them, so the box is only shown. A money entry has no such
 * box: its card's heading names the garden or trip.
 */
export function VentureName({
  kind,
  venture,
}: {
  kind: 'garden' | 'trip';
  venture: { code: string; name_ur: string; name_en: string } | undefined;
}) {
  const language = useLanguage();
  return (
    <div className="min-w-0" data-box={kind}>
      <Field
        label={<Localized id={kind === 'garden' ? 'glossary-bagh' : 'glossary-market-safar'} />}
      >
        {(props) => (
          <TextInput
            {...props}
            // A trip's name already begins with its code; a garden's does not (as in the choice box).
            value={
              venture === undefined
                ? ''
                : kind === 'trip'
                  ? displayName(venture, language)
                  : `${venture.code} ${displayName(venture, language)}`
            }
            readOnly
            onChange={() => undefined}
          />
        )}
      </Field>
    </div>
  );
}

/** A garden and one money entry of it. `kind` tells the entry from a sale or a fruit row with the same number. */
export function useGardenEntry(
  gardenId: number | null,
  entryId: number | null,
  kind: 'installment' | 'cost' | 'other_sale',
) {
  const query = useAllPagesQuery({
    queryKey: ['assistant-draft', 'edit-garden', gardenId],
    enabled: gardenId !== null,
    fetchPage: (offset, limit) =>
      gardensGet({ id: gardenId ?? 0, history_offset: offset, history_limit: limit }),
    rowsIn: (page) => page.history.length,
    totalOf: (page) => page.history_count,
  });
  const row = query.data?.pages
    .flatMap((page) => page.history)
    .find((one) => one.entry_id === entryId && one.kind === kind);
  useLoadRest(query, row === undefined);
  return { garden: query.data?.pages[0]?.row, row };
}

/** A trip and one money entry of it. `kind` tells a cost from a sale: each has its own numbers. */
export function useTripEntry(
  tripId: number | null,
  entryId: number | null,
  kind: 'cost' | 'other_sale',
) {
  const query = useAllPagesQuery({
    queryKey: ['assistant-draft', 'edit-trip', tripId],
    enabled: tripId !== null,
    fetchPage: (offset, limit) =>
      tripsGet({ id: tripId ?? 0, entries_offset: offset, entries_limit: limit }),
    rowsIn: (page) => page.entries.length,
    totalOf: (page) => page.entries_count,
  });
  const row = query.data?.pages
    .flatMap((page) => page.entries)
    .find((one) => one.id === entryId && one.kind === kind);
  useLoadRest(query, row === undefined);
  return { trip: query.data?.pages[0]?.row, row };
}
