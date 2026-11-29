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

Recorded from backend's T1 report (29-11-2026):

**Settings**
- `DaySettings` gains `opening_time` (settings key `opening_time`, default 05:00).
- `settings_day_set` and `backup_settings_set` take an optional `password` argument. It is needed only when a time changes, and wrong tries wait the same way as a password change.
- The opening time must be before the closing time, or the save fails with ERR_OUT_OF_RANGE.

**Day status**
- `DayStatus` gains `opening_time`, `closing_time` and `outside_hours`.

**The pass**
- One shared type, `AfterHoursPass {reason, sign}`, is sent as the optional command argument `afterHours` on 47 save, edit and cancel commands.
- The sign never shows in logs or Debug output.
- These existing reasons and signs also count as the pass, so the user is not asked twice:
  - cancels, write-off undos and `gardens_reopen`;
  - `vouchers_edit`;
  - a reopen-and-fix, for the saves on the days it reopened.

**Error and audit**
- Error ERR_OUTSIDE_HOURS, on the field `after_hours`, with the values opening and closing.
- Audit `after_hours_save`: the command and the reason, never the sign.
- Audit `after_hours_sign_wrong`: a security event for a wrong sign.

**Not gated**
- undo
- accounts, masters and partner setup, including a partner's opening
- settings and backup
- drafts
- day close, reopen and fix
- the sell date setting
- the assistant

**Lead decision:** `trips_set_partners`, `gardens_set_partners` and the garden and trip header edits are gated, because they change an entry. The sell date is not gated, because it posts nothing.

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

## 8. State at Umar's pause (29-11-2026)

**Backend:** T2 is built. Its own tests pass: plan102 9/9, ipc_auth 21/21, day_settings 4/4, b5 4/4, and clippy is clean. The services and app test run, including golden_day, was stopped by the pause.

**Frontend:** T3 and T4 are built. There is one after-hours box, in the command client. Settings has the opening time, and a time change asks for the password. Its new tests pass 10/10, and typecheck, lint and i18n pass. A full frontend run had started when the pause came.

**Lead decision:** when a late save also asks the cash-below-zero question, the same pass goes with that "yes", so Umar signs once. Any change to the entry, a lock or a logout drops the pass.

**Next, on "continue":**
1. Rerun the backend services and app tests.
2. Run the frontend tests.
3. Both send their hand-offs.
4. The lead checks plans 101, 102 and 103, commits and pushes them, and restarts the app.

## 9. Hand-offs (29-11-2026)

**Backend:** one guard, `services::hours::gate`, sits inside the transaction of all 45 entry writes.
- `cargo test` for services, app and backup: 2,337 passed. golden_day: 176/176, with no figure changed. plan102: 9/9. ipc_auth: all 48 save commands refuse at 22:00.
- 2 plan76_excel tests failed on the old R5 layout. They are updated and pass, with the same figures.

**Gate items for robustness:**
- `robustness_clock` "the_day_changes_at_midnight" saves at 00:00 on purpose. Its saves need `hours::enter(pass)`.
- `robustness_gate_t1`: the FR-17.13 equity check.

**Frontend:**
- The after-hours box lives in the command client, with a status-bar line while outside hours.
- Settings has the opening time, and changing a time asks for the password.
- Tests: after-hours 10/10, status 4/4. typecheck, lint, prettier and i18n pass. The lead reran typecheck and i18n:check before the commit, and both pass.
