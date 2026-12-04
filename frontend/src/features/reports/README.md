# reports (plans 14 and 20)

The print commands of plan 14 (`reports_bikri_print_data`, `reports_voucher_print_data`,
`reports_print`, `reports_list_printers`) and the report engine of plan 20 (`reports_catalog`,
`reports_run`, `reports_print_data`), with the رپورٹ area built on it.

## The report area (plan 20, PRD 19)

- `pages/ReportsHomePage.tsx`: the catalogue grouped as PRD 19.2 (Sales, Accounts, Collections,
  Business). Only groups that have a report show. ↑ ↓ move, Enter opens.
- `pages/ReportPage.tsx`: the ONE screen every report uses (route `/reports/$id`). The catalogue
  says which filter boxes a report takes; the backend sends its columns, rows and totals. A new
  report needs no new screen: it appears in the catalogue and this page draws it.
- `filters.ts`: what the boxes hold and how it becomes the filters the backend reads (every key is
  sent; a box the report does not take is sent empty). `search.ts`: the address of a report can
  carry `party`, `from`, `to`, `as_of` and `period` (the party card's buttons use it, FR-7.65).
- `cells.ts` and `columns.ts`: a cell and a column of any report as the shared `ListGrid` wants
  them. The screen writes what the backend sent (money through `formatPaisa`, names through
  `displayName`); it adds up nothing.
- `components/`: `ReportFilterBar` (the boxes), `ReportResults` (the four states, the table, the
  totals row, the page buttons), `ReportSummary` and `ReportRange` (the lines above the table),
  `ReportPreview` (the print preview).
- `print/ReportPrintDocument.tsx`: the printed report on the shared print layout (firm header,
  filters, rows, totals row, amount in words, page footer). The in-app preview and the hidden print
  window (later) draw this same page.

## Rules the screen keeps

- A report shows one page at a time (25, 50 or 100 rows, the shared pager; Code Standards B31). The
  totals row is the backend's, over the whole filter, never a sum of the rows on screen.
- A filter change asks the backend once, 250 ms after the last key. A half-typed date is refused
  under its own box and the rows already on screen stay.
- Filters live in the page's state, above the grid, so a language switch loses nothing.
- A row opens its record (Enter): بکری, voucher, or the ledger of an account.

## Round 4 (plan 20, step F3): the other early reports, search and the party card

- The Sales (R2, R3, R4, R6, R7, R8), Collections (R20, R21, R22, R24, R26, R27) and Business
  (R28, R30) reports use the same one screen. Nothing was added to `ReportPage`: the catalogue lists
  them and the filters come from it.
- `columns.ts` holds `COLUMN_STEPS`: a report has more columns than a 1024 px window holds, and a
  table never scrolls sideways (NFR-USE-15), so the less used columns wait for the normal or the
  wide step (F22). The print has every column. Checked at 1024, 1366 and 1920 in both languages with
  no sideways scroll and no cut cell. A name or a code with a name wraps instead of being cut.
- Filter boxes (`components/ReportFilterBar.tsx`): a report with more than five boxes folds its
  record pickers behind "More filters" in a compact window; from the normal width every box shows.
  New boxes: paid or due (R38), and by month or by day (R28).
- Money cells use the grid type `figure` (120 px) and counts the type `count`; a phone is `short`.
- R28 names the month from Fluent (`report-month-1` ... `12`, `monthText`). R21, R22 and R8 name the
  rows the backend leaves with an empty name (no city, no collector, no اڈا, `emptyNameMessageId`).
  R30 shows a minus sign where the backend sends a negative amount.
- Party card buttons (FR-7.65): `PartyReportLinks` (in `AppShell`) gives the shared `PartyCard` a
  function that opens R13 or R14 for the account on the card (`open-report.ts`, `partyReportSearch`).
  The range is the whole history: an empty `from` is the first day of data. Change it in one place.
- Global search (FR-5.4): `app/layout/global-search-extras.tsx` adds the
  screens and reports (found by their name in either language, or a report by its number) to the
  backend's accounts, بکری and vouchers. `GlobalSearch.tsx` has a few lines marked "Run B".

## Round 7: R12, R29, R31, R32

- R12 (cash book), R29 (expenses), R31 (partner statement) and R32 (money lent) are the same one
  screen. The catalogue says what each takes: a new filter kind `partner` (`ReportFilters.partner_id`)
  and `party_required` meaning the partner for R31 (`canRun` in `filters.ts`). R29 has an "all partners"
  choice, R31 does not and says "pick a partner first" until one is chosen.
- The partner box is `ReportPartnerSelect` (the short list of partners, `usePartnerList`). R32's party
  box is the people who can borrow (control 0103, `ControlAccountPicker`, `partyBoxOf` returns `lent`).
- A new cell and column kind `message` (a Fluent ID with arguments the backend names): `cellText`
  works the arguments out (text, number, money, percent like `formatBps`, names through `displayName`,
  and a message inside a message) and the print writes the same sentence in the print language
  (`printMessageText`). R31 lines are such sentences, so a line reads the same in both languages and
  on paper (PRD FR-17.10).
- `scripts/copy-backend-fixtures.mjs` copies the backend's fixtures byte for byte; run it again when
  the backend changes a type or a fixture. `PENDING_REPORTS` (tests/helpers/reports-real.ts) names the
  reports the backend lists that have no screen or words here yet. It is empty now: all 32 reports
  of the catalogue have a screen, words and a test.
- Tests: `reports-screens-round7.test.tsx`, plus the contract and filter tests. Windows spec:
  `46-reports-month.e2e.mjs`.

## Round 8: R10, R15, R23, R25, R33, R34

- **R10 stock** has no fruit column yet (round 11). **R23** and **R25** have no mode, bank or cheque
  column; a cancelled voucher is listed with its status and left out of the money.
- **R15 vouchers** has the kind box (`ReportVoucherTypeSelect`, filter `voucher_type`). With no kind
  picked the totals row is empty and the backend sends `summary` lines, the saved money of each
  kind. They are drawn above the table (`ReportSummary`) and never added up here. With a kind picked
  there is one total and no summary.
- **R33 trip profit or loss** has the layout box (`ReportTripViewSelect`, filter `trip_view`): trip
  (the default), item, day, month or partner. A trip heading is a group row. The layout is sent every
  time and is not a filter to clear. The partner layout shows the share as a percent (`percentText`)
  and the money columns. A result can be negative: `result` and `net` are signed columns
  (`SIGNED_COLUMNS` in `columns.ts`). They draw as a balance, with the sign, the word (loss or
  profit, `report-result-*`) in the unit slot and red for a loss (`tone`, see `shared/grid`). A loss
  is never shown by colour alone.
- **R34 day summary** is a flat list of rows [date, label, count, amount]: one block for each day.
  A heading row (`report-r34-partner-shares`) comes before the partner rows. It has no totals row:
  `totalsFor` returns no row when every total cell is empty, and the print draws no `tfoot` then.
- A text cell that holds a date or a range ("0070 10-10-2026", the heading of a trip) keeps its
  digits in order in Urdu: `shared/grid/NumberRuns` puts each run in its own isolate, on screen and
  on paper.
- Tests: `reports-screens-round8.test.tsx`, `number-runs.test.tsx`, plus the contract and filter
  tests. Windows spec: `47-reports-round8.e2e.mjs`. Screenshot snippet: `shots-plan25.playwright.txt`.

## Remembered filters (round 9, PRD FR-7.45)

- Each report keeps the filters the Owner last used, under the screen name `report.<id>` (for example
  `report.r20`), through `shared/screen-state`. `remember.ts` says what is kept (never a
  چکتا buyer's key or any money) and reads it back, leaving out what can no longer be read. An address with
  filters in it (the party card's buttons, the dashboard's partner card) wins over what was kept.
  Clearing the filters forgets them. Tests: `remembered-filters.test.tsx`.

## R35, the party day sheet (round 11, plan 27, PRD FR-19.12, E2E-43)

- One report, two layouts, both on the generic screen. With no party it is the table of every party
  of the day: a group row for the buyers and one for the sellers (each with its own figures), a blank
  column for the collector's note (the wide step and the print), and under the table the shop's total
  اگراہی and the sellers' credit, debit and balance. The table has no pinned totals row (the backend
  sends all its totals empty, like R34): a row under both sections would read as the total of all of
  them. The buyers' total is in their group row and in the line under the table. With a party it is his slip: the lines of his day
  and, right under them, the footer lines in the order the backend sends.
- Enter on a party of the table opens his slip (a چکتا buyer with his key, so the slip is his and
  not the whole account's); "All parties" goes back with the day still typed. The day box is called
  "Day" and the line under the boxes says "Sheet for 10-10-2026" (not "Balances as of").
- The footer is under the lines, like the client's own slip, on screen (`ReportResults`) and in the
  print (`ReportPrintDocument`, `data.report === 'R35'`); every other report has its lines above the
  table. The words of the footer are backend message IDs; the glossary has the four terms the client's
  slip uses (تازہ بنام, پچھلا بقایا, ٹوٹل رقم, بقایا). A buyer's slip says "Receipt" (وصولی,
  `report-r35-received`), a seller's says "Payment" (ادائیگی, `report-r35-paid`).
- 17e, the client's own layouts (Umar 20-10-2026): a slip has no totals row, its total نگ is the first
  footer line, then the lines in the backend's order (buyer: total نگ, تازہ بنام, پچھلا بقایا, then
  موقع پر ادا, وصولی and the others only when the backend sends them, ٹوٹل رقم; seller: ends with
  `report-r35-balance`). The all-parties table prints its short code in its own column (never wrapped,
  `print-nowrap`) and the party as his name with tag and phone only (`Cell nameOnly`), so the code is
  not written twice. A چکتا buyer has his phone after his name in the dash form, English digits.
  The header names the day with the word "Day" (the backend sends `report-filter-day` for R35).
- Tests: `reports-screens-round11.test.tsx`, `reports-print-r35.test.tsx` (the print data of the table
  and both slips, in both languages, A4 and A5), the round 11 block of `reports-api-contract.test.ts`.
  Windows specs: `49-party-sheet-analytics-round11.e2e.mjs`, step 6 of
  `53-report-prints-round14.e2e.mjs`. Screenshots: `tests/e2e/shots-plan31.playwright.txt`.

## R36, the gardens report, and the garden rows of R34 (round 11, PRD 19.2 R36, FR-12.37)

- R36 is on the generic screen. Boxes: the days (the gardens made in them), the item, the partner, one
  garden (`GardenFilterSelect`) and the layout (`ReportGardenViewSelect`): by garden, 15 columns, or by
  partner, 7. The layout is sent only when it is by partner. `columns.ts` chooses the steps by layout
  (`GARDEN_LAYOUT_STEPS`, `GARDEN_PARTNER_LAYOUT_STEPS`): the print has every column. Enter on a garden
  opens its screen. The balance column carries the word "Profit" or "Loss" (red for a loss) only on the
  row of a CLOSED garden (FR-12.38, `CLOSED_ONLY_COLUMNS`, `signModeOf`, `isClosedGardenRow` in
  `columns.ts`). An open garden's running balance starts below zero by design, so it keeps only its
  sign, and the totals row has no word. The by-partner layout has no state cell, so it keeps signs only.
- R34 has two rows more for each day (what was paid into the gardens, what came in); they are
  information and are not added to the cash lines. Tests: the garden block of
  `reports-screens-round11.test.tsx` and of `reports-api-contract.test.ts`.

## R1, the sale book, and R5, the credit buyers' details (round 12, PRD 19.2 R1 and R5, FR-12.12)

> Since plan 80 (Q-R5-2, PRD v1.43) R5 is its own screen, ادھاری تفصیل (`pages/AdhariSheetPage.tsx`,
> route `/reports/adhari-sheet`, command `reports_adhari_sheet`, columns in `adhari-columns.ts`). It replaces the
> v1.41 اگراہی sheet: no search box, no parchi button, its print is only itself (`reports_adhari_sheet_print`).
> Its guide card shows the sheet's own columns and its one filter, the day (`catalog.ts`). The notes below about R5 on the generic screen are kept for the cell and the print
> code they describe (the assistant still reads the R5 report).

- Both were on the generic screen. R5 took the days and the usual party boxes. Its table writes each
  sale line the way the client's own print does, "(item qty . rate)" (`report-detail-sale-short`,
  `shortSale` in `cells.ts` and `columns.ts`), and has a numbered first column (`report-col-serial`).
  The print draws the same lines (`buyersList` in `ReportPrintDocument.tsx`).
- R1 is the lots of ONE بکری, so it cannot run without one: the new box kind `bikri` shows
  `ReportBikriBox` (the number typed, the backend's own `bikri_find`, the first hit highlighted, so a
  number and Enter takes it). `filters.ts` keeps it in `bikri` and `bikriText`, sends `bikri_id` (always
  in the wire, null when not picked) and `canRun` asks for it. Until one is picked the screen says
  `report-pick-bikri` and draws no rows.
- R1's print is the bill itself: once a بکری is picked the preview button gives way to the shared
  `PrintAction` of the sale book (its box, its F9, its languages and paper). R1 has its own column
  steps in `COLUMN_STEPS`: the lot's number charges stay behind the wider steps, and the print has all.
- R5 "Print all slips" (PRD 19.2 R5, retired in plan 76): the button next to the print preview opened `BuyerBillsPreview`
  (the same frame as the report preview, with the print language and the paper). It asks the backend's
  own command `reports_buyer_bills_print_data` (`reportsBuyerBillsPrintData`, hook
  `useBuyerBillsPrintData`) for every buyer of the filter, and `print/BuyerBillsPrintDocument.tsx` draws
  one `print-sheet` for each buyer (print.css starts each on a new page): the shared sheet header
  (`print/ReportSheetHeader.tsx`), who the slip is for, his lines "(item qty . rate)", his totals row and
  his total نگ. What all the slips come to is in the preview only (`data-slips-total`), not on a buyer's
  paper. The cells are the shared `print/PrintCell.tsx` that the report print uses too. Sending to the
  printer and saving as PDF wait for the report print job (plan 17e), like the report preview.
- The rate in the detail line is written plain, "2600", through the `plain` option of `formatPaisa`
  (`money(amount, true)` of the list context): the one place that skips the grouping, as on the client's
  own print. Tests: `reports-screens-round12.test.tsx`, the R1 and R5 blocks of
  `reports-api-contract.test.ts`, `money-format.test.ts`.

## R37, the fruit register, and the fruit parts of R10, R34 and R31 (round 13, PRD 16.7, 19.2 R37)

- R37 is on the generic screen. Its boxes are the days, "Partner or guests", the item and the garden.
  The partner box (`ReportPartnerSelect`, props `guests` and `guestsOnly`) is labelled
  `fruit-filter-for` and also offers the shop's guests: a partner OR the guests, never both. The
  choice is kept in `guestsOnly` (remembered like the other boxes) and sent as `guests_only: true`
  only when it is set and no partner is chosen (`filtersToWire`); the backend refuses both together.
  The columns are the date, the document (FRT-n), who it was for (a name, or the word guests), the
  seller of the lot, the item, the packing, the weight (a short figure, only for items sold by
  weight), the quantity, the rate, the value and where it came from; `COLUMN_STEPS.R37` keeps the
  first five at every step. Enter on a line opens the fruit screen (`/rokar/fruit`), which lists the
  entry (it has no page for one entry yet).
- R10 has a `fruit_taken` column between the write-offs and the balance (the backend works the
  balance out); R10 shows it from the normal step, and moved its document column to the wide step to
  make room. R34 has one row after the gardens' two (`report-r34-fruit-taken`: the count is نگ, the
  amount the value). R31 writes the garden and fruit lines with the partners module's own sentences
  (`partners-statement-*`): nothing in the screen changed for them.

## Prints on the shared layout, English digits, numbers in running text (round 14, 17e)

- Every report, analytics and R5 slips print draws the shared `PrintRoot`, `PrintHeader` and
  `PrintScreenFooter` (`shared/print`, never a header of its own). The preview asks the backend for
  its frame with `usePrintFrameOf(language, data)` (command `reports_print_header`, from the print's
  title and filters, in the language the print was asked for) and passes it to `ReportPrintDocument` or
  `BuyerBillsPrintDocument`. The firm, its contacts, the trade mark and the footer are the backend's.
- A table wider than its sheet is made to fit: a table of more than eight columns is set in the smaller
  size with tighter cells (`print-table-dense` in `reports.css`), the headings of figure columns may
  wrap, and `useFitToSheet` zooms what still runs past the sheet down to it (`print/fit.ts`, never
  below 0.55). Without it the analytics views of trips and partners (up to eighteen columns) were
  wider than an A4 page.
- Every number inside a line of words is in its own isolate in Inter (`<Num>`, `<Code>` or
  `number-run`): the grid text cells through `shared/grid/NumberRuns.tsx` (every number, not only
  dates), the counts, ranges and windows through `<num>` in the Fluent message and
  `elems={RUNNING_NUMBER}`, and in prints through `PrintCell.tsx`. The guard test
  `tests/unit/running-text-numbers.test.tsx` draws 14 screens and 8 prints in both languages and fails
  on any digit outside one (`tests/helpers/bare-digits.ts`; titles and tabs are names and are the only
  exception; the firm line of the shared header is checked too since Run A fixed it). The print digits are
  0-9 in both languages (the Urdu-digits setting stays off by default).

## The print job: printer and PDF (round 14, 17e)

- The two buttons of the print preview (`PrintPreviewFrame`, `usePrintJob`) are real. Print sends
  `reports_print_report` (or `analytics_print_view`, `to: 'printer'`) and Save as PDF sends the same
  with `to: 'pdf'`; the backend opens the hidden print window on the route `#/print?report=<id>` (or
  `analytics=<view>`, plus `language`, `paper`, `filters` as percent-encoded JSON, `slips=1` for the
  slips of R5 and the job number). That window draws `ReportPrintPage` (`print/ReportPrintPage.tsx`),
  which asks for the print data and the frame itself, applies the print's language and direction to
  the page root, and fires the ready event the backend waits for (or the failure event with the
  error). The preview and the hidden window draw the same `ReportPrintDocument`, so what is seen is
  what is printed. On a system that is neither Windows nor a Mac the backend answers
  `ERR_PRINT_WINDOWS_ONLY`, shown in words.
- Tests: `report-print-job.test.tsx` (the buttons and what they send), `report-print-window.test.tsx`
  (the hidden window, ready and failed). The real print dialog and the PDF are a hand check:
  Windows is LOCAL-ONLY in the Mac phase, and a native Mac dialog cannot be clicked by a test.

## Not built yet

- (Nothing open for the report area. Excel is built: the buttons are `shared/export`.)

## Older notes (plan 14)

- `api.ts` is the only file that knows the command shapes. Every command takes one `{ input }`.
- `hooks.ts`: `useBikriPrintData` (one document, never read again by itself), `usePrinters` (an
  empty list is an answer, not an error: only Windows knows its printers), `usePrintDocs`.
- Printing works on Windows and on a Mac (plan 69). On Windows the printer, the copies and the paper
  are chosen in the app. On a Mac Print and Save as PDF both open the system print window, from the
  same templates, and its PDF button saves a PDF; the printer choice is hidden there (a Mac has no
  printer list) and a short hint under the print choices says how to make a PDF. On any other
  system `reports_print` answers `ERR_PRINT_WINDOWS_ONLY` and the print box offers the in-app
  preview (`features/bikri/print/PrintPreview.tsx`), which draws the same documents.
- The hidden print window may call `reports_bikri_print_data` only (its capability allows no other
  command, NFR-SEC-10). `features/bikri/print/BikriPrintPage.tsx` is that window's route.

Plan 17e adds `reports_collection_print_data`, `reports_print_collection` and `reports_print_header`
(`reportsCollectionPrintData`, `reportsPrintCollection`, `reportsPrintHeader`; hooks
`useCollectionPrintData`, `usePrintCollection`, `usePrintFrame`). `reports_print_header` is the ONE
command every report print asks for its header and footer (title and facts in, `PrintFrame` out); the
layout is `shared/print` (`PrintRoot`, `PrintHeader`). The collection list template and its print box
are in `features/vouchers/print/`.

## The dead amount, R38 (plan 40, PRD FR-10.10)

`pages/DeadAmountPage.tsx` (route `/reports/dead-amount`, opened by the tile ڈوبی رقم) lists everyone moved
to the dead amount from `reports_dead_amount` (`reportsDeadAmount`, `useDeadAmount`), one page at a time
with the backend's totals over the whole filter. `dead-columns.ts` has its columns; the wide ones (type,
reason, corrections, last recovery) come with the wide layout step. Enter on a row opens his ledger;
"دوبارہ فعال کریں" asks for a reason through the shared dialogs. The dues reports R20, R24 and R32 have
`components/DeadMoveButton` ("ڈوبی رقم میں ڈالیں" for the row that has focus, found by `dead-row.ts`), and a
ledger of a person in the dead amount has `components/DeadHeading`. Print and Excel of R38 come with the
report engine once the backend adds `R38` to `ReportId`.

## The day slips and the day total sheet, R35 and R34 (plan 42, PRD v1.12, FR-19.12, R34)

- **A party's day slip is R35 with one party** (`filters.party`), the same `ReportPage` and
  `ReportPrintData` as every report. Its goods columns are item, packing, quantity, rate, amount; the
  row after an item that has more than one line has the kind `item_total` (bold, "Banana total"). Its
  labelled lines (goods value, commission, لاگا, today's total, paid today, left today, previous and new
  balance; for a seller the gross sale, each deduction and the net sale of the day) are the page's
  `summary`, in the backend's order. `isSlip` / `isSlipPage` tell a slip from the table of every party
  (its first column is `item`, not `code`).
- **On screen** `components/SlipSummary.tsx` draws the lines as a card beside the goods (below them at
  the compact step). **In print** `print/SlipLines.tsx` draws them under the goods, the figures in one
  column on the physical right edge with the side word (بنام, جمع) in a slot after a balance. A
  summary line the backend sent EMPTY (nothing paid yet) is a blank to write on (`print-write-line`,
  `slip-write-line`), never a zero. On the 80 mm roll the goods are two rows of text for each line
  (`print/SlipGoods.tsx`). The preview offers the roll only for a slip (`PrintPreviewFrame roll`).
- **Named entries** (plan 112): a line's `entries` are drawn by their kind and number (پیشگی 4). On
  `report-r35-other` they replace the line; on `report-r35-paid-today` they stand indented under it,
  except on the buyer parchi, which stays short (`SlipLines paidParts`). A line with `quiet` is a sale
  line on a day with no sale and is not drawn; such a day has no goods table. `slip-lines.ts` holds
  these rules and the seller's words, shared by the screen and the print. The slip is titled by the
  party's name (`named_title_id`).
- **R34 has `tables`**: the buyers' and the sellers' short table of each day. On screen
  `components/DayTables.tsx` draws them under the lines (the whole page scrolls, `ReportResults`). In
  print `print/daySheet.ts` cuts the lines after the sellers' lines of each day and puts the two tables
  there, before the cash lines; the two tables of a day get one zoom so they have one size on A5.
- Nothing here adds up or works out a side: every figure, balance and side comes from the backend.

## The guide card of a report (plan 75, PRD FR-19.14)

- Pointing at a report on the reports page, or moving to it with ↑ ↓ or Tab, opens a card beside it that
  says what the report holds: its name, ID and group; what it shows; what you can do (screen, print, PDF,
  Excel, and the special print of R1, R5 and R35); when to use it; its columns; its filters (and that an
  account must be chosen first, when the catalogue says so); and a button that opens it.
- `components/ReportCard.tsx` is the small card (name, line of help, the ID as a quiet badge). It wraps its
  link in the shared `HoverDetails` (`shared/ui/HoverDetails.tsx`), which does the opening, closing, side
  and Esc. `components/ReportGuideCard.tsx` is what the card holds.
- The columns are `column_title_ids` and the filters are `filters` of the catalogue entry, so the card
  never names a column or a filter the report does not have, and opening it needs no call to the backend.
  `catalog.ts` has the helpers: `detailIdOf` and `whenIdOf` (the words `report-rNN-detail` and
  `report-rNN-when`, both languages, for every report), `filterLabelIdsOf` (one word for each filter kind;
  a new kind stops the build until it has its words) and `specialPrintIdOf`.
- The first report has the focus when the page opens, set with `focusQuietly`, so no card opens until the
  user points at one or presses a key.

## Plan 76: the اگراہی sheet (R5), the buyer parchi, the overall sale print and the table prints

- **R5 is its own screen** (`pages/CollectionSheetPage.tsx`, route `/reports/collection-sheet`; `/reports/R5` and
  every link that names `R5` redirect to it). It is the day's compact list: one row for each buyer who owes or
  bought that day (code, name with tag, goods as "(item qty . rate)", previous due, today's bill, paid on the spot,
  total due), sorted by name, with the backend's totals and the dead amount listed apart. The day is in the
  address (`?date=`), the search goes to the backend, Enter opens the ledger (R13). Commands:
  `reports_collection_sheet` and `reports_collection_sheet_print_data` (`collection-hooks.ts`,
  `collection-columns.ts`). The old "Print All" of the generic screen is gone: the one slip for each buyer is the
  buyer parchi.
- **Table prints.** `TablePrintData` (the backend's header, columns, every row and totals in the print language)
  is drawn by the shared print layout: `print/table-print.ts` turns it into the `PrintTable` that
  `ReportPrintDocument` draws (extra totals rows included), and `components/TablePrintPreview.tsx` is the preview
  frame (language, paper, Print, Save as PDF, Excel). The buyer dues page, the commission page, the partner month
  statement and the R5 sheet use it (`TablePrintPreview` is exported from the module index).
- **Buyer parchi and overall sale print** (`print/DaySlipsDocument.tsx`, `components/DaySlipsPreview.tsx`): party
  slips from the R35 builders (`DaySlipsPrintData`). The parchi has the buyers only, several to an A4 page (two
  columns, dashed cut lines, never cut across a page, the firm's name on each slip, an empty line for the وصولی);
  the overall sale print has the one header, the sellers' slips and then the buyers' slips. They open from the sale
  book's second print box (Shift+F9: what to print, which lines) and from the R5 sheet (the parchi of the day).
- Print and Save as PDF go through job commands per kind (`reports_collection_sheet_print`,
  `reports_buyer_parchi_print`, `reports_sale_print`, `dashboard_buyer_dues_print`, `dashboard_commission_print`,
  `partners_statement_month_print`). The job commands are agreed with `backend` and may still be pending: until
  they exist the frame shows the backend's refusal. Tests: `collection-sheet-page.test.tsx`,
  `adhari-print.test.tsx`.

## Plan 76: Excel of the table pages

The اگراہی sheet (R5), the buyer dues, the commission month and a partner's month statement each have an Excel
button beside Print preview, and in the print preview (with the print language chosen there). One command,
`tables_export_excel`, writes every row of the filter from the same table as the print
(`api.ts: tablesExportExcel`, `table-excel.ts: useTableExcel`). The commission partner columns and the partner
statement follow the partner code. `TablePrintPreview` takes the exporter and shows its notices.

## Plan 100: the buyer parchi header

- White paper. At the top: the fruit picture on one side, the firm name with the owners and their phones in
  the middle, the munshi and his phone on the other side; under them the firm's phones, two to a line. Both
  sides are 23 mm, as wide as a phone number. At the A4 print width, 4 slips fit a page with up to 4 firm
  phones (checked in headless Chrome; the Mac WebKit and Windows prints are LOCAL-ONLY checks).
