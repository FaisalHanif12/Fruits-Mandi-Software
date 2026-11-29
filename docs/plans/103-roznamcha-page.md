# Plan 103: The روزنامچہ page (day book), rebuilt

Branch: fix/rokar-garden. PRD v1.62, FR-19.18. Also R11, FR-19.11, FR-19.13 and FR-20.5.

## 1. Goal

A dedicated, organised روزنامچہ page that does its job: the full day book of one day. It shows every entry in time order with its journal lines, the day's cash, the entries by type, and a balance check. It replaces the plain R11 report screen.

## 2. Umar's answers (29-11-2026)

- It shows one day at a time.
- Each entry is a block with its lines.
- The top shows the day's cash, the entries by type, and the balance check.
- It shows the latest version of each entry only, with a switch for old versions and reversals.

## 3. Lead decisions

- The new page has its own frontend route and module, `features/roznamcha`. The dashboard button "روزنامچہ" and the R11 card on the reports page both open it. The old R11 screen view is removed. R11's backend data (`reports::run` R11) stays unchanged, because the assistant reads it.
- Backend reads (one read each, page by page, B31):
  - `roznamcha_day(date, filters, show_history, page)` returns:
    - summary: cash start, cash in, cash out, cash end, Σ بنام, Σ جمع, and by_type rows with kind, count and total over the whole filter;
    - the day status: open or closed;
    - one page of entries. Each entry has its id, kind, number, time, party, lot names, narration, edited and cancelled marks, a link target, and lines (account code and name, dr, cr), plus its own total.
  - The money figures come from the posted journal through the same functions that روکڑ and R11 use. There is no new money maths.
  - Cash end equals the R12 closing for that date.
  - Without history, an entry and its reversal both drop out. An edited entry shows only its current posting. The totals with or without history are equal, because each removed pair nets to zero. A test proves this.
- The print uses the same data. The backup pack's روزنامچہ PDF switches to this print, so `mandi-backup` calls the new print data.
- No change to any amount or posting. golden_day passes with no figure changed.

## 4. Worked numbers (the worked day, 10-10-26)

- Start 50,000, cash in 22,800, cash out 14,316, end 58,484.
- Entries by type: بکری 2, وصولی 1, ادائیگی 1, خرچہ 2 (دکان 1, ذاتی 1).
- Σ بنام = Σ جمع ✓.
- بکری 1 block: total 36,564 = 36,564.

## 5. Contract (backend reports it in T1; the lead records it here)

Reported by backend-rz (T1, 29-11-2026):
- Commands:
  - `roznamcha_day(input: RoznamchaDayInput) -> RoznamchaDay`
  - `roznamcha_print_data(input: RoznamchaPrintInput) -> RoznamchaPrintData`
  - `roznamcha_print(input: PrintRoznamchaInput) -> PrintOutcome`. This is the shared print job, route `print=roznamcha`. The PDF name is `roznamcha-<YYYYMMDD>-<lang>.pdf`.
- Input:
  - `date?`
  - `filters?`: `entry_type?`, `party?` (`account_id`, `person_key?`), `number?`
  - `show_history`
  - `offset`, `limit` (0 means 100; the most is 1000)
- `RoznamchaDay` has these fields:
  - date, today, previous_date, next_date (null on today), day_state (open or closed);
  - total_count, offset, limit;
  - summary: cash_start, cash_in, cash_out and cash_end (all `_paisa`), entry_count, dr_total_paisa, cr_total_paisa, balanced, and by_type rows (entry_type, count, total_paisa, kinds);
  - entries. Each entry has entry_id, entry_type, kind, number, saved_at (UTC), status (live, reversed or reversal), is_cancelled, edited, refs, lots, narration, source, its lines (line_no, account, narration, dr_paisa, cr_paisa), dr_total_paisa and cr_total_paisa.
- Errors:
  - ERR_DATE_INVALID and ERR_DATE_IN_FUTURE, pointing at `date`
  - ERR_NOT_A_NUMBER, pointing at `filters.number`
  - ERR_NOT_FOUND, pointing at `filters.party.account_id`
  - ERR_OUT_OF_RANGE, pointing at `limit`
- What the figures mean:
  - Cash is for the whole day and is never filtered.
  - The entry count and the بنام and جمع totals follow every filter.
  - by_type ignores the type filter, so all the chips stay visible.
  - Totals count only the entries still in force, so they are the same with history on or off.
  - With history off, only a reversal pair dated on that same day is hidden. A month-close reversal of an older day stays visible.

Additions from backend-rz (T2, 29-11-2026):
- `RoznamchaDay` has two new fields:
  - `first_entry_date`: text, or null. The previous-day button stops at this date.
  - `party`: a RecordRef, or null. It is the account the list is filtered to. A چکتا buyer shows by his own names.
- `RoznamchaEntry.edited` is now an `EditStamp`, or null.
- `saved_at` stays in UTC. The screen turns it into Pakistan time with the shared formatter. Only the print data carries the time as Pakistan-time text.
- Excel: `tables_export_excel` takes `{kind:'roznamcha', date?, filters?, show_history, language, paper?}`. It is built from the same read as the print. It needs one new word ID, `print-roznamcha-col-time`, which frontend-rz adds.
- Excel columns: time, entry, code, account, narration, status, بنام, جمع. When history is on, two more columns hold the old versions and reversals (`print-roznamcha-col-old-debit` and `-credit`). The sheet has no block total rows. Adding up the بنام and جمع columns gives the day's totals exactly, with history on or off, and a test checks this.
- The cash in and out of the day now use the same SAME_DAY_PAIR rule as the history switch. A test covers a reversal dated on a different day.

Lead decisions on T1:
1. The backup pack makes no روزنامچہ PDF yet. Its PDF step is pending the Windows phase. So nothing switches now. The doc comments name `roznamcha_print_data` as the source, and a test builds this data from a read-only snapshot. The Windows step will use it.
2. The page is not behind the partner code. It shows the same journal lines as R11, and R11 is open. The code in FR-17.11 guards partner totals and summaries, not journal lines.

## 6. Tasks

| # | Task | Owner | Blocked by |
|---|---|---|---|
| T1 | Contract and gen:types | backend | plan 102 T1 |
| T2 | Read service, print data, backup pack switch, tests (the worked day, history on and off totals equal, paging, 1,000 entries in a day under NFR-SPD-24) | backend | T1 |
| T3 | New page: day navigation, summary cards, type chips, entry blocks, switch, search, four states, keyboard, ur and en at 1024, 1366 and 1920. Remove the old R11 screen route. Rewire the dashboard button and the reports card. | frontend | T1 |
| T4 | Print template (A4, compact, day blocks), wire up, screenshots | frontend | T2, T3 |

## 7. Acceptance checklist

- The worked day shows the Section 4 figures. Cash end equals R12 and the tile.
- With history off and on, the day totals are equal. Reversals show only when the switch is on.
- A click on a type filters the list to it. A click on a block header opens the entry.
- Print and PDF of the day work in ur and en. The backup pack PDF uses the new layout.
- The assistant's R11 golden questions still pass.

## 8. Backend hand-off (backend-rz, 29-11-2026)

**Checks passed:**
- fmt; clippy on core, reports, services, backup and app
- reports roznamcha: 7
- services roznamcha: 9
- golden_day: 176/176
- cash_kinds: 30
- assistant golden_questions: 27
- app ipc_auth 19, tauri_conf 9, sign-in-first 1, print_report 7
- gen:types and i18n:check

**Worked day:** start 50,000, in 22,800, out 14,316, end 58,484 (equal to R12). بکری 1 block 36,564 = 36,564. Day 81,480 = 81,480.

**Money review:** done before and after the build. The re-check after the Excel change found no problems.

**Speed:** 1,000 entries in a day load in 15 to 40 ms for the first page (debug build). This was not measured on 10 years of data. Opening cash for a very old day reads the cash book from that day on, so robustness should time it at the gate.

**Behaviour:**
- With history off, only pairs reversed on the same day are hidden. The totals never change with the switch.
- The edit mark shows only on the latest version. An old version of a بکری shows no lot names.
- The Excel sheet has no block total rows. Old-version lines get their own two columns.
- The backup pack still makes no روزنامچہ PDF. That comes in the Windows phase.

**Commit with it:** the three `backend/app/permissions/autogenerated/roznamcha_*.toml` files.

## 9. Frontend hand-off (frontend-rz, 29-11-2026)

**What is built:**
- The page shows one day at a time. It covers the summary, chips, search, history switch, paging, entry blocks, Pakistan time, F9 print preview, the hidden print window and Excel.
- The dashboard button and the R11 card open it. The route /reports/R11 redirects here.

**Checks:**
- eslint, stylelint, prettier and i18n:check pass. `tsc -p tsconfig.json` has no errors.
- Its own 7 test files pass: 534 of 534.
- The worked day shows 50,000 / 22,800 / 14,316 / 58,484, the بکری 1 block 36,564, and the day 81,480 = 81,480.

**Screenshots** of every state in ur and en at 1024, 1366 and 1920, plus WebKit at 1024, are in `frontend/tests/e2e/output/screenshots/plan103/`.

**Decisions:**
- In print, each entry stays whole on a page.
- An old R11 link with a date range opens the last day of the range [A].

**Polish asked:** fixed amount columns, so the figures sit nearer the account names.

**Still to do:**
- Urdu review of the new words (NFR-URD-4).
- LOCAL-ONLY: check on Windows WebView2.

## 10. Signed-in IPC test (29-11-2026)

`backend/app/tests/roznamcha_ipc.rs` passes 1 of 1, with clippy and fmt clean. It signs in and calls `roznamcha_day`, the print data and the Excel export for the worked day, using the exact inputs the screen sends. It checks 50,000 / 22,800 / 14,316 / 58,484 and the ERR_DATE_IN_FUTURE refusal. `roznamcha_print` is tested only up to its refusal, because there is no print window in tests. This file goes in the plan 103 commit.
