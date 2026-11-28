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
