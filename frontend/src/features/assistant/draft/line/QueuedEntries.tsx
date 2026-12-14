// The entries of the same message that wait behind the card on the screen (plan 114 batch 3, BK-G04). Each is one short
// line: its kind, who it is about and its amount, then every other value the app read, so no number the Owner said is out
// of sight. They come back one by one when this card is saved or left. Nothing is worked out: an amount is shown as the
// text it came as, with the group marks of the app's grouping (display only).

import { Localized, useLocalization } from '@fluent/react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import type { QueuedEntry } from '../../../../bindings/QueuedEntry';
import { groupDigits, useGrouping } from '../../../../shared/format';
import { isEmpty, valuesOf } from '../forms/fields';
import { titleIdOf } from '../model';
import { useTail, WHO } from './EntryLine';
import { Joined } from './Sep';
import { ValueText } from './ValueText';

function QueuedRow({ card, entry }: { card: DraftCard; entry: QueuedEntry }) {
  const grouping = useGrouping();
  // The waiting entry read as a card of its own, so the same parts of a line are drawn for it.
  const waiting: DraftCard = { ...card, action: entry.action, fields: entry.fields };
  const tail = useTail(waiting);
  const v = valuesOf(waiting);
  const who = WHO.find((key) => !isEmpty(v[key]));
  const amount = (v['amount'] ?? '').trim();
  const parts = [
    <Localized key="kind" id={titleIdOf(entry.action)}>
      <span className="text-ink" />
    </Localized>,
    who === undefined ? null : <ValueText key="who" fieldKey={who} text={v[who] ?? ''} />,
    amount === '' ? null : (
      <bdi key="amount" dir="ltr" className="type-number text-ink">
        {/^\d+$/.test(amount) ? groupDigits(amount, grouping) : amount}
      </bdi>
    ),
    ...tail,
  ];
  return (
    <li className="flex flex-wrap items-baseline gap-x-2 type-body text-ink-muted">
      <Joined parts={parts} />
    </li>
  );
}

export function QueuedEntries({ card }: { card: DraftCard }) {
  const { l10n } = useLocalization();
  const queued = card.queued ?? [];
  if (queued.length === 0) return null;
  return (
    <section
      data-slot="assistant-draft-queued"
      aria-label={l10n.getString('assistant-draft-queued-label')}
      // At 1024 x 600 the heading shares the first line, so the body above keeps its room.
      className="flex shrink-0 flex-col gap-1 border-t border-border bg-surface-sunken px-4 py-2 short:gap-0 short:py-1 shortest:flex-row shortest:flex-wrap shortest:items-baseline shortest:gap-x-3 shortest:py-0"
    >
      <Localized id="assistant-draft-queued-title">
        <p className="type-label text-ink-muted" />
      </Localized>
      <ul className="flex flex-col">
        {queued.map((entry, index) => (
          <QueuedRow key={index} card={card} entry={entry} />
        ))}
      </ul>
    </section>
  );
}
