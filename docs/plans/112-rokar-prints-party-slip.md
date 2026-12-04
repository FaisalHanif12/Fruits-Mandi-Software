# Plan 112: روکڑ list prints and clear party day slips (Umar, 05-12-2026)

## 1. Goal

Two print fixes Umar asked for after testing on 05-12-2026.

- **P1. Print on every روکڑ list.** وصولی, ادائیگی and پیشگی already print one selected entry. Keep that. The same Print button also prints the whole list: the 30-day window on screen (for example this month's وصولی) or a date range the user picks. خرچہ, ادھار رقم, الگ کھاتہ and جنرل have no Print button today; they get the same one.
- **P2. Party day slip names each entry.** The day slip printed from پارٹی کھاتے (R35, FR-19.12) shows a پیشگی of 200,000 as "دیگر اندراج" and "آج کا ادھار". Each entry of the day must print under its own name (پیشگی 4, ادائیگی 2, وصولی 3, نقد ادھار, جنرل ...), with the same words the بکری prints already use. The English seller slip runs off the page; the side words and labels must be short enough to stay inside it.

## 2. Requirements

| # | Point | PRD / NFR |
|---|---|---|
| P1 | Print a list: the window, a date range, or one selected entry | FR-19.10, FR-19.11, FR-19.3, FR-19.13 |
| P2 | Day slip: named entries, the same words as the بکری prints, fits the page | FR-19.12, FR-19.15, FR-12.43, FR-12.47, FR-19.13 |

No golden number changes. No money is worked out on screen; every figure comes from the backend (CLAUDE.md rule 1).

## 3. Decisions (lead)

- P1: the Print button opens a small box: "منتخب اندراج" (only when a row is selected; the existing print, unchanged), "اس فہرست کے سب اندراج" (the window and filters on screen, default when nothing is selected), and "تاریخیں چنیں" (from and to). The list print holds every row of that period from the backend, with the totals over the whole filter (B31, F34), and the header names the list, the dates and any party filter (FR-19.10).
- P2: in the day slip, "دیگر اندراج" is replaced by one line per entry of that day, named by its kind and number, with its side word. A day with no sale shows no empty goods table and no zero goods lines. The line "آج کا ادھار" (today's bill less cash paid today) is renamed "آج کا باقی" / "Left Today" (Umar, 05-12-2026, the FR-19.12 word); the buyer parchi, built from the same lines, follows. R5 keeps its "آج کا ادھار" column. The slip title names the party ("<name> کی روزانہ پرچی", FR-19.12). English side words are short ("You owe" / "Owed to you" style) and every value stays inside the page at A4.

## 4. Tasks

| # | Task | Owner |
|---|---|---|
| T1 | R35 day slip data: one named line per non-sale entry of the day (kind, number, amount, side); any list print data the روکڑ lists need | backend |
| T2 | P1 screens: Print box and list print on وصولی, ادائیگی, پیشگی, خرچہ, ادھار رقم, الگ کھاتہ, جنرل | frontend (rokar) |
| T3 | P2 slip template and words, fit inside the page, both languages | frontend (slip) |
| T4 | Checks, commit, push | lead |

## 5. Acceptance

- [ ] Each of the seven روکڑ lists prints: one selected entry (as before), the 30-day window, a chosen date range. Totals from the backend.
- [ ] The day slip of a پیشگی-only day reads "پیشگی 4 ... 200,000" with its side, not "دیگر اندراج"; same for ادائیگی, وصولی, نقد ادھار, جنرل.
- [ ] The day slip of a sale day uses the بکری slip's words.
- [ ] English seller slip stays inside the page at A4. Urdu and English both checked.
- [ ] typecheck, lint, related tests, i18n:check; golden tests unchanged.

## 6. Out of scope

Reviewer and robustness gate (only when Umar says continue).

## 7. Contract (backend-p112, 05-12-2026)

- P2: `ReportSummaryLine` and `ReportPrintSummaryLine` gain optional `entries[]` {type_id, number, cell} and optional `quiet`.
  - On `report-r35-other`, the entries are drawn instead of the line.
  - On `report-r35-paid-today`, they are drawn under it.
  - `quiet` lines (sale lines of a day with no sale) are not drawn.
  - No figure, id or order changes.
- P1: new read-only commands `vouchers_list_print_data`, `vouchers_print_list`, `partner_takes_print_data` and `partner_takes_print`.
  - Inputs: `VouchersListPrintInput` and `PartnerTakesPrintInput` {list, language, paper}; `PrintVouchersListInput` and `PrintPartnerTakesInput` {sheet, to, copies}.
  - New print window kinds: `vouchers-list` and `partner-takes`.
  - They return every row of the window or date range, with totals over the whole filter (B31).
- Single-entry slip (lead decision): the voucher slip prints every saved voucher kind, so "منتخب اندراج" works on all seven tabs.
- No schema change, no new money maths.

## 8. Decisions during the build and follow-ups

- The voucher screen's top Print button and F9 work as before. F9 on the other lists opens the new box.
- On the buyer parchi, the parts of "paid" are not listed, so 4 slips still fit one page (FR-19.15). The day slip and seller bill list them.
- On the seller slip, the cash given with the lots, listed under نقد ادائیگی, reads "بکری کے ساتھ نقد" / "Cash with the Sale".
- A سرمایہ entry prints no single-entry slip, because it belongs to the partner section.
- Follow-up: on the shop expense list sheet, the second total row should read "کھاتوں کی ادائیگی (خرچہ نہیں)".
- Follow-up: at 1024x600 the "تاریخیں چنیں" box needs a short scroll to reach Print.
- Follow-up (from before this plan): 30 cases of running-text-numbers.test.tsx fail on the clock time in features/backup/components/CloudStateText.tsx (plan 104).
