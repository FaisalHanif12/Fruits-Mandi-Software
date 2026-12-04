# Plan 111: Umar's review of 04-12-2026 (eight points)

## 1. Goal

Umar tested the app on 03 and 04-12-2026 and found eight problems. This plan fixes all eight, each in its own work copy so they run in parallel, without changing any golden expected number and without any regression.

## 2. Requirements

| # | Point | PRD / NFR | Owner |
|---|---|---|---|
| I1 | کل مالیت counts the garden accounts | FR-9.10 | backend |
| I2 | One page for gardens and market trips | FR-9.1, 12.10, 12.11, FR-19.11 | backend + frontend |
| I3 | A clean cloud backup page; backup now uploads at once | FR-20.3, FR-20.8, NFR-BAK-10, NFR-BAK-11 | backend + frontend |
| I4 | Assistant: "total gurahi" and "tum kon ho" | FR-7.90, FR-7.79, FR-7.76 | backend + frontend (text) |
| I5 | بکری: the trip or garden card goes under the sale lines | FR-12.52 | frontend |
| I6 | Trip form: no "کس کو بھیجا", no "کس سے خریدا" | 12.10 | frontend |
| I7 | Partner statement: one trip line shown twice | FR-17.10, FR-17.12 | backend |
| I8 | Pages on the gardens and trips lists | FR-19.11 | backend + frontend (with I2) |

All golden tests (Code Standards 9.2) must still pass unchanged.

## 3. Decisions (lead, from Umar's words of 04-12-2026)

**I1. Garden accounts leave کل مالیت.** A garden account (control 0306) holds the garden partners' own money until the garden closes, when it goes to their 0604 accounts, which are capital. It is not money the shop must give to anyone, and a بنام balance is not money anyone owes the shop. So both rows go: "باغ کی وہ رقم جو بندش پر دینی ہے" (garden plus) and the garden minus row. The page note says the net = the books' equity plus the open gardens' balances. [A, symmetry: Umar named only the give side.] The باغات tile and the partner totals are unchanged.

Worked numbers (Umar's data, 03-12-2026): give was 323,840 + 47,400 + 99,600 = 470,840. After: 323,840 + 47,400 = 371,240. The net rises by exactly 99,600.

**I2 and I8. One page "باغات اور مارکیٹ سفر" (Gardens and Market Trips).**
- The dashboard tiles باغات and مارکیٹ سفر both open it, with the kind filter set to that kind.
- One row per garden and per trip: kind, code, name or market, date, status (کھلا / بند), and its profit or loss with the side word (منافع / نقصان). Garden: open = running balance (FR-12.37), closed = closing result. Trip: result (FR-12.27). Also the commission on its goods.
- Filters at the top: kind (سب, باغ, مارکیٹ سفر), status (سب, کھلا, بند), search (code, name, market), date range.
- Under the table: the totals from the backend over the whole filter: gardens' profit or loss, trips' profit or loss, and both together.
- A click or Enter on a row opens that garden's or trip's own page (the existing detail pages).
- **Pages (Umar asked us to choose):** 30 rows a page, newest first, with previous and next buttons and "page x of y". Rows inside a page stay under their month heading. Reason: a shop starts one or two trips or gardens a month, so a month window would often show one row or none. The date filter still shows one month when wanted.
- The same 30-row pages, with month headings and backend totals, go on the existing باغات and مارکیٹ سفر list pages (I8).

**I3. The backup page shows what the Owner needs, calmly.**
- "بیک اپ ابھی لیں" makes the day's copy and uploads it to the cloud at once (not queued), showing progress, then ✓ with the time. Offline: a single plain line that it will upload when the internet is back.
- Removed from the page: the amber restore-test banner (the monthly reminder moves to the attention bell only, NFR-BAK-11), the grey "بیک اپ یا بحالی چل رہی ہے" line while nothing is running, the "readable pack not built yet" note, and the USB status card when USB is off. No warning colour unless a copy really failed.
- Kept: the key card, the cloud status card (last uploaded copy, day, time, ✓), the copies list with the cloud tab first, restore and restore test buttons.

**I4. Assistant.**
- "total gurahi kitni hai", "kul gurahi", "total ugrahi", "ٹوٹل اگراہی" and their spellings answer the کل اگراہی tile (buyers + sellers + dead amount + money lent), checked as FR-7.76, never the buyers' dues alone. "gurahi", "garahi", "grahi" join the lexicon spellings of اگراہی.
- "tum kon ho", "aap kaun ho", "who are you", "تم کون ہو" and their forms get a fixed answer, no model call, not counted: "میں عدنان اسسٹنٹ ہوں۔ میں اس دکان کے تمام کھاتوں اور حسابات سے متعلق آپ کے ہر سوال کا جواب دے سکتا ہوں۔" / "I am Adnan Assistant. I can answer any question about this shop's ledgers and accounts." Message id `assistant-identity-answer` (both files). No change to the D6 prompt files.
- Every existing assistant test passes. Speed unchanged.

**I5.** On بکری بک the summary card of a trip or garden lot (partners, commission, cost, trade profit) is shown under the sale lines grid, never between the lots and the sale lines.

**I6.** The trip form asks only the market (منڈی) for where the goods were bought. "کس کو بھیجا" (sent person) goes from the new trip form and the trip header edit; "کس سے خریدا" (supplier) goes from the purchase lines. The database columns stay, written as null, and old values are still shown read-only on old trips and purchases.

**I7.** On a day where a trip's sale line and its closing note carry the same figures (the trip closed with that sale), the statement shows one line: the sale line with its amount, marked "(سفر بند)". The closing note is shown as its own line only when its figures differ from the day's sale lines. Same rule on screen, in the month card and in the statement print. The running کل رقم does not change.

## 4. Worked numbers

- I1: above.
- I7 (Umar's data, عدنان, 03-12-2026): lines before: −125,000; 2,840; 21,620 (trip 0070 sale, result 14,740, his 7,370); −37,500; note (0070 closed, same figures). After: −125,000; 2,840; 21,620 "(سفر بند)"; −37,500. Day net −138,040 and کل رقم 664,305 unchanged.

## 5. Contract

- I2/I8: a new read command `ventures_list` (backend designs it in T1 and writes the exact types here; frontend builds against it). Input: kind (all, garden, trip), status (all, open, closed), text, from and to dates, page (1-based), limit 30. Output: rows (kind, id, code, name_ur, name_en, market, entry_date, status, result_paisa signed, commission_paisa), total_rows, page_count, totals (gardens_result_paisa, trips_result_paisa, all_result_paisa, commission_paisa). Money as numbers in paisa. Read-only.
- I3: `backup_now` keeps its name; its result says whether the cloud upload finished, waits for the internet, or failed with a reason code. Backend writes the exact change here.
- I4: no command change; one new answer kind or reuse of an existing fixed answer, decided by backend, with the Fluent id above.

## 6. Tasks

| # | Task | Owner | Work copy |
|---|---|---|---|
| T1 | I1 | backend-1 | p111-worth |
| T2 | I2 + I8 backend | backend-2 | p111-ventures |
| T3 | I2 + I8 frontend, and I6 | frontend-2 | p111-ventures |
| T4 | I3 backend | backend-3 | p111-backup |
| T5 | I3 frontend | frontend-3 | p111-backup |
| T6 | I4 backend | backend-4 | p111-assistant |
| T7 | I4 text | frontend-4 | p111-assistant |
| T8 | I7 | backend-5 | p111-partner |
| T9 | I5 | frontend-5 | p111-bikri |
| T10 | Merge, full checks, PRD update, commit, push | lead | main folder |

## 7. Acceptance checklist

- [ ] I1: کل مالیت has no garden row; tile and page agree; net = equity + open gardens' balances; test.
- [ ] I2: the page lists both kinds with status and result; filters; totals from the backend; rows open the detail; both tiles open it; 30-row pages; both languages.
- [ ] I3: backup now uploads at once and shows ✓; no amber banner on a healthy page; restore test still works; reminder in the bell.
- [ ] I4: "total gurahi kitni hai" = کل اگراہی tile; "tum kon ho" = the identity answer, not counted; all assistant tests pass.
- [ ] I5: the venture card is under the sale lines.
- [ ] I6: no sent-person or supplier input; old values still shown.
- [ ] I7: one line for a trip closed by its sale; totals unchanged; test.
- [ ] I8: 30-row pages with previous and next on gardens and trips lists.
- [ ] `pnpm lint`, `pnpm typecheck`, `pnpm test`, `pnpm i18n:check`, golden tests all green after the merge.

## 8. Out of scope

Reviewer and robustness gate (only when Umar says continue). Windows checks.

## 9. Open questions for Umar

- I1: the garden minus row also leaves کل مالیت (symmetry). Confirm.
- I8: 30 rows a page was chosen over a month window. Confirm.

## 10. Decisions during the build

- I3 (backend-backup-2, 04-12-2026): root cause: the manual copy did upload at once, but stayed in the queue while sending, so the page said "waiting for internet". A new "uploading" state and a clear backup_now outcome fix it. The NFR-BAK-11 reminder is a new attention kind `restore_test_due`. The lead allowed one mechanical match arm in the robustness-owned file backend/crates/assistant/tests/robustness_year/oracle.rs, because the robustness teammate is not active in this run.
- I7 (04-12-2026): the closing note folds into the sale line only when one single sale line carries exactly the trip's closing figures. With two or more sale lines that day the note stays, as the trip total.
- I2 contract (backend-ventures, T1, agreed with frontend-ventures): `ventures_list(VenturesListInput)` → `VenturesList`.
  - Input: kind (all | garden | trip), status (all | open | closed), text or null (code, name, market), from or null, to or null, page (1-based, 0 = 1), limit (0 = 30; above 100 = ERR_OUT_OF_RANGE).
  - Output: rows `VentureListRow` {kind, id, code, name_ur, name_en, market or null, entry_date, status (open | closed), result_paisa (signed), commission_paisa}; total_rows; page_count; page; totals `VenturesListTotals` {gardens_result_paisa, trips_result_paisa, all_result_paisa, commission_paisa} over the whole filter; months `MonthSubtotal[]` {month, count, result_paisa, commission_paisa} over the whole filter, for the month headings. Newest first (entry_date desc, id desc).
- I8: gardens_list and trips_list already page (offset, limit, total_count, whole-filter totals) at 30 rows; no backend change. The frontend makes the pager always visible with previous and next.
- I2 (04-12-2026): the tiles preset only the kind; status stays سب, as Umar asked for every garden and trip with its status. So the page total is not the tile figure (FR-9.11 replaces the FR-9.1 tile-equals-page rule for this page). Trip نگ and cost left stay on the Market Trips list.
- Follow-up (not this run): print, PDF and Excel of the gardens and trips page (FR-19.10).
- Follow-up (found by frontend-ventures, already in the main folder before plan 111): the single trip page scrolls sideways at 1024 and 1366 wide (NFR-USE-15).
- Follow-up: at 1024x600 in Urdu the round assistant button covers the Last page button on the gardens and trips page until you scroll.
