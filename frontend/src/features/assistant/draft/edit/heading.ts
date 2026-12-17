// The title of a card in its fixed header. An edit card names what it changes there (the entry's number and day, or the
// record's name), so it stays in view while the body scrolls (PRD FR-7.95, FR-7.97).

import type { ReactLocalization } from '@fluent/react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import { isoToDisplayDate } from '../../../../shared/format';
import { displayName, type useLanguage } from '../../../../shared/i18n';
import { savedTitleIdOf, titleIdOf } from '../model';

/**
 * The changes whose entry is named in the heading: by its garden or trip, and a مال آیا and a خریداری by the item (the
 * name the backend sends for them). The garden or trip of those two stands under the heading (line/Lines.tsx), so the
 * Owner sees both before he signs (S16).
 */
const VENTURE_NAMED: ReadonlySet<DraftCard['action']> = new Set([
  'garden_arrival',
  'trip_purchase',
  'garden_new',
  'garden_installment',
  'garden_cost',
  'garden_other_sale',
  'trip_new',
  'trip_cost',
  'trip_other_sale',
]);

export function headingOf(
  card: DraftCard,
  l10n: ReactLocalization,
  language: ReturnType<typeof useLanguage>,
): string {
  if (card.mode !== 'edit') {
    return l10n.getString('assistant-draft-heading', {
      kind: l10n.getString(titleIdOf(card.action)),
    });
  }
  const kind = l10n.getString(savedTitleIdOf(card.action));
  const generic = () => l10n.getString('assistant-draft-edit-heading', { kind });
  const entry = card.edit?.entry ?? null;
  if (entry === null) return generic();
  if (entry.number !== null && entry.date !== null) {
    const vars = { kind, number: String(entry.number), date: isoToDisplayDate(entry.date) };
    return VENTURE_NAMED.has(card.action) && entry.name !== null
      ? l10n.getString('assistant-draft-edit-heading-venture', {
          ...vars,
          name: displayName(entry.name, language),
        })
      : l10n.getString('assistant-draft-edit-heading-entry', vars);
  }
  if (entry.name !== null) {
    return l10n.getString('assistant-draft-edit-heading-record', {
      kind,
      name: displayName(entry.name, language),
    });
  }
  return generic();
}
