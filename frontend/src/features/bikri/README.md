# bikri (plans 12 and 13)

The sale book, `/bikri/book` (PRD 12.1 to 12.6, E2E-26): the date and number in the top row, the lots, the sale
lines of the selected lot, the live summary (per lot and for the whole sale), the live partner
split, the cash note and the party card of the party the cursor is on. Plan 13 adds saving (F10),
the draft, the saved بکری opened read-only (`/bikri/book?id=12`), the list "آج کی بکری"
(`/bikri/today`), first / previous / next / last, find, and the چکتا buyers of the buyer box (plan 64, PRD
Section 13). Later sales, edit, cancel and undo are plan 16 (see the section below); printing is plan 14.

## Rules this module keeps

- **The frontend works out no money and no quantity.** The draft goes to `bikri_preview` as the
  text the user typed (`"20+5"`, `"5,000"`), 50 ms after the last key. Every number on the screen
  is a number that came back, shown with `formatPaisa`. The quantity a new line starts with
  (`remaining_qty`) and the grey rate hint (`rate_hint`) also come from the backend.
- **The preview is the only path.** `useBikriPreview` keeps each answer under the draft it was
  asked for, so an answer for older text never replaces the answer for newer text (F35). While the
  next answer is on its way the last one stays on screen.
- **The header is the date and the number (plan 71, PRD v1.34).** `HeadFields` sits in the top row of the
  page beside the name of the screen and its buttons (`BikriToolbar` `head`). Truck, زمیندار, اڈا and the
  fields behind "More" are gone, with truck memory, the same-truck notice, the freight split and the header
  seller and store defaults. `HeaderState` still has the old fields: an old draft loads without error and
  `applySnapshot` leaves them out of a new بکری (the store moves to each lot); an old saved بکری keeps them
  and its edit sends them back as they came, unseen; the saved view shows each only when it is there.
- **A fill is a visible value.** The seller of a lot (the lot before it), the item, packing and مارکہ from
  his last lot, and the quantity of a new line are put in the cell like typed text and are Enter stops
  (`useDraftFills`). The quantity of a new line
  is filled at once, before the buyer: a line with no buyer and no rate is blank and ignored. The
  rate is never filled: the last rate is grey italic words ("Last 900") in the empty cell, never a bare
  figure, and `Ctrl+D` copies the rate of the line above. A line with something typed on it that is
  not complete says what it still needs under the lines ("Line 3: Enter the rate.", `MissingNotes`);
  a blank row says nothing (D8 Bug 1).
  A چکتا buyer pays the whole bill on the spot: his line carries the account چکتا کھاتہ and his own names and
  phone (`SaleInput.chukta`), chosen in the buyer box, with no cell and no Enter stop of its own.
- **Money paid on the spot (موقع پر جمع, plan 65, PRD FR-12.44).** The last money cell of a line (`SALE.paid`,
  after the buyer total) is typed as text and sent as `SaleInput.paid` (empty is sent as nothing). A line takes
  four Enters: buyer, qty, rate, paid. For a buyer who must pay in full the backend sets the amount
  (`LineCalc.paid_fixed`): the preview puts it in `calc[SALE.paidFixed]`, the cell shows it as a calculated
  cell and cannot be typed in, Enter skips it (three Enters), and if the answer closes it while the cursor is on
  it the cursor goes on by itself (`fixedFromCalc` of the shared grid). What is left on the account is shown in
  the details of the line and in the summary (ادھاری is the sum of what is left, نقدی the sum of what was paid).
  The refusal `ERR_PAID_EXCEEDS_TOTAL` is on the cell. Tests: `bikri-paid.test.tsx`.
- **Figures of a line by window, and the "Manual" mark (plan 72 P13, PRD FR-11.10).** The grid of a line has the
  buyer total in every window, the seller commission and the buyer commission from 1366 px, and the seller
  amount as well from 1920 px (`columns.ts`; the sums are kept in `bikri-column-widths.test.ts`). The seller amount
  (below 1920 px) and the لاگا are in the details of the line. A cell whose figure rests on a charge typed by hand
  carries a small pencil named "Manual" (`RowView.manual`, `GridView.manual`, `cellManual` of the shared grid): the
  commission cell of that side, and the buyer total when any charge of the line is typed. The backend says which
  charges are typed (`source: typed`, method `manual`); the screen adds nothing. Tests:
  `bikri-typed-commission-grid.test.tsx` (1024, 1366 and 1920 px, both languages).
- **The whole-sale view has no second copy.** The switch on the lines area (the same as the
  summary's) shows the lines of all lots in one grid with a lot column. `stores.all`
  (`union-store.ts`) lists the rows of the lots' stores and hands each change to the lot that owns
  the row. Screens move the cursor into the lines with `stores.focusSaleLine`, which knows which
  grid is on screen.
- **The numbers strip** (`NumbersStrip`) is pinned to the bottom in compact and normal windows with
  the numbers of the selected lot and of the whole sale and the cash note. It has nothing the
  keyboard can reach. It sits on the row of the round assistant button and stops short of it at the
  end side (`pb-chat-edge`, `min-h-launcher`, `pe-chat-beside`; Umar, 04-12-2026), so the grids get
  the height above.
- **Unsaved data lives above the grids** (`draft-store.ts`: the header store, the lots store and
  one sale lines store per lot). A language switch re-creates the grids and loses nothing (F39).

## Saving, drafts and the saved view (plan 13)

- **F10 and Ctrl+S save; Ctrl+Enter saves and, from plan 14, prints.** `useSaveFlow` sends the
  draft as typed to `bikri_save` with `confirm_cash_below_zero` always set. If the live answer says
  cash goes below zero the `CashConfirmDialog` opens first (focus on No; No puts the cursor on the
  نقد cell). If the backend refuses for the cash instead (the answer on screen was older), the box
  opens with the cash worked out for the draft as it is now. One save at a time. A refusal shows each
  problem at its cell by field path and in the problem list, keeps everything typed, and goes away
  when the text typed changes (not when the cursor moves or the language switches).
- **After a save** a message "بکری 5 محفوظ ہو گئی", then a new empty بکری opens with the cursor on
  the date (the editor is remade with a new key). The id of the بکری saved last is kept in
  the page state (`lastSaved`): it is the way back to it ("last saved ... open") and the hook that
  edit (plan 16) opens with. `after-save.ts` is the hook for printing: plan 14 calls
  `registerPrintAfterSave`.
- **The draft** (`draft-snapshot.ts`, `hooks/useDraftAutosave.ts`, `draft-offer.tsx`): every 5
  seconds the draft stores go to `drafts_save` as JSON text (nothing for an empty draft, nothing
  when the text did not change, and the draft is thrown away when the user empties the screen). A
  save stops it and throws away a draft that was on its way. At start-up the app offers "Finish the
  last بکری?": restore opens the sale book with it, discard throws it away, Esc keeps it for the
  next start. A snapshot that cannot be read is thrown away without a word.
- **Leaving with typed work** asks first (`LeaveGuard`: save, leave without saving, back), also
  for the shell menu, the "Partner setup" link and the arrows. "Leave" throws the draft away.
- **The saved view** (`components/saved/`) is the layout of the sale book without grids: the
  date and saved-at (and the old header values, each only when there), a card for each lot with its lines, the summary (one lot or the whole, from the
  stored sums `SavedTotals`), the partners' share and the entries made in the books. It shows only
  stored values and never calls the preview. A cancelled بکری says so in words, in red.
- **The toolbar** (`BikriToolbar`) is the same on the new and the saved بکری: the name of the screen
  (from the wide step), the date and the number, and at the end Print, Credit Details and Save (or New
  on a saved one), in one row that wraps only in the smallest window. It has no find button and no
  arrows (Umar, 12-11-2026): `F3` opens the find box (`bikri_find`, by number, truck, seller, buyer, day
  or item).
- **The list** (`pages/TodayBikriPage.tsx`, `list-columns.ts`): filters day, seller, item, status;
  the columns come with the wider layout steps. The نگ column of FR-12.7 (sold / received) does not fit
  beside the other nine at any step (200 px side menu: 1332 px at 1920 px), so the "More columns"
  tick adds it (kept per computer, `bikri.list_more_columns`). Where the room is short one column
  steps aside: خام (compact), the day and time (normal and wide). Plan in `list-columns.ts`,
  helper `shared/grid/moreColumns.ts`.
- **Past Sales, the days of the window** (PRD FR-12.46 v1.39, plan 75 7.7): today's section is always open;
  each of the 7 earlier days is one closed line (`components/PastDays.tsx`: arrow, date, the count and the
  خام بکری pills, all the backend's). The arrow, or Enter or Space on the line, opens the day's بکری under it
  (`components/PastDayRows.tsx`, one `bikri_list` call for that day, made only when it opens); several days
  can be open; a day with no بکری is one line with no arrow. Which days are open is the page's state
  (`past-days.ts` has the rules), so a language switch keeps it. A move of the window or a new filter closes
  every day; "تاریخ پر جائیں" and the way back from an edit open the one day they name; a search, a filter and
  "show every بکری" open every day with a match. The window itself is asked for with a page of one row
  (`useBikriWindow`): only its days and totals are read. The open rows have the whole width, because the
  list columns fit the narrowest window exactly.

## Files

| File                                                                                  | What it holds                                                                                                                       |
| ------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| `pages/BikriBookPage.tsx`                                                             | The screen: four states, layout at the three window sizes, which party the card shows                                               |
| `components/`                                                                         | `HeadFields`, `LotsSection`, `LotMore`, `SalesSection` (+ `ActiveLine`), `LineDetails`, `SummaryPanel`, `SplitPanel`, `ProblemList` |
| `columns.ts`                                                                          | The columns of the two grids and the Enter stops (lot: 8 cells; line: buyer, qty, rate, paid)                                       |
| `draft-store.ts`, `draft.ts`, `union-store.ts`                                        | The stores, the lines of all lots as one list for the whole-sale view, and the draft built from them as the backend takes it        |
| `preview-view.ts`, `grid-views.ts`, `problems.ts`                                     | What the answer shows in each cell, and where each problem goes                                                                     |
| `hooks/`                                                                              | `useBikriPreview`, `useDraftFills`                                                                                                  |
| `api.ts`                                                                              | The only file that knows the command shapes                                                                                         |
| `draft-snapshot.ts`, `draft-offer.tsx`, `after-save.ts`                               | The draft as text, the start-up offer, the printing hook                                                                            |
| `hooks/useSaveFlow.tsx`, `useSaveBikri.ts`, `useDraftAutosave.ts`, `useBikriReads.ts` | The save flow, the call and what it refreshes, the 5 second draft, the reads                                                        |
| `components/BikriToolbar.tsx`, `BikriFindDialog.tsx`, `components/saved/`             | The top row, the find box, and the saved view                                                                                       |
| `pages/TodayBikriPage.tsx`, `list-columns.ts`                                         | The list of بکری                                                                                                                    |

## Prints (plan 14)

The seller bill (A4), the buyer slips (A5 or the 80 mm roll, one for each buyer) (a چکتا buyer has a slip of his own, with his name and phone),
in Urdu or English (PRD FR-12.12). Layout and styles are in `shared/print`; this folder only picks
the columns.

| File                                                                                            | What it is                                                                                                                                                                                                                                                                                      |
| ----------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `print/SellerBillTemplate.tsx`, `BuyerSlipTemplate.tsx`, `BikriPrintDocument.tsx`, `columns.ts` | The two templates and which goods columns each has. They calculate nothing                                                                                                                                                                                                                      |
| `print/BikriPrintPage.tsx`, `params.ts`                                                         | The hidden print window's route `#/print?bikri=..&doc=..&language=..&job=..[&buyer=..]`. It reads `reports_bikri_print_data` (the only command it may call), draws the document, waits for the fonts, and says `print-ready-<job>` with `{ height_px }` or `print-error-<job>` with `{ codes }` |
| `print/BikriPrintView.tsx`, `PrintPreview.tsx`                                                  | One document on screen (the window, and the in-app preview where printing is not available)                                                                                                                                                                                                     |
| `print/PrintBox.tsx`, `PrintAction.tsx`                                                         | The print box (F9 and the "Print" button of the toolbar): language, documents, one buyer, copies, printer or PDF                                                                                                                                                                                |
| `print/usePrintAfterSave.tsx`, `after-save.ts`                                                  | `Ctrl+Enter`: save, print the ticked documents, open a new بکری. A failed print never undoes the save                                                                                                                                                                                           |

## Tests

`tests/unit/bikri-contract.test.tsx` (the draft the screen sends equals the backend's request
files for Event 1 and E2E-26, and the screen shows the backend's answer),
`bikri-whole-view.test.tsx` and `bikri-union-store.test.ts` (the whole-sale view and its store),
`bikri-strip.test.tsx` (the numbers strip), `bikri-backend-cases.test.tsx` (shares not 100%, weight items, no sale
lines, money paid above the total), `bikri.test.tsx` (Event 1 by keyboard, the numbers, ⓘ, E2E-26),
`bikri-save.test.tsx` (the save flow, cash box both ways, refusals, the leave guard, Event 1 to F10),
`bikri-event2.test.tsx` (Event 2 by keyboard to F10), `bikri-autosave.test.tsx` and
`bikri-draft-snapshot.test.ts` and `bikri-draft-offer.test.tsx` (the draft), `bikri-saved.test.tsx`
(the saved view, arrows, find), `bikri-list.test.tsx` (the list), `chukta.test.tsx` (the چکتا buyer in the buyer box)
and `list-extras.test.tsx` (the merged list of a name field),
`bikri-states.test.tsx` (four states, a late answer, the override of a commission, the cash note,
problems at their cells, the freight split, a language switch in the middle of
an entry), `bikri-preview-hook.test.tsx` (the 50 ms), `entry-grid-pieces.test.tsx`,
`cash-confirm-dialog.test.tsx`, `suggest-input.test.tsx`. The fake backend is
`tests/helpers/bikri.ts`, with the files the backend wrote: `tests/fixtures/bikri_preview_event1`
and `bikri_preview_e2e26`, each as `.json` (the answer) and `_request.json` (what the screen
sends). They are copied from `backend/crates/services/tests/fixtures/`, never edited. The Windows spec is
`tests/e2e/specs/12-bikri-entry.e2e.mjs`; plan 13 adds `13-bikri-save.e2e.mjs` (Events 1 and 2 saved
by keyboard) and `14-bikri-draft.e2e.mjs` (E2E-17).

The prints: `print-layout.test.tsx` (the three templates in both languages, numbers isolated, paper
class, digits), `print-foundation.test.ts` (the footer text, the print stylesheet, the Fluent ids,
the commands), `print-route.test.tsx` (the hidden window calls one command and emits its events),
`print-box.test.tsx`, `print-after-save.test.tsx`, `print-settings.test.tsx` (the Printing tab),
`print-speed.test.tsx` (15 pages, NFR-SPD-14). Canned data: `tests/helpers/print-data.ts`, which
follows the generated binding types. The Windows spec is `15-bikri-print.e2e.mjs` (PDFs in both
languages); `tests/e2e/print-shots.mjs` makes the Chrome PDFs and pictures.

## Goods left, later sale, edit, cancel, undo (plan 16)

- **باقی مال** (`pages/StockPage.tsx`, `stock-columns.ts`, `components/stock/`): the list of
  lots with goods left, the card of the lot under it, and the write-off boxes. Enter on a lot starts
  a later sale (`/bikri/later?lot=40`, `pages/LaterSalePage.tsx`).
- **One form for sale lines** (`components/LinesForm.tsx`): used by the later sale and by the edit
  of a later entry (`components/LaterPostingEdit.tsx`). The preview and the save are the
  backend's later-sale or edit commands (`preview-source.ts`, `hooks/useSaveBikri.ts`); the hooks
  `useBikriPreview` and `useSaveFlow` are the sale book's, given another source.
- **Edit mode of the sale book**: `/bikri/book?id=12&edit=57` opens `EditBikri` in
  `pages/BikriBookPage.tsx`. `hooks/useEditSession.ts` loads the entry (`bikri_open_for_edit`),
  reads the saved بکری for names, puts the backend's draft into the stores
  (`draft-load.ts`: ids to records, keys to row ids, the ids of saved lots and lines in hidden
  cells `LOT.lotId` and `SALE.saleId`) and keeps a copy of every loaded cell (`edit-changes.ts`).
  The changed cells are marked and listed (`edit-view.ts`, `edit-fields.ts`,
  `components/EditChangesCard.tsx`). The session is not under the `['bikri']` query key, so a save
  never remakes the stores under the user's hands. An edit keeps no draft and never touches the
  draft of a new بکری.
- **Cancel** (`components/CancelBikriFlow.tsx`): `bikri_cancel_preview` for the entries and cash,
  the reason, the cash question, `bikri_cancel`. **Undo** (`hooks/useUndoSave.tsx`): the button on
  the message after a save and Alt+Z for 10 seconds.
- **Tests**: `bikri-stock.test.tsx`, `bikri-later-sale.test.tsx`, `bikri-edit-cancel.test.tsx` (edit,
  cancel and undo), `bikri-draft-load.test.ts` (a draft from the backend in the stores and the
  comparison), the toast button in `ui-overlays.test.tsx`. Canned answers: `tests/helpers/bikri-plan16.ts`
  (the double) and `bikri-plan16-data.ts`. `bikri-plan16-contract.test.tsx` runs the screens on the
  backend's own files (`tests/fixtures/bikri_stock_list`, `bikri_write_off_*`, `bikri_later_sale_*`,
  `bikri_open_for_edit_event1`, `bikri_edit_*_akram_610`, `bikri_cancel_*_event2`,
  `bikri_undo_event1`, each with its `_request.json`; read through `tests/helpers/bikri-plan16-real.ts`).
  It checks that the draft an edit loads goes back unchanged, that a changed rate gives exactly the
  request file, and that the later sale, cancel, write-off and undo send what the backend's tests send.
  The Windows specs are `18-bikri-later-sale`, `19-bikri-edit`, `20-bikri-cancel`, `21-bikri-undo`.

## Trip goods in the sale book (plan 16b, PRD FR-12.26, C21, C25)

- A lot whose seller is اپنا مال (`isOwnLot`, code 030119998; offered only by the lots grid's seller
  column, scope `lot_seller`) shows `components/OwnLotPanel.tsx` under the sale lines (plan 111 I5;
  a garden's goods arrived lot shows `ArrivalLotPanel` there too). A new lot with no purchase yet
  shows only its choice (`OwnPurchaseCard`) under the lots grid until one is taken. The panel has the
  choice of the purchase, its facts, and what the backend worked out for the lot (`LotPreview.own`): the
  commission, the seller credit with each trip partner's part, the cost and the result, each with
  its working. A saved lot shows the same in `SavedLotCard` (`SavedLot.own` and `purchase`).
- Keys: after the seller is taken focus goes to the purchase choice; choosing a purchase fills the
  item, packing and quantity in the visible cells and `Select`'s `afterChoose` moves focus to the
  quantity (Radix would otherwise give it back to the choice). Enter then never stops at the نقد
  cell, which does not apply.
- A new own lot sends no cash and no advance tick (`cash_paid` null, `adjust_advance` false); a
  saved one (an edit) sends back what the backend gave, so an edit that changes nothing sends the
  draft as it came (`hooks/useDraftFills.ts` keeps a saved lot's cash).
- The goods left list shows the trip's purchases apart (`OwnStockSection`, `own-stock-columns.ts`):
  the card has every figure, the write-off and its undo (nothing is posted), and a way to open the
  trip.
- The advance tick (plan 78 C3, PRD FR-12.23): "Take the advance off this sale" is the SELLER's, in the summary
  (`components/AdvanceTicks.tsx`), not the lot's. It is off when a بکری opens. One tick covers every lot of that
  seller (`advance-tick.ts` changes them all, `adjustAdvanceOf` in `draft.ts` says what each lot sends: a new lot
  sends the seller's tick, a saved lot the tick it was saved with). Own goods, a garden's lot and a carried lot
  are not covered. It shows only for a seller who has an open advance (the party card's, the backend's).
- **Tests**: `bikri-own-real-answers.test.tsx` (the panel, the saved view of E2E-34 and E2E-41, the
  goods left list, write-off and undo and an edit, on the backend's `bikri_*_own_lot_*` and
  `bikri_stock_list_own_rows` files, read through `tests/helpers/bikri-own-real.ts`),
  `bikri-own-keyboard.test.tsx` (the whole entry by keyboard with a language switch in the middle),
  `bikri-own-real-shapes.test.ts` (canned data has the real shape; every working the backend can
  send has words in both languages). The development page shows it all with `?own`
  (`/dev/bikri?own`, `&id=1`, `&id=1&edit=4`, `&stock`). The Windows spec is `23-trip-goods-in-bikri`.

## A line over the lot, and the name of a lot (plan 57, PRD FR-12.6)

- **A line that sells more than the lot has left is not worked out.** The backend answers it with
  `calc: null` and `ERR_QTY_EXCEEDS_LOT` (with `available`) at `lots[i].sales[j].qty`; the lot's
  `totals` is null when no line is worked out. The screen shows what the backend sent and nothing
  else: the figure cells of that line stay empty (never 0), the cell is red, and the words are
  written in plain view under the sale lines (`QtyNotes`, data from `grid-views.ts` `qtyNotes`). The
  list of problems above the grids leaves a quantity problem out when the note under the grid says
  it (`ProblemList`). The summary and the strip say "the totals wait" while no line is worked out,
  and "N lines are left out" beside figures of the lines that are (`leftOut`, counted from the
  problems; a presence check, never a sum).
- **Every lot label names its seller and item** (`lot-name.ts`): the sales title, the lot / whole
  switch of the lines area and of the summary, the strip, the "more" button, the whole-sale lot
  column, and in the saved view the lot switch and the lot title. The name goes through
  `displayName` (with the tag). The comma is
  in Fluent (`bikri-lot-who`). The isolation marks Fluent puts round the inner names are taken off:
  nested isolates read left to right in Urdu and showed the item before the seller.
- **Tests**: `bikri-over-qty.test.tsx` (Umar's case on the screen, the summary and the strip),
  `bikri-lot-labels.test.tsx`. Photographs: `#/dev/bikri?over` opens Umar's case (type 70 in the
  quantity).

## The quality of a sale line (plan 58, PRD FR-12.42)

- Each sale line can carry a quality (`درجہ`: اول, دوم, سوم), optional and never a change of any
  figure. It is `typed[SALE.grade]` (`first`, `second`, `third` or empty), sent to the backend as
  `grade` only when there is one (`draft.ts`), and loaded back for an edit (`draft-load.ts`).
- In the sale lines grid it is a `select` cell (`columns.ts`, `shared/grid/SelectCellEditor.tsx`),
  not an Enter stop: a line is still buyer, qty, rate.
- The saved view shows a quality column in a lot only when one of its lines has a quality, and the
  edit list "what you changed" names it (`edit-fields.ts`).
- Prints and reports write the word after the item through `gradedItem` (`shared/format/grade.ts`):
  "سیب اول" / "Apple First". A line with no quality is written exactly as before.

## Plan 76: carried lots beside new lots (FR-12.48)

- "+ From unsold stock" on the بکری screen opens a picker of lots with a balance (`CarriedLotPicker.tsx`); a chosen
  lot is a carried lot: its seller, item, packing, received quantity and lot charges are locked, and its lines are
  a later sale. New lots beside it are first postings. One save (`bikri_mixed_save`), one undo
  (`bikri_mixed_undo`), one cash question; the preview is the whole screen (`bikri_mixed_preview`). The separate
  later sale screen is gone: `/bikri/later` redirects to the بکری screen with the lot carried, and the "sell"
  button of باقی مال does the same.
- The second print box (Shift+F9) offers the buyer parchi or the overall sale print, for the whole day or this بکری
  (`print/AdhariPrintBox.tsx`, `DaySlipsPreview` of the reports module).
- Tests: `bikri-carried-lots.test.tsx`, `bikri-plan16-contract.test.tsx` (E2E-16b on the mixed commands),
  `adhari-print.test.tsx`.

## Plan 85: a new بکری on a closed day, and a lot that says what it lacks (FR-21.4 v1.49, FR-12.6)

- A new بکری whose date is a closed day gets `ERR_DATE_CLOSED` on `header.entry_date` and no figures. The page shows
  the shared `ClosedDayEntryNotice` (shared/edit) with "Reopen the day and save": the reason and the Owner's sign
  reopen the day, the preview is asked again, the figures fill, and the save (`finishFixSession` in `onSaved`)
  closes the days again. Test: `bikri-closed-day-new.test.tsx`.
- A lot that misses its seller, item, packing or quantity received gives its lines no figures. When a line of that
  lot has a quantity and a rate, `grid-views.ts` (`tellLotNeeds`, `LOT_NEEDS` in `problems.ts`) puts the specific
  words red on the lot cell and in `LotNotes` under the lots grid, at once, not after a save try. A lot with no
  typed line stays silent (plan 79: only critical messages). Test: `bikri-lot-missing-at-once.test.tsx`.

- **A seller's summary (plan 91, plan 95 item 8, PRD FR-12.23 v1.53, FR-12.52 v1.57, FR-12.3, C6, C8).** Each seller's block in
  the summary (`AdvanceTicks` draws one `SellerPaid` for each seller of a lot the tick covers, 2 or 3 to a row by the
  summary's own width, one in a narrow one) has the advance tick and the lines of his account from
  `BikriPreview.sellers` (`SellerPaidLines`: previous balance, today's net, موقع پر ادائیگی, the rest credited to his
  account, the advance typed on his lots, over-paid, charges above the sale when they exist, new balance with its working
  behind the ⓘ). There is NO box to type an amount here (Umar, 23-11-2026): cash to the seller is typed only in the
  **نقد ادائیگی** of his lots (the lots grid column and the summary line read `glossary-naqd-adaigi`), and موقع پر
  ادائیگی is the sum of those, worked out by the backend. The lots' نقد are the draft's only truth, so the autosave, a
  language switch and the save lose nothing (F39). When `sellers[k].needs_confirm` is true an amber line warns "یہ آج کی
  بکری سے زیادہ ہے، بقایا بڑھے گا", and F10 opens the "is this entry correct?" box naming him and his new balance
  (`SellerOverConfirmDialog`, on the shared `ConfirmEntryDialog`; the cash box is the same shell). A No puts the cursor on
  the نقد ادائیگی cell of his first lot with cash. The yes is the cash question's: `confirm_cash_below_zero` (the backend
  refuses with `ERR_SELLER_PAID_ABOVE_TODAY` otherwise and the flow asks again with a fresh preview). The seller bill and
  the day slip print the lines from the backend's print data. Tests: `bikri-seller-paid.test.tsx`,
  `bikri-seller-paid-real.test.tsx` (the backend's recorded answers) and `seller-paid-print.test.tsx`.

- **The پیشگی of a lot (plan 95 item 11, PRD FR-12.52).** The lot's "more" panel has a پیشگی field (`LOT.advance`, sent as
  `LotInput.advance`, text as typed). It is a real advance with its own posting in the same save, not a deduction of the
  sale; the backend works it out and checks it (the cash question too). Own, garden and arrival lots do not show it.

- **Short notes that hide (plan 95 items 1 and 2, plan 97 items 2 and 4, PRD FR-12.52).** `shared/hooks/useTimedNotices`
  shows a note for `NOTICE_MS` (5 s, the one constant, also `ERROR_BUBBLE_MS`) and shows it again when the user repeats the
  action. The page gives the count of repeated actions (each try to save, each change typed in the lots or lines, each Enter
  there) through `NoticePulseContext` (`ScreenProviders` on the page; `NoticeScope` in `LinesForm` for a later sale). Everything that is a
  note uses it: the list above the lots (`ProblemList`, warnings and errors), the notes under the grids (`QtyNotes`,
  `MissingNotes`, `LotNotes`), the refusal of a save (`TimedErrorNotice`) and the "all sold" note. The red mark on a cell or
  figure stays until the problem is fixed, and a save is still refused while an error stands. Umar's rule is "all warnings
  disappear in 5 seconds", so the rest fades too (the lead's decision, plan 97): the words under the fields of the "more"
  panel, the line details and the own-goods panel (`Field` with `fadeError`: the red mark and `aria-invalid` stay and the words
  stay in a line only a screen reader reads), the summary notes ("one line is left out", the net below zero), the seller's
  "will grow" line, the cash below zero note (`CashNote fade`; the confirm box at save still asks, FR-6.7) and the own-goods
  loss note (`shared/ui/TimedNote`). Only a notice that carries a button (the closed-day notice) stays.
  A sold out lot (the backend's `balance_qty` is 0) takes no new sale line by any path: the "+" button, `↓` on the last
  line and `Enter` on its last stop (the grid asks `GridInterceptors.onNewRow` before every key that makes a row, so there
  is no screen-level key handler), and the words "all of this seller's goods are sold" show for 5 s, again on each try.
  Tests: `bikri-lot-warning-timer.test.tsx`, `bikri-notes-fade.test.tsx`, `bikri-lot-buttons.test.tsx`,
  `bikri-sold-out-keys.test.tsx`, `grid-new-row-refused.test.tsx`.
- **The seller card title (plan 97 item 3).** The title of a seller's card in the summary (`SellerPaid`) is his name with
  his tag only; the "paid on the spot" words are the label of the row inside the card.

- **The button beside a lot's seller (plan 95 item 6).** The seller column has `cellButton` (shared grid): a real icon
  button after the name. A press selects that lot and shows its sale lines (the cursor goes to the first line), or its
  summary when the lot is sold out. A press on it never opens the picker and never moves the cursor (the grid leaves the
  mouse press alone). The page holds its scroll position for 0.4 s after any other press in the lots (`holdScroll`), so a
  click on the نقد ادائیگی cell never makes the page jump.

- **Short forms by keyboard (plan 95 item 4).** The forms opened from a picker ("add it here", PRD FR-7.69) are drawn in
  a portal, but React still sent their key presses to the picker cell's handler, so Tab or ↓ ended the edit and took the form
  with it. `PickerCellEditor` now answers only keys from its own element. Test: `bikri-short-form-keys.test.tsx`.
