// One entry of the day as a block (PRD FR-19.18): a header (what it is and its number, the time on the
// 12-hour clock, the parties, partner, expense head, garden or trip, the lots of a بکری, the note and
// the marks), under it every journal line of the entry (code, account, debit, credit, centred under
// their headings), then the block's own total from the backend. The header opens the entry (a click,
// or Enter; ↑ and ↓ move from block to block). An entry with no screen of its own has no button. The
// block shows what it is given and adds nothing up (CLAUDE.md rule 1).

import { Localized, useLocalization } from '@fluent/react';
import { Ban, CornerUpLeft, History, SquareArrowOutUpRight } from 'lucide-react';
import { useId, type ReactNode } from 'react';
import type { RecordRef } from '../../../bindings/RecordRef';
import type { ReportRowSource } from '../../../bindings/ReportRowSource';
import { isZeroPaisa, utcToLocalTime } from '../../../shared/format';
import { displayName, useLanguage, useLotNames } from '../../../shared/i18n';
import {
  Code,
  EditedMark,
  Num,
  ScriptText,
  StatusChip,
  Table,
  type TableColumn,
  stampTimeText,
} from '../../../shared/ui';
import { entryMessageId } from '../kinds';
import type { RoznamchaEntry, RoznamchaLine } from '../types';

/** The records a click on a header can open (the others have no screen of their own). */
const OPENABLE: ReadonlySet<ReportRowSource['kind']> = new Set([
  'bikri',
  'voucher',
  'account',
  'purchase',
  'trip',
  'garden',
  'fruit',
]);

export function canOpen(source: ReportRowSource): boolean {
  return OPENABLE.has(source.kind);
}

/** The title of an entry, "وصولی 1": the word of what it is and its number. */
function useEntryTitle(entry: RoznamchaEntry): string {
  const { l10n } = useLocalization();
  const kind = l10n.getString(entryMessageId(entry.kind));
  return entry.number === null
    ? kind
    : l10n.getString('report-doc-number', { kind, number: String(entry.number) });
}

/** The names of the parties of an entry, with a comma between them and "and N more" when there are more. */
function Parties({ parties, count }: { parties: readonly RecordRef[]; count: number }) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  if (parties.length === 0) return null;
  const more = count - parties.length;
  return (
    <span
      className="type-body inline-flex flex-wrap items-center gap-x-1 text-ink"
      data-entry-parties=""
    >
      {parties.map((party, index) => (
        <span
          key={`${String(party.id)}-${party.name_en}-${String(index)}`}
          className="inline-flex items-center"
        >
          <bdi>{displayName(party, language)}</bdi>
          {index < parties.length - 1 ? (
            <span>{l10n.getString('roznamcha-name-comma')}</span>
          ) : null}
        </span>
      ))}
      {more > 0 ? (
        <Localized id="roznamcha-more-parties" vars={{ count: String(more) }}>
          <span className="text-ink-muted" />
        </Localized>
      ) : null}
    </span>
  );
}

/** The state of an old version or a reversing entry (shown when history is on) and of a cancelled record. */
function StatusMarks({ entry }: { entry: RoznamchaEntry }) {
  return (
    <>
      {entry.status === 'reversed' ? (
        <StatusChip tone="muted" icon={History}>
          <Localized id="roznamcha-status-old" />
        </StatusChip>
      ) : null}
      {entry.status === 'reversal' ? (
        <StatusChip tone="muted" icon={CornerUpLeft}>
          <Localized id="roznamcha-status-reversal" />
        </StatusChip>
      ) : null}
      {entry.is_cancelled ? (
        <StatusChip tone="warn" icon={Ban}>
          <Localized id="roznamcha-status-cancelled" />
        </StatusChip>
      ) : null}
    </>
  );
}

/** The words of the header: title, time, who it is about, lots, note and marks. */
function HeaderWords({
  entry,
  title,
  titleId,
}: {
  entry: RoznamchaEntry;
  title: string;
  titleId: string;
}) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const { lotName } = useLotNames();
  const { refs } = entry;
  const abouts: readonly (RecordRef | null)[] = [
    refs.partner,
    refs.expense_head,
    refs.garden,
    refs.trip,
  ];
  return (
    <span className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1">
      <span id={titleId} className="type-label text-ink">
        {title}
      </span>
      {/* The time the entry was saved, on this computer's clock (Pakistan time at the shop, G9). The
          marks Fluent puts round the hour and the minute are taken off: with them, the right-to-left
          line would read the minutes before the hour ("40:9"). */}
      <bdi className="type-body text-ink-muted" data-entry-time="">
        {stampTimeText(utcToLocalTime(entry.saved_at), l10n)}
      </bdi>
      <Parties parties={refs.parties} count={refs.party_count} />
      {abouts.map((record, index) =>
        record === null ? null : (
          <bdi key={index} className="type-body text-ink">
            {displayName(record, language)}
          </bdi>
        ),
      )}
      {entry.lots.length === 0 ? null : (
        <span className="inline-flex flex-wrap items-center gap-1" data-entry-lots="">
          {entry.lots.map((lot) => (
            <bdi
              key={lot.lot_id}
              className="type-chip rounded-1 border border-border bg-surface px-2"
            >
              {lotName(lot.seller, lot.item, lot.counter)}
            </bdi>
          ))}
        </span>
      )}
      {entry.narration === null || entry.narration === '' ? null : (
        <span className="type-body text-ink-muted" data-entry-narration="">
          <ScriptText>{entry.narration}</ScriptText>
        </span>
      )}
      {entry.edited === null ? null : <EditedMark stamp={entry.edited} />}
      <StatusMarks entry={entry} />
    </span>
  );
}

interface EntryBlockProps {
  entry: RoznamchaEntry;
  /** Opens the record behind the entry. */
  onOpen: (source: ReportRowSource) => void;
}

const HEADER = 'flex w-full min-w-0 items-start justify-between gap-3 px-3 py-2 text-start';

export function EntryBlock({ entry, onOpen }: EntryBlockProps) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const titleId = useId();
  const title = useEntryTitle(entry);
  const money = (key: 'dr_paisa' | 'cr_paisa') => (line: RoznamchaLine) =>
    isZeroPaisa(line[key]) ? null : <Num paisa={line[key]} />;
  const columns: readonly TableColumn<RoznamchaLine>[] = [
    {
      id: 'code',
      header: l10n.getString('report-col-code'),
      kind: 'number',
      size: 'code',
      cell: (line) => <Code>{line.account.code}</Code>,
    },
    {
      id: 'account',
      header: l10n.getString('report-col-account'),
      cell: (line) => (
        <span className="flex flex-col">
          <bdi>{displayName(line.account, language)}</bdi>
          {line.narration === null || line.narration === '' ? null : (
            <span className="type-chip text-ink-muted">
              <ScriptText>{line.narration}</ScriptText>
            </span>
          )}
        </span>
      ),
      total: <Localized id="glossary-meezan" />,
    },
    {
      id: 'debit',
      header: l10n.getString('glossary-banaam'),
      kind: 'number',
      size: 'ledger',
      cell: money('dr_paisa'),
      total: <Num paisa={entry.dr_total_paisa} />,
    },
    {
      id: 'credit',
      header: l10n.getString('glossary-jama'),
      kind: 'number',
      size: 'ledger',
      cell: money('cr_paisa'),
      total: <Num paisa={entry.cr_total_paisa} />,
    },
  ];
  const words: ReactNode = <HeaderWords entry={entry} title={title} titleId={titleId} />;
  // An old version, its reversal and a cancelled record stand apart: a dashed edge, besides their chips.
  const old = entry.status !== 'live' || entry.is_cancelled;
  return (
    <article
      aria-labelledby={titleId}
      data-entry={entry.entry_id}
      data-kind={entry.kind}
      data-status={entry.status}
      className={`min-w-0 overflow-hidden rounded-3 border bg-surface ${
        old ? 'border-dashed border-border-control' : 'border-border'
      }`}
    >
      <h3 className="bg-surface-sunken">
        {canOpen(entry.source) ? (
          <button
            type="button"
            data-nav-item=""
            title={l10n.getString('roznamcha-open-entry', { title })}
            onClick={() => {
              onOpen(entry.source);
            }}
            className={`${HEADER} transition-calm hover:bg-primary-soft`}
          >
            {words}
            <SquareArrowOutUpRight
              aria-hidden="true"
              className="mt-1 size-icon-md shrink-0 text-ink-muted rtl:-scale-x-100"
            />
          </button>
        ) : (
          <span className={HEADER}>{words}</span>
        )}
      </h3>
      <Table
        dense
        label={l10n.getString('roznamcha-lines-label', { title })}
        columns={columns}
        rows={entry.lines}
        rowKey={(line) => String(line.line_no)}
      />
    </article>
  );
}
