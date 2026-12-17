// بکری بک (route /bikri/book; PRD 12.1 to 12.6, plans 12, 13 and 71): the munshi types the whole
// بکری and sees every number live. One screen: the date and number in the top row with the buttons
// (the header card is gone, plan 71 H1, H4), the lots, the sale lines of the selected lot,
// the summary (per lot and for the whole بکری), the live partner split, the cash note, and the
// party card of the party he is on. F10 saves it as one action (useSaveFlow), then a new empty
// بکری is ready. `/bikri/book?id=12` opens a saved بکری read-only, in the same layout.
//
// - The draft is kept safe: every 5 seconds the stores go to the backend (useDraftAutosave), and
//   after a crash the app offers it back (draft-offer). Leaving with typed work asks first
//   (LeaveGuard, PRD FR-7.9).
//
// - The frontend works out no money. It sends the draft as typed to `bikri_preview` 50 ms after
//   the last key and shows what comes back (Code Standards F35, CLAUDE.md rule 1). The preview and
//   the save are the same function in the backend, so what is on screen is what will be saved.
// - Everything typed is in the draft stores above the grids, so a language switch re-creates the
//   grids and loses nothing (F39).
// - Keys: the grids and forms get theirs from shared/grid and shared/keyboard (F27). The date is the
//   first field; Enter on it goes to the lots; Enter on the last cell of a lot goes to its sale lines.
// - Four states: loading while today arrives, an error with a retry, the empty summary with its
//   button before anything is typed, and the data.

import { Localized, useLocalization } from '@fluent/react';
import { useNavigate, useRouter, useSearch } from '@tanstack/react-router';
import { ChevronLeft, FileText } from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { LeaveGuard } from '../../../app/LeaveGuard';
import { useDayStatus } from '../../../app/use-day-status';
import type { BikriEdited } from '../../../bindings/BikriEdited';
import type { BikriPreview } from '../../../bindings/BikriPreview';
import type { BikriSaved } from '../../../bindings/BikriSaved';
import type { EditableBikri } from '../../../bindings/EditableBikri';
import type { FieldError } from '../../../bindings/FieldError';
import type { UiError } from '../../../bindings/UiError';
import { cardChuktaOf } from '../../../shared/accounts';
import { uiErrorOf } from '../../../shared/api';
import { draftsDiscard } from '../../../shared/drafts';
import { isoToDisplayDate, useGrouping } from '../../../shared/format';
import { displayName, useLanguage } from '../../../shared/i18n';
import type { EntryRow } from '../../../shared/grid';
import {
  NoticePulseContext,
  holdScroll,
  isFromStep,
  useLayoutStep,
  useRefusalIntoView,
} from '../../../shared/hooks';
import { SHORTCUTS, useEscape, useShortcut } from '../../../shared/keyboard';
import {
  Button,
  CashConfirmDialog,
  CashNote,
  Code,
  EmptyState,
  ErrorState,
  InfoHint,
  LinkButton,
  LoadingState,
  Notice,
  Num,
  PartyCard,
  EditBand,
  EditReasonDialog,
  EditReviewCard,
  EntryActions,
  TitleOrTabs,
  showToast,
  useErrorText,
  useSectionTabs,
} from '../../../shared/ui';
import {
  ClosedDayEntryNotice,
  finishFixSession,
  useEditReview,
  useEntryMarks,
  useFixDayFlow,
  useFixStore,
} from '../../../shared/edit';
import { bikriEditReview } from '../api';
import { BikriToolbar } from '../components/BikriToolbar';
import { SavedBikriView } from '../components/saved/SavedBikriView';
import { PrintAction } from '../print/PrintAction';
import { PrintAfterSave } from '../print/PrintAfterSave';
import { usePendingRestore } from '../draft-offer';
import { BIKRI_DRAFT_SCREEN, applySnapshot } from '../draft-snapshot';
import { useBikriDetail, useStockList } from '../hooks/useBikriReads';
import { useDraftAutosave } from '../hooks/useDraftAutosave';
import { useEditDiff } from '../hooks/useEditDiff';
import { useEditReason, type EditReason } from '../hooks/useEditReason';
import { useEditorCard } from '../hooks/useEditorCard';
import { useEditSession } from '../hooks/useEditSession';
import { keepPastReturn, usePastReturn } from '../hooks/usePastReturn';
import { firstEditablePosting } from '../edit-target';
import { pastAddress } from '../past-window';
import { useSaveFlow, type SaveMutation } from '../hooks/useSaveFlow';
import { isMixedSaved, useSaveBikri, useSaveEdit, useSaveMixed } from '../hooks/useSaveBikri';
import { UNDO_WINDOW_MS, requestUndo } from '../undo';
import { afterSave } from '../after-save';
import { addCarriedLots } from '../carried-lots';
import { rememberMixedSave } from '../print/mixed-save-ids';
import { CancelBikriFlow } from '../components/CancelBikriFlow';
import { ClosedDayNotice } from '../components/ClosedDayNotice';
import { EditChangesCard } from '../components/EditChangesCard';
import { LaterPostingEdit } from '../components/LaterPostingEdit';
import type { Baseline } from '../edit-changes';
import { lotMarkCells, saleMarkCells } from '../edit-marks';
import { changedCellWords } from '../edit-view';
import { editSource, mixedPath, mixedSource } from '../preview-source';
import { HeadFields } from '../components/HeadFields';
import { LotMore } from '../components/LotMore';
import { ArrivalLotPanel } from '../components/ArrivalLotPanel';
import { OwnLotPanel, OwnPurchaseCard } from '../components/OwnLotPanel';
import { LotsSection } from '../components/LotsSection';
import { ProblemList } from '../components/ProblemList';
import { TimedErrorNotice } from '../components/TimedErrorNotice';
import { ActiveLine, SalesSection } from '../components/SalesSection';
import { NumbersStrip } from '../components/NumbersStrip';
import { SplitPanel } from '../components/SplitPanel';
import { AdvanceTicks } from '../components/AdvanceTicks';
import { SellerOverConfirmDialog } from '../components/SellerOverConfirmDialog';
import { SummaryPanel } from '../components/SummaryPanel';
import {
  BikriDraftProvider,
  createBikriDraft,
  useBikriDraft,
  type BikriDraftStores,
} from '../draft-store';
import {
  awaitsPurchase,
  buildDraft,
  isArrivalLot,
  isCarriedLot,
  isFilledByUser,
  isOwnLot,
} from '../draft';
import { useGridViews } from '../hooks/useGridViews';
import {
  LotCountersProvider,
  lotLabelVars,
  useLotCounters,
  useLotWho,
  type LotCounters,
} from '../lot-name';
import { useBikriPreview } from '../hooks/useBikriPreview';
import { useDraftFills } from '../hooks/useDraftFills';
import { LOT_GRID_FIELD, LOT_OWN_FIELD, problemsOf, type Problem } from '../problems';
import { LOT, SALE } from '../types';

/** The parts of the screen the keyboard or the mouse can be in, for the party card. */
type Region = 'lots' | 'sales';

/** A refusal made of the problems that are errors, so each field can show the words of its own. */
function errorOf(problems: readonly Problem[]): UiError | null {
  const errors = problems.filter((problem) => problem.severity === 'error');
  return errors.length === 0
    ? null
    : { ok: false, errors: errors.map((problem) => problem.item), ref: '' };
}

/** The problems of a refusal that point at a field, in the shape of the preview's problems. */
function refusalErrors(error: UiError | null): FieldError[] {
  if (error === null) return [];
  const items: FieldError[] = [];
  for (const item of error.errors) {
    if (item.field !== null && item.field !== '') {
      items.push({ code: item.code, field: item.field, values: item.values });
    }
  }
  return items;
}

/** The problems of the preview and of the last refusal, each once. */
function withoutRepeats(items: readonly FieldError[]): FieldError[] {
  const seen = new Set<string>();
  return items.filter((item) => {
    const key = `${item.code}|${item.field}`;
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
}

/** What the editor needs when it edits a posting instead of making a new بکری (plan 16). */
export interface EditMode {
  kind: 'edit';
  entryId: number;
  editable: EditableBikri;
  baseline: Baseline;
  /** The backend's numbers for the entry as loaded (the "before" of the comparison). */
  before: BikriPreview | null;
  mutation: SaveMutation<BikriEdited>;
  /** The reason typed in the box that asks for it. Read when the save is sent. */
  reason: EditReason;
  /** The posting is not of today, so a save asks for a reason first (plan 16, open questions). */
  needsReason: boolean;
  /** The edit was saved. */
  onSaved: (edited: BikriEdited) => void;
  /** The user leaves without saving (Esc, Back). */
  onBack: () => void;
  /** The words of the Back button, when it goes to a list and not to the saved بکری (plan 72). */
  backLabelId?: string;
  /** True once saved, so the leave guard does not ask. */
  done: boolean;
}

/** What the editor needs for a new بکری. */
export interface NewMode {
  kind: 'new';
  /** A بکری was saved. The page opens a new one (and, in plan 14, prints for Ctrl+Enter). */
  onSaved: (saved: BikriSaved, andNext: boolean) => void;
  /** The undo button of the message was pressed (PRD FR-7.47). */
  onUndo: (saved: BikriSaved) => void;
  /** The بکری saved last, with a way to open it. */
  lastSaved: { id: number; number: number } | null;
  /** The find box (F3) opens with the screen: the address asked for it (plan 55 Section 11.1). */
  openFind: boolean;
}

interface EditorProps {
  /** Opens a saved بکری by its id. */
  onOpenSaved: (id: number) => void;
  mode: NewMode | EditMode;
}

/**
 * Which lots of an edit can be removed with Ctrl+Delete or the row's button (PRD FR-7.70, plan 80 Q-R2-1). In the edit
 * of a first posting every lot can: a lot added in the edit, and a saved one, which the backend takes out of the
 * بکری unless a later sale, a write-off or fruit taken rests on it (then it refuses and the words say why, at the
 * lots). A carried lot belongs to an earlier بکری and is never removed here, and the lot of a later sale is not
 * the edit's to remove (its own lines only).
 */
function removableLot(firstPosting: boolean): (row: EntryRow) => boolean {
  return (row) => (row.typed[LOT.lotId] ?? '') === '' || (firstPosting && !isCarriedLot(row));
}

/**
 * The two things the whole screen hands down: the lot numbers, and the count of the user's repeated actions that shows a hidden
 * note again (plan 97 item 4). One component, so the body of the screen keeps its place in the tree.
 */
function ScreenProviders({
  lotCounters,
  pulse,
  children,
}: {
  lotCounters: LotCounters;
  pulse: number;
  children: ReactNode;
}) {
  return (
    <LotCountersProvider value={lotCounters}>
      <NoticePulseContext.Provider value={pulse}>{children}</NoticePulseContext.Provider>
    </LotCountersProvider>
  );
}

function Editor({ onOpenSaved, mode }: EditorProps) {
  const { l10n } = useLocalization();
  const grouping = useGrouping();
  const stores = useBikriDraft();
  const errorText = useErrorText();
  const language = useLanguage();
  const edit = mode.kind === 'edit' ? mode : null;
  // In an edit, which lots can be removed (plan 80 Q-R2-1): all in a first posting, only a new one in a later sale.
  const inEdit = edit !== null;
  const firstPosting = edit?.editable.posting_type === 'bikri_first';
  const canRemoveLot = useMemo(
    () => (inEdit ? removableLot(firstPosting) : undefined),
    [inEdit, firstPosting],
  );
  const newBikri = mode.kind === 'new' ? mode : null;
  const lastSaved = newBikri?.lastSaved ?? null;
  const newMutation = useSaveBikri();
  const mixedMutation = useSaveMixed();
  // Lots carried over from earlier بکری are on the screen: the preview and the save then use the mixed
  // commands, which write them with the new lots in one go (plan 76 point 1). With none, nothing changes.
  const carriedCount = stores.lots((state) => state.rows.filter(isCarriedLot).length);
  const mixed = edit === null && carriedCount > 0;
  const entryId = edit?.entryId;
  const source = useMemo(
    () => (entryId !== undefined ? editSource(entryId) : mixed ? mixedSource(stores) : undefined),
    [entryId, mixed, stores],
  );
  const { query, stale, draft } = useBikriPreview(stores, source);
  const preview = query.data;
  // The changes of an edit and their effect, worked out by the backend (plan 44, FR-7.70).
  const editReview = useEditReview(
    `bikri:${String(entryId ?? 0)}`,
    entryId === undefined ? null : draft,
    (typed) => bikriEditReview(entryId ?? 0, typed),
  );
  const reopened = useFixStore((state) => state.session);
  const inSection = useSectionTabs() !== null;
  useDraftFills(stores, preview, stale);

  // Safety and saving (plan 13). The draft goes to the backend every 5 seconds; a save stops that.
  // An edit has no draft of its own and never touches the draft of a new بکری (plan 16).
  const autosave = useDraftAutosave(stores, { enabled: edit === null });
  const flow = useSaveFlow<BikriSaved | BikriEdited>({
    stores,
    draft,
    preview,
    current: preview !== undefined && !stale,
    mutation: edit === null ? (mixed ? mixedMutation : newMutation) : edit.mutation,
    askPreview: source?.run,
    toastId:
      edit !== null ? 'bikri-edit-saved-toast' : mixed ? 'bikri-mixed-saved-toast' : undefined,
    toastOptions: (saved) =>
      newBikri === null || 'old_entry_id' in saved
        ? undefined
        : {
            durationMs: UNDO_WINDOW_MS,
            action: {
              label: <Localized id="bikri-undo" />,
              altText: l10n.getString('bikri-undo'),
              shortcut: SHORTCUTS.undoSave,
              onAction: () => {
                newBikri.onUndo(saved);
              },
            },
          },
    onSaved: (saved, andNext) => {
      if ('old_entry_id' in saved) {
        edit?.onSaved(saved);
        return;
      }
      autosave.stop();
      // A new بکری saved through a reopened day: the days close again, in order (PRD FR-21.4, plan 85).
      void finishFixSession(l10n);
      newBikri?.onSaved(saved, andNext);
    },
  });
  const [findOpen, setFindOpen] = useState(newBikri?.openFind ?? false);
  const [askReason, setAskReason] = useState(false);
  const dialogOpen = flow.ask !== null || findOpen || askReason;

  /** F10: an edit of an earlier day asks for the reason first (plan 16). */
  // Each try to save, so the error bubble of the date shows again (plan 93 T8).
  const [saveTries, setSaveTries] = useState(0);
  // Each change the user makes in the lots or the lines, so a lot warning that has hidden shows again (PRD FR-12.52).
  const [typingPulse, setTypingPulse] = useState(0);
  const bumpTyping = () => {
    setTypingPulse((count) => count + 1);
  };
  // An Enter in the lots or the lines is the same action again too: a cell that was refused keeps the cursor on Enter, and
  // the note of its problem shows again (plan 97 item 4).
  const bumpOnEnter = (event: { key: string }) => {
    if (event.key === 'Enter') bumpTyping();
  };
  const trySave = (andNext: boolean) => {
    setSaveTries((count) => count + 1);
    if (edit !== null) {
      if (!edit.editable.editable) return;
      // The backend says whether the entry needs a reason; until it has said, the day decides.
      const reasonNeeded = editReview.review?.reason_required ?? edit.needsReason;
      if (reasonNeeded && edit.reason.get().trim() === '') {
        setAskReason(true);
        return;
      }
    }
    void flow.save(andNext);
  };
  useShortcut(
    SHORTCUTS.save,
    () => {
      trySave(false);
    },
    { enabled: !dialogOpen },
  );
  useShortcut(
    SHORTCUTS.saveAndNext,
    () => {
      setSaveTries((count) => count + 1);
      void flow.save(true);
    },
    { enabled: !dialogOpen && edit === null },
  );
  useShortcut(
    SHORTCUTS.find,
    () => {
      setFindOpen(true);
    },
    { enabled: !dialogOpen && edit === null },
  );
  useEscape(
    'leave',
    () => {
      edit?.onBack();
    },
    edit !== null,
  );
  // The backend asks for a reason although the screen did not: ask now (plan 16).
  const refusedForReason =
    flow.refusal?.errors.some((item) => item.code === 'ERR_REASON_REQUIRED') ?? false;
  const [askedFor, setAskedFor] = useState<UiError | null>(null);
  if (refusedForReason && flow.refusal !== askedFor) {
    setAskedFor(flow.refusal);
    setAskReason(true);
  }

  const entryDate = stores.header((state) => state.entryDate);
  const lotRows = stores.lots((state) => state.rows);
  const selected = stores.view((state) => state.selectedLot);
  const whole = stores.view((state) => state.wholeView);
  const lotKey = selected ?? lotRows[0]?.rowId ?? '';
  const lotIndex = Math.max(
    lotRows.findIndex((row) => row.rowId === lotKey),
    0,
  );
  const lotRow = lotRows[lotIndex];
  const salesStore = stores.salesFor(lotKey);
  const salesRows = salesStore((state) => state.rows);
  // The whole-sale view draws the lines of every lot, so the page follows the rows of all of them.
  const allRows = stores.all((state) => state.rows);
  const salesFocus = salesStore((state) => state.focus);
  const lotsFocus = stores.lots((state) => state.focus);
  const activeLine = Math.max(
    salesRows.findIndex((row) => row.rowId === salesFocus?.rowId),
    0,
  );

  // The preview's problems, and what the backend refused on the last save. A problem that only
  // says "this is empty" waits until he tries to save (plan 12 contract).
  const refused = flow.refusal;
  // The paths of a refusal of a mixed save name `carried[i]` and `new_lots[k]`: they are put in the form
  // of the whole screen, like the paths of its preview (every other path is left as it is).
  const refusedItems = useMemo(
    () =>
      refusalErrors(refused).map((item) => ({
        ...item,
        field: mixedPath(item.field, carriedCount),
      })),
    [refused, carriedCount],
  );
  const problems = useMemo(
    () =>
      problemsOf(
        withoutRepeats([...(preview?.errors ?? []), ...refusedItems]),
        preview?.warnings ?? [],
        flow.tried,
      ),
    [preview, refusedItems, flow.tried],
  );
  const formError = useMemo(() => errorOf(problems), [problems]);
  // The lines the figures leave out: their quantity is wrong, so they are not worked out (PRD
  // FR-12.6). The summary and the strip say so, so a missing figure is never taken for a zero.
  const qtyRefused = problems.filter(
    (problem) =>
      problem.severity === 'error' && problem.where.kind === 'line' && problem.where.sub === 'qty',
  );
  const leftOutWhole = qtyRefused.length;
  const leftOutLot = qtyRefused.filter(
    (problem) => problem.where.kind === 'line' && problem.where.lot === lotIndex,
  ).length;
  const say = useMemo(
    () => (id: string, vars?: Record<string, string>) => l10n.getString(id, vars),
    [l10n],
  );
  // The lot of a line in the whole-sale view, and the name every label of a lot shows: its number
  // and its name, the seller, the item and the counter the backend gave it (PRD FR-12.1, FR-12.6,
  // FR-12.45). The labels below the page read the same counters through the provider.
  const getLotRows = useCallback(() => stores.lots.getState().rows, [stores]);
  const lotCounters = useLotCounters(preview, getLotRows);
  const lotWho = useLotWho(lotCounters);
  // What the grids show from the answer, and the keys of the lines of every lot. Worked out again only
  // when the answer, the problems, the lines or the language change, not on every move of the cursor.
  const { views, lineKeysByLot } = useGridViews({
    stores,
    preview,
    problems,
    lotRows,
    allRows,
    lotKey,
    whole,
    grouping,
    say,
    lotWho,
    errorText,
    current: preview !== undefined && !stale,
    tried: flow.tried,
  });

  // What the user changed in a posting open for edit: marked in the grids and listed (plan 16).
  const diff = useEditDiff(stores, edit?.baseline);
  const lotChanged = useMemo(
    () => (diff === null ? undefined : changedCellWords(diff.lotCells, 'lot', say, language)),
    [diff, say, language],
  );
  const saleChanged = useMemo(
    () => (diff === null ? undefined : changedCellWords(diff.saleCells, 'line', say, language)),
    [diff, say, language],
  );

  // What earlier edits changed in this posting: a small mark on each cell, with the words of the edit
  // as its tip (PRD FR-7.71). The lots and the lines of the page are in the order of the posting.
  const entryMarks = useEntryMarks('bikri', edit?.editable.bikri_id ?? null, true);
  const lotMarks = lotMarkCells(
    entryMarks,
    lotRows.map((row) => row.rowId),
  );
  // Read again whenever any line of any lot changes (`allRows` changed).
  const saleMarks = saleMarkCells(entryMarks, lineKeysByLot);

  // A problem on a field of the "more" panel keeps the panel open; the weight field shows for a
  // lot or line that asks for weight (PRD E23).
  const lotProblems = problems.filter(
    (problem) =>
      problem.where.kind === 'lot' &&
      problem.where.lot === lotIndex &&
      LOT_GRID_FIELD[problem.where.sub] === undefined &&
      !LOT_OWN_FIELD.has(problem.where.sub),
  );
  const usesWeight =
    preview?.lots.find((lot) => lot.key === lotKey)?.sold_by_weight === true ||
    (lotRow?.typed[LOT.weight] ?? '') !== '' ||
    salesRows.some((row) => (row.typed[SALE.weight] ?? '') !== '') ||
    problems.some(
      (problem) =>
        problem.item.code === 'ERR_WEIGHT_REQUIRED' &&
        (problem.where.kind === 'line' || problem.where.kind === 'lot') &&
        problem.where.lot === lotIndex,
    );

  // Which part of the screen the user is in decides which party the card shows.
  const [region, setRegion] = useState<Region | null>(null);
  const [editorCard, setEditorCard] = useEditorCard();
  const focusedSales = salesRows.find((row) => row.rowId === salesFocus?.rowId);
  const focusedLot = lotRows.find((row) => row.rowId === lotsFocus?.rowId);
  const cardAccount =
    editorCard?.accountId ??
    (region === 'sales'
      ? (focusedSales?.picked?.[SALE.buyer]?.id ?? null)
      : region === 'lots'
        ? (focusedLot?.picked?.[LOT.seller]?.id ?? null)
        : null);

  const rootRef = useRef<HTMLDivElement>(null);
  // The box the screen scrolls in. A press on a cell of the lots does not move it (plan 95 item 7).
  const scrollRef = useRef<HTMLDivElement>(null);
  // The button beside a lot's seller (plan 95 item 6, PRD FR-12.52): that lot is selected and its sale lines are brought into
  // view; a lot that is sold out shows its summary instead (FR-12.49), where the dropdown already names it.
  const showLot = (rowId: string) => {
    const view = stores.view.getState();
    view.setWhole(false);
    view.select(rowId);
    const soldOut = preview?.lots.find((lot) => lot.key === rowId)?.balance_qty === 0;
    if (!soldOut) stores.focusSaleLine(rowId, 0, SALE.buyer);
    // The lines of the lot are drawn after the selection: look for the heading once they are.
    window.setTimeout(() => {
      const heading = rootRef.current?.querySelector(
        soldOut ? '#bikri-summary-heading' : '#bikri-sales-heading',
      );
      if (heading instanceof HTMLElement && typeof heading.scrollIntoView === 'function') {
        heading.scrollIntoView({ block: 'start' });
      }
    }, 0);
  };
  // A refusal above the grid he is typing in is brought into view (never left unseen).
  useRefusalIntoView(rootRef, refused);
  /** The next thing to type after the date: the first seller. */
  const goToLots = useCallback(() => {
    stores.lots.getState().setPendingFocus({ rowIndex: 0, field: LOT.seller });
  }, [stores]);
  // The user starts on the date, the first field (plan 71 H1). A posting open for edit keeps its
  // day, so the cursor starts on the lots.
  const editing = edit !== null;
  useEffect(() => {
    if (!editing) {
      rootRef.current?.querySelector<HTMLInputElement>('[data-bikri-head] input')?.focus();
    } else {
      goToLots();
    }
  }, [editing, goToLots]);

  // A sale whose every typed line is refused has nothing to total: its figures wait for the
  // quantity, as the lot's do (`totals` is null then, PRD FR-12.6). It is a check that a line is
  // worked out, never a sum.
  const nothingCounted =
    leftOutWhole > 0 &&
    preview !== undefined &&
    !preview.lots.some((lot) => lot.lines.some((line) => line.calc !== null));
  const wholeTotals = nothingCounted ? null : (preview?.summary ?? null);
  const totals = whole
    ? wholeTotals
    : (preview?.lots.find((lot) => lot.key === lotKey)?.totals ?? null);
  const lotPreview = preview?.lots.find((lot) => lot.key === lotKey);
  const netIsNegative = whole
    ? (preview?.lots.some((lot) => lot.net_is_negative) ?? false)
    : (lotPreview?.net_is_negative ?? false);

  const step = useLayoutStep();
  const wide = isFromStep(step, 'wide');
  // The key numbers are docked under the grids where the summary is far below (F22).
  const stripShown = !wide && preview !== undefined;
  const lotMoreForced = lotProblems.length > 0;
  // A چکتا buyer's card is his own: his names and phone, no balance (PRD FR-13.6).
  const cardChukta =
    editorCard !== null
      ? editorCard.chukta
      : region === 'sales'
        ? cardChuktaOf(focusedSales?.picked?.[SALE.buyer])
        : null;
  const card = <PartyCard accountId={cardAccount} chukta={cardChukta} />;

  // The cash note, the summary and the partner split: the numbers the munshi watches. They go to a
  // column of their own in a wide window, and under the sale lines in the others (F22).
  const numbers = (
    <>
      {preview === undefined ? null : <CashNote cash={preview.cash} fade />}
      {query.isError ? (
        <ErrorState
          title={<Localized id="bikri-preview-failed" />}
          error={uiErrorOf(query.error)}
          onRetry={() => {
            void query.refetch();
          }}
        />
      ) : preview !== undefined ? (
        <>
          <SummaryPanel
            totals={totals}
            whole={whole}
            lots={lotRows.map((row, index) =>
              l10n.getString('bikri-summary-lot', { ...lotLabelVars(index + 1, lotWho(row)) }),
            )}
            selectedLot={lotIndex + 1}
            onChoose={(lot) => {
              const view = stores.view.getState();
              if (lot === null) {
                view.setWhole(true);
                return;
              }
              const chosen = lotRows[lot - 1];
              if (chosen !== undefined) view.select(chosen.rowId);
              view.setWhole(false);
            }}
            netIsNegative={netIsNegative}
            leftOut={whole ? leftOutWhole : leftOutLot}
            advance={
              <AdvanceTicks
                shown={whole ? lotRows : lotRows.slice(lotIndex, lotIndex + 1)}
                sellers={preview.sellers}
                gardens={preview.gardens}
                trips={preview.trips}
                previewLots={preview.lots}
                whole={whole}
              />
            }
          />
          <SplitPanel preview={preview} />
        </>
      ) : query.isFetching ? (
        <LoadingState rows={6} />
      ) : (
        <EmptyState
          icon={FileText}
          title={<Localized id="bikri-empty-title" />}
          help={<Localized id="bikri-empty-help" />}
          action={
            <Button onClick={goToLots}>
              <Localized id="bikri-empty-action" />
            </Button>
          }
        />
      )}
    </>
  );

  // The numbers of the selected lot as the backend worked them out for the entry as loaded, to set
  // beside the preview's (plan 16).
  const beforeTotals = edit?.before?.lots.find((lot) => lot.key === lotKey)?.totals ?? null;

  const dirty = edit === null ? isFilledByUser(draft) : !edit.done && !(diff?.unchanged ?? true);

  return (
    <ScreenProviders lotCounters={lotCounters} pulse={saveTries + typingPulse}>
      <div ref={rootRef} className="fill-to-corner flex min-h-0 flex-col gap-3 short:gap-2">
        {/* The screen scrolls in this area, and it runs down to the status bar through the band the shell
          keeps under every screen for the round assistant button (`fill-to-corner`), so nothing is cut
          off above empty space (Umar, 12-11-2026). Its last row scrolls clear of the button: with no
          numbers strip the area ends with that band as padding, and with the strip the area ends above
          it: the strip takes the band (never over the area, so it cannot cover a grid, plan 38). */}
        {/* `relative`: this scroll box holds drop-downs (Radix Select keeps a hidden native <select> beside each), and
          it must be their containing block, or the screen under the shell scrolls instead (plan 92). */}
        <div
          ref={scrollRef}
          className={`no-scrollbar relative -mx-2 flex min-h-0 flex-1 flex-col gap-3 overflow-auto px-2 pt-1 short:gap-2 ${
            stripShown ? 'pb-4' : 'pb-corner'
          }`}
        >
          {edit === null ? (
            <BikriToolbar
              title={
                // The side menu already says where we are, so the name gives its room to the grids
                // in the smallest window (design system 8, plan 12). Screen readers still hear it.
                // The line of help is behind an ⓘ, so the name and the buttons are one row (plan 38).
                <div
                  className={
                    // Here the tabs and the controls share ONE row (Umar, 22-11-2026, plan 93 T7): the tabs take the
                    // room that is left (`flex-1`, no natural width) and the rest go behind "More". At the compact
                    // step (1024 to 1365) they keep at least the open tab and "More" (`min-w-section-tabs`), and
                    // when the row is then too wide the buttons go to the row below (plan 93 T8).
                    inSection
                      ? 'flex min-w-section-tabs flex-1 items-center gap-2 normal:min-w-0'
                      : 'contents wide:flex wide:items-center wide:gap-1'
                  }
                >
                  {/* In a section (PRD FR-5.3, v1.56) the row of tabs is the name. */}
                  <TitleOrTabs title={<Localized id="glossary-bikri-book" />}>
                    <Localized id="glossary-bikri-book">
                      <h1 className="sr-only wide:not-sr-only wide:type-section" />
                    </Localized>
                  </TitleOrTabs>
                  <div className="hidden wide:block">
                    <InfoHint>
                      <Localized id="bikri-help">
                        <p />
                      </Localized>
                    </InfoHint>
                  </div>
                </div>
              }
              head={
                <div
                  data-bikri-head=""
                  onFocusCapture={() => {
                    setRegion(null);
                  }}
                >
                  <HeadFields error={formError} number={null} onDone={goToLots} pulse={saveTries} />
                </div>
              }
              onOpen={onOpenSaved}
              findOpen={findOpen}
              onFindOpenChange={setFindOpen}
              lastSaved={
                lastSaved === null ? null : (
                  <span className="flex items-center gap-2 type-body text-ink-muted">
                    <Localized id="bikri-last-saved" vars={{ number: String(lastSaved.number) }}>
                      <span />
                    </Localized>
                    <LinkButton
                      onClick={() => {
                        onOpenSaved(lastSaved.id);
                      }}
                    >
                      <Localized id="bikri-last-saved-open" />
                    </LinkButton>
                  </span>
                )
              }
            >
              <PrintAction target={lastSaved} enabled={!dialogOpen} />
              <Button
                variant="primary"
                shortcut={SHORTCUTS.save}
                busy={flow.busy}
                onClick={() => {
                  trySave(false);
                }}
              >
                <Localized id="bikri-save" />
              </Button>
            </BikriToolbar>
          ) : (
            <div className="flex flex-wrap items-center gap-2">
              <Button shortcut={SHORTCUTS.back} onClick={edit.onBack}>
                <Localized id={edit.backLabelId ?? 'bikri-edit-back'} />
              </Button>
              <div data-bikri-head="">
                <HeadFields
                  error={formError}
                  number={edit.editable.number}
                  editing
                  onDone={goToLots}
                  pulse={saveTries}
                />
              </div>
              <div className="ms-auto flex flex-wrap items-center gap-2">
                <Button
                  variant="primary"
                  shortcut={SHORTCUTS.save}
                  busy={flow.busy}
                  disabled={!edit.editable.editable}
                  onClick={() => {
                    trySave(false);
                  }}
                >
                  <Localized id="bikri-edit-save" />
                </Button>
              </div>
            </div>
          )}
          {edit !== null && !edit.editable.editable ? (
            <ClosedDayNotice date={edit.editable.entry_date} />
          ) : null}
          {edit === null ? (
            // A new بکری on a closed day has no figures and cannot be saved: the notice says so and offers
            // "Reopen the day and save" (PRD FR-21.4, FR-12.6, plan 85). The figures fill once the day is open.
            <ClosedDayEntryNotice
              errors={problems.map((problem) => problem.item)}
              date={entryDate}
              onReopened={flow.clearRefusal}
            />
          ) : null}
          {refused === null ? null : (
            <TimedErrorNotice
              error={refused}
              fieldsShown={refusedItems.map((item) => item.field)}
            />
          )}
          {edit === null ? null : (
            <>
              <Localized id="bikri-edit-title" vars={{ number: String(edit.editable.number) }}>
                <h1 className="type-title" />
              </Localized>
              <EditBand
                kind="bikri"
                number={String(edit.editable.number)}
                date={edit.editable.entry_date}
                reopenedDays={reopened?.days ?? []}
              />
            </>
          )}
          <ProblemList
            problems={problems}
            selectedLot={lotIndex}
            activeLine={activeLine}
            whole={whole}
          />
          <div className="grid grid-cols-1 gap-3 wide:grid-cols-3">
            <div className="flex min-w-0 flex-col gap-3 wide:col-span-2">
              <div
                className="flex flex-col gap-2"
                onFocusCapture={() => {
                  setRegion('lots');
                }}
                onInputCapture={bumpTyping}
                onKeyDownCapture={bumpOnEnter}
                onPointerDownCapture={(event) => {
                  // The button beside a lot's seller scrolls on purpose, so it is not held (plan 95 item 6).
                  const pressed = event.target;
                  if (
                    pressed instanceof Element &&
                    pressed.closest('[data-cell-button]') !== null
                  ) {
                    return;
                  }
                  if (scrollRef.current !== null) holdScroll(scrollRef.current);
                }}
              >
                <LotsSection
                  view={views.lots}
                  allowCarried={edit === null}
                  note={
                    carriedCount === 0 ? null : (
                      <div className="flex flex-col gap-2">
                        {carriedCount === 0 ? null : (
                          <Notice tone="info">
                            <Localized
                              id="bikri-carried-note"
                              elems={{ num: <Num /> }}
                              vars={{ count: carriedCount }}
                            >
                              <span />
                            </Localized>{' '}
                            <Localized
                              id="bikri-carried-note-hint"
                              elems={{ key: <Code /> }}
                              vars={{ key: SHORTCUTS.removeRow.label }}
                            >
                              <span />
                            </Localized>
                          </Notice>
                        )}
                      </div>
                    )
                  }
                  onCardAccount={setEditorCard}
                  moreForced={lotMoreForced}
                  cellChanged={lotChanged}
                  cellMarks={lotMarks}
                  canRemoveRow={canRemoveLot}
                  onShowLot={showLot}
                />
                {lotRow === undefined || !awaitsPurchase(lotRow) ? null : (
                  <OwnPurchaseCard row={lotRow} lotIndex={lotIndex} error={formError} />
                )}
                {lotRow === undefined || isCarriedLot(lotRow) ? null : (
                  <LotMore
                    row={lotRow}
                    lotIndex={lotIndex}
                    lot={lotPreview}
                    error={formError}
                    hasProblem={lotProblems.length > 0}
                  />
                )}
              </div>
              <div
                onFocusCapture={() => {
                  setRegion('sales');
                }}
                onInputCapture={bumpTyping}
                onKeyDownCapture={bumpOnEnter}
              >
                <SalesSection
                  lotKey={lotKey}
                  lotIndex={lotIndex}
                  whole={whole}
                  view={views.sales}
                  onCardAccount={setEditorCard}
                  card={wide ? null : card}
                  cellChanged={saleChanged}
                  cellMarks={saleMarks}
                  soldOut={(key) => preview?.lots.find((lot) => lot.key === key)?.balance_qty === 0}
                />
              </div>
              {wide ? null : numbers}
              <ActiveLine
                lotKey={lotKey}
                lotIndex={lotIndex}
                preview={preview}
                error={formError}
                usesWeight={usesWeight}
              />
              {/* What the selected lot of trip or garden goods is and gives: under the sale lines,
                never between the lots and the lines (plan 111 I5). */}
              {lotRow === undefined || !isOwnLot(lotRow) || awaitsPurchase(lotRow) ? null : (
                <OwnLotPanel row={lotRow} lotIndex={lotIndex} error={formError} lot={lotPreview} />
              )}
              {lotRow === undefined || !isArrivalLot(lotRow) ? null : (
                <ArrivalLotPanel
                  row={lotRow}
                  lotIndex={lotIndex}
                  error={formError}
                  lot={lotPreview}
                />
              )}
              {diff === null ? null : (
                <>
                  <EditReviewCard
                    review={editReview.review}
                    pending={editReview.pending}
                    error={editReview.error}
                  />
                  <EditChangesCard before={beforeTotals} after={lotPreview?.totals ?? null} />
                </>
              )}
            </div>
            {wide ? (
              <div className="flex min-w-0 flex-col gap-3">
                {card}
                {numbers}
              </div>
            ) : null}
          </div>
        </div>
        {/* The key numbers stay in view under the grids where the summary is far below (F22). They sit
          on the row of the round assistant button, at the very bottom of the screen, so the grids get
          the height above (Umar, 04-12-2026): centred on the button (`pb-chat-edge`, `min-h-launcher`)
          and stopping short of it at the end side (`pe-chat-beside`). A strip of two lines grows
          upward. */}
        {!stripShown ? null : (
          <div className="shrink-0 pb-chat-edge pe-chat-beside">
            <div className="flex min-h-launcher flex-col justify-center">
              <NumbersStrip
                lotNumber={lotIndex + 1}
                lotWho={lotWho(lotRow)}
                lotCount={preview.lots.length}
                showWhole={whole}
                lot={{
                  totals: lotPreview?.totals ?? null,
                  netIsNegative: lotPreview?.net_is_negative ?? false,
                  leftOut: leftOutLot,
                }}
                whole={{
                  totals: wholeTotals,
                  netIsNegative: preview.lots.some((lot) => lot.net_is_negative),
                  leftOut: leftOutWhole,
                }}
                cash={preview.cash}
              />
            </div>
          </div>
        )}
        {flow.asked === null ? null : flow.asked.sellers.length > 0 ? (
          // A seller paid on the spot more than he may take without a question (plan 91): the same question as the
          // cash one, with the sellers named; one yes answers both.
          <SellerOverConfirmDialog
            open={flow.ask !== null}
            onOpenChange={flow.onCashOpenChange}
            entries={flow.asked.sellers.map((seller) => {
              const picked = lotRows
                .map((row) => row.picked?.[LOT.seller])
                .find((one) => one?.id === seller.seller_account_id);
              return {
                sellerId: seller.seller_account_id,
                name: picked === undefined ? '' : displayName(picked, language),
                balance: { amount_paisa: seller.new_paisa, side: seller.new_side },
              };
            })}
            cashAfter={flow.asked.cash.needs_confirm ? flow.asked.cash.cash_after_paisa : null}
            onConfirm={flow.confirmCash}
            onCloseFocus={flow.onCashCloseFocus}
          />
        ) : flow.cashAfter === null ? null : (
          <CashConfirmDialog
            open={flow.ask !== null}
            onOpenChange={flow.onCashOpenChange}
            cashAfter={flow.cashAfter}
            onConfirm={flow.confirmCash}
            onCloseFocus={flow.onCashCloseFocus}
          />
        )}
        {edit === null ? null : (
          <EditReasonDialog
            open={askReason}
            onOpenChange={setAskReason}
            date={edit.editable.entry_date}
            initialReason={reopened?.reason ?? ''}
            error={null}
            busy={flow.busy}
            onConfirm={(reason) => {
              edit.reason.set(reason);
              setAskReason(false);
              void flow.save(false);
            }}
          />
        )}
        {/* Leaving with typed work asks first (PRD FR-7.9). "Leave" throws the draft of a new
          بکری away too; an edit has no draft, and leaving it never touches the one of a new
          بکری (plan 16). */}
        <LeaveGuard
          dirty={dirty}
          onSave={() => flow.save(false)}
          {...(edit === null
            ? {
                onLeave: () => {
                  autosave.stop();
                  void draftsDiscard(BIKRI_DRAFT_SCREEN).catch(() => null);
                },
              }
            : {})}
        />
      </div>
    </ScreenProviders>
  );
}

interface BikriBookProps {
  /** Fills the draft before the screen opens (the sample page). */
  initialDraft?: ((stores: BikriDraftStores) => void) | undefined;
}

/**
 * A new draft: today as its date, or the draft the user chose to restore at start-up. The draft is
 * only read here (this runs again in development); the screen forgets it once it has opened.
 */
function newSession(
  today: string,
  initialDraft: BikriBookProps['initialDraft'],
  openFind: boolean,
) {
  const stores = createBikriDraft(isoToDisplayDate(today));
  const restored = usePendingRestore.getState().snapshot;
  if (restored !== null) applySnapshot(stores, restored);
  initialDraft?.(stores);
  // A restored or seeded draft is what the user left: today's trip goods are not added to it.
  return { stores, key: 0, openFind };
}

/**
 * The new, unsaved بکری. After a save it opens another empty one (a new `key` remakes the editor,
 * so the first field has focus and nothing of the old one is left). The id of the بکری saved last
 * is kept here: it is the way back to it. The message after a save has the undo button for 10
 * seconds (PRD FR-7.47).
 */
function NewBikri({ today, initialDraft }: { today: string } & BikriBookProps) {
  const navigate = useNavigate();
  // The address asks for the find box (`?find=true`, plan 55 Section 11.1): it opens with the first
  // entry only, and the request is taken out of the address so a reload or a save does not ask again.
  const rawSearch: Record<string, unknown> = useSearch({ strict: false });
  const wantsFind = rawSearch['find'] === true;
  // `?carry=40` brings lot 40 of the goods left onto the new بکری (plan 76 point 1): the Stock page's "sell"
  // and the old address of a later sale come here. It is taken out of the address once it is on the screen.
  const carryLot = typeof rawSearch['carry'] === 'number' ? rawSearch['carry'] : null;
  const [session, setSession] = useState(() => newSession(today, initialDraft, wantsFind));
  useEffect(() => {
    if (wantsFind) void navigate({ to: '/bikri/book', search: {}, replace: true });
  }, [wantsFind, navigate]);
  const carried = useStockList(
    {
      date: null,
      from: null,
      to: null,
      seller_id: null,
      item_id: null,
      include_written_off: false,
      lot_id: carryLot,
      search: null,
    },
    carryLot !== null,
  );
  const carriedRow = carried.data?.pages[0]?.rows.find((row) => row.lot_id === carryLot);
  const carriedAsked = useRef<number | null>(null);
  useEffect(() => {
    if (carryLot === null || carried.isPending) return;
    if (carriedAsked.current === carryLot) return;
    carriedAsked.current = carryLot;
    if (carriedRow !== undefined && carriedRow.balance > 0) {
      addCarriedLots(session.stores, [carriedRow]);
    } else {
      // The lot was sold out, written off or is not there: nothing is put on the screen and he is told.
      showToast(
        'error',
        <Localized id="bikri-carried-gone">
          <span />
        </Localized>,
      );
    }
    void navigate({ to: '/bikri/book', search: {}, replace: true });
  }, [carryLot, carried.isPending, carriedRow, navigate, session.stores]);
  const [lastSaved, setLastSaved] = useState<{ id: number; number: number } | null>(null);
  // The undo button outlives the render it was made in: it reads the stores of the entry that is
  // open when it is pressed.
  const sessionRef = useRef(session);
  useEffect(() => {
    sessionRef.current = session;
  });
  const openSaved = (id: number) => {
    void navigate({ to: '/bikri/book', search: { id } });
  };
  // The screen has opened on the draft the user chose to restore: it is not waiting any more.
  useEffect(() => {
    usePendingRestore.getState().clear();
  }, []);

  return (
    <BikriDraftProvider value={session.stores}>
      <Editor
        key={session.key}
        onOpenSaved={openSaved}
        mode={{
          kind: 'new',
          lastSaved,
          openFind: session.openFind,
          onSaved: (saved, andNext) => {
            setLastSaved({ id: saved.bikri_id, number: saved.number });
            // The print box offers "this save only" with the old بکری of the carried lots (plan 76 point 3).
            if (isMixedSaved(saved)) rememberMixedSave(saved.mixed);
            // A mixed save with no new بکری has nothing of its own to print: its lots print with their
            // own بکری, and the whole-day print is the choice of the print box (plan 76 point 3).
            if (!isMixedSaved(saved) || saved.mixed.new_bikri_id !== null)
              afterSave(saved, andNext);
            setSession((current) => ({
              stores: createBikriDraft(isoToDisplayDate(today)),
              key: current.key + 1,
              openFind: false,
            }));
          },
          onUndo: (saved) => {
            // The undone values replace the entry that is open. If he has already started
            // another, nothing of his is lost: he is told to finish or clear it first.
            if (isFilledByUser(buildDraft(sessionRef.current.stores))) {
              showToast(
                'error',
                <Localized id="bikri-undo-busy">
                  <span />
                </Localized>,
              );
              return;
            }
            // A mixed save is taken back as a whole: the carried postings and the new بکری together.
            if (isMixedSaved(saved)) requestUndo({ mixed: saved.mixed });
            else requestUndo({ id: saved.bikri_id, number: saved.number });
          },
        }}
      />
    </BikriDraftProvider>
  );
}

/** A saved بکری opened read-only, with the same toolbar as the new one, and edit and cancel. */
function SavedBikri({ id }: { id: number }) {
  const navigate = useNavigate();
  // Opened from پچھلی بکری: the way back is kept on every address and shown as a button (plan 72 P10).
  const back = usePastReturn();
  const keep = keepPastReturn(back);
  const detail = useBikriDetail(id);
  const [findOpen, setFindOpen] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const dialogOpen = findOpen || cancelling;
  useShortcut(
    SHORTCUTS.find,
    () => {
      setFindOpen(true);
    },
    { enabled: !dialogOpen },
  );
  const openSaved = (next: number) => {
    void navigate({ to: '/bikri/book', search: { id: next, ...keep } });
  };
  const openNew = () => {
    void navigate({ to: '/bikri/book', search: {} });
  };
  const openEdit = (entryId: number) => {
    void navigate({ to: '/bikri/book', search: { id, edit: entryId, ...keep } });
  };
  const backToList = () => {
    if (back !== undefined) void navigate({ to: '/bikri/today', search: pastAddress(back, id) });
  };
  // Esc goes back to the list the بکری was opened from, at the same window and row, like the button and like
  // Esc in the edit (plan 72, decided 13-11-2026). Without `past` it leaves as before. A box over the screen
  // (find, cancel) takes its own Esc first.
  useEscape('leave', backToList, back !== undefined && !dialogOpen);

  const saved = detail.data?.status === 'saved';
  const needsReopen = detail.data?.needs_reopen === true;
  // The posting the Edit button opens: the first that can be edited, else (a closed day) the first
  // that is still standing. The list of entries offers the others. The rows of پچھلی بکری use the same.
  const firstEditable = detail.data === undefined ? undefined : firstEditablePosting(detail.data);

  // Edit on a closed day: the box asks for the reason, the days reopen, and the entry opens for
  // editing. The days close again after the save or when the user leaves (plan 44, PRD FR-21.4).
  const router = useRouter();
  const fixFlow = useFixDayFlow();
  const startEdit = (entryId: number) => {
    if (!needsReopen || detail.data === undefined) {
      openEdit(entryId);
      return;
    }
    const posting = detail.data.postings.find((candidate) => candidate.entry_id === entryId);
    fixFlow.start({
      date: posting?.entry_date ?? detail.data.entry_date,
      ownerHref: router.buildLocation({
        to: '/bikri/book',
        search: { id, edit: entryId, ...keep },
      }).href,
      then: () => {
        openEdit(entryId);
      },
    });
  };

  let body;
  if (detail.isPending) {
    body = <LoadingState />;
  } else if (detail.isError) {
    body = (
      <ErrorState
        title={<Localized id="bikri-saved-failed" />}
        error={uiErrorOf(detail.error)}
        onRetry={() => {
          void detail.refetch();
        }}
      />
    );
  } else {
    body = (
      <SavedBikriView
        detail={detail.data}
        onEdit={saved ? startEdit : undefined}
        needsReopen={needsReopen}
      />
    );
  }
  return (
    <div className="flex flex-col gap-3">
      <BikriToolbar onOpen={openSaved} findOpen={findOpen} onFindOpenChange={setFindOpen}>
        {back === undefined ? null : (
          <Button onClick={backToList}>
            <ChevronLeft aria-hidden="true" className="size-icon-md rtl:rotate-180" />
            <Localized id="bikri-past-back-to-list" />
          </Button>
        )}
        <PrintAction
          target={detail.data === undefined ? null : { id, number: detail.data.number }}
          enabled={!dialogOpen}
        />
        {saved && detail.data !== undefined ? (
          <EntryActions
            flags={{
              ...detail.data,
              can_edit: detail.data.can_edit && firstEditable !== undefined,
            }}
            busy={fixFlow.busy}
            onEdit={() => {
              if (firstEditable !== undefined) startEdit(firstEditable.entry_id);
            }}
            onCancel={() => {
              setCancelling(true);
            }}
          />
        ) : null}
        <Button variant="primary" shortcut={SHORTCUTS.newBikri} onClick={openNew}>
          <Localized id="bikri-new" />
        </Button>
      </BikriToolbar>
      {body}
      {fixFlow.dialog}
      <CancelBikriFlow
        target={cancelling && detail.data !== undefined ? { id, number: detail.data.number } : null}
        onClose={() => {
          setCancelling(false);
        }}
        onCancelled={() => {
          setCancelling(false);
        }}
      />
    </div>
  );
}

/**
 * One posting of a saved بکری open for edit (`/bikri/book?id=12&edit=57`, PRD FR-12.18). The first
 * posting is edited in the sale book itself, with its header, lots and lines; a later sale is
 * edited in the form of its lines. The day of the posting is kept. Saving goes back to the saved
 * بکری, which shows the new posting.
 */
function EditBikri({ bikriId, entryId }: { bikriId: number; entryId: number }) {
  const navigate = useNavigate();
  const session = useEditSession(bikriId, entryId);
  const day = useDayStatus();
  const reason = useEditReason();
  const [done, setDone] = useState(false);
  const version = session.data?.editable.version ?? 0;
  const mutation = useSaveEdit(entryId, version, () => {
    const text = reason.get().trim();
    return text === '' ? null : text;
  });
  // After a save the screen goes back to the saved بکری, or, when the Owner came from پچھلی بکری, to
  // that list at the same window and row (plan 72 P10). The guard is told first, so it does not ask.
  const pastBack = usePastReturn();
  const keep = keepPastReturn(pastBack);
  useEffect(() => {
    if (!done) return;
    if (pastBack === undefined) {
      void navigate({ to: '/bikri/book', search: { id: bikriId } });
    } else {
      void navigate({ to: '/bikri/today', search: pastAddress(pastBack, bikriId) });
    }
  }, [done, navigate, bikriId, pastBack]);
  // Back (and Esc) without a save: to the list the Owner came from, at the same window and row; else to
  // the saved بکری (plan 72 P10).
  const back = () => {
    if (pastBack === undefined) {
      void navigate({ to: '/bikri/book', search: { id: bikriId } });
    } else {
      void navigate({ to: '/bikri/today', search: pastAddress(pastBack, bikriId) });
    }
  };

  if (session.isError || day.isError) {
    return (
      <ErrorState
        title={<Localized id="bikri-edit-failed" />}
        error={uiErrorOf(session.isError ? session.error : day.error)}
        onRetry={() => {
          void session.refetch();
          void day.refetch();
        }}
      />
    );
  }
  if (!session.isSuccess || !day.isSuccess) return <LoadingState />;
  const { editable, stores, baseline, before } = session.data;
  const needsReason = editable.entry_date !== day.data.today;
  if (editable.posting_type === 'bikri_later') {
    return (
      <BikriDraftProvider value={stores}>
        <LaterPostingEdit
          editable={editable}
          baseline={baseline}
          before={before}
          mutation={mutation}
          reason={reason}
          needsReason={needsReason}
          done={done}
          onSaved={() => {
            setDone(true);
          }}
          onBack={back}
        />
      </BikriDraftProvider>
    );
  }
  return (
    <BikriDraftProvider value={stores}>
      <Editor
        onOpenSaved={(next) => {
          void navigate({ to: '/bikri/book', search: { id: next, ...keep } });
        }}
        mode={{
          kind: 'edit',
          entryId,
          editable,
          baseline,
          before,
          mutation,
          reason,
          needsReason,
          done,
          onSaved: () => {
            setDone(true);
          },
          onBack: back,
          ...(pastBack === undefined ? {} : { backLabelId: 'bikri-past-back-to-list' }),
        }}
      />
    </BikriDraftProvider>
  );
}

/** A whole positive number of the address, or null. */
function idOf(value: unknown): number | null {
  return typeof value === 'number' && Number.isSafeInteger(value) && value > 0 ? value : null;
}

/** The ids in the address: `?id=12` is a saved بکری, `?id=12&edit=57` its posting open for edit. */
function useSavedIds(): { id: number | null; edit: number | null } {
  const search = useSearch({ strict: false });
  const id: unknown = (search as { id?: unknown }).id;
  const edit: unknown = (search as { edit?: unknown }).edit;
  return { id: idOf(id), edit: idOf(edit) };
}

function BikriBookContent({ initialDraft }: BikriBookProps) {
  const { id: savedId, edit: editId } = useSavedIds();
  const day = useDayStatus();
  // A draft restored at start-up remakes the new بکری, even when it is already open.
  const restoreTick = usePendingRestore((state) => state.tick);
  if (savedId !== null && editId !== null) {
    return (
      <EditBikri key={`${String(savedId)}-${String(editId)}`} bikriId={savedId} entryId={editId} />
    );
  }
  if (savedId !== null) return <SavedBikri id={savedId} />;
  if (day.isPending) return <LoadingState />;
  if (day.isError) {
    return (
      <ErrorState
        title={<Localized id="bikri-load-failed" />}
        error={uiErrorOf(day.error)}
        onRetry={() => {
          void day.refetch();
        }}
      />
    );
  }
  return <NewBikri key={restoreTick} today={day.data.today} initialDraft={initialDraft} />;
}

export function BikriBookPage({ initialDraft }: BikriBookProps) {
  return (
    <>
      {/* Ctrl+Enter saves and prints the documents of "print after save" (PRD FR-7.57, plan 14). */}
      <PrintAfterSave />
      <BikriBookContent initialDraft={initialDraft} />
    </>
  );
}
