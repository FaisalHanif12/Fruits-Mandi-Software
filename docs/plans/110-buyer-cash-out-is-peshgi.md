# Plan 110 (v2): ادائیگی and پیشگی follow the screen; a پیشگی is kept apart unless ticked

Umar, 01-12-2026, approved after a clarification round. This replaces v1 (renaming every buyer payment to پیشگی), which is undone.

## 1. Rules (sellers and buyers alike)

1. **The word follows the screen.** Money given on the ادائیگی screen is an ادائیگی; money given on the پیشگی screen is a پیشگی. Nothing is renamed. (مانی's 50,000, entered on ادائیگی, stays "ادائیگی 2".) A buyer پیشگی saved with an ادائیگی number (plan 88) is still shown as پیشگی, because the app remembers it was a پیشگی (plan 99).
2. **ادائیگی always reduces** what the shop owes the party, at once. If the shop owes him nothing, it becomes what he owes the shop (بنام), as today (FR-15.7, FR-15.11).
3. **پیشگی has a tick "پچھلے بقایا سے کاٹیں"** (Take it off what we owe him), **off by default**.
   - **Unticked:** an open advance. What the shop owes him is unchanged; the advance stays open and is shown on its own, on his statement and everywhere. It is taken off later only by the بکری tick "پیشگی اس بکری سے کاٹیں" (FR-12.23), his وصولی (FR-15.12), or by ticking this box in an edit.
   - **Ticked:** it reduces what the shop owes him, exactly like an ادائیگی (it is not an open advance).
4. **Change it later by editing:** open the پیشگی, tick (or untick) the box, save with the reason and the sign (FR-15.3, FR-7.71). The old posting is reversed and the new one posted on the same date (FR-6.3).
5. **The dashboard shows both** (Umar: "show both"): "بیوپاریوں کو ادائیگی باقی" counts the full amount the shop owes, and "پیشگی باقی" counts every unticked open advance, **not netted** against each other. The pages behind the tiles, the party card, the attention list and the partners' totals (FR-17.13) follow the same rule. This replaces the "net sides" rule of plan 100 (FR-9.6, FR-17.13 covered part) for advances.

### 1b. Decisions after backend's questions (01-12-2026)

- **The tick is for sellers only** (Umar). A buyer's پیشگی stays as today: it is his bill (it first reduces anything the shop owes him), shown as پیشگی on his statement. No migration.
- "پورا بقایا" and the over-pay warning on ادائیگی use the full payable again (lead).
- A ticked پیشگی larger than what the shop owes: the rest is "بیوپاری کے ذمے", like an ادائیگی (lead).
- The fields `advance_covered`, `uncovered` and `net_payable` stay for the assistant, with the new meaning: covered always 0, uncovered = the full open advance, net payable = the full payable (lead).

## 2. Worked example (the shop owes احسان 100,000 at the start)

| Step | Shop owes him | Open advance |
|---|---|---|
| Start | 100,000 | 0 |
| ادائیگی 50,000 | 50,000 | 0 |
| پیشگی 50,000, unticked | 50,000 | 50,000 |
| Later: that پیشگی edited, ticked | 0 | 0 |

His ledger balance (journal) after the پیشگی is the same either way (50,000 جمع − 50,000 = 0 net in the books); the tick only decides whether the 50,000 is an open advance or a payment. The dashboard shows 50,000 in each tile until it is ticked. With 50,000 owed at the start instead, the same steps end with him owing the shop 50,000.

## 3. Money and golden numbers

- In the journal both are party بنام, روکڑ جمع. Unticked = an advance line (`is_advance`), matched by advance matching (FR-15.8); ticked = a plain payment line, settling his oldest credits (FR-7.59). No new arithmetic; matching and splits use the shared functions.
- **Golden change approved by Umar ("show both"):** E2E-28's tiles go back to the original figures: بیوپاریوں کو ادائیگی باقی **19,316**, پیشگی باقی **15,000** (plan 100 had changed them to 4,316 and 0). Any other test that pinned the net-sides figures (FR-9.6, FR-17.13) is listed by backend for the lead to check against this rule before it changes. No other expected number changes.
- The money-calculations agent reviews the change before and after.

## 4. Undo of v1

- Backend's v1 label changes (every buyer payment shown as "پیشگی (ادائیگی N)") are reverted; the label follows rule 1.
- Frontend's auto-switch of the ادائیگی screen to پیشگی for a buyer is removed (the munshi chooses the screen).

## 5. Owners

- `backend`: tick field on the پیشگی voucher (input, save, edit), matching by the tick, tiles and pages (rule 5), labels (rule 1), money-calculations review, tests with the worked example and E2E-28; `pnpm gen:types` (tell the lead first).
- `frontend`: the tick on the پیشگی form (buyer and seller), shown in edit; undo the auto-switch; Fluent words; lean tests.
- PRD: FR-15.4, FR-15.8, FR-15.11, FR-9.1, FR-9.6, FR-17.13 updated by the lead (v1.67).
