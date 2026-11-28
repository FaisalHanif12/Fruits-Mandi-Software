# Plan 102: Shop hours (5 am to 9 pm)

Branch: fix/rokar-garden. PRD v1.62, FR-21.5 and Section 21 "Day".

## 1. Goal

The books are open for saving only from the opening time to the closing time: 05:00 to 21:00 shop time by default. Outside these hours, any save that posts, edits or cancels an entry needs a reason and the Owner's sign, and the pass covers that one save only.

## 2. Umar's answers (29-11-2026)

- The books stay closed from 9 pm until 5 am. After midnight, the new date is closed too. At 5 am the day opens by itself.
- The credential is a reason and the sign. It is the same box as FR-21.4.
- The pass covers one save only.
- Both times can be changed in Settings. Changing them needs the password.

## 3. Requirements and lead decisions

- New setting: `opening_time`, "HH:MM", default "05:00", next to `closing_time` (default "21:00"). Changing either needs the Owner's password and is written to the audit log. If the opening time is not before the closing time, the save is refused with ERR_OUT_OF_RANGE.
- Gate: every service that posts, edits or cancels an entry checks the hours inside the same transaction. This covers بکری save and later sale, vouchers, خرچہ, ادھار رقم, الگ کھاتہ, سرمایہ, جنرل, پھل, trips, gardens, write-offs and their edits and cancels.
  - Outside hours, without a pass, the save fails with a new error `ERR_OUTSIDE_HOURS`, carrying the values opening and closing.
  - The pass is the input fields `after_hours_reason` and `sign`, checked with the existing sign check. A wrong sign gives ERR_SIGN_WRONG and an audit row.
  - The right sign writes an audit row (action `after_hours_save`, with the reason, never the sign).
  - The gate lives in one place: a guard in services, reused by every save. It is not copied into each command.
  - Edits and cancels already carry a reason and sign (FR-15.3, FR-7.93). The same values count as the pass, so the user is not asked twice.
  - Where the closed-day reopen flow already asks a reason and sign (FR-21.4), that one box counts as the pass too.
- Not gated: reads, prints, the assistant, the 10-second undo, accounts and masters, settings, backup, the automatic close.
- Shop time is Pakistan time (UTC+5), the same as `day_auto.rs`. Tests use an injected clock.

## 4. Worked example

The hours are 05:00 to 21:00.
- 20:59: a وصولی saves as usual.
- 21:00: the save fails with ERR_OUTSIDE_HOURS. With the reason "دیر سے وصولی" and the sign "adnan" it saves, and one audit row is written.
- 01:00 on the new date: the same as 21:00.
- 05:00: the save goes through as usual.
- A wrong sign at 22:00: nothing is saved, and an audit row records the wrong sign.

## 5. Contract (backend reports it in T1; the lead records it here)

The settings command fields, the error and its values, the pass fields on save inputs (or one shared wrapper type), and the audit actions.

## 6. Tasks

| # | Task | Owner | Blocked by |
|---|---|---|---|
| T1 | Contract and gen:types | backend | plan 101 T1 |
| T2 | Guard, setting, audit, tests (clock edges 04:59, 05:00, 20:59, 21:00, 00:30; the pass is single use; the edit and cancel pass is reused) | backend | T1 |
| T3 | Settings, Day: the opening time field (password). One shared after-hours box on every entry screen, merged with the closed-day box and the cancel and edit boxes. ur and en words. | frontend | T1 |
| T4 | Wire up and run the checks: a save at a mocked 22:00 asks, saves with the sign, and the next save asks again | frontend | T2, T3 |

## 7. Acceptance checklist

- Each case of the Section 4 example passes in the backend tests and on screen.
- No save that posts goes through outside hours without the pass, for every service in Section 3. There is an IPC test for each command.
- Undo, reports and account saves still work at 22:00.
- golden_day passes with no figure changed. Tests that save at a fixed clock run inside hours.
