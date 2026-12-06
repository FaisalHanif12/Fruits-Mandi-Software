// The one grid for reading a list (masters, registers): AG Grid, set up once here, read-only
// (plan 06, PRD FR-7.17, NFR-SPD-18, Code Standards F18, F34). Only the rows in view are drawn,
// so thousands of rows stay smooth. Keys: ↑ ↓ move between rows, Page Up and Page Down move a
// screenful, or turn the page of a list with page buttons (`paging`), Enter (or a double click)
// opens the row, and Tab leaves the grid. Nothing is typed in it,
// so a language switch only rebuilds it (`enableRtl` is fixed when a grid is created) and the
// row that had focus is focused again. Sorting is off: the backend sends the rows in the right
// order, with Urdu letters in Urdu order (NFR-URD-19), which a browser sort cannot do.

import { useLocalization } from '@fluent/react';
import type {
  CellClassParams,
  ITooltipParams,
  CellKeyDownEvent,
  ColDef,
  GridApi,
  IRowNode,
  GridReadyEvent,
  ICellRendererParams,
  IsFullWidthRowParams,
  SortChangedEvent,
  SuppressKeyboardEventParams,
  ValueGetterParams,
} from 'ag-grid-community';
import { AgGridReact } from 'ag-grid-react';
import type { MonthSubtotal } from '../../bindings/MonthSubtotal';
import type { SortInput } from '../../bindings/SortInput';
import { useCallback, useEffect, useMemo, useRef, type ReactNode } from 'react';
import { tokenPx } from '../hooks/tokenPx';
import type { Language } from '../../i18n';
import { formatPaisa, formatPaisaValue, groupDigits, useGrouping, type Paisa } from '../format';
import { isFromStep, useLayoutStep, type LayoutStep } from '../hooks/useLayoutStep';
import { StatusChip, type StatusChipLook } from '../ui/StatusChip';
import { directionOf, useLanguage } from '../i18n';
import './agGridSetup';
import { listGridClassName } from './listGridClass';
import { FillCell, FillNumberCell, NumberRuns, NumberRunsCell, hasNumberRun } from './NumberRuns';
import {
  LIST_COLUMN_WIDTHS,
  LIST_GROW_MIN_WIDTH,
  isListCentred,
  isListNumberLike,
  type ListColumnType,
} from './columnTypes';

/** The height of a quiet group heading when the design token is not there (tests have no CSS). */
const QUIET_HEADING_ROW_PX = 32;

/** Between two row ids in the key of the marked rows; an id never holds it. */
const MARK_SEPARATOR = '\u0000';

/** How many frames the grid waits for a new page's first row before it stops asking for focus. */
const FOCUS_RETRIES = 30;

/** What a column needs to turn a row into text: the language, Fluent, and money formatting. */
export interface ListContext {
  language: Language;
  /** A Fluent message ID as words in the app language (the label of a choice, for example), with its variables. */
  text: (id: string, vars?: Record<string, string | number>) => string;
  /**
   * An amount from the backend as whole rupees with the app's grouping (never worked out here). With
   * `plain` the separators are left out, for a rate inside a line of words ("2600", PRD 19.2 R5).
   */
  money: (amount: Paisa, plain?: boolean) => string;
  /**
   * A signed amount that came as a plain number from the backend (a correction, below 0 or above 0):
   * the same text as `money`, with a minus sign when it is below zero. Never worked out here.
   */
  signedMoney: (value: number) => string;
}

/**
 * A column whose cell is a control the user presses (a switch, a button), drawn by the screen with the
 * shared components. A click or Enter on the control does its own job and never opens the row; `Space`
 * on the focused cell of the column does the same as pressing the control (the keyboard way to it).
 */
export interface ListCellControl<T> {
  /** The control of one row. It reads its own state and runs its own command (CLAUDE.md rule 1). */
  readonly render: (row: T, context: ListContext) => ReactNode;
  /** What `Space` does on the focused cell of this column. */
  readonly onSpace: (row: T) => void;
}

export { LIST_GRID_CLASS, LIST_GRID_SELECTOR } from './listGridClass';

/** The mark on the element of a cell control, so a click or a key on it is not the row's. */
const CELL_CONTROL_MARK = 'data-cell-control';

/** True when the event comes from inside a cell control. */
function fromCellControl(event: Event | null | undefined): boolean {
  const target = event?.target;
  return target instanceof Element && target.closest(`[${CELL_CONTROL_MARK}]`) !== null;
}

export interface ListColumn<T> {
  /** The ID of the column. */
  readonly field: string;
  /** A control in the cell instead of text (see `ListCellControl`). The text of `value` is its name for search. */
  readonly control?: ListCellControl<T> | undefined;
  readonly type: ListColumnType;
  /** The Fluent message ID of the header. */
  readonly headerId: string;
  /**
   * The words of the header when they are not one message: the heading of a column that stands for
   * a day, a month or an item (analytics, plan 21). Names go through `displayName` (F38).
   */
  readonly headerText?: ((context: ListContext) => string) | undefined;
  /** The text of the cell, already for display. Names go through `displayName` (F38). */
  readonly value: (row: T, context: ListContext) => string;
  /**
   * The script of the text, when it is not the language of the app: the other script's name
   * (an Urdu name in the English app) reads in its own font and size, with its own `lang`
   * (NFR-USE-20, NFR-URD-10).
   */
  readonly script?: ((language: Language) => Language) | undefined;
  /**
   * The narrowest layout step this column is shown at. Less used columns come with the wider
   * steps, so a list never scrolls sideways (NFR-USE-15, Code Standards F22). Default: compact.
   */
  readonly from?: LayoutStep | undefined;
  /**
   * The column takes the free width of the grid, and gives it up again when the grid is narrow
   * (down to `LIST_GROW_MIN_WIDTH`). Several columns can grow; they share the free width.
   */
  readonly grow?: boolean | undefined;
  /**
   * A long text (the goods behind a ledger line) wraps onto more lines and the row grows with it,
   * instead of being cut off. Used by report columns; short columns never wrap.
   */
  readonly wrap?: boolean | undefined;
  /**
   * A short word set after the figure, which stays in the middle of the column, whatever the word is
   * (a balance's side, بنام or جمع; NFR-USE-19, plan 39 R1). The total row asks for the
   * word of this column under the key `<field>:unit` of the totals values.
   */
  readonly unit?: ((row: T, context: ListContext) => string) | undefined;
  /**
   * A figure that reads as a loss is set in the due colour (R33: a trip that lost money). Colour is
   * never the only signal (NFR-USE-12): the minus sign is there, and a column with a word in `unit`
   * says "Loss". The total row asks for the tone under the key `<field>:tone`.
   */
  readonly tone?: ((row: T, context: ListContext) => 'due' | undefined) | undefined;
  /**
   * The state of the row drawn as a chip: the word of `value` with an icon and a soft tone, centred under
   * its heading (plan 75, item 4). Nothing, or an empty word, draws plain text as before. The word is
   * always in the chip, so colour is never the only signal (NFR-USE-12).
   */
  readonly chip?: ((row: T, context: ListContext) => StatusChipLook | undefined) | undefined;
  /**
   * A sentence shown when the pointer rests on the cell. The status column of an edited entry uses
   * it for "Edited: 31-10-2026 4:35 pm, Owner" (plan 44, PRD FR-7.71). The word is also in the cell,
   * so the tip is never the only place the fact is told.
   */
  readonly tip?: ((row: T, context: ListContext) => string | undefined) | undefined;
  /**
   * The name the backend sorts this column by (a field of its rows, plan 38 R4). A column with one
   * has a clickable title: the first click sorts ascending, the second descending, the third goes
   * back to the list's own order. The backend sorts the whole filter, never only the page. A name
   * column gives a function of the language (`name_ur` or `name_en`), so it sorts in the order of
   * the script on screen.
   */
  readonly sortKey?: string | ((language: Language) => string) | undefined;
}

/** The name the backend sorts a column by, in the language on screen. */
function sortKeyOf<T>(column: ListColumn<T>, language: Language): string | undefined {
  const key = column.sortKey;
  return typeof key === 'function' ? key(language) : key;
}

/** The order of a list chosen on a column title, and how to change it. */
export interface ListSort {
  value: SortInput | null;
  onChange: (next: SortInput | null) => void;
}

/**
 * A list in date order that shows a heading row above each month: the month, how many rows the whole
 * filter has in it, and the backend's subtotals (plan 38 R4). The subtotals are over the whole filter,
 * never added up from the rows on the page. `monthOf` gives the month of a row as `YYYY-MM`.
 */
export interface ListMonths<T> {
  months: readonly MonthSubtotal[];
  monthOf: (row: T) => string;
  /**
   * The column a subtotal of the backend is shown under, when its name is not the column's (the
   * register's `open` figure goes under the column of paid or due).
   */
  columnOf?: Readonly<Record<string, string>> | undefined;
  /**
   * Where the rest of a month's rows are, when they are not all on the page on screen: "Continued on the next
   * page" shows on its heading (plan 113 B1). The backend says it (a month that has rows on an earlier or a later
   * page); the grid only puts the words. Without it no month says anything.
   */
  continues?: ((month: string) => MonthContinues | null) | undefined;
}

/** Where the rest of a month's rows are, when they are not all on this page. */
export type MonthContinues = 'previous' | 'next' | 'other';

/** The heading row of a month, among the rows of the grid. Never a record: no key opens it. */
interface MonthHeading {
  readonly monthHeading: MonthSubtotal;
  readonly continues: MonthContinues | null;
}

function isMonthHeading(row: unknown): row is MonthHeading {
  return typeof row === 'object' && row !== null && 'monthHeading' in row;
}

/**
 * A heading drawn across the whole row above a group of rows (plan 72: a day of the past sales). The
 * screen says what it shows; the grid only puts it in place. It is never a record.
 */
export interface ListHeading {
  /** The group the heading heads. It is also the heading's row id, so it must be one of a kind. */
  readonly key: string;
  /**
   * A heading with nothing under it (a day with no بکری): one quiet line on the page ground, so the
   * groups that hold rows stand out.
   */
  readonly quiet?: boolean;
  /** The words and figures of the heading. Figures are the backend's, never worked out here. */
  readonly render: (context: ListContext) => ReactNode;
}

/**
 * Rows in groups, each group under its heading, in the order of `headings`. A heading with no rows
 * (a day with no بکری) is still drawn. `groupOf` gives the key of the group a row belongs to.
 */
export interface ListGroups<T> {
  readonly headings: readonly ListHeading[];
  readonly groupOf: (row: T) => string;
}

interface GroupHeading {
  readonly groupHeading: ListHeading;
}

function isGroupHeading(row: unknown): row is GroupHeading {
  return typeof row === 'object' && row !== null && 'groupHeading' in row;
}

/** A heading of either kind: the rows no key opens and no focus restore lands on. */
function isHeadingRow(row: unknown): boolean {
  return isMonthHeading(row) || isGroupHeading(row);
}

/** The rows with each heading before its own rows. Rows of a group with no heading follow the last. */
function withGroupHeadings<T>(
  rows: readonly T[],
  groups: ListGroups<T> | undefined,
): (T | MonthHeading | GroupHeading)[] {
  if (groups === undefined || groups.headings.length === 0) return [...rows];
  const byKey = new Map<string, T[]>();
  for (const row of rows) {
    const key = groups.groupOf(row);
    const bucket = byKey.get(key);
    if (bucket === undefined) byKey.set(key, [row]);
    else bucket.push(row);
  }
  const made: (T | GroupHeading)[] = [];
  for (const heading of groups.headings) {
    made.push({ groupHeading: heading });
    const bucket = byKey.get(heading.key);
    if (bucket !== undefined) made.push(...bucket);
    byKey.delete(heading.key);
  }
  for (const rest of byKey.values()) made.push(...rest);
  return made;
}

/** The rows with a heading before the first row of each month the backend sent a subtotal for. */
function withMonthHeadings<T>(
  rows: readonly T[],
  subtotals: readonly MonthSubtotal[] | undefined,
  monthOf: ((row: T) => string) | undefined,
  continuesOf: ((month: string) => MonthContinues | null) | undefined,
): (T | MonthHeading)[] {
  if (subtotals === undefined || monthOf === undefined || subtotals.length === 0) return [...rows];
  const made: (T | MonthHeading)[] = [];
  let previous: string | null = null;
  for (const row of rows) {
    const month = monthOf(row);
    if (month !== previous) {
      const found = subtotals.find((candidate) => candidate.month === month);
      if (found !== undefined) {
        made.push({ monthHeading: found, continues: continuesOf?.(month) ?? null });
      }
      previous = month;
    }
    made.push(row);
  }
  return made;
}

/** A list with page buttons: Page Up and Page Down turn the page (PRD FR-7.17, plan 38 R1). */
export interface ListPaging {
  /** A page turn asked for with a key. The screen moves the page. */
  onPage: (direction: 'previous' | 'next') => void;
  /**
   * Counts the page turns made with the keys. When it grows and `ready` is true, focus goes to the
   * first row of the page that is on screen then.
   */
  focusFirst: number;
  /** The page asked for has arrived. */
  ready: boolean;
}

interface ListGridProps<T> {
  columns: readonly ListColumn<T>[];
  rows: readonly T[];
  /** A stable ID of the row, never its position. */
  getRowId: (row: T) => string;
  /** The Fluent message ID of the list's name, read by screen readers. */
  labelId: string;
  /** The values the name needs, for a list that is one of several alike (the day grids of Past Sales). */
  labelVars?: Record<string, string> | undefined;
  /**
   * Enter or a double click on a row. `column` is the column of the cell that had focus or was
   * clicked, for a list whose cells open different records (the lines behind an analytics number).
   */
  onOpen: (row: T, column?: string) => void;
  /**
   * Enter or a double click on the pinned totals row, with the column of the cell. Without it the
   * totals row opens nothing.
   */
  onOpenTotals?: ((column: string) => void) | undefined;
  /** A row that is switched off reads dimmer. */
  isInactive?: ((row: T) => boolean) | undefined;
  /** A row that heads a group (a head in a list of heads) reads stronger. */
  isGroup?: ((row: T) => boolean) | undefined;
  /**
   * The rows to mark, for example the rows an entry has just added (plan 96). They read tinted, and the
   * list scrolls to the first of them. The grid draws the rows again when the marks change, so a screen
   * marks rows seldom (after a save), never with the focus. Keep it the same array between renders while
   * the marks do not change.
   */
  markedRowIds?: readonly string[] | undefined;
  /** The row to focus when the grid is first drawn, for example the one just edited. */
  focusRowId?: string | null | undefined;
  /** Asked when the grid is drawn: the row that had focus before a rebuild (see ListGrid). */
  readFocusRow?: (() => string | null) | undefined;
  /** Tells the screen which row has focus, so a rebuilt grid can focus it again. */
  onFocusRow?: ((rowId: string) => void) | undefined;
  /**
   * 'fill': the parent gives the grid its height and only visible rows are drawn. 'auto': the
   * grid is as tall as its rows and draws them all (short lists, tests).
   */
  heightMode?: 'fill' | 'auto';
  /** For a list with page buttons: Page Up and Page Down turn the page. */
  paging?: ListPaging | undefined;
  /** The order of the list: a click on the title of a column with a `sortKey` changes it. */
  sort?: ListSort | undefined;
  /** A heading row above each month, for a list in date order (plan 38 R4). */
  months?: ListMonths<T> | undefined;
  /**
   * A heading above each group of rows, in the order given, also for a group with no rows (plan 72:
   * the days of the past sales). Keep `headings` and `groupOf` the same objects between renders.
   */
  groups?: ListGroups<T> | undefined;
  /**
   * A total row pinned under the last row, with each figure under its column (Code Standards F19).
   * It gives the column that holds the word and the text of the columns that have a total. The
   * figures are the backend's, passed through `context.money`. Shown only while at least one of
   * its columns is on screen, so a layout step without them keeps the totals where the screen put
   * them.
   */
  totals?:
    ((context: ListContext) => { labelField: string; values: Record<string, string> }) | undefined;
}

/** How long the pointer rests on a cell before its tip shows (plan 44: the edit stamp of a row). */
const TOOLTIP_DELAY_MS = 300;

function toColDef<T>(
  column: ListColumn<T>,
  headerName: string,
  context: ListContext,
  total: Record<string, string> | undefined,
  sort: { value: SortInput | null } | undefined,
  /** The rows of this list grow with a long column: the other cells keep their words in the middle. */
  growing: boolean,
): ColDef<T> {
  const unitOf = column.unit;
  const sortKey = sortKeyOf(column, context.language);
  const sortable = sort !== undefined && sortKey !== undefined;
  return {
    colId: column.field,
    headerName,
    width: LIST_COLUMN_WIDTHS[column.type],
    ...(column.grow === true ? { flex: 1, minWidth: LIST_GROW_MIN_WIDTH } : {}),
    resizable: false,
    // The backend sorts the whole filter; the grid only shows the arrow and tells the screen. The
    // comparator never moves a row, so the order of the answer stays (a browser sort cannot do the
    // Urdu order either, NFR-URD-19).
    sortable,
    ...(sortable
      ? {
          comparator: () => 0,
          sortingOrder: ['asc', 'desc', null] as ('asc' | 'desc' | null)[],
          sort: sort.value?.column === sortKey ? sort.value.direction : null,
        }
      : {}),
    suppressMovable: true,
    suppressHeaderMenuButton: true,
    // A long header (for example "Credit allowed") wraps instead of being cut off.
    wrapHeaderText: true,
    autoHeaderHeight: true,
    // A heading row (a month, a day) holds no record: AG Grid still asks it for its value when a column title is
    // clicked (it sorts every node, even with a comparator that never moves one), so it gets the empty text, and
    // `column.value` is never called with something that is not a row of the list (plan 113 B1).
    valueGetter: (params: ValueGetterParams<T>) =>
      params.node?.rowPinned === 'bottom'
        ? (total?.[column.field] ?? '')
        : params.data === undefined || isHeadingRow(params.data)
          ? ''
          : column.value(params.data, context),
    cellClass: [
      ...(isListNumberLike(column.type) ? ['cell-num'] : []),
      // A name: words at the start edge, even when it is made of digits (a trip is its number and day).
      ...(column.type === 'name' ? ['cell-name'] : []),
      ...(column.wrap === true ? ['cell-wrap'] : []),
      ...(column.control === undefined ? [] : ['cell-control']),
      ...(column.chip === undefined ? [] : ['cell-center', 'cell-chip']),
      ...(isListCentred(column.type) ? ['cell-center'] : []),
    ],
    ...(column.tip === undefined
      ? {}
      : {
          tooltipValueGetter: (params: ITooltipParams<T>) =>
            params.data === undefined ? undefined : column.tip?.(params.data, context),
        }),
    ...(column.tone === undefined && column.type !== 'money'
      ? {}
      : {
          cellClassRules: {
            // A zero amount is read in the quiet ink, so the figures that matter stand out (plan 75,
            // item 8). Colour only: the 0 is there, in the same place, and so is its heading and total.
            ...(column.type === 'money'
              ? {
                  'cell-zero': (params: CellClassParams<T>) =>
                    params.node.rowPinned !== 'bottom' && params.value === '0',
                }
              : {}),
            ...(column.tone === undefined
              ? {}
              : {
                  'cell-tone-due': (params: CellClassParams<T>) =>
                    params.node.rowPinned === 'bottom'
                      ? total?.[`${column.field}:tone`] === 'due'
                      : params.data !== undefined && column.tone?.(params.data, context) === 'due',
                }),
          },
        }),
    ...(column.wrap === true ? { wrapText: true, autoHeight: true } : {}),
    // The heading of a number column is centred over its figures (NFR-USE-19, plan 39 R1).
    headerClass: isListNumberLike(column.type)
      ? ['header-num']
      : column.chip === undefined && !isListCentred(column.type)
        ? []
        : ['header-center'],
    ...(column.script === undefined
      ? {}
      : {
          cellRenderer: (params: ICellRendererParams<T>) => {
            const words = (
              <span lang={column.script?.(context.language)} className="cell-lang">
                {typeof params.value === 'string' ? <NumberRuns text={params.value} /> : ''}
              </span>
            );
            return growing ? <span className="cell-fill">{words}</span> : words;
          },
        }),
    ...(column.chip === undefined
      ? {}
      : {
          cellRenderer: (params: ICellRendererParams<T>) => {
            const look =
              params.data === undefined || params.node.rowPinned != null
                ? undefined
                : column.chip?.(params.data, context);
            const words = typeof params.value === 'string' ? params.value : '';
            return look === undefined || words === '' ? (
              words
            ) : (
              <StatusChip tone={look.tone} icon={look.icon}>
                {words}
              </StatusChip>
            );
          },
        }),
    // A text cell with a number inside keeps it in order and in Inter in Urdu (F25). Only a cell that
    // holds a number gets the renderer; every other cell is drawn by the grid as before. In a list
    // whose rows grow with a long column, every other cell is put in the middle of its row too.
    ...(column.control === undefined
      ? {}
      : {
          cellRenderer: (params: ICellRendererParams<T>) =>
            params.data === undefined || params.node.rowPinned != null ? null : (
              <span {...{ [CELL_CONTROL_MARK]: '' }}>
                {column.control?.render(params.data, context)}
              </span>
            ),
        }),
    ...(column.control === undefined &&
    column.script === undefined &&
    column.chip === undefined &&
    unitOf === undefined &&
    !isListNumberLike(column.type)
      ? growing
        ? { cellRenderer: FillCell }
        : {
            cellRendererSelector: (params: ICellRendererParams<T>) =>
              hasNumberRun(params.value) ? { component: NumberRunsCell } : undefined,
          }
      : {}),
    ...(growing &&
    column.script === undefined &&
    unitOf === undefined &&
    isListNumberLike(column.type)
      ? { cellRenderer: FillNumberCell }
      : {}),
    ...(unitOf === undefined
      ? {}
      : {
          cellRenderer: (params: ICellRendererParams<T>) => {
            const unit =
              params.node.rowPinned === 'bottom'
                ? (total?.[`${column.field}:unit`] ?? '')
                : params.data === undefined
                  ? ''
                  : unitOf(params.data, context);
            const figure = (
              <span className="cell-with-unit">
                <span>{typeof params.value === 'string' ? params.value : ''}</span>
                <span className="cell-unit" dir="auto">
                  {unit}
                </span>
              </span>
            );
            return growing ? <span className="cell-fill">{figure}</span> : figure;
          },
        }),
  };
}

/** What a month heading needs to say: the month, its count and its subtotals under their names. */
interface MonthHeadingText {
  title: string;
  count: string;
  /** "Continued on the next page": where the rest of the month's rows are, when they are on another page. */
  note: string | null;
  figures: readonly { key: string; label: string; value: string }[];
}

/**
 * The heading row of a month (plan 38 R4) or of a group of rows (plan 72) across the whole row:
 * stronger, on the sunken ground.
 */
function MonthHeadingCell(
  props: ICellRendererParams & {
    describe: (heading: MonthSubtotal, continues: MonthContinues | null) => MonthHeadingText;
    // Not `context`: AG Grid's own params have a field of that name.
    listContext: ListContext;
  },
) {
  const data: unknown = props.data;
  if (isGroupHeading(data)) {
    const quiet = data.groupHeading.quiet === true;
    return (
      <div className={`month-heading month-heading-group${quiet ? ' month-heading-quiet' : ''}`}>
        {data.groupHeading.render(props.listContext)}
      </div>
    );
  }
  if (!isMonthHeading(data)) return null;
  const text = props.describe(data.monthHeading, data.continues);
  return (
    <div className="month-heading">
      <span className="month-heading-title">
        <NumberRuns text={text.title} />
      </span>
      <span className="month-heading-count">
        <NumberRuns text={text.count} />
      </span>
      {text.note === null ? null : <span className="month-heading-note">{text.note}</span>}
      {text.figures.map((figure) => (
        <span key={figure.key} className="month-heading-figure">
          <span className="month-heading-label">{figure.label}</span>
          <bdi dir="ltr" className="number-run">
            {figure.value}
          </bdi>
        </span>
      ))}
    </div>
  );
}

function GridInner<T>({
  columns,
  rows,
  getRowId,
  labelId,
  labelVars,
  onOpen,
  onOpenTotals,
  isInactive,
  isGroup,
  markedRowIds,
  focusRowId,
  readFocusRow,
  onFocusRow,
  heightMode = 'fill',
  paging,
  sort,
  months,
  groups,
  totals,
}: ListGridProps<T>) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const direction = directionOf(language);
  const apiRef = useRef<GridApi<T> | null>(null);

  const grouping = useGrouping();
  const step = useLayoutStep();
  const shown = useMemo(
    () => columns.filter((column) => isFromStep(step, column.from ?? 'compact')),
    [columns, step],
  );
  const context = useMemo<ListContext>(
    () => ({
      language,
      text: (id, vars) => l10n.getString(id, vars),
      money: (amount, plain = false) => formatPaisa(amount, { grouping, plain }),
      signedMoney: (value) => formatPaisaValue(value, { grouping, plain: false }),
    }),
    [language, l10n, grouping],
  );
  // The rows with the heading of each month among them, when the list is in date order.
  // The parts are used, not the `months` object the screen makes anew on every render.
  const monthSubtotals = months?.months;
  const monthOf = months?.monthOf;
  const monthColumnOf = months?.columnOf;
  const monthContinuesOf = months?.continues;
  const groupHeadings = groups?.headings;
  const groupOf = groups?.groupOf;
  const displayRows = useMemo(
    () =>
      groupHeadings !== undefined && groupOf !== undefined
        ? withGroupHeadings(rows, { headings: groupHeadings, groupOf })
        : withMonthHeadings(rows, monthSubtotals, monthOf, monthContinuesOf),
    [rows, monthSubtotals, monthOf, monthContinuesOf, groupHeadings, groupOf],
  );
  /** The words of a month heading: the month, its count and the subtotals under their column names. */
  const describeMonth = useCallback(
    (heading: MonthSubtotal, continues: MonthContinues | null) => {
      const [year = '', month = ''] = heading.month.split('-');
      const figures = heading.figures.flatMap((figure) => {
        const field = monthColumnOf?.[figure.key] ?? figure.key;
        const column = shown.find((candidate) => candidate.field === field);
        if (column === undefined) return [];
        return [
          {
            key: figure.key,
            label: column.headerText?.(context) ?? l10n.getString(column.headerId),
            value: figure.is_money
              ? formatPaisaValue(figure.value, { grouping })
              : groupDigits(String(figure.value), grouping),
          },
        ];
      });
      return {
        title: `${l10n.getString(`report-month-${String(Number(month))}`)} ${year}`,
        count: l10n.getString('common-month-count', { count: String(heading.count) }),
        note: continues === null ? null : l10n.getString(`common-month-continues-${continues}`),
        figures,
      };
    },
    [shown, context, l10n, grouping, monthColumnOf],
  );
  // The total row exists while one of its columns is on screen. The word "Total" stands in the first
  // text column, never in a column of figures (plan 39 R6): a screen that names a column of figures
  // as the label's place has the word moved to the first text column that has no total of its own.
  const total = useMemo(() => {
    const made = totals?.(context);
    if (made === undefined) return undefined;
    const visible = shown.some((column) => made.values[column.field] !== undefined);
    if (!visible) return undefined;
    const label = made.values[made.labelField] ?? '';
    const labelColumn = shown.find((column) => column.field === made.labelField);
    const home =
      labelColumn !== undefined && isListNumberLike(labelColumn.type)
        ? shown.find(
            (column) => !isListNumberLike(column.type) && made.values[column.field] === undefined,
          )
        : undefined;
    if (home === undefined) return { ...made.values, [made.labelField]: label };
    return { ...made.values, [made.labelField]: '', [home.field]: label };
  }, [totals, context, shown]);
  // The grid takes the current order, not the `sort` object the screen makes anew on every render:
  // new column definitions on every render would rebuild the headings under a click.
  const sortOn = sort !== undefined;
  const sortValue = sort?.value ?? null;
  const sortState = useMemo(() => (sortOn ? { value: sortValue } : undefined), [sortOn, sortValue]);
  const growing = shown.some((column) => column.wrap === true);
  const columnDefs = useMemo(
    () =>
      shown.map((column) =>
        toColDef(
          column,
          column.headerText?.(context) ?? l10n.getString(column.headerId),
          context,
          total,
          sortState,
          growing,
        ),
      ),
    [shown, l10n, context, total, sortState, growing],
  );
  // The total row and the columns can change together (the "More columns" tick of the account
  // list). The grid then draws the new total row with the value getters it had before, so the
  // word in its label cell stayed empty. Drawing the cells again after the change fixes that.
  useEffect(() => {
    apiRef.current?.refreshCells({ force: true });
  }, [columnDefs]);

  // A page turned with Page Up or Page Down puts focus on the first row of the new page, once it
  // is on screen. A grid drawn later (a language switch) starts with the turns it has already seen.
  const turnsSeen = useRef(paging?.focusFirst ?? 0);
  const rootRef = useRef<HTMLDivElement | null>(null);
  const focusFrame = useRef(0);
  const firstField = columns[0]?.field;
  useEffect(() => {
    if (paging === undefined || firstField === undefined) return;
    if (paging.focusFirst === turnsSeen.current || !paging.ready) return;
    turnsSeen.current = paging.focusFirst;
    // The cell that had focus was drawn again with the old page, so the browser has lost its focus
    // and the next Page Down would reach nothing. The new row is drawn a moment later, so focus is
    // asked for again until it is inside the grid (a few frames at most).
    let frames = 0;
    // The first row of records: a month heading above it is not a place to type or open.
    const firstIndex = (): number => {
      const api = apiRef.current;
      if (api === null) return 0;
      for (let index = 0; index < api.getDisplayedRowCount(); index += 1) {
        if (!isHeadingRow(api.getDisplayedRowAtIndex(index)?.data)) return index;
      }
      return 0;
    };
    const focusFirstRow = () => {
      const index = firstIndex();
      apiRef.current?.setFocusedCell(index, firstField);
      apiRef.current?.ensureIndexVisible(index);
      // The grid marks the cell but leaves the browser focus where it lost it: it is put on the
      // marked cell, so the next key reaches the grid.
      rootRef.current?.querySelector<HTMLElement>('.ag-cell-focus')?.focus();
    };
    // Focus is settled when it is inside the grid and on the first row. The grid keeps the cells
    // of the rows it draws again, so the cell that was clicked on the old page can still hold the
    // browser focus while it now shows another row.
    const focusIsOnFirstRow = (): boolean => {
      const root = rootRef.current;
      if (!root?.contains(document.activeElement)) return false;
      const row = root.querySelector('.ag-cell-focus')?.closest('.ag-row');
      return row?.getAttribute('row-index') === String(firstIndex());
    };
    const settle = () => {
      if (focusIsOnFirstRow() || frames >= FOCUS_RETRIES) {
        return;
      }
      frames += 1;
      focusFirstRow();
      focusFrame.current = requestAnimationFrame(settle);
    };
    focusFirstRow();
    focusFrame.current = requestAnimationFrame(settle);
  }, [paging, firstField, rows]);
  useEffect(
    () => () => {
      cancelAnimationFrame(focusFrame.current);
    },
    [],
  );

  // The row the screen wants focused is put back when it is drawn after the grid was made, too: a list that
  // comes back from an edit draws its rows from the cache, or the day it belongs to opens a moment later, so
  // `onGridReady` (below) found no row yet and nothing had focus, and the keyboard could not go on from the row
  // (PRD FR-12.46, NFR-USE-7). It is left alone when another control has the keys (a search box above the list)
  // and when the focus is already on that row, so a click on another cell is never moved.
  const restoreFrame = useRef(0);
  // Read at the moment of the restore: a screen makes its `getRowId` anew on every render, and that must not run it.
  const rowIdOf = useRef(getRowId);
  useEffect(() => {
    rowIdOf.current = getRowId;
  });
  // The rows the grid itself has reported the focus on since these rows were drawn. A `focusRowId` that is one of
  // them is the screen handing the grid its own report back; by then the user may have moved on (↓ again), and a
  // restore a frame later would pull the focus back to the row he left.
  const reportedHere = useRef(new Set<string>());
  const restoredRows = useRef(rows);
  useEffect(() => {
    const redrawn = restoredRows.current !== rows;
    restoredRows.current = rows;
    if (redrawn) reportedHere.current.clear();
    const wanted = focusRowId;
    if (wanted === null || wanted === undefined || firstField === undefined) return;
    if (
      !redrawn &&
      reportedHere.current.has(wanted) &&
      rootRef.current?.contains(document.activeElement) === true
    ) {
      return;
    }
    let frames = 0;
    const settle = () => {
      const api = apiRef.current;
      const root = rootRef.current;
      if (api === null || root === null) {
        // The grid is not ready yet (it was made in this very render): ask again in a moment.
        if (frames < FOCUS_RETRIES) {
          frames += 1;
          restoreFrame.current = requestAnimationFrame(settle);
        }
        return;
      }
      const active = document.activeElement;
      if (active !== null && active !== document.body && !root.contains(active)) return;
      let index = -1;
      api.forEachNode((node, position) => {
        if (
          node.data !== undefined &&
          !isHeadingRow(node.data) &&
          rowIdOf.current(node.data) === wanted
        ) {
          index = position;
        }
      });
      if (index < 0) {
        // The row is not in the grid yet: it is drawn a moment later (a few frames at most).
        if (frames < FOCUS_RETRIES) {
          frames += 1;
          restoreFrame.current = requestAnimationFrame(settle);
        }
        return;
      }
      // Until the grid is ready, AG Grid answers undefined here, not only null.
      if (api.getFocusedCell()?.rowIndex === index && root.contains(active)) return;
      api.setFocusedCell(index, firstField);
      api.ensureIndexVisible(index);
      // The grid marks the cell but leaves the browser focus where it was lost: it is put on the marked cell.
      root.querySelector<HTMLElement>('.ag-cell-focus')?.focus();
    };
    restoreFrame.current = requestAnimationFrame(settle);
    return () => {
      cancelAnimationFrame(restoreFrame.current);
    };
  }, [rows, focusRowId, firstField]);

  // The marked rows (plan 96) read tinted. The grid draws the class of a row only when the row is drawn, so
  // a change of the marks draws the rows concerned again (those marked now and those marked before, never
  // the whole list); if the key focus was in one of them it is put back on the same cell. The first marked
  // row is brought into view. A list that never marks a row does nothing here.
  const markKey = markedRowIds === undefined ? '' : markedRowIds.join(MARK_SEPARATOR);
  const markedNow = useRef<ReadonlySet<string>>(new Set());
  useEffect(() => {
    const before = markedNow.current;
    const now = new Set(markKey === '' ? [] : markKey.split(MARK_SEPARATOR));
    markedNow.current = now;
    const api = apiRef.current;
    const root = rootRef.current;
    if (api === null || root === null || (now.size === 0 && before.size === 0)) return;
    const touched: IRowNode<T>[] = [];
    const firstId = markKey === '' ? undefined : markKey.split(MARK_SEPARATOR)[0];
    let firstIndex = -1;
    api.forEachNode((node, position) => {
      if (node.data === undefined || isHeadingRow(node.data)) return;
      const id = rowIdOf.current(node.data);
      if (now.has(id) || before.has(id)) touched.push(node);
      if (firstIndex < 0 && id === firstId) firstIndex = position;
    });
    const focused = api.getFocusedCell();
    const keysHere = root.contains(document.activeElement);
    api.redrawRows({ rowNodes: touched });
    if (
      keysHere &&
      focused !== null &&
      touched.some((node) => node.rowIndex === focused.rowIndex)
    ) {
      api.setFocusedCell(focused.rowIndex, focused.column);
      requestAnimationFrame(() => {
        root.querySelector<HTMLElement>('.ag-cell-focus')?.focus();
      });
    }
    if (firstIndex >= 0) api.ensureIndexVisible(firstIndex);
  }, [markKey, rows]);

  // The page turn of the screen is made anew on every render. It is read at the moment of the key,
  // so the options handed to the grid below stay the same object: a new `defaultColDef` on every
  // render made the grid rebuild its columns, and a click on a title or a row was lost (plan 38).
  const onPageRef = useRef(paging?.onPage);
  useEffect(() => {
    onPageRef.current = paging?.onPage;
  });
  const suppressKeyboardEvent = useCallback((params: SuppressKeyboardEventParams<T>) => {
    const key = params.event;
    const onPage = onPageRef.current;
    if (onPage === undefined || key.ctrlKey || key.altKey || key.metaKey || key.shiftKey) {
      return false;
    }
    if (key.key !== 'PageDown' && key.key !== 'PageUp') return false;
    // The grid would scroll a screenful; the list turns its page instead.
    key.preventDefault();
    if (key.type === 'keydown') onPage(key.key === 'PageDown' ? 'next' : 'previous');
    return true;
  }, []);
  const defaultColDef = useMemo(() => ({ suppressKeyboardEvent }), [suppressKeyboardEvent]);
  const isFullWidthRow = useCallback(
    (params: IsFullWidthRowParams<T>) => isHeadingRow(params.rowNode.data),
    [],
  );
  const fullWidthParams = useMemo(
    () => ({ describe: describeMonth, listContext: context }),
    [describeMonth, context],
  );

  const onGridReady = (event: GridReadyEvent<T>) => {
    apiRef.current = event.api;
    const first = columns[0]?.field;
    const wanted = readFocusRow?.() ?? focusRowId;
    if (wanted === null || wanted === undefined || first === undefined) return;
    let index = -1;
    event.api.forEachNode((node, position) => {
      if (node.data !== undefined && !isHeadingRow(node.data) && getRowId(node.data) === wanted) {
        index = position;
      }
    });
    if (index >= 0) {
      event.api.setFocusedCell(index, first);
      event.api.ensureIndexVisible(index);
    }
  };

  // A click on a column title: the grid has marked the column, and the screen asks the backend for
  // the new order. Only a click counts, not the order the screen itself puts back.
  const onSortChanged = (event: SortChangedEvent<T>) => {
    if (sort === undefined || event.source !== 'uiColumnSorted') return;
    const marked = event.api.getColumnState().find((state) => state.sort != null);
    const column = columns.find((candidate) => candidate.field === marked?.colId);
    const key = column === undefined ? undefined : sortKeyOf(column, language);
    if (marked?.sort == null || key === undefined) {
      sort.onChange(null);
      return;
    }
    // The script of the names on screen goes with the sort: Urdu names sort in Urdu order.
    sort.onChange({ column: key, direction: marked.sort, language });
  };

  const onCellKeyDown = (event: CellKeyDownEvent<T>) => {
    const key = event.event;
    if (!(key instanceof KeyboardEvent) || event.data === undefined) return;
    // A key on a control in a cell is the control's own: Enter or Space presses it, and the row is not opened.
    if (fromCellControl(key)) return;
    // Space on the focused cell of a control column does what its control does.
    if (key.key === ' ') {
      const control = columns.find(
        (candidate) => candidate.field === event.column.getColId(),
      )?.control;
      if (control === undefined || isHeadingRow(event.data) || event.node.isRowPinned()) return;
      key.preventDefault();
      control.onSpace(event.data);
      return;
    }
    if (key.key !== 'Enter') return;
    // A heading (a month, a day) opens nothing.
    if (isHeadingRow(event.data)) return;
    key.preventDefault();
    const column = event.column.getColId();
    // The totals row is pinned and has no record behind it: it opens only what the screen offers.
    if (event.node.isRowPinned()) {
      onOpenTotals?.(column);
      return;
    }
    onOpen(event.data, column);
  };

  return (
    <div
      ref={rootRef}
      className={listGridClassName(heightMode, growing)}
      role="group"
      aria-label={l10n.getString(labelId, labelVars)}
      dir={direction}
    >
      <AgGridReact<T>
        theme="legacy"
        enableRtl={direction === 'rtl'}
        tooltipShowDelay={TOOLTIP_DELAY_MS}
        // A heading row is not a record: it is drawn across the whole row by the renderer below.
        rowData={displayRows as T[]}
        {...(months === undefined && groups === undefined
          ? {}
          : {
              isFullWidthRow,
              fullWidthCellRenderer: MonthHeadingCell,
              fullWidthCellRendererParams: fullWidthParams,
            })}
        pinnedBottomRowData={total === undefined ? [] : [{} as T]}
        columnDefs={columnDefs}
        defaultColDef={defaultColDef}
        getRowId={(params) => {
          if (isMonthHeading(params.data)) return `month:${params.data.monthHeading.month}`;
          if (isGroupHeading(params.data)) return `group:${params.data.groupHeading.key}`;
          return getRowId(params.data);
        }}
        // A group heading with nothing under it is one compact line; every other row keeps the list's row.
        getRowHeight={(params) =>
          isGroupHeading(params.data) && params.data.groupHeading.quiet === true
            ? tokenPx('--list-quiet-h', QUIET_HEADING_ROW_PX)
            : undefined
        }
        domLayout={heightMode === 'auto' ? 'autoHeight' : 'normal'}
        suppressColumnVirtualisation
        suppressNoRowsOverlay
        animateRows={false}
        suppressMovableColumns
        // Tab leaves the grid like it leaves any field; the arrows move inside it.
        tabToNextCell={() => false}
        tabToNextHeader={() => false}
        rowClassRules={{
          // The totals row is a pinned row with no record behind it: no class rule reads it.
          'row-inactive': (params) =>
            params.data !== undefined &&
            !isHeadingRow(params.data) &&
            !params.node.isRowPinned() &&
            isInactive?.(params.data) === true,
          'row-group': (params) =>
            params.data !== undefined &&
            (isHeadingRow(params.data) ||
              (!params.node.isRowPinned() && isGroup?.(params.data) === true)),
          'row-marked': (params) =>
            params.data !== undefined &&
            !isHeadingRow(params.data) &&
            !params.node.isRowPinned() &&
            markedNow.current.has(rowIdOf.current(params.data)),
        }}
        onGridReady={onGridReady}
        onSortChanged={onSortChanged}
        onCellKeyDown={onCellKeyDown}
        onCellDoubleClicked={(event) => {
          if (event.data === undefined || isHeadingRow(event.data)) return;
          // Two quick presses of a control are not a double click on the row.
          if (fromCellControl(event.event)) return;
          const column = event.column.getColId();
          if (event.node.isRowPinned()) {
            onOpenTotals?.(column);
            return;
          }
          onOpen(event.data, column);
        }}
        onCellFocused={(event) => {
          if (event.rowIndex === null || onFocusRow === undefined) return;
          const row = apiRef.current?.getDisplayedRowAtIndex(event.rowIndex)?.data;
          if (row === undefined || isHeadingRow(row)) return;
          const rowId = getRowId(row);
          reportedHere.current.add(rowId);
          onFocusRow(rowId);
        }}
      />
    </div>
  );
}

/** The list grid. It is rebuilt when the language changes, and the focused row is focused again. */
export function ListGrid<T>(props: ListGridProps<T>) {
  const language = useLanguage();
  // The row that has focus, kept here so it survives the rebuild (a new grid starts empty).
  const focused = useRef<string | null>(props.focusRowId ?? null);
  const { onFocusRow } = props;
  return (
    <GridInner<T>
      key={language}
      {...props}
      readFocusRow={() => focused.current}
      onFocusRow={(rowId) => {
        focused.current = rowId;
        onFocusRow?.(rowId);
      }}
    />
  );
}
