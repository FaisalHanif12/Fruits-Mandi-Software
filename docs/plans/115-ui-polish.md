# Plan 115: small UI faults on every screen

| | |
|---|---|
| Status | Umar's request, 18-12-2026 (five pictures). Building. |
| Branch | `feature/assistant-writes` (Mac phase: commit and push, no pull request) |

## 1. Goal

Umar sees small faults that make the app look unfinished: letters cut by the box around them, a badge cut by the top bar. Find every such fault on every screen, in Urdu and in English, and fix it. Fix the cause once in the shared part, not screen by screen.

## 2. Requirements

NFR-USE-16 (nothing overlaps or is cut off, down to 1024 x 600), NFR-USE-20 (text sizes), NFR-URD-10 and NFR-URD-11 (Nastaliq is drawn whole, line height at least 1.8), NFR-USE-12 (colour is never alone). Rules 7, 8 and 9 of CLAUDE.md.

## 3. Umar's five pictures

| # | Where | Fault | Cause (read from the code) |
|---|---|---|---|
| U1 | باغات, the state chip «کھلا» | The top stroke of «کھ» is cut | `StatusChip`: `truncate` (hides what leaves the box) with `type-chip-small` (line height 1) |
| U2 | بکری, line details, «فی نگ» | The top stroke of «گ» is cut | `SegmentedControl`: fixed height with `overflow-hidden` |
| U3 | بکری, line details, «کمیشن بیوپاری» | The first stroke of «ک» is cut at the start edge. The same label in the second column is whole. | Something around the first column clips at its edge. To be found. |
| U4 | Top bar, the bell | The top of the red «11» is cut | `AttentionBell`: the badge stands 8 px above its button. What clips it is to be found. |
| U5 | باغات, the search box | The placeholder «لکھیں» touches or crosses the top border | Text box height against the Nastaliq ink |

Also seen in the same pictures, to be judged by the owner of the part: `%` beside the box but «٪» on the button; the page row stands closer to the table than the other gaps; «1 اندراجات» (one entry, plural word); narrow word gaps («نیاباغ», «چلتابقایا»); the assistant button stands on the window edge.

## 4. What counts as a fault

1. **Cut**: ink of a letter, badge, ring, shadow or icon is cut by its box or by the window.
2. **Overlap**: text or controls touch or cover each other, or a floating button hides content that cannot be scrolled free.
3. **Out of line**: labels, boxes, icons and numbers of one row or one column that do not line up; text not in the middle of its button or chip.
4. **Unequal**: the same thing looks different on two screens (gap, height, corner, border, title, filter card, table, page row, button order).
5. **Wrong direction**: an arrow, a minus, a date or a number run on the wrong side after a language switch.
6. **Text**: a raw message ID, an English word on an Urdu screen, a plural word with 1, two signs for one thing, a word cut by "..." with no way to read it whole.
7. **State**: the empty, loading, error and full states of a screen that break the layout. Long names, crore amounts.

**Not allowed in this plan:** a change of behaviour, keys, money format, glossary words, or a new design. Such ideas go into Section 8 for Umar.

## 5. Who does what

| Name | Audits and fixes | May edit |
|---|---|---|
| `frontend` | U1, U2, U4, U5 and all shared parts. Builds the ink check. Takes the shared findings of the others. | `shared/**`, `app/**`, `styles/**`, `i18n/**`, their tests |
| `ui-1` | U3. بکری, sales lists, روکڑ, roznamcha, day, month | `features/`: bikri, cashbook, roznamcha, day, month, fruit; their tests |
| `ui-2` | باغات, مارکیٹ سفر, شراکت دار, purchases, vouchers (وصولی, ادائیگی, پیشگی, خرچہ) | `features/`: gardens, trips, partners, purchases, vouchers; their tests |
| `ui-3` | ڈیش بورڈ, انڈکس, تجزیات, رپورٹ, بیک اپ, ترتیبات, login, restore, audit, party ledgers, the assistant panel, print preview | `features/`: dashboard, masters, rules, analytics, reports, backup, settings, auth, restore, audit, party_ledgers, assistant; their tests |

Nobody edits another owner's files. A fault in a shared part goes to `frontend` as one short line (file, what, picture), never fixed around inside a feature.

## 6. How

1. **Work in a copy** of the repository (scratchpad, with `frontend/src/i18n`). Umar's app is open and shows every change in `frontend/` at once, so a half-done edit would break his screen and lose what he typed. Changes go into the tree as finished, tested patches, when the lead says so. The copy has its own `frontend/node_modules` folder (a clone, or one link per package, without `.vite`). A link to the whole folder makes vite write its cache into the tree his app runs from.
2. **The ink check** (`frontend`, first): a script that opens a page, measures the drawn ink of each text (canvas `actualBoundingBox`, with the element's font) against every box around it that clips, and lists the cuts. It also lists elements that leave the window and text that overlaps text. The others run the same script on their pages.
3. Each page: Urdu and English, 1440 x 900 and 1024 x 600, with real-looking data (long names, crore amounts, 0 and 1 rows, many rows), and with its dialogs and open lists. Look at every picture by eye as well; the script cannot see "ugly".
4. **The engine matters.** Umar's app on the Mac runs on WebKit, and WebKit cuts Nastaliq where Chrome does not. Use a WebKit browser if one is installed, else say which faults were only checked in Chrome. Windows (WebView2) stays LOCAL-ONLY.
5. Each fix of a shared part gets one test that would fail before it.

## 7. Acceptance

- U1 to U5 are whole, shown in before and after pictures, in both languages.
- The ink check lists 0 cuts on every page of Section 5, in both languages and both sizes. What is left is named with its reason.
- Each owner hands over a table: page, fault, severity, fixed or not, picture.
- tsc, lint, `pnpm i18n:check` and the frontend tests are green. No golden or money test is changed.
- No change in what a key does.

## 8. Questions and ideas for Umar

- **Decided (lead, 18-12-2026):** the purchase lines of a trip at 1024 px are wider than the page. Narrower columns and 12 px side padding at that width; if it still does not fit, the grid scrolls sideways with a visible bar. No column may be out of reach.
- **Idea for Umar:** at 1024 x 600 the forms "new garden" and "new trip" open scrolled down to the first box, so the title is out of sight.
- **Ideas for Umar (ui-2, ui-3):** Latin words typed in the Urdu screen («Lahore Mandi») use the Urdu font's Latin letters; the Inter font would read better. The account form's help text stands in one narrow column. The dashboard guide card covers two tiles while open. The change-password dialog is very wide for three boxes. On the backup key card two buttons are stacked with different widths.
- **Found, high (ui-2):** in the split dialog a plain number next to an Urdu word loses digits («کل 100 نگ» shows «00نگ»). `frontend` fixes it first and searches every message for the same pattern.
- **Found (ui-3):** the round assistant button still covers controls on some pages ("next month" on sales, commission, kharch and dues). ui-3 finds the cause per page.
- **Cause of most cuts (frontend, group 1):** the Gulzar font puts its ink high in the line, so a box one line tall cuts the top of ک, گ and ل, and a word that starts with ک leans 0.4 em past the start edge. Fix in common parts: font metric overrides (baseline at 1.5 em), an `ink-room` class beside every clipping box, no clipping in grid headings and the switch, the shell no longer scrolls by 5 px (U4). Ink check over 37 pages: 342 cuts before, 70 after. It goes into the tree together with ui-2 and ui-3, after one combined full check, at a time Umar is not using the app.
- **Questions for Umar:** (a) a taller state chip, so the top of «کھلا» stays inside the pill; (b) the audit filter hint is longer than its box: shorter words, or put it under the box.
- **Money cells (decision, 18-12):** every amount cell holds 5 crore whole (least width 100 px, 136 px with the ⓘ); an amount never ends in "...". Measured on the real screens: the بکری sale book does not scroll at 1024, 1366 or 1920 (the page may use more width at 1920). The purchase lines grid scrolls sideways by 128 px at 1024 and 86 px at 1366; the focused cell always comes into view. **Question for Umar:** move the purchase cost columns (freight, labour, other) behind the line details at those sizes, as بکری does, so nothing scrolls?
- **Row height:** stays 44 px. At 45 px five list pages show one row fewer. «کمیشن» in the rules list keeps a 0.8 px cut (named leftover).
- **Umar's answers (18-12):** taller state chip (done, rows not taller); shorter audit hint (done, fits at both sizes).
- **Print:** seller bill and buyer slip, A5 and 80 mm, ur and en, 32 page counts the same before and after the font change.
- **Ideas for later:** the round assistant button covers the "next month" bar before scrolling on sales, commission, kharch and dues; WindowNav buttons differ in height when one is off; one sticky action row in every FormDialog; plurals in 10 feature messages.
