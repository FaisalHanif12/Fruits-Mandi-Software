// باغات اور مارکیٹ سفر (route /ventures; plan 111 I2 and I8, PRD FR-9.1, 12.10, 12.11, FR-19.11): the
// dashboard tiles باغات and مارکیٹ سفر open it with the kind chosen. One row for each garden and market
// trip, newest first, under its month's heading: its profit or loss and the commission on its goods. Thirty
// rows a page, with the page buttons. The filters are the kind, open or closed, a search over the code, the
// name and the market, and the days. The rows, the counts, the month figures and the totals are the
// backend's over the whole filter; the page adds nothing up (CLAUDE.md rule 1). Enter (or a double click) on
// a row opens that garden or trip on its own page.
//
// - The kind, the status and the search are kept in the address, so a language switch, a reload and the way
//   back from a garden or a trip land on the same page. The days are remembered by the period box.
// - Four states: loading, an error with a retry, none yet (with a button to make one), and the rows. A
//   filter with no match says so and offers to clear it.

import { Localized } from '@fluent/react';
import { useNavigate } from '@tanstack/react-router';
import { Plus, SearchX, Trees } from 'lucide-react';
import { useCallback, useState } from 'react';
import { useDayStatus } from '../../../app/use-day-status';
import type { VentureListRow } from '../../../bindings/VentureListRow';
import { uiErrorOf } from '../../../shared/api';
import { PagedList, type ListContext } from '../../../shared/grid';
import { useFocusFirstField, usePeriod } from '../../../shared/hooks';
import { formNavigationProps } from '../../../shared/keyboard';
import { isNegativePaisa } from '../../../shared/format';
import {
  Button,
  EmptyState,
  Field,
  FilterBar,
  FilterCard,
  ListPage,
  PeriodBox,
  Select,
} from '../../../shared/ui';
import { VentureTotals } from '../components/VentureTotals';
import { VENTURE_COLUMNS } from '../ventures-columns';
import { useVenturesList } from '../ventures-hooks';
import { VENTURE_KINDS, VENTURE_STATES, useVenturesFilters } from '../ventures-search';

/** The month of a row's day, `YYYY-MM`: the list is in date order. */
const MONTH_OF = (row: VentureListRow) => row.entry_date.slice(0, 7);
/** The backend names a month's figures like the fields of a row; the columns have short names. */
const MONTH_COLUMNS = { result_paisa: 'result', commission_paisa: 'commission' } as const;

/** The grid also asks for the id of the pinned totals row, which is no garden and no trip. */
function rowId(row: VentureListRow): string {
  const { kind, id } = row as Partial<VentureListRow>;
  return kind === undefined || id === undefined ? 'totals' : `${kind}-${String(id)}`;
}

export function VenturesPage() {
  const navigate = useNavigate();
  const day = useDayStatus();
  const period = usePeriod('dashboard.ventures', 'all', day.data?.today);
  const [filters, change] = useVenturesFilters();
  // The box keeps what is typed itself, so the cursor never jumps; the address follows it.
  const [search, setSearch] = useState(filters.text);
  const typeSearch = (text: string) => {
    setSearch(text);
    change({ text });
  };
  const [focusId, setFocusId] = useState<string | null>(null);
  const containerRef = useFocusFirstField<HTMLDivElement>();
  const list = useVenturesList(
    { ...filters, text: search, from: period.range.from, to: period.range.to },
    period.ready,
  );
  const first = list.data?.pages[0];
  // A refusal shows as the state, not as the rows of the filter before it.
  const rows = list.isError ? undefined : first?.rows;

  const open = useCallback(
    (row: VentureListRow) => {
      void navigate({
        to: row.kind === 'garden' ? '/gardens/$id' : '/trips/$id',
        params: { id: String(row.id) },
      });
    },
    [navigate],
  );

  // The totals row is the backend's, over every garden and trip of the filter, never a sum of rows.
  const totals = useCallback(
    (context: ListContext) => {
      const sums = first?.totals;
      return {
        labelField: 'name',
        values:
          sums === undefined
            ? {}
            : {
                name: context.text('ventures-page-total-both'),
                result: context.money(sums.all_result_paisa),
                'result:unit': context.text(
                  isNegativePaisa(sums.all_result_paisa)
                    ? 'ventures-page-loss'
                    : 'ventures-page-profit',
                ),
                'result:tone': isNegativePaisa(sums.all_result_paisa) ? 'due' : '',
                commission: context.money(sums.commission_paisa),
              },
      };
    },
    [first],
  );

  const noFilter =
    filters.status === 'all' &&
    search.trim() === '' &&
    period.range.from === '' &&
    period.range.to === '';
  const newButtons = (
    <div className="flex flex-wrap justify-center gap-2">
      {filters.kind === 'trip' ? null : (
        <Button
          variant="primary"
          onClick={() => {
            void navigate({ to: '/gardens/new' });
          }}
        >
          <Plus aria-hidden="true" className="size-icon-md" />
          <Localized id="gardens-new" />
        </Button>
      )}
      {filters.kind === 'garden' ? null : (
        <Button
          variant={filters.kind === 'trip' ? 'primary' : 'secondary'}
          onClick={() => {
            void navigate({ to: '/trips/new' });
          }}
        >
          <Plus aria-hidden="true" className="size-icon-md" />
          <Localized id="trips-new" />
        </Button>
      )}
    </div>
  );
  const empty = noFilter ? (
    <EmptyState
      icon={Trees}
      title={<Localized id={`ventures-page-empty-${filters.kind}`} />}
      help={<Localized id="ventures-page-empty-help" />}
      action={newButtons}
    />
  ) : (
    <EmptyState
      icon={SearchX}
      title={<Localized id="ventures-page-no-match" />}
      help={<Localized id="ventures-page-no-match-help" />}
      action={
        <Button
          onClick={() => {
            period.change({ kind: 'all', from: '', to: '' });
            setSearch('');
            change({ kind: 'all', status: 'all', text: '' });
          }}
        >
          <Localized id="ventures-page-clear" />
        </Button>
      }
    />
  );

  return (
    <ListPage
      icon={Trees}
      titleId="ventures-page-title"
      help={
        <Localized id="ventures-page-help">
          <p />
        </Localized>
      }
      filters={
        <div ref={containerRef} {...formNavigationProps}>
          <FilterCard>
            <FilterBar
              screen="dashboard.ventures"
              search={{
                value: search,
                onChange: typeSearch,
                placeholderId: 'ventures-page-search-hint',
              }}
            >
              <Field label={<Localized id="ventures-page-kind" />}>
                {(control) => (
                  <Select
                    {...control}
                    value={filters.kind}
                    onChange={(kind) => {
                      change({ kind });
                    }}
                    options={VENTURE_KINDS.map((choice) => ({
                      value: choice,
                      label: <Localized id={`ventures-page-kind-${choice}`} />,
                    }))}
                  />
                )}
              </Field>
              <Field label={<Localized id="ventures-page-state" />}>
                {(control) => (
                  <Select
                    {...control}
                    value={filters.status}
                    onChange={(status) => {
                      change({ status });
                    }}
                    options={VENTURE_STATES.map((choice) => ({
                      value: choice,
                      label: <Localized id={`ventures-page-state-${choice}`} />,
                    }))}
                  />
                )}
              </Field>
              {period.ready ? <PeriodBox period={period} /> : null}
            </FilterBar>
          </FilterCard>
        </div>
      }
    >
      <PagedList<VentureListRow>
        columns={VENTURE_COLUMNS}
        rows={rows}
        getRowId={rowId}
        labelId="ventures-page-label"
        failedId="ventures-page-failed"
        error={list.isError ? uiErrorOf(list.error) : null}
        onRetry={() => {
          void list.refetch();
        }}
        pager={list.pager}
        alwaysPager
        months={
          first === undefined
            ? undefined
            : { months: first.months, monthOf: MONTH_OF, columnOf: MONTH_COLUMNS }
        }
        empty={empty}
        onOpen={open}
        onFocusRow={setFocusId}
        focusRowId={focusId}
        // Closed rows are not dimmed: a closed trip's loss stays red; the chip says "closed".
        totals={totals}
        footer={first === undefined ? undefined : <VentureTotals totals={first.totals} />}
      />
    </ListPage>
  );
}
