# Plan 101: R5 as one list, payable khatas paid from خرچہ

Branch: fix/rokar-garden (same run as plan 100). PRD v1.62.

## 1. Goal

Two fixes from Umar (29-11-2026).
1. ادھاری تفصیل (R5) is one list. It has no heading row and no subtotal row.
2. The munshi can pay کرایہ کھاتہ, مزدوری کھاتہ, منشیانہ کھاتہ and کرایہ سٹور کھاتہ from the خرچہ screen. The khata then goes down everywhere: in the khata itself, the bell, کل مالیت and روکڑ.

## 2. Umar's answers (29-11-2026)

- R5 order: today's buyers first, then the others. Each group is sorted by Urdu name.
- Khata payment: the four khatas appear in the خرچہ مد list of دکان خرچہ.
- His two old entries (دکان خرچہ 2 and 3, 10,000 each, head کرعیہ, 26-11-2026): he will cancel them and enter them again himself. Nothing is built for them.
- A payment above what the khata owes: an amber warning, and the save is still allowed.

## 3. Requirements

- R5 (v1.62 text): one list with today's buyers first, then the buyers who did not buy today, each group by Urdu name. For a buyer who did not buy, آج کا مال, آج کا بل and آج کا ادھار show "-", followed by his پچھلا بقایا and کل ادھار. Only the final total row "کل ادھار، سب گاہک" stays. Remove the row "آج کے گاہک" and the heading "دوسرے گاہک جنہوں نے آج نہیں خریدا". Totals do not change.
- FR-16.15, FR-14.2: under دکان خرچہ, the خرچہ مد list shows the expense heads first, then the four payable khatas (02010001 to 02010004). Each khata shows what it owes and the mark ادائیگی.
  - Choosing a khata saves an **ادائیگی voucher** (type payment) on that account: the khata بنام and روکڑ جمع. It gets the ادائیگی number series, has no partner share rows, and is not in آج کا خرچہ, the kharch page, R29 or view M.
  - The live preview under the form says that no partner is affected and shows what the khata owes before and after the payment.
  - If the amount is more than the khata owes, an amber warning shows and the save is still allowed (FR-15.7 style).
  - The FR-6.7 cash-below-zero confirm applies.
  - The دکان خرچہ list on the خرچہ screen also shows these payments, marked ادائیگی. Edit and cancel work as for an ادائیگی (FR-15.3, FR-7.93).
- No golden number changes.

## 4. Worked numbers

کرایہ کھاتہ owes 31,000 (Umar's data). Two payments of 10,000 from the خرچہ screen:
- کرایہ کھاتہ goes 31,000 → 21,000 → 11,000.
- روکڑ goes down by 20,000.
- The bell's کرایہ کھاتہ line drops to 11,000.
- The give side of کل مالیت drops by 20,000. The have side also drops by 20,000 (روکڑ), so the net does not change.
- No partner's کل رقم or profit changes.

## 5. Contract (backend proposes in T1; the lead records it here)

Recorded from backend's T1 report (29-11-2026). gen:types was clean.

**R5**
- `AdhariSheet.rows` is one list, page by page: today's buyers first, then the others who owe. Each group is in Urdu order.
- Each `AdhariSheetRow` has a new `bought_today` flag.
- `bill_paisa` and `today_credit_paisa` are null for a buyer who did not buy today. Print and Excel show "-".
- Removed from the type: `totals`, `others`, `others_count`, `other_rows` and `AdhariOtherRow`. What stays: `all_totals`, plus the dead-amount and credit extra rows.
- No figure changes. The assistant's R5 (`sales::run_r5`) is a different function and does not change.

**Khata payment**
- New read `vouchers_payable_khatas({text})` returns rows of `{account_id, code, name_ur, name_en, owes: Balance}`, from control 0201.
- Saving uses the existing `vouchers_preview` and `vouchers_save_payment` on that account. That path already accepts payable accounts and writes no partner rows and no matching.
- The preview sets `payable_open` = max(owes, 0). In an edit, the old payment is taken back first.
- An amount above `payable_open` gives the warning `ERR_PAYMENT_ABOVE_PAYABLE`, and the save is still allowed. There is no پیشگی note.

**The دکان خرچہ list**
- `vouchers_list` takes a new input `khata_payments`. With it, the shop expense list also shows payments on control 0201, and `row.voucher_type` tells the two kinds apart.
- `total_paisa` stays shop expense only. A new total, `totals.khata_payments_paisa`, holds the payments.

**Edit and cancel**
- A khata payment is edited and cancelled as an ادائیگی.
- An entry cannot change its type, so a khata payment cannot become a shop expense, or the other way round. The screen says "cancel and enter again".

The money pre-review found no golden figure change.

- Either the expense head picker command returns the four khatas too, marked with a kind and with their balance, or a separate read does this. The backend chooses and reports.
- Saving: the screen calls the existing ادائیگی save with the khata account, or a thin wrapper. It must be one service function and one transaction.
- The list of دکان خرچہ entries includes these payments with a kind field.
- R5 data: the rows come from the backend already in the final order, with a flag `bought_today`. Today's columns are empty for a buyer who did not buy today.

## 6. Tasks

| # | Task | Owner | Blocked by |
|---|---|---|---|
| T1 | Contract: picker read, list kind, R5 row order and flag; gen:types | backend | backend's plan 100 hand-off |
| T2 | Backend logic and tests (khata payment via the خرچہ screen, R5 order) | backend | T1 |
| T3 | Screens: khata items in the خرچہ مد picker, preview, warning, list mark; R5 print and screen as one list with dashes; ur and en words | frontend | T1 |
| T4 | Wire up and check against Umar's numbers | frontend | T2, T3 |
| T5 | Alignment fix and sweep (Section 9) | frontend | |
| T6 | Pakistan time everywhere (Section 10) | frontend | |

## 7. Acceptance checklist

- R5 for 24-11-2026 on Umar's data shows انس, مانی, then ہارون with "-" in the three today columns. There is no extra row. The totals are 77,620 / 77,620 / 523,950 / 601,570.
- A khata payment of 10,000 from the خرچہ screen lowers کرایہ کھاتہ by 10,000 in R13, the bell, کل مالیت and the دینا part of the tile. روکڑ goes down by 10,000. There are no partner share rows. آج کا خرچہ is unchanged.
- An overpayment shows the warning and still saves.
- golden_day passes with no expected number changed.

## 8. Out of scope

The old entries 2 and 3 (Umar fixes them). A note that suggests a khata when a head name looks like کرایہ.

## 9. Alignment fix (Umar, 29-11-2026)

Umar's screenshots show two problems.
1. On the کل مالیت page, the long Urdu label "باغ کی وہ رقم جو بندش پر دینی ہے" runs onto two lines and its top is cut off by the row.
2. On the کل مالیت tile, the small line reads "لینا2,096,530، دینا489,840". There is no space between each word and its number, so the line looks jumbled.

The fix (NFR-URD-10, NFR-URD-11, NFR-USE-19, F25):
- Table rows grow with their text. Nastaliq line height is at least 1.8, and no cell clips or hides text. This is fixed once in the shared table and grid, not on each page.
- Every word-and-number pair has a clear gap, and each number is wrapped in `<Num>`. Two pairs on one line have a visible separator between them, or each pair goes on its own line.
- Sweep: check every page that has tables or tiles in both languages, at 1024, 1366 and 1920 wide: the dashboard and all tile pages, reports, analytics, روکڑ, the party pages, partners, gardens, trips and the bell. Fix any clipped text or number with no gap. Report each page checked, with a screenshot.

## 10. Pakistan time everywhere (Umar, 29-11-2026)

The audit detail shows "28-11-2026 00:36:12". That is the stored UTC time, shown as it is stored. Every time the app shows must be Pakistan time: Asia/Karachi, UTC+5, with no daylight saving. This must hold whatever time zone the computer is set to (Code Standards G9).

- One shared formatter in `shared/format/dates.ts` turns a UTC time from the backend into Pakistan time. It also reads a time sent without "Z" as UTC. Every time shown goes through it.
- Sweep these places: the audit list and detail, edit stamps and history (FR-7.71), the backup list and the status bar time, the question log, the day close and reopen times, پچھلی بکری times, the روزنامچہ times, and print headers.
- Audit detail extra (follow-up 3 of plan 100): show its dates as DD-MM-YYYY. Show its field names as words where the backend gives a label. The lead logs any field without a label as a backend follow-up.
- Add a test with the computer zone set to UTC: the time 2026-11-28T00:36:12Z shows as 28-11-2026 05:36.

## 11. Backend hand-off (T2, 29-11-2026)

**Checks:**
- fmt passes. Clippy on core, domain, db, reports, services, assistant and app passes.
- Targeted tests (core, db, reports, plus 20 services targets): 1,293 passed, 0 failed.
- golden_day: 176/176, with no expected number changed.
- app: 184 passed and 1 failed. The failure is the robustness_security table, which is missing the plan 103 commands. backend-rz is fixing it.

**Section 4 is now a test:**
- کرایہ کھاتہ goes 31,000 → 21,000 → 11,000, and روکڑ goes down by 20,000.
- The bell shows 11,000.
- In کل مالیت, the have and give sides each drop by 20,000, so the net does not change.
- Partners, partner share rows, آج کا خرچہ, R29 and view M do not change.

**Other changes:**
- Some test fixtures were rewritten for the new R5 layout. The figures in them are the same.

**Money review:** done before and after. Nothing needs fixing, and no golden figure changed.
