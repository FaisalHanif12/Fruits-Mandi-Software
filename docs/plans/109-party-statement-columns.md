# Plan 109: party statement shows qty . rate, commission and لاگا, so each total is justified

Umar, 01-12-2026: in پارٹی کھاتے, a buyer's statement print shows "آم 20" and 21,360, with nothing to show how 21,360 was made. "Show the rate of the goods in the تفصیل along with quantity, with the dot as the divider (quantity . price), then the total commission or لاگا, so the total is justified. For the seller too: quantity, rate, commission and other deductions, then the total. By default print only the lines on the page (the 30-day window); for more, set از and تا."

## 1. Worked numbers (مانی, from Umar's print)

| بکری | تفصیل | مال کی رقم | کمیشن | لاگا | بنام |
|---|---|---|---|---|---|
| 1 | آم 20 . 1,000 | 20,000 | 1,200 | 160 | 21,360 |
| 2 | کیلا 40 . 400 | 16,000 | 960 | 320 | 17,280 |
| 3 | مالٹا 30 . 2,000 | 60,000 | 3,600 | 240 | 63,840 |
| 4 | آم 10 . 3,000 | 30,000 | 1,800 | 80 | 31,880 |

Each row: مال کی رقم + کمیشن + لاگا = بنام. Opening 30,000; ادائیگی 2 (نقد ادھار) 50,000 بنام; paid on the spot 21,360 جمع (بکری 1); closing 193,000 بنام. Same totals as today.

## 2. What changes

**Buyer statement** (print, and the screen statement of FR-12.47 / FR-19.8):
- تفصیل: each item of the بکری as "item qty . rate" (the R5 style, "(آم 20 . 1,000)"), several items on their own short lines inside the same row.
- New columns: مال کی رقم (goods value), کمیشن (buyer commission), لاگا. Then بنام, جمع (paid on the spot and وصولی), بقایا as today.
- A row that is not a sale (opening, وصولی, ادائیگی / نقد ادھار) leaves the three new columns empty.
- Totals row: مال کی رقم, کمیشن, لاگا, بنام, جمع, closing بقایا.

**Seller statement**:
- تفصیل: each lot "item qty . rate" (seller rate).
- New columns: خام بکری, کمیشن (seller commission), کٹوتی (all other deductions together: کرایہ, مزدوری, منشیانہ, فون, کرایہ سٹور; نقد shows in بنام as paid), then جمع (his credit, C8), بنام, بقایا. Each sale row: خام بکری − کمیشن − کٹوتی = جمع.

**Print window**: the print, by default, holds exactly the rows of the window shown (the 30-day window, or the از / تا range chosen). For more rows the Owner sets از and تا. The print header shows the period (it does today).

**Rules**: every figure comes from the backend (stored line values, R13 / R35 functions); the frontend adds nothing (CLAUDE.md rule 1). Numbers centred in their columns (NFR-USE-19), digits 0-9, both languages, compact (FR-12.47), A4 fits.

**Item lines always print** (Umar, 01-12-2026): the "with items" choice of FR-12.47 (off by default) goes; every sale row shows its goods as "item qty . rate". The input field stays and is ignored.

**Contract** (agreed by `statement` and `backend`): `StatementRowsRow` gains `goods: Vec<StatementGoodsLine{item, grade?, qty, rate_paisa, weight_grams?}>`, `goods_paisa`, `commission_paisa`, `laga_paisa`, `other_deductions_paisa` (0 / empty on non-sale rows; replaced rows and reversals carry them so pairs net to 0). `StatementRows` gains `goods_total_paisa`, `commission_total_paisa`, `laga_total_paisa`, `other_deductions_total_paisa` over the whole period. Print columns: buyer date, entry, detail, goods, commission, laga, debit, credit, balance; seller date, entry, detail, gross, commission, deductions, credit, debit, balance. Heading ids `print-statement-rows-col-goods|commission|laga|gross|deductions`.

## 3. Owner

New teammate `statement` (frontend-dev): `frontend/src/features/party_ledgers/**` and the statement print template only. If the backend statement data lacks per-row goods value, commission, لاگا or the qty and rate per item, ask the lead; `backend` (idle) adds them to the statement command, then `pnpm gen:types`. Never touch `frontend/src/features/assistant/**` (frontend is working there) or `backend/crates/assistant/**`.

## 4. Proof (lean)

One test with the worked numbers above (buyer), one seller test (a lot with commission and kٹوتی), screenshots ur and en at A4. Typecheck, lint, i18n:check.
