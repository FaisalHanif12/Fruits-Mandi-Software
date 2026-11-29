// روزنامچہ, the day book (route /reports/roznamcha; PRD FR-19.18, FR-19.11, FR-7.92, plan 103). It
// shows one day at a time: today first, with the previous and next day, a go-to-date box, Page Up and
// Page Down, never past today. At the top the day's cash and the check "debit = credit"; under them the
// entries by type (a chip keeps one type); then each entry as a block with its journal lines, in the
// order they were saved. A switch shows old versions and reversals. It loads page by page. Every
// figure, count and verdict is the backend's; the page adds up and compares nothing (CLAUDE.md rule 1).
//
// The day and the filters are kept in the address, so a language switch, a reload and Back from an
// opened entry land on the same page (F39, FR-7.92). F9 shows the print of the day; Esc leaves it,
// then leaves the page. Four states: loading, an error with a retry, nothing on the day (with a way
// on), and the blocks.

import { Localized } from '@fluent/react';
import { useNavigate } from '@tanstack/react-router';
import { BookOpenCheck, Printer, SearchX } from 'lucide-react';
import { useState, type KeyboardEvent } from 'react';
import { useDayStatus } from '../../../app/use-day-status';
import type { RecordRef } from '../../../bindings/RecordRef';
import { uiErrorOf } from '../../../shared/api';
import { addDays, isoToDisplayDate } from '../../../shared/format';
import { ExcelExportButton, ExcelExportNotices } from '../../../shared/export';
import { Pager } from '../../../shared/grid';
import { useLanguage } from '../../../shared/i18n';
import {
  describePager,
  useDebouncedValue,
  useFocusFirstField,
  usePagerControl,
} from '../../../shared/hooks';
import { SHORTCUTS, useEscape, useRovingKeys, useShortcut } from '../../../shared/keyboard';
import {
  Button,
  EmptyState,
  ErrorState,
  ListPage,
  LoadingState,
  type PickerValue,
} from '../../../shared/ui';
import { useOpenRowSource, useTableExcel } from '../../reports';
import { DayBar } from '../components/DayBar';
import { DayCards } from '../components/DayCards';
import { DayFilters } from '../components/DayFilters';
import { DayPrintPreview } from '../components/DayPrintPreview';
import { EntryBlock } from '../components/EntryBlock';
import { TypeChips } from '../components/TypeChips';
import { useRoznamchaDay } from '../hooks';
import {
  dayInput,
  dayShown,
  isEntryNumber,
  isFiltered,
  useRoznamchaFilters,
  wireFilters,
} from '../search';

/** How long the number box rests before the backend is asked (Code Standards F35). */
const TYPING_SETTLE_MS = 250;
/** Page Up and Page Down keep their own meaning inside an open list of a picker. */
const OWNS_PAGE_KEYS = '[role="combobox"][aria-expanded="true"], [role="listbox"]';

/**
 * The account of the filter with its names. A link brings only the id, so the names the day sends
 * back for that account are used.
 */
function namedAccount(account: PickerValue | null, party: RecordRef | null): PickerValue | null {
  if (account === null || party?.id !== account.id) return account;
  if (account.name_ur !== '' || account.name_en !== '') return account;
  return { ...account, code: party.code, name_ur: party.name_ur, name_en: party.name_en };
}

interface ScreenProps {
  /** The backend's today, `YYYY-MM-DD`. */
  today: string;
  /** The first day of the books, used until the day book says its own first day. */
  firstOfBooks: string | null;
}

function RoznamchaScreen({ today, firstOfBooks }: ScreenProps) {
  const navigate = useNavigate();
  const openSource = useOpenRowSource();
  const [filters, change] = useRoznamchaFilters();
  const date = dayShown(filters, today);
  // Only digits are asked for; anything else is told under the box and not sent (a hint, Code
  // Standards 4.1 layer 1; the backend checks it again).
  const numberOk = isEntryNumber(filters.q);
  const number = useDebouncedValue(numberOk ? filters.q.trim() : '', TYPING_SETTLE_MS);
  const pagerControl = usePagerControl(
    'roznamcha.day',
    JSON.stringify([
      date,
      filters.type,
      filters.account?.id,
      filters.person,
      number,
      filters.history,
    ]),
  );
  const input = pagerControl.ready
    ? dayInput(date, filters, number, {
        offset: (pagerControl.page - 1) * pagerControl.pageSize,
        limit: pagerControl.pageSize,
      })
    : null;
  const read = useRoznamchaDay(input);
  // The previous-day button stops at the first day with an entry.
  const first = read.data?.first_entry_date ?? firstOfBooks;
  // The rows of another day are never shown under this day's heading while the new one is coming.
  const data = read.data?.date === date ? read.data : undefined;
  const [view, setView] = useState<'day' | 'preview'>('day');
  const showing = view === 'day';
  const language = useLanguage();
  // What the print and the sheet are of: the day and the filters on screen, every entry of them.
  const scope = { date, filters: wireFilters(filters, number), show_history: filters.history };
  const exporter = useTableExcel('roznamcha', (sheet) => ({
    kind: 'roznamcha',
    ...scope,
    language: sheet,
  }));

  const moveTo = (day: string) => {
    // Today is the address with no date, so a reload on it is always the latest day.
    change({ date: day === today ? null : day, rel: null });
  };
  useShortcut(
    SHORTCUTS.pastEarlier,
    () => {
      if (first === null || date > first) moveTo(addDays(date, -1));
    },
    { unlessFocusIn: OWNS_PAGE_KEYS, enabled: showing },
  );
  useShortcut(
    SHORTCUTS.pastLater,
    () => {
      if (date < today) moveTo(addDays(date, 1));
    },
    { unlessFocusIn: OWNS_PAGE_KEYS, enabled: showing },
  );
  useShortcut(SHORTCUTS.print, () => {
    if (showing && data !== undefined) setView('preview');
  });
  // Esc closes the preview first; with the day on screen, Esc is the shell's (back to the page the
  // user came from, FR-7.18).
  useEscape(
    'leave',
    () => {
      setView('day');
    },
    !showing,
  );
  // ↑ ↓ move from one block's header to the next, Home and End jump. Page Up and Page Down are the
  // day's, so the list's key handler leaves them alone.
  const roving = useRovingKeys();
  const onListKeys = (event: KeyboardEvent<HTMLElement>) => {
    if (event.key === 'PageUp' || event.key === 'PageDown') return;
    roving(event);
  };
  const filtersRef = useFocusFirstField<HTMLDivElement>();

  if (!showing) {
    return (
      <ListPage icon={BookOpenCheck} titleId="roznamcha-title">
        <DayPrintPreview
          scope={scope}
          exporter={exporter}
          onBack={() => {
            setView('day');
          }}
        />
      </ListPage>
    );
  }

  const pager = describePager(pagerControl, data?.total_count ?? 0, read.isFetching);

  let body;
  if (read.isError) {
    body = (
      <ErrorState
        title={<Localized id="roznamcha-failed" />}
        error={uiErrorOf(read.error)}
        onRetry={() => {
          void read.refetch();
        }}
      />
    );
  } else if (data === undefined) {
    body = <LoadingState rows={6} />;
  } else if (data.entries.length === 0) {
    body = isFiltered(filters) ? (
      <EmptyState
        icon={SearchX}
        title={<Localized id="roznamcha-empty-filtered" />}
        help={<Localized id="roznamcha-empty-filtered-help" />}
        action={
          <Button
            variant="primary"
            onClick={() => {
              change({ type: null, account: null, person: null, q: '' });
            }}
          >
            <Localized id="roznamcha-clear-filters" />
          </Button>
        }
      />
    ) : (
      <EmptyState
        icon={BookOpenCheck}
        title={<Localized id="roznamcha-empty" vars={{ date: isoToDisplayDate(date) }} />}
        help={
          <Localized id={date === today ? 'roznamcha-empty-today-help' : 'roznamcha-empty-help'} />
        }
        action={
          date === today ? (
            <Button
              variant="primary"
              shortcut={SHORTCUTS.newBikri}
              onClick={() => {
                void navigate({ to: '/bikri/book' });
              }}
            >
              <Localized id="roznamcha-new-bikri" />
            </Button>
          ) : (
            <Button
              variant="primary"
              onClick={() => {
                moveTo(today);
              }}
            >
              <Localized id="period-date-latest-button" />
            </Button>
          )
        }
      />
    );
  } else {
    body = (
      <div
        onKeyDown={onListKeys}
        aria-busy={read.isFetching}
        className="flex flex-col gap-3"
        data-roznamcha-entries=""
      >
        {data.entries.map((entry) => (
          <EntryBlock key={entry.entry_id} entry={entry} onOpen={openSource} />
        ))}
        <Pager pager={pager} />
      </div>
    );
  }

  return (
    <ListPage
      icon={BookOpenCheck}
      titleId="roznamcha-title"
      help={
        <Localized id="roznamcha-help">
          <p />
        </Localized>
      }
      actions={
        <>
          <ExcelExportButton
            exporter={exporter}
            language={language}
            disabled={data === undefined}
          />
          <Button
            variant="primary"
            shortcut={SHORTCUTS.print}
            disabled={data === undefined}
            onClick={() => {
              setView('preview');
            }}
          >
            <Printer aria-hidden="true" className="size-icon-md" />
            <Localized id="roznamcha-print" />
          </Button>
        </>
      }
      filters={
        <div className="flex flex-col gap-2">
          <DayBar
            day={date}
            today={today}
            first={first}
            dayOpen={data === undefined ? null : data.day_state === 'open'}
            onMove={moveTo}
          />
          {data === undefined ? null : <DayCards summary={data.summary} />}
          <div ref={filtersRef}>
            <DayFilters
              today={today}
              onGoToDay={moveTo}
              number={filters.q}
              numberRefused={!numberOk}
              onNumber={(q) => {
                change({ q });
              }}
              account={namedAccount(filters.account, data?.party ?? null)}
              onAccount={(account) => {
                // A hand-picked account is the whole account, never one چکتا buyer of a link.
                change({ account, person: null });
              }}
              history={filters.history}
              onHistory={(history) => {
                change({ history });
              }}
            />
          </div>
          {/* A day with nothing to filter has no chips; a chosen type keeps its chip to switch it off. */}
          {data === undefined ||
          (data.summary.by_type.length === 0 && filters.type === null) ? null : (
            <TypeChips
              types={data.summary.by_type}
              chosen={filters.type}
              onChoose={(type) => {
                change({ type });
              }}
            />
          )}
        </div>
      }
    >
      <ExcelExportNotices exporter={exporter} />
      {body}
    </ListPage>
  );
}

/** The route's page: it waits for today, then opens the day book. */
export function RoznamchaPage() {
  const day = useDayStatus();
  if (day.isPending) return <LoadingState />;
  if (day.isError) {
    return (
      <ErrorState
        title={<Localized id="roznamcha-failed" />}
        error={uiErrorOf(day.error)}
        onRetry={() => {
          void day.refetch();
        }}
      />
    );
  }
  return <RoznamchaScreen today={day.data.today} firstOfBooks={day.data.first_entry_date} />;
}
