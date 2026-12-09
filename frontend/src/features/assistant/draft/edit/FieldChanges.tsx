// The old and new value of each changed box of a record that has no edit preview: an account, a list record, a
// commission rule (plan 113 D4, PRD FR-7.70 "Shown before save", FR-7.95). The old text is the one the backend sent on
// the card (`old`); the new one is what the box holds. A record key is shown by its name, a choice by its words, so a
// raw key or value never shows. Nothing is worked out.

import { Localized, useLocalization } from '@fluent/react';
import { useQuery } from '@tanstack/react-query';
import type { DraftCard } from '../../../../bindings/DraftCard';
import { accountsGet } from '../../../../shared/accounts';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { findMaster, type SearchScope } from '../../../../shared/search';
import { choiceId } from '../choice-words';
import { dateShown, recordIdOf } from '../forms/fields';
import { isChanged, oldOf } from './model';

/** How the text of a box is shown, by its key. A key not listed is shown as written. */
const ACCOUNT_BOXES = new Set(['linked_account', 'party', 'owner']);
const MASTER_BOXES: Readonly<Record<string, SearchScope>> = {
  city: 'city',
  adda: 'adda',
  default_marka: 'marka',
  default_packing: 'packing',
  collector: 'collector',
  item: 'item',
};
const FLAG_BOXES = new Set(['opening_is_advance', 'credit_allowed']);
const DATE_BOXES = new Set(['opening_date', 'from_date', 'to_date', 'sell_date']);

/** One value as words. A record is read by its id; while it is read, nothing shows. */
function useValueText(key: string, text: string): string {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const id = recordIdOf(text);
  const account = ACCOUNT_BOXES.has(key);
  const scope = MASTER_BOXES[key];
  const record = account || scope !== undefined;
  const found = useQuery({
    queryKey: ['assistant-draft', 'edit-name', key, id],
    queryFn: async () => {
      if (account) return accountsGet(id ?? 0);
      return scope === undefined ? null : findMaster(scope, id ?? 0);
    },
    enabled: record && id !== null,
  });
  if (text.trim() === '') return l10n.getString('edit-empty');
  if (record) return found.data == null ? '' : displayName(found.data, language);
  if (FLAG_BOXES.has(key)) return l10n.getString(text === 'true' ? 'common-yes' : 'common-no');
  if (DATE_BOXES.has(key)) return dateShown(text);
  const words = choiceId(key, text);
  return words === null ? text : l10n.getString(words);
}

function ChangeLine({
  boxKey,
  labelId,
  before,
  after,
}: {
  boxKey: string;
  labelId: string;
  before: string;
  after: string;
}) {
  const { l10n } = useLocalization();
  const was = useValueText(boxKey, before);
  const now = useValueText(boxKey, after);
  return (
    <li className="type-body text-ink">
      <Localized
        id="edit-review-change"
        vars={{ where: '', field: l10n.getString(labelId), before: was, after: now }}
      >
        <span />
      </Localized>
    </li>
  );
}

/** `labels` names each box (its Fluent id, the same as the box's label). A box with no label here is not listed. */
export function FieldChanges({
  card,
  labels,
}: {
  card: DraftCard;
  labels: Readonly<Record<string, string>>;
}) {
  const changed = card.fields.filter(
    (field) => isChanged(field) && labels[field.key] !== undefined && field.text !== oldOf(field),
  );
  return (
    <div data-edit-review="">
      {changed.length === 0 ? (
        <Localized id="edit-review-none">
          <p className="type-body text-ink-muted" />
        </Localized>
      ) : (
        <ul className="flex flex-col gap-1">
          {changed.map((field) => (
            <ChangeLine
              key={field.key}
              boxKey={field.key}
              labelId={labels[field.key] ?? ''}
              before={oldOf(field) ?? ''}
              after={field.text}
            />
          ))}
        </ul>
      )}
    </div>
  );
}
