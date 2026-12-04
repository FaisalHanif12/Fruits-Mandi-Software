// A list of any module with its four states (Code Standards F8, F34, PRD FR-19.11, FR-7.46):
// loading, an error with a retry, nothing yet (the screen's own helpful message), and the rows. The
// rows come one page at a time with the page buttons under them (`Pager`, plan 38 R1), and only the
// rows in view are drawn. The totals under the columns and the count are the backend's over the
// whole filter, never a sum of the rows on screen. Page Up and Page Down in the table turn the
// page. The rows are read only here: Enter on a row does nothing unless the screen gives `onOpen`.

import { Localized } from '@fluent/react';
import { useState, type ReactNode } from 'react';
import type { UiError } from '../../bindings/UiError';
import type { PagerState } from '../hooks';
import { ErrorState, LoadingState } from '../ui';
import {
  ListGrid,
  type ListColumn,
  type ListContext,
  type ListGroups,
  type ListMonths,
  type ListSort,
} from './ListGrid';
import { ListRegion, listHeightMode } from './ListRegion';
import { Pager } from './Pager';
import { useListPaging } from './useListPaging';

interface PagedListProps<T> {
  columns: readonly ListColumn<T>[];
  /** The rows of the page on screen, or undefined while the first page is on its way. */
  rows: readonly T[] | undefined;
  getRowId: (row: T) => string;
  /** The Fluent message ID of the list's name, read by screen readers. */
  labelId: string;
  /** The values the name needs, for a list that is one of several alike. */
  labelVars?: Record<string, string> | undefined;
  /** The Fluent message ID of "the list could not be opened". */
  failedId: string;
  /** Why the first page could not load, or null. */
  error: UiError | null;
  onRetry: () => void;
  /** Where the list is: the page on screen, the rows per page and the count of the whole filter. */
  pager: PagerState;
  /**
   * The order of the list, from `usePagedQuery` (`{ value: list.sort, onChange: list.setSort }`).
   * With it, the title of every column that has a `sortKey` is a button (plan 38 R4).
   */
  sort?: ListSort | undefined;
  /**
   * A heading row above each month, with the backend's count and subtotals of the month over the
   * whole filter (plan 38 R4). Only for a list in date order: ask the backend for `months` only
   * when no other sort is chosen.
   */
  months?: ListMonths<T> | undefined;
  /**
   * A heading above each group of rows, also for a group with no rows (plan 72: the days of the
   * past sales). The screen builds the rows and headings of the page on screen; keep `groups` and
   * its parts the same objects between renders.
   */
  groups?: ListGroups<T> | undefined;
  /**
   * What Page Up and Page Down do in this list instead of turning the page (plan 72: the window of
   * days moves). The page buttons under the list still turn the page.
   */
  onPageKey?: ((direction: 'previous' | 'next') => void) | undefined;
  /** Shown when the filter has no rows: why, and what to do next. */
  empty: ReactNode;
  isInactive?: ((row: T) => boolean) | undefined;
  /** Enter or a click on a row, for a list whose rows open something. Default: nothing opens. */
  onOpen?: ((row: T) => void) | undefined;
  /**
   * For a screen that acts on the row that has focus (edit, cancel, print): it is told which row
   * has focus, and keeps it, so a language switch (which rebuilds the grid) keeps it too.
   */
  onFocusRow?: ((rowId: string) => void) | undefined;
  focusRowId?: string | null | undefined;
  /**
   * The grid is as tall as its rows, whatever their number, and the page scrolls: for a list inside a
   * screen that scrolls (the rows of one open day of the past sales, plan 75). Default: a list of more
   * than ten rows fills the height the screen leaves.
   */
  autoHeight?: boolean | undefined;
  /** The backend's total row under the columns. */
  totals?:
    ((context: ListContext) => { labelField: string; values: Record<string, string> }) | undefined;
  /**
   * Shown right under the page buttons, with the rows only: more of the backend's totals than one row
   * holds (plan 111: the gardens' and the trips' figures apart).
   */
  footer?: ReactNode;
  /** The page buttons and "Page x of y" show even when one page holds everything (plan 111 I8). */
  alwaysPager?: boolean;
}

export function PagedList<T>({
  columns,
  rows,
  getRowId,
  labelId,
  labelVars,
  failedId,
  error,
  onRetry,
  pager,
  sort,
  months,
  groups,
  onPageKey,
  empty,
  isInactive,
  onOpen,
  onFocusRow,
  focusRowId,
  autoHeight = false,
  totals,
  footer,
  alwaysPager = false,
}: PagedListProps<T>) {
  // The row that has focus, kept here so a language switch (which rebuilds the grid) keeps it.
  const [ownFocusId, setOwnFocusId] = useState<string | null>(null);
  const turning = useListPaging(pager);
  // A screen that gives the keys another job keeps the focus rule of the page turn, and the keys are its own.
  const paging = onPageKey === undefined ? turning : { ...turning, onPage: onPageKey };
  const focusId = focusRowId === undefined ? ownFocusId : focusRowId;
  if (rows === undefined) {
    return error === null ? (
      <LoadingState />
    ) : (
      <ErrorState title={<Localized id={failedId} />} error={error} onRetry={onRetry} />
    );
  }
  if (rows.length === 0) return <>{empty}</>;
  // The work area of a list (plan 38 G2): the grid takes the height the screen leaves, with its
  // header and its totals row fixed and the rows scrolling between them, and the page buttons stay
  // under it, always in view. On a screen that is not given a fixed height (a list under a form)
  // the grid keeps a floor of a few rows and the page scrolls as before.
  return (
    <div className={autoHeight ? 'flex flex-col gap-2' : 'flex min-h-0 flex-1 flex-col gap-2'}>
      <ListRegion rowCount={autoHeight ? 0 : rows.length}>
        <ListGrid<T>
          columns={columns}
          rows={rows}
          getRowId={getRowId}
          labelId={labelId}
          labelVars={labelVars}
          onOpen={onOpen ?? (() => undefined)}
          onFocusRow={(rowId) => {
            setOwnFocusId(rowId);
            onFocusRow?.(rowId);
          }}
          focusRowId={focusId}
          heightMode={autoHeight ? 'auto' : listHeightMode(rows.length)}
          isInactive={isInactive}
          totals={totals}
          paging={paging}
          sort={sort}
          months={months}
          groups={groups}
        />
      </ListRegion>
      <div className="shrink-0">
        <Pager pager={pager} always={alwaysPager} />
      </div>
      {footer === undefined ? null : <div className="shrink-0">{footer}</div>}
    </div>
  );
}
