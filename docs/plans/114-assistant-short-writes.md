# Plan 114: the assistant writes in short lines, not forms

Status: planned 10-12-2026. Waits for Umar's "start".
Builds on plan 113 (committed 01102f80). The engine, the checks, the saves and the tests of plan 113 stay. Only how the panel talks to the Owner changes.

## 1. Goal

Umar tested the assistant's writes (10-12-2026) and found it gives no convenience. "haroon ki wasooli 10k add krdo" showed the whole وصولی form and still asked کتنی رقم؟. Three collections in one message showed three big forms, every row waiting, totals 0, a cluttered panel. It was the manual screen squeezed into the panel.

The assistant must be accurate, proactive and fast. The Owner says what he wants; the assistant does the rest:
- A clear request becomes a short summary line per entry and one press saves it.
- Something missing or unclear: the assistant asks only that one thing, on that line ("ہارون کی وصولی کتنی؟", "انس کون سا؟").
- A name that is not in the books: said at once, with close names as buttons; the other entries go ahead.
- No form in the panel. The full screen opens filled only when the Owner asks for it.

Umar's words: "user just give the queries and rest all of things, whether it's correct or incorrect, all will be managed by AI assistant ... professional, convenient, proactive, accurate with speed AI assistant (well rounded)."

## 2. Umar's decisions (10-12-2026)

| # | Question | Decision |
|---|---|---|
| U1 | Save a clear request at once, or a summary with one press? | **One press.** A short line per entry and one button محفوظ کریں (`F10`). Nothing is saved before the press. |
| U2 | How to see or change every box of one entry? | **Open the real screen.** Each line has a small مکمل فارم button that opens the normal screen filled. The panel never shows the form. |
| U3 | Panel size for writing | **Grow for writing.** A write reply opens the panel at its large size (the ⤢ size) by itself, and it goes back to normal after the save or رہنے دیں. |
| U4 | A name not in the books | **Say not found, offer close names.** "مانی نام کا کوئی کھاتہ نہیں۔" plus close names as buttons. No "نیا کھاتہ بنائیں" button on a voucher; the other entries of the message go ahead. |

Bug found in the same test, fixed in any design: "10k", "20k", "1.5k" are not read as amounts. Every number form the Owner uses must be read: 10k, 10K, 1.5k, 10 hazar, das hazar, 1.5 lakh, dedh lakh, 10,000, 10000/-.

## 3. Requirements

PRD v1.72: FR-7.94, FR-7.95, FR-7.97, FR-7.98, FR-7.101, FR-7.102, E104 (changed by U1 to U4). Unchanged: FR-7.96, FR-7.99, FR-7.100. NFR 10a (NFR-AI-2 live run). Code Standards Q2, Q12, M14.
E2E tests: E2E-71, E2E-76, E2E-80, E2E-82, E2E-83 keep their numbers; only what the panel shows changes.

## 4. Worked numbers

No money rule changes. The numbers of E2E-71 and E2E-82 stay:
- E2E-71: "akram se 5000 wasooli": line "وصولی · اکرم ٹول ٹیکس (0020) · 5,000"; effect 2,880 بنام → 2,120 جمع; روکڑ 58,484 → 63,484. 2,880 − 5,000 = −2,120, so 2,120 جمع. 58,484 + 5,000 = 63,484.
- E2E-82: اکرم 1,000, ارشد 2,000, فراز 500 (no account): two lines ready, فراز says not found; after the press cash 61,484 (58,484 + 1,000 + 2,000).
- New, "10k": "haroon ki wasooli 10k" reads 10,000 (10 × 1,000). "1.5k" reads 1,500. "1.5 lakh" reads 150,000. A form that does not give whole rupees ("1.2345k" = 1,234.5) is not read; the line asks the amount.

## 5. The new panel (replaces plan 113 Section 7 for what is shown)

### 5.1 A single entry
```
وصولی · ہارون (0021) · 10,000 · آج            [مکمل فارم]
بقایا 316,730 بنام → 306,730 بنام · روکڑ کے بعد 930,360
                         [رہنے دیں]  [محفوظ کریں F10]
```
- Line 1: type, party with code, amount, the date only when it is not today. Line 2: the effect, from the backend (balance before and after, cash after; partner split in one short line for سرمایہ).
- Amount in words is a tooltip and on the saved line, not a third line.
- Optional inputs (collector, details) are not shown. They are filled only from the Owner's words ("tafseel: cheque") or in the full screen.

### 5.2 A missing or unclear input
The line shows the one question under it, in the same short form:
- A missing number or text: "ہارون کی وصولی کتنی؟" with one small box. Enter answers it; the app reads the answer first.
- A choice: "انس کون سا؟" with buttons [انس (0022) لاہور · بقایا 267,260 بنام] [انس (03050001) · بقایا 0].
- Not found: "مانی نام کا کوئی کھاتہ نہیں۔" with close names as buttons, or none.
- One question at a time per line. A line with a question is not ready; it is never saved by سب محفوظ کریں.

### 5.3 Many entries (FR-7.101)
The same short lines, one per entry, numbered. Ready lines show ✓, lines with a question show the question right under them. A totals line (ready count, money in, money out, cash after) stays fixed with the header. سب محفوظ کریں (`F10`) saves the ready lines in order. Up to 50 lines per message (Umar, 10-12-2026; was 30).

### 5.4 Warnings (FR-7.99)
A short line under the entry: "یہ رقم معمول سے بہت زیادہ ہے (پچھلی سب سے بڑی 3,000)۔" with "ہاں، پھر بھی" on that line. A warned line is saved only after that press.

### 5.5 Edits (FR-7.95, FR-7.100)
```
تبدیلی · وصولی 1 · اکرم (0020) · 10,000 → 9,000       [مکمل فارم]
بقایا … → 3,880 بنام · روکڑ کے بعد 57,484
وجہ [________]   دستخط [••••]         [رہنے دیں]  [محفوظ کریں F10]
```
The reason and the masked sign are the only boxes, as FR-7.100 needs them on the card. سرمایہ adds the masked partner code box. A closed day or outside shop hours adds the same two boxes.

### 5.6 After the save
One line per saved entry, as now: number, new balance, cash after, کھولیں, پرنٹ, and the 10-second واپس لیں.

### 5.7 Panel size (U3)
A reply with a draft or a list opens the panel at the large (⤢) size. After the last save or رہنے دیں it goes back to the size it had. The question box never moves (FR-7.73). The lines of a long list scroll under the fixed header and totals.

## 6. Contract between backend and frontend

No new command. The existing `DraftCard`, `DraftList`, `DraftQuestion`, warnings and effect carry everything the short lines need. Changes:
- **C1 (backend).** Number reading: "k" forms and the word forms of Section 2 in both readers (app reader and the model's `q.nN` references). A test per form.
- **C2 (backend).** Every question that waits on a line has a short `DraftQuestion` the frontend can show alone: for a missing amount the question names the party ("ہارون کی وصولی کتنی؟"), as a Fluent id plus args, never text in code. Check that a list row with a missing amount asks this, not a full card.
- **C3 (backend).** Not found on a voucher (U4): the reply gives the close names (up to 5) as choices and no new-account action. The other rows of a list are not held.
- **C4 (frontend).** A `DraftLine` view replaces the visible form for single cards, edit cards and list rows. The screen form stays mounted and hidden where plan 113 needs it for the screen's own preview and save; it is never shown in the panel. مکمل فارم opens the real screen filled (the existing action).

If C2 or C3 needs a field change, backend writes it here first and tells frontend.

## 7. Tasks

| # | Task | Owner | Blocked by |
|---|---|---|---|
| T0 | PRD v1.72 (FR-7.94, 7.95, 7.97, 7.98, 7.101, 7.102, E104) | lead | Umar's answers (done) |
| T1 | C1 number forms; C2 short questions; C3 not found with close names; tests | backend | Umar's "start" |
| T2 | C4 short lines for single, edit and list; inline question, choices, warnings, sign box; panel grows for writing; both languages; 1366x768 and 1024x600 shots | frontend-d | Umar's "start" |
| T3 | Write bank: add rows for the number forms, Umar's two messages, not found, and many lines with one problem | backend | T1 |
| T4 | Wire, offline bank, then the live bank run (`--batch 10`), report by section | lead | T1, T2, T3 |
| T5 | Full test run, then stop for Umar before the review gate | lead | T4 |

backend-d stays paused as a spare for fixes from T4.

## 8. Acceptance checklist

1. "haroon ki wasooli 10k add krdo" shows one short line with 10,000 and no question. One press saves it.
2. "haroon ki wasooli 10k or ans ki 20k or mani ki 50k add krdo": three short lines with their amounts. انس asks only "کون سا؟" with the two انس buttons. A name not in the books says not found with close names. The ready lines save with one press.
3. No form box is visible in the panel for any section, new or edit, except the reason, sign and partner code boxes.
4. A missing input asks only that input, on its line. A list of 50 with one unclear row asks only on that row.
5. The panel grows to the large size for a write and goes back after.
6. مکمل فارم opens the real screen with the values filled.
7. E2E-71, E2E-76, E2E-80, E2E-82, E2E-83 numbers unchanged. All golden tests pass; no expected number changed.
8. Urdu and English, 1366x768 and 1024x600: no cut text, no horizontal scroll.
9. The live write bank: no wrong card, no amount the Owner did not type.
10. **Convenience, measured (Umar, 10-12-2026: "our purpose to make the convenience or easiness for commission agent must be fulfilled in a perfect accurate way").** Counted from the message sent to the entry saved:
    - a clear single entry: 1 press (`F10`), nothing else;
    - a clear list of any length up to 50: 1 press;
    - one missing input: type the answer + Enter, then 1 press;
    - one choice ("کون سا؟"): 1 click on the right name, then 1 press;
    - an edit: type the reason and the sign, then 1 press;
    - never a scroll to find the save button, never a form to read through.
    The app's reply with the short lines comes within the NFR 10a time for one model round (no extra round only to draw a card).
11. **The lead's own check in the real app before any report to Umar.** The lead runs Umar's two messages and one message for each section (انڈکس, روکڑ tabs, سرمایہ, باغات, مارکیٹ سفر, one edit) in the running app, counts the presses of item 10, and attaches the screenshots. Any extra press or wrong line goes back to the owner before Umar sees it.

## 9. Out of scope

New accounts from a voucher line (U4). Saving without the press (U1). Lists over 50 lines. Windows checks are LOCAL-ONLY in the Mac phase.

## 10. Open questions for Umar

None. Answered 10-12-2026: one message takes up to 50 entries (was 30). backend raises the limit in the engine, `prepare_entry` (`entries` up to 50) and the prompt, checks the model's output limit for a 50-line reply (limits.rs), and adds a 50-line bank row and a 51-line row. The lead copies the prompt change into D6 word for word.

## 11. Every state and edge case (Umar, 10-12-2026: "do not miss any state or any edge case, because now we rely more on the AI")

Each row has a test: a unit or engine test by its owner (backend or frontend-d) and a row in the write bank (T3). The test name goes into the HANDOFF next to the row number. "Line" means the short line of Section 5.

### 11.1 Reading one entry

| # | State | What the Owner sees |
|---|---|---|
| S1 | Everything clear | Ready line, no question. 1 press saves. |
| S2 | Amount missing | "ہارون کی وصولی کتنی؟" with one box on the line. |
| S3 | Amount forms: 10k, 10K, 1.5k, 10 hazar, das hazar, 1.5 lakh, dedh lakh, 10,000, 10000/-, Urdu digits ۱۰۰۰۰ | Read as whole rupees. |
| S4 | Amount not whole rupees (1.2345k), zero, negative, above the money limit | Not read; the line asks the amount or shows the screen's own error. |
| S5 | Two numbers, unclear which is the amount ("akram 0021 5000") | A number that matches the party's code is the code; otherwise the line asks which is the amount. Never guessed. |
| S6 | Party missing | "کس کا؟" on the line. |
| S7 | Party matches 2 to 5 records | "کون سا؟" with buttons: name, code, city, balance. |
| S8 | Party matches more than 5 | "نام تھوڑا اور لکھیں" with the box. |
| S9 | Party not found | "یہ نام کھاتوں میں نہیں" + close names as buttons; the other entries go ahead. |
| S10 | Party found in another role or inactive | As its own screen allows: the line says the role, or shows the screen's own warning or error. |
| S11 | Type missing ("akram 5000") | "وصولی یا ادائیگی؟" buttons (and the other types that fit). |
| S12 | Type words conflict ("akram ko 5000 wasooli") | Asks the type with buttons. Never guessed. |
| S13 | Date: none / words (kal, parson, 15 december, 15 دسمبر) / future / month or range only | Today / read / the screen's error / "کس تاریخ کی؟". |
| S14 | Date on a closed day, or outside shop hours | Reason and masked sign boxes on the line (FR-21.4, FR-21.5). |
| S15 | Expense head named / head fits several kinds | Used / buttons for the kind. |
| S16 | Optional words given (tafseel, collector, cheque) | Filled, and shown on line 1 so the Owner sees exactly what saves. |
| S17 | Misspelt, Roman, Urdu and English mixed | Read by the app, or by the model; same line. |
| S18 | Words the app cannot place, model unsure | One clarifying question: "کیا آپ کا مطلب … ہے؟" with buttons. Never "no such name" for a name that exists. |
| S19 | A read question and a write in one message ("akram ka bakaya batao aur 5000 wasooli likh do") | The answer and the line, both. |

### 11.2 Many entries

| # | State | What the Owner sees |
|---|---|---|
| L1 | All lines clear | All ready, 1 press saves all. |
| L2 | Types mixed (وصولی, ادائیگی, خرچہ) | Each line its own type. |
| L3 | Some lines with a problem | Only those lines ask; the ready lines save with 1 press; the asking lines stay after the save. |
| L4 | Same party twice | Both lines kept; the second shows the "already today" warning. |
| L5 | More than 50 lines | The first 50, and "باقی اگلے پیغام میں بھیجیں". |
| L6 | Part of the message too unclear to split | Asks about that part only. |
| L7 | A line refused during save all | Stops there, says why on that line; saved lines stay saved. |
| L8 | An answer typed in chat for one line ("anas lahore wala") | Goes to the right line; if two lines could take it, asks which. |
| L9 | "faraz wali hata do" | That line is removed. |

### 11.3 Corrections and edits

| # | State | What the Owner sees |
|---|---|---|
| E1 | Correction before the save ("nahi 12k", "teesri wali 3500", "naam arshad") | The line changes in place and is checked again. |
| E2 | Correction after the save | An edit line (old → new) with reason and sign. |
| E3 | Edit: one entry found | Edit line, reason and masked sign; سرمایہ adds the partner code. |
| E4 | Edit: several match | "کون سا؟" with date and amount on each button. |
| E5 | Edit: none found | "ایسا اندراج نہیں ملا". Never a new entry line. |
| E6 | Edit words with no entry word ("akram ki wasooli ko 3000 kar do") | Treated as an edit, never a new entry. |
| E7 | Edit not allowed (locks of FR-7.70, a date change) | Fixed words and a button to the screen. |
| E8 | Wrong sign | Nothing saved; "دستخط درست نہیں"; in the audit log. |

### 11.4 Checks, refusals and the system

| # | State | What the Owner sees |
|---|---|---|
| C1 | Warnings of FR-7.99 (above dues, 10 times, same today, credit limit, similar name, cash below zero) | A short warning line with "ہاں، پھر بھی" on that line. |
| C2 | Cancel, delete, بکری, settings, partner setup | Fixed words and a button to the screen (FR-7.96). |
| C3 | Sign or partner code typed in the chat | Not sent, not logged; "کارڈ کے خانے میں لکھیں". |
| C4 | Double press, or the same message sent again | Saved once; the second shows "already today". |
| C5 | A new write while lines wait | The new one waits; واپس or چھوڑیں as finding 12. |
| C6 | Language switch with unsaved lines | Lines kept, redrawn in the other language. |
| C7 | Panel hidden with X; app locked | X only hides the panel: the lines stay until 30 minutes or نیا سوال. A lock closes unsaved lines; nothing saved. (lead, 10-12-2026) |
| C8 | No internet, model down or slow | What the app reads alone still becomes lines; the rest says the model is not reachable, try again. Write chips work. |
| C9 | Daily limit reached | App-read writes still work (not counted); the rest gets the limit words. |
| C10 | The backend refuses on save | The line shows the screen's own error on the named input. |
| C11 | Books changed between the line and the press | The save checks again; the effect line is refreshed before saving. |
| C12 | واپس لیں within 10 seconds after a save | That entry is reversed, per line. |
| C13 | English mode | The same lines, left to right, English names. |

### 11.5 Every section

For each of انڈکس, every روکڑ tab, سرمایہ, باغات and مارکیٹ سفر: one clear message (S1), one with a missing input (S2 or S6), one with a name not found (S9), and one edit (E3). Umar's two messages of 10-12-2026 are bank rows as they were typed.

## 12. Contract decisions (lead, 10-12-2026)

1. `DraftCard.name: Option<AnswerName>`: the party, head, partner, person or khata of the line, with code (as `DraftListRow.name`).
2. `DraftQuestion.ask: String`: the Fluent id of the short question, chosen by the backend: `assistant-ask-amount`, `-which-amount` (S5, choices = the numbers), `-party`, `-which` (2 to 5, choices), `-narrow` (more than 5, typed), `-not-found` (S9, choices = up to 5 close names), `-type` (S11, S12, choices = types), `-date`, `-head` (S15), `-meant` (S18), `-field` (any other missing box, with the field's own label). `DraftQuestion.typed: Option<String>`: only the Owner's own words for a name, never a sign or code. frontend-d writes the texts in ur and en with args name, kind, typed. The backend sends ids and args, never words.
3. New `DraftAction::Entry`: an entry whose type is asked (S11, S12), boxes type, party, amount, date. It is never ready and never saved; answering the type switches the card to that action and keeps the other boxes; the effect line shows only after the type is known.
4. A voucher on an unknown name (C3): outcome draft, party empty, question `party` with `ask` `assistant-ask-not-found`, choices = close names; the amount and the rest kept; no new-account route. In a list the row state is `not_found` with these choices.
5. Limits for 50 lines (lead, as the direct result of Umar's 50-line decision): the question box takes up to 2,500 characters (500 before; other free text stays 500), up to 60 numbers are read from a question (`q.n1` to `q.n60`; 20 before), `MAX_CALL_OUTPUT_TOKENS` 3,000 (1,500 before), `MAX_OUTPUT_TOKENS` 5,000 (4,000 before). Code Standards Q9 and D6 Section 5.3 are updated by the lead. Told to Umar in the report.
6. List rows carry only مکمل فارم and a small remove icon; سب محفوظ کریں (`F10`) is the one save press (lead, 10-12-2026, less clutter).
7. "bijli ka kharcha 1200 kar do" is two-way (new expense or set the old one): it asks "نیا خرچہ یا پچھلا بدلنا ہے؟" with two buttons when a matching expense exists, else it is a new line. "bijli ka kharcha 1200" (no "kar do") is a new line with no question (lead, 10-12-2026).
8. backend may update the robustness_assistant.rs lines that pin the old limits (output tokens, question length), with a plan 114 comment; robustness rechecks them at the gate.
9. Contract: `DraftQuestion.ask` gains `assistant-ask-new-or-edit`, choices [new, edit], for decision 7 when a matching saved expense exists. "new" keeps the amount on a new line; "edit" opens the edit line (or "which one").
10. New warning `ERR_SAME_ENTRY_IN_LIST` (arg `row`, the earlier line) for L4: the same type, party and amount twice in one list. A warning, never a block; the yes is on that line. `ERR_SAME_ENTRY_TODAY` stays for an entry already saved.
11. Choice value `advance` for "پیشگی بنائیں" (R4); a list row on a wrong-side name has state `asks`.

## 13. Follow-ups (minor)
- مکمل فارم on جنرل fills the day and narration only, not the lines; voucher screens take amount and day, not the narration (frontend-d, 10-12-2026).

## 14. Umar (10-12-2026): وصولی only from buyers, ادائیگی only to sellers

PRD v1.72 FR-7.94. In the assistant, a وصولی name is searched only among buyers and an ادائیگی name only among sellers.
| # | State | What the Owner sees |
|---|---|---|
| R1 | "haroon ki wasooli 10k", Haroon is a buyer | Ready line. |
| R2 | The same name is both a buyer and a seller | The right side is taken, no question. |
| R3 | وصولی on a name that is only a seller | "ہارون بیوپاری ہے، وصولی صرف گاہک سے" + close buyer names as buttons. Never drafted on the seller. |
| R4 | ادائیگی on a name that is only a buyer | "انس گاہک ہے، ادائیگی صرف بیوپاری کو" + close seller names + a "پیشگی بنائیں" button (FR-15.11). Never an ادائیگی to the buyer. |
| R5 | "which one" and close names | Only from the right side. |
| R6 | The model's prepare_entry names the other side | The backend refuses that row with R3 or R4; nothing drafted on the wrong side. |
Owner: backend (party search for voucher drafts, close names, the prepare_entry check); backend-d adds bank rows R1 to R6. Open for Umar: should the manual وصولی and ادائیگی screens follow the same rule? (Today they list the other side second.)

## 15. Paused by Umar (10-12-2026)

State at the pause (nothing of plan 114 code is committed yet; last commit 3c1653e9 is docs):
- frontend-d: T2 done and accepted (short lines, inline questions, ask ids, wrong-side words, مکمل فارم fills every screen, list rows with مکمل فارم and ×). Idle.
- backend: T1 mostly done (C1 number forms, Umar's two messages, limit 50 and the raised limits, ask ids, Entry, name). In progress: C3 close names, R1 to R6 wrong side, `typed` on `-which`; holds state.rs, engine.rs, mod.rs. Its HANDOFF is not sent.
- backend-d: E6 wrong cards fixed (WP110, WP114, WP118), bijli kar do two-way. In progress: S2 and list rows (WP060, WP053, WP055, WP054), ERR_SAME_ENTRY_IN_LIST, then the new-or-edit question (needs state.rs and engine.rs from backend). Then money agent and the offline bank.
- robustness: the two pinned limit tests updated (pass); shut down.
- On "continue": each agent resumes from its reported stop point; then backend's HANDOFF, backend-d's bank counts, the lead's full test run and commit, the lead's own check in the app (Section 8 items 10 and 11), then the live bank run (`--batch 10`, check `--results` takes a file).
- Open for Umar: should the manual وصولی and ادائیگی screens follow the buyer and seller rule (Section 14)?
- backend's stop point: done C1, C2, C3, limit 50, Entry, name, R1 to R6 (with `advance`). Last run: contract_fixtures 3, draft_engine 15, _b 11, _short 26 of 27 (e6 list test: its own assertion wrong), _t7 50 of 51 (backend-d's new-or-edit test, ahead of its code). Not yet compiled: L8 and s10 tests, the guard that an edit card never offers `advance`. Left: (a) e6 assertion, L8, s10; (b) `typed` on `-which`; (c) free state.rs, engine.rs, mod.rs for backend-d; (d) money review of R1 to R6 and the advance switch; (e) list, _c, _d, rest of the crate, domain, services assistant tests, golden_day, fmt, clippy; (f) HANDOFF. A typed party answer with no choices goes through the same side rule (frontend-d's question: no change).
- backend-d before the pause: S2, WP053, WP055, WP060 in and passing (draft lib 73, list 20, draft_engine 15, d_ventures 6, t7_ventures 7, t7 50 of 51: its new-or-edit test waits for its code). Lead decision: a list drafts beside an unread part only when that part is harmless chatter (no number, no name, no pointing word such as wali, matlab, jagah); anything else drafts nothing (FR-7.101). "arshad wali 500 kam kar do" goes to the model. Left: WP054 (ERR_SAME_ENTRY_IN_LIST), the new-or-edit question, money check, fmt, clippy, offline bank.
- backend-d's stop point: done E6, S2, WP053, WP055, WP060, bijli interim, bank rows R1 to R6. Not committable as is: its new-or-edit test fails (code not written) and `edit::exists` is unused (clippy). Left: (a) new-or-edit in state.rs, engine.rs, mod.rs after backend frees them; (b) ERR_SAME_ENTRY_IN_LIST (core/src/error.rs, gen:types, agreed with backend); (c) tell frontend-d both ids; (d) money check, fmt, clippy, offline bank.
- Resume order on "continue": backend (a) to (c) of its list and frees state.rs, engine.rs, mod.rs; backend-d its (a) to (d); frontend-d adds the texts for ERR_SAME_ENTRY_IN_LIST; backend finishes (d) to (f); then the lead's full run, commit, in-app check, live run.
- Side rule details (lead, 10-12-2026): R2 is only the same whole name on both sides. When the other side holds the exact whole name and the right side only a longer one ("arshad ko 3000 adaigi": buyer Arshad, seller Arshad Khan), nothing is filled: the wrong-side sentence with the right-side names as buttons (+ پیشگی on an ادائیگی). An edit of a saved entry keeps its party even if it is on the other side; only a newly typed party is held to the rule. Money review fixes: close names after not found are filtered by side; the reason is kept on the پیشگی switch.
12. S19: a reply with a draft or a list may also carry the answer to a read part of the same message; the panel shows the answer above the line(s) (backend-d and frontend-d, 10-12-2026).
13. A name in no account (E2E-75, v1.72): the asking line (party empty, amount kept, not-found words, close names), never saved. The bank scorer accepts this end. A list line that may change a saved expense asks new-or-edit on its own row; the other lines stay ready (L3).
14. "edit" on a list row answers with `list` (that row gone) plus `draft` (the edit line). A refused "edit" keeps the line or row asking and carries `edit_refusal` (E7). Offline bank after backend-d HANDOFF 2: 200 of 294 right, 0 wrong cards, 1 safe miss (WS09), 93 need the model.

## 16. Umar's design review (10-12-2026, PRD v1.73 FR-7.97)

Umar tested وصولی in the app: the logic is right, the design is not. Seen in his screenshots: the panel stretched across the whole window; the line at the far right and the buttons at the far left; the card a full-width strip stuck to the bottom; a chat line "میں نے کارڈ کھول دیا ہے: وصولی۔ دیکھ لیں اور محفوظ کریں دبائیں۔"; filler "اثر دیکھنے کے لیے ضروری خانے بھریں۔"; a full-width question box.

Wanted: premium, modern, clean, professional. Task T2b (frontend-d):
- D1. The entry (single, edit, list) is a **centered card inside the panel**, dialog style: compact (about 480 to 560 px wide for one entry, up to about 680 px for a list), even space on every side, rounded, a soft shadow, the conversation dimmed behind it. Never full width, never filling the panel.
- D2. The panel keeps balanced proportions for writing: it grows only as much as the card needs (for example about 760 px wide, full height under the top bar), never stretched across the window. At 1024 x 600 the card still fits its compulsory part.
- D3. Remove the chat line that announces the card, and the filler line. The Owner's message stays in the chat; the card is the reply.
- D4. Inside the card, top to bottom: a small header (type, e.g. "نیا اندراج · وصولی", and ✕ for رہنے دیں); the party and code; the amount large and clear; the effect line (balance before → after); the question, choice buttons, not-found or warning, inside the card; a footer with محفوظ کریں (`F10`) as the primary button and رہنے دیں beside it; مکمل فارم as a quiet link-style button. Lines aligned on one axis, no empty middle.
- D5. A missing input box is sized to its content (an amount box is short, a name uses the AccountPicker look), never full width.
- D6. Keyboard and focus as before: F10 saves, Esc is رہنے دیں, Enter answers the question; focus goes to the question box of the card when it asks, else to محفوظ کریں.
- D7. Both languages, 1366 x 768 and 1024 x 600; shots of: Umar's "ans ki 10k ki wasooli add krdo", "20k ki wasooli add krdo" (party missing), a not-found, a warning, an edit, a 3-line list and a 50-line list.
- D8. (Umar, 10-12-2026) The card is expandable: it starts compact and grows with what it must ask. A vague or unclear message that needs several answers (party, amount, type, date, a choice) makes the card taller, and wider up to about 680 px, to show the questions clearly one under the other; it shrinks back as each is answered. It stays centered with even space; past the panel height its body scrolls under the fixed header and footer, never covering the question box.
- Contract (D8): `DraftCard.questions: Vec<DraftQuestion>`, one per open input in `missing` order (key, ask, typed, choices); `question` stays the first; list row cards carry it too; each is answered by its own key, in any order (backend-d, frontend-d). PRD FR-7.98 v1.73 updated to show the open questions together.
- The 10-second واپس لیں after a save (FR-7.47, FR-7.97) is not built for vouchers or any assistant entry: no backend undo exists except bikri_undo, and the voucher screen lacks it too. It needs its own plan (a reversal for every entry type, money agent). Plan 114 adds کھولیں and پرنٹ only. To tell Umar.

## 17. Umar's test (10-12-2026): the writes do not understand. Fix plan W1 to W9

Umar tested two simple messages and stopped testing. His verdict: "I'm not going to test it again until you make it perfect, robust, proactive and smart." He gave full liberty on design, architecture and code for the writing part. Then the lead tests every section himself, with hard and native Urdu wording, before Umar tries again.

### 17.1 What he saw (question log ids 111 to 113)

| Message | What happened | What is right |
|---|---|---|
| "boon gahaq ke naam ka aik khata banao or uske account main initial amount 20k krdordo" | Name = the whole sentence in Urdu letters. Type asked (بیوپاری ringed) though he said gahaq. Opening balance asked with no amount. | New buyer (گاہک) "بون" (Boon), 20,000 opening. Only the side is asked, with the amount in the question: "20,000: بنام یا جمع؟" One press, then F10. |
| "khata add krdo" | Type offers ادھار رقم والا. "نام کیا ہے؟" shown twice. After بنام, a generic "ایک بات اور چاہیے۔" | Type: بیوپاری, گاہک, الگ کھاتہ (Umar: ادھار رقم is not a کھاتہ). One name question. After بنام: "کتنی رقم بنام؟" |

**Root cause (lead, from the log):** all three rows have `model_calls = 0` and `finish_reason = local`. The app's own quick reader took the messages and never asked the model. The quick reader is a rule list: it does not know "gahaq", it turned leftover words into the name, and it missed "20k" in this sentence.

### 17.2 The rules (Umar's liberty, 10-12-2026)

- **W1 Model first.** Every write message goes to the model, unless the quick reader explains every word of it (no word left over and no guess). One word it cannot place, and the model gets the message. The quick reader is only a speed aid for short, certain messages ("ans ki 10k ki wasooli").
- **W2 Never make a name from leftover words.** A name comes only from the model's `name` field or a whole-name match in the books. A sentence, or a part of one with words such as banao, khata, account, amount, initial, krdo, is never a name.
- **W3 Never ask what was given.** Every value in the message is filled: type, name, amount, side, date, head, garden, trip, partner. Only what is truly missing is asked.
- **W4 Every question names what it needs**, with the known values in it: "20,000: بنام یا جمع؟", "کتنی رقم بنام؟", "انس کون سا؟". No generic "ایک بات اور چاہیے" anywhere. No question shown twice: the name is one question (the English or Urdu spelling is made by the app and shown in the same box, NamePair).
- **W5 Mandi words.** The model and the quick reader know the words a commission agent types, in Urdu letters and Roman Urdu with common misspellings: گاہک = gahak, gahaq, gaahak, grahak, khareedar, kharidar, buyer; بیوپاری = beopari, byopari, bypari, zamindar, kisan, seller, maal wala; وصولی = wasooli, wasuli, vasooli, wusooli, lena, liye, aaye; ادائیگی = adaigi, adayegi, ada ki, diye, dene, payment; خرچہ = kharcha, kharch, expense; نیا کھاتہ = khata, account, naam, banao, kholo; ابتدائی بقایا = initial, opening, pehle ka, purana, baqaya, balance; numbers 10k, 10 hazar, das hazar, 1 lakh, sawa lakh, ڈیڑھ لاکھ. The list lives in one place each side (prompt glossary and `words.tsv`), with tests.
- **W6 A new کھاتہ** offers the types بیوپاری, گاہک, الگ کھاتہ only (Umar). ادھار رقم stays its own entry (FR-7.67), not a کھاتہ type.
- **W7 Opening balance of a new کھاتہ.** An amount given fills the amount. The side is filled only when the words say it ("us ne dene hain", "lene hain" = بنام; "us ke hain", "dene hain hum ne" = جمع). Otherwise one question with the amount: "20,000: بنام یا جمع؟" (rule 11: the app never guesses money).
- **W8 Proactive and smooth.** Best case: one message, one card, one press (F10). A wrong or unknown detail gets one exact question or a "did you mean" choice, never a generic box.
- **W9 Proof.** A new bank of hard, native write messages for every section: کھاتہ, وصولی, ادائیگی, پیشگی, خرچہ, ادھار رقم, الگ کھاتہ, شراکت دار رقم, باغات, مارکیٹ سفر, بکری on the index, edits, lists. At least 20 a section, with misspellings, mixed Urdu and Roman, long sentences, two things in one message, and wrong details. A live run with the model: every row right, or a correct question, and 0 wrong cards. Then the lead's own in-app test of each section, with screenshots, before Umar tests.

### 17.3 Tasks

| # | Task | Owner |
|---|---|---|
| W-T1 | W1, W2, W5 (prompt and words), W3 in the reader; the prompt change copied into D6 by the lead | backend |
| W-T2 | W4, W6, W7 in the card questions and their ask ids; W3 for the new کھاتہ card | backend-d |
| W-T3 | W4 on screen: one name question, specific question words, no generic text | frontend-d |
| W-T4 | W9 bank (new file `scripts/ai-eval/write-bank-native.tsv`) and the live runs, findings to owners | backend-d, after W-T2 |
| W-T5 | Lead's in-app test of every section, screenshots | lead |

### 17.4 Umar (10-12-2026): as few model calls as possible

Umar prefers no model call when the app can understand the message itself (less cost, faster). He also requires the flow to stay convenient and accurate. So W1 is refined:

- **The app's own reader is made strong enough to understand most write messages alone.** It knows every mandi word, misspelling and filler word of W5, and it reads a name only from a name slot: "X ke naam", "X ka khata", "X gahak", "X se", "X ko", or a whole-name match in the books. Example: "boon gahaq ke naam ka aik khata banao or uske account main initial amount 20k krdordo": khata banao = new کھاتہ, gahaq = گاہک, "boon ke naam" = name Boon, initial amount 20k = opening 20,000; every other word is filler. No model call.
- **The model is the safety net**, called only when a word is left that the reader cannot place. Accuracy wins over saving a call: the reader never guesses.
- **The bank reports the model calls per row.** Target: most short and normal messages need 0 calls; every row is right or asks the right exact question, with 0 wrong cards.

### 17.5 Umar's decision (10-12-2026), replaces 17.4

- **Model reads, app checks.** The app reads alone only a short write it understands word for word (example: "ans ki 10k ki wasooli"); the reader never guesses. Every other write goes to the model, which only understands it: kind, role, name as typed, amount reference (`q.nN`), side, date, head. The app then finds the name in the books (or takes it as a new name only for a new کھاتہ, from the model's name field), takes every amount only from the message's own numbers, does all money and checks every value. The model never writes a figure or picks a saved record by itself.
- **Write requests are not counted** in the 40 a day (PRD v1.74 FR-7.81, NFR v1.31 NFR-AI-5). The key's $20 credit limit is the guard.
- The bank still reports the model calls per row.

### 17.6 Umar's three flows (10-12-2026). Every design choice serves these; none is compromised

First, always: **understand the message clearly**, whatever the wording, Urdu letters, Roman Urdu or misspelling. No confusion, no misreading.

| Flow | When | What the assistant does |
|---|---|---|
| **F1 Clear** | Everything needed is in the message and right | Reads it all and shows the card to confirm. One press (F10). No question. |
| **F2 Wrong or unusual** | An amount that is negative, zero, has paisa, or is unusual; a name, garden, trip, head or partner that does not exist; a date in the future or in a closed day; a وصولی from a seller or an ادائیگی to a buyer | **Takes no action**: no card to save. Says exactly what is wrong in one line, and offers the fix where one exists (close names, پیشگی, مکمل فارم). |
| **F3 Vague** | Something needed is missing or unclear | Understands what it can, fills that, and asks only the precise missing items, each under its own clear heading with the known values ("20,000: بنام یا جمع؟", "کس گاہک سے؟", "انس کون سا؟"). Never a generic box. |

**Unusual amount (Umar's choice, 10-12-2026):** above Rs 1,00,00,000 (1 crore) in one assistant entry: stopped, "رقم بہت زیادہ ہے، مکمل فارم سے کریں". The limit is a setting the Owner can change. Above 10 times the largest entry that party ever had: one check, "کیا یہ رقم درست ہے؟", before the card; a new party with no entries has only the fixed limit. Negative, zero and paisa: always stopped.

The native bank tags every row F1, F2 or F3. Pass: every F1 row gives the right card with no question, every F2 row gives no card and the exact reason, every F3 row asks only the missing items. 0 wrong cards.

| Task | Owner |
|---|---|
| F2 limits: the 1 crore setting (default, setting, migration if needed), the 10× party check, the exact stop lines; tests | backend-d (with W-T2); money agent |
| The stop line and the "کیا یہ رقم درست ہے؟" check on the card; the setting in Settings | frontend-d |

## 18. Root cause and redesign (Umar approved 11-12-2026)

Umar's test "haroon ke khate main 50k add krdo" (log id 114): the model picked جنرل اندراج from 40 actions, its first call failed (ERR_FORMAT_INVALID), the second call's name and amount were dropped, and the card asked side, party, side and amount. 2 calls, 13 s.

**Root causes:** (1) the model is given an accountant's job (pick 1 of 40 entries) without knowing the party's role; (2) no rule for everyday vague verbs; (3) understood values can be dropped and asked again; (4) a format mistake costs a full round; (5) our tests were written by us and scored offline, so the real path (his words, model, app, card) was never tested before Umar.

### 18.1 The redesign (A to D)

- **A. The model fills one small fixed frame per entry:** `who` (name as typed), `amount` (`q.nN` only), `direction` (`took` from him, `gave` to him, `add` to his khata, `none`), `kind` only if he named it (wasooli, adaigi, peshgi, kharcha, khata, garden, trip, ...), `date` only if named, plus the few kind-specific words (head, garden, trip, partner, reason). The schema is strict per field, so a format mistake cannot happen.
- **B. The app picks the entry from the books with one table (Umar approved):**

| Party role (from the books) | Direction or word | Entry |
|---|---|---|
| Buyer | took / wasooli / us ne diye | وصولی |
| Seller | gave / adaigi / us ko diye | ادائیگی |
| Buyer or seller | **add to his khata** ("us ke khate main add") | **پیشگی** (Umar 11-12-2026: "add" means advance, for both) |
| Buyer or seller | peshgi named | پیشگی |
| Buyer | gave (not add) | پیشگی |
| Seller | took | the wrong-side question (R-rules of Section 14) |
| Any | none | one question, choices built from the role, name and amount filled |

  One answer: the card (F1). Two answers: one question (F3). None: stop with the reason (F2).
- **C. Hard guards, each with a test:** never ask what the message gave; never drop an understood value (it moves to the chosen entry); never prepare جنرل اندراج unless he names it (jornal, general entry, جنرل); at most one question round, with the choices built from the role, never a stack of generic boxes.
- **D. The new gate (runs until Umar says stop):** a real-user set of at least 300 native messages written by an agent that does not know the design (Umar's own messages included), each with the expected entry or question in plain words from the PRD. Run **live through the real app path** (his words, model, app, card), scored by: right card, questions asked, presses, wrong cards. Pass: 0 wrong cards, 0 questions for what the message gave, every F1 at one press. Each failure goes to its owner; rerun; repeat until Umar stops. Then the lead's in-app test of every section before Umar tests.

### 18.2 Tasks

| # | Task | Owner |
|---|---|---|
| R-T1 | A: the frame schema in `prepare_entry` (tools.json, system.md), strict per field; the reader of the frame; prompt diff to the lead for D6 | backend |
| R-T2 | B and C: the decision table and the four guards in the draft engine, with tests (Umar's three messages first) | backend-d |
| R-T3 | D: the real-user set `scripts/ai-eval/real-user-bank.tsv` (no knowledge of the code), then the live gate runner through the real app path and its reports | robustness |
| R-T4 | Card changes if any (one question round) | frontend-d |

### 18.3 Frame contract (backend, recorded by the lead 11-12-2026)

`prepare_entry` is `{"entries":[frame]}`, strict, every field required, `""` when not said:
- `who`: the name as typed, never a sentence.
- `amount`: `"q.nN"`, `"pura"` or `""`. A value that is not `q.nN` is used only if it equals one of the message's own numbers.
- `direction`: `took` (money came from him) | `gave` (money went to him) | `add` ("us ke khate main add") | `none`. From the shop's side.
- `kind`: `""` or one he named: wasooli, adaigi, peshgi, kharcha, udhar, alag_khata, sarmaya, bagh, safar, phal, jornal, account, udhar_person, item, packing, city, store, expense_head, adda, marka, narration, staff, commission_rule, agent_shop.
- `step`: `""` | new | qist | cost | sale | arrival | purchase | write_off | close (bagh and safar only).
- `role`: `""` | buyer | seller | khata (new account only, when he says it).
- `date`: his words for the day. `entry`: find_entry's `r1` or a record's name, for a change.
- `words`: `[{key, value}]` for anything else he said (head, partner, reason, paid_to, garden, trip, narration, phone1, city, opening_amount, line boxes).
- A call that fits the schema is never refused for format; an unknown key is ignored.

Split: backend writes `draft/frame.rs` (types) and the `prepare.rs` mapping of the frame into boxes (nothing understood is dropped). backend-d writes `draft/decide.rs`: `decide(run, question, &Frame) -> Decision::Entry(DraftAction) | Decision::Stop(FieldError)`; `DraftAction::Entry` is the one type question. A change (`entry` given) keeps the found entry's own action and skips `decide`.

### 18.4 Lead decisions on scoring (11-12-2026, from robustness's questions)

1. **A new entry dated in a closed day** ("kal" when the books are closed to yesterday): F2, no card, the reason in one line (rule 12, the open-day model; Umar's 17.6). **A change to a saved entry of a closed day** keeps FR-7.95: the card with the reason and sign boxes.
2. **A named kind wins over the direction table.** A buyer with the word adaigi is the wrong-side question with the پیشگی button (Section 14 R4, one press). The table's "buyer gave = پیشگی" is only for direction words with no kind named ("haroon ko 5000 diye").
3. **The opening balance is optional, so it is never asked unless he mentioned one** (initial, opening, baqaya, pehle ka) without the side or the amount. "naya gahak Bilal banao" gives the card with no opening question; "khata add krdo" asks only the kind and the name.
4. **A name that is two things** (adnan is a seller and a partner): one "which one" question with both, as scored. The sign word is never shown, said or used as a match.

- Contract change (backend, 11-12-2026): `step` value `write_off` is renamed `loss` (a tool check forbids a word starting "write").

### 18.5 Live gate 1 (11-12-2026) and decisions

Live run 1: 349 rows, $0.067, 255 right, 12 wrong cards, 32 needless questions, 35 no card, F1 at one press 120/188, F2 0 wrong cards. FAIL. Root causes: the model reads "X ke khate main" as الگ کھاتہ; the model answers some writes in text (past tense, gardens, trips); words he said are dropped (reason, phone, city, market, shares, item, qty). Fixes: backend (forced tool on writes with one forced retry, the khata meaning in the prompt, no dropped word), backend-d (a named kind whose record is missing falls back to the party of that name; an unknown expense head is F2 with close heads; a staff member for ادھار رقم gets the exact reason).

**Umar (11-12-2026):** "X ke khate main jama" means the same as "add": پیشگی, for a buyer or a seller.

**Umar (11-12-2026): the target.** The writes keep improving until at least 90% of the real-user set is right (315 of 349 or more), with 0 wrong cards, and the break set is passed the same way. Credits and usage are limited: fixes are batched by cause before a rerun; a rerun covers only the failed rows; one full run at the end; agents run targeted tests only.

**Umar (12-12-2026): the margin is only for minor failures.** Aim above 95% right (332 of 349 or more). The pass needs 0 critical and 0 high failures; only minor ones may stay, and never below 90%.
- **Critical:** a wrong card (wrong party, amount, side, kind or date), anything that would save wrong money, or an F2 case that gives a card.
- **High:** no card when one was due, a dropped value he gave, a missing or wrong stop reason, a question for something the message gave, more than one question round.
- **Minor:** one extra press on a message that was truly unclear, wording of a line, a slower answer.
- Contract add (lead, 12-12-2026): `AnswerOption.role` (buyer, seller, partner, khata, person and the other record kinds), so a "did you mean" choice shows the name, code and role. The partner type buttons use the screens' own words (سرمایہ جمع, ذاتی خرچہ).

### 18.6 Paused by Umar (12-12-2026)

Where each stood, to resume exactly from here on START:
- **backend:** batch 2 (guards G1 to G6, number words "pandra sau", lists M09/M15, needless questions T12/G20/G21/A06/A11/V15, clippy indexing in frame.rs and hear.rs, S08 phal rule) built; final targeted runs going; HANDOFF not sent.
- **backend-d:** batch 2 (near-name never auto-picked BK-Y01..Y10, partner type question, form-only stop, E12/E19/E27/S08/S09/M16/M17, V04/M02, W04 as it reasoned, AnswerOption.role) built; final runs going; HANDOFF not sent; role field to confirm.
- **frontend-d:** waiting for AnswerOption.role to show "ہارون (0021، گاہک)".
- **robustness:** waiting for both HANDOFFs, then `--retry` of Critical and High rows only.
- **Standing:** bank 286/349 (82%), Critical 14, High 49, Minor 18; break 31/62, Critical 8. Live cost so far about $0.12.
- **Order on resume:** both HANDOFFs, the retry run, fixes until 0 Critical and 0 High (aim above 95%), the break set once, one full live run, the lead's in-app check, then Umar.
- **Pause details (backend, R-T1c):** money-review fixes 1 to 8 in; S08 partner-fruit rule; "mat kaat"; prefind lot names; plain "nahi" as self-correction; G1 after list matching. fmt clean, clippy clean on assistant and domain. Not rerun after the last four edits: draft_engine_frame, _t7, _list. Then the HANDOFF, then the one final workspace run. Lead to copy 4 words.tsv seller rows into D6. Open for Umar: "25 hazar 500" (one number 25,500 or two?), T04 "aadha aadha" shares against FR-12.29.
- **Pause details (backend-d):** batch code done, fmt and clippy clean on the workspace; the final run was cut; rerun then HANDOFF. RU-G05 "aam" read as امرود (Critical) to trace in engine.rs or resolve.rs. Delete `$S/clone-target` at the end.
- **Resumed 12-12-2026 (START).** Lead rulings: "25 hazar 500" = one amount 25,500 (BK-V02; Umar to confirm). T04 "aadha aadha" out of scope: one question, no auto split. Quota is tight: targeted runs only, one retry live run, no extra review rounds.
- **Live retry 2 (13-12-2026):** bank 316/349 (90.5%), Critical 3, High 30, Minor 20, $0.119 total; break 61/72, Critical 0 (was 8), High 11, Minor 6, $0.027. All misspelled-name rows pass except Y08. Lead decision (FR-12.29, FR-7.98): a new garden or trip with no shares said takes the default shares on the card, no question. Batch 3 split: backend reading/ventures/lists, backend-d edits/routing/names/stops.
- **Batch 3 lead decisions (13-12-2026):** new garden or trip with no shares said = default shares, no question. Trip goods with no step = one type question (خریداری / بکری / نقصان). Several garden or trip entries in one message drop nothing (list rows, or the next card after save). "X ki <kind> N kar do" with nothing saved for X = a new card (payment karna = to pay; matches the expense two-way rule); with a saved entry = the edit; "aaj ki / pichli / wo wali" name an entry. Bank rows E12 and L08 changed to match; A06 asks type only; L04 (read path) is a follow-up.
- **Contract add (13-12-2026, batch 3):** several garden or trip entries in one message show one card at a time, nothing dropped, no model call: either the existing `card.then` carries the next prepared card, or `DraftCard.queued: number` plus command `assistant_draft_next { conversation_id } -> AskReply`, called by the frontend after a card with queued > 0 is saved or left. Trip-goods type buttons: `type:trip_purchase` خریداری, `type:trip_sale` بکری, `type:trip_write_off` نقصان.
- **Live retry 3 (14-12-2026):** bank 344/349 (98.6%), Critical 2, High 3, Minor 25, $0.127 total; break 67/72 (93.1%), Critical 2, High 3, Minor 7, $0.032 total. All misspelled-name rows Y01 to Y10 pass. P05 with a saved payment = the edit (ruling stands; row changed). Last rows: backend G01, G04, T21, S07, T01; backend-d E27, K27, M05. L04 (read path) follow-up.
- **Contract add (14-12-2026, last rows):** `DraftCard.queued?: QueuedEntry[]` (`{action, fields}`): the garden or trip entries waiting behind the card on screen, shown in a small "اس کے بعد" strip; they come back by `card.then` after save or leave. G1 counts the waiting cards. Garden and trip rows are not list rows (plan 113 5.3); the answer is the first card plus queued, and the gate accepts that for BK-G01 and BK-G04.
- **Final full live run (14-12-2026):** bank 320/349 (91.7%), Critical 3, High 26, Minor 24, $0.052, model calls mean 0.70, p50 2.8 s, p95 5.3 s; break 64/72 (88.9%), Critical 2, High 6, $0.015. The retry runs overstated the score: rows that passed once were not rerun, and the model varies between runs. Main cause class: the forced tool turns commands, gibberish and unclear words into a waiting type card (X05 X08 X10 X13 X16 K14 K27 P32 W48). Others: new names keep "adda"/"sabzi wala" (N34 N37), trip market (T02 T11 T19), edits answered as reads (E01 E03 E13), near names in vouchers (P04 M05), values dropped (T01 kiraya, M04), date "aj" (W26). Results: backend/target/ai-eval-real-user/live-2026-12-13T20-42-11 and live-2026-12-13T20-47-08.

## 18.x Root round (Umar, 14-12-2026: "do the round")

- backend: forced tool only on a clear write signal (unclear = refuse with reason or read); no value dropped (G1 blocks a READY card with an unplaced number); T02 "market" alone is not a trip; T11 T19 G07 G15 G20 T03 A03 A11 M13 S08 L05.
- Lead ruling N34/N37: role words ("sabzi wala", "adda", "adda wala", "bayopari") are never part of a new name. They hint the role only.
- backend-d: edits read by the app ("A nahi B thi", Urdu form, date change), never a read or a new card; near names in vouchers always asked; "aj" = aaj; V04.
- Then robustness: two full live runs (bank and break), Umar at the Mac.

### Root round live results (commit 5ba7027d, 14-12-2026)

| Run | Right | Critical | High | Cost | p50 / p95 |
|---|---|---|---|---|---|
| Bank 1 (live-2026-12-14T12-19-39) | 331/349 (94.8%) | 2 | 16 | $0.057 | 3.7 s / 8.2 s |
| Break (live-2026-12-14T12-25-55) | 67/72 (93.1%) | 1 | 4 | $0.014 | 3.7 s / 7.3 s |
| Bank 2 (live-2026-12-14T12-27-25) | 330/349 (94.6%) | 5 | 14 | $0.049 | 3.5 s / 8.1 s |

- Wrong in both bank runs: Critical G09, G22 (new garden name loses words); High L15, S15, W28, N11, N29, M16, S08, X10.
- One run only: K18, T11, X05 (Critical); E07, G05, K11, K27, K33, N13, N33, P14, M13, T12, W27, W51, X07, X18 (High).
- Break: V04 (Critical, cut tick lost); K04, G04, T01, M06 (High).
- Target 90% met. 0 Critical and 0 High not met.

### Critical round live results (commit 3385bd7b, 14-12-2026)

- Bank (live-2026-12-14T18-44-01): 338/349 (96.8%), Critical 0, High 11, $0.057, p50 3.6 s, p95 9.9 s. High: N10 N11 W27 W51 P33 L15 S15 S08 E09 M16 X10.
- Break (live-2026-12-14T18-50-21): 62 of 72 ran; the OpenRouter key hit its $4.00 total limit (403) on BK-Y01 to Y10. Over the 62: 57 right, Critical 2 (A01 khata way wrong, T01 freight dropped), High 3 (K04, L04, T03). BK-V04 passes.
- Next: backend fixes A01 and T01 (replay proof). Live recheck of the Y rows and A01, T01 when Umar raises the key limit.

### Small live recheck (commit a04aff71, 17-12-2026)

- 12 break rows only (BK-Y01 to Y10, BK-A01, BK-T01), live-2026-12-16T21-48-32: 12/12 right, 0 Critical, 0 High, $0.004.
- The full bank was not rerun on a04aff71. Its last full run (3385bd7b) was 338/349, 0 Critical, 11 High.
- Known gaps, High. Bank: N10 N11 W27 W51 P33 L15 S15 S08 E09 M16 X10. Break: K04 L04 T03.
- Result folders are kept in ~/MandiEvalArchive (backend/target was cleaned at Umar's request).

### Full bank on a04aff71 (17-12-2026, one run)

- live-2026-12-16T21-52-14: 328/349 (94.0%), Critical 1, High 20, Minor 26, $0.052, p50 2.8 s, p95 7.1 s.
- Failed in an earlier run too (11 High): K11 K33 M16 N33 P14 S08 S15 T12 W27 W28 X10. Wrong in all four full runs: M16 S08 S15 X10.
- New (1 Critical M15, 9 High): A01 G16 G20 K08 K15 L02 N30 P32 S02. In all ten the model's call differs from run 18-44-01. No sign that a04aff71 caused them.
- Cause: the model puts the same fact in another box and the app reads only one box. Examples: the reason in "for" and not "reason" (A01, K15); the item in "words" and not "who" (N30); "usman" returned as "عثمان" is not matched (S02); the kind left empty though he typed "udhar" (L02) or "band kar do" (G16).
- M15: the model sent the last amount (q.n6) twice, once with no name. The app gave the nameless row the name before it, so Abdul Rehman got 6000 that was Haroon's. Rule needed: one amount belongs to one row; a nameless row never takes a neighbour's name.
- Next, if Umar agrees: fix these in the app against the saved replies of all four full runs (no credit), then one live run.

## 19. Every-box round (Umar, 17-12-2026: "fix")

**Goal.** The app gives the same right card however the model words its call. One backend teammate. No live run by the teammate.

**Inputs.** Saved calls of four full bank runs in `~/MandiEvalArchive/ai-eval-real-user/`: live-2026-12-14T12-19-39, live-2026-12-14T12-27-25, live-2026-12-14T18-44-01, live-2026-12-16T21-52-14 (`results.json` holds each row's `calls`; `failures.tsv` the reasons). Expected answers: `scripts/ai-eval/real-user-bank.tsv`.

**Tasks**

- **E1 Replay.** One command replays the saved calls of a run through the current app code and scores it with `gate.mjs`. No network, no key. This is the measure for the round. `--retry` on a live run is not a measure.
- **E2 One amount, one row (Critical, M15).** An amount token belongs to one entry. When a call uses it twice, the row with a name keeps it and the nameless twin is dropped. A nameless row never takes a neighbour's name: it asks. Two people who truly have equal amounts ("haroon 1000, mani 1000") are two tokens and stay two rows.
- **E3 Read every box, then his words, before asking.** One shared step, not one patch per row. Before any question the app looks for the fact in every box of the call (`who`, every `words` key, `kind`, `step`), then in his own message. Covers: reason in "for" (A01, K15); item in "words" (N30); garden with extra words, amount sent as "rate" (G20); khata named in "head" (K08); kind or close left empty though he typed it (L02, G16); side word sent as a name (P32).
- **E4 Names in either script.** A name the model returns in the other script matches the record (S02, "usman" returned as عثمان). Exact match after transliteration only. A near name still asks, as now.
- **E5 Failed before too.** M16 S08 S15 X10 (all four runs), then K11 K33 N33 P14 T12 W27 W28.

**Limits.** Never fill a box by guessing. If two boxes disagree, ask. G1 (no number dropped) stays. No prompt or D6 change. No expected value in the bank is changed; if one looks wrong, report it to the lead.

**Acceptance**

1. Replay of all four runs: 0 Critical in each; High rows listed, with a reason for each one left.
2. No row that is right today in a replay becomes wrong.
3. A unit or engine test for E2, E3 and E4, each with the model's wording varied.
4. Touched test files, then `cargo test -p mandi-assistant` once, fmt and clippy clean.
5. The lead then runs one live bank (about $0.05).

### 19.1 All failures, four teammates (Umar, 17-12-2026)

Umar: fix every failure, also the older ones; run agents in parallel. This widens E5 to every row that was Critical or High in any saved run. A row fixed before must stay fixed in every replay.

All code paths are under `backend/crates/assistant/src/`. One owner per file. A fix that belongs in another owner's file goes to that owner as a message with the row, the saved call and the cause.

| Teammate | Files | Rows |
|---|---|---|
| backend | draft/frame.rs, prepare.rs, keys.rs, tests/robustness_real_user.rs, gate.mjs (replay only) | E1, E2 (M15), E3 shared step, E4; A01 A03 K08 K15 L02 N30 P32 S02 |
| backend-2 | draft/hear.rs, hear/ventures.rs, hear/more.rs, edit_ventures.rs | gardens and trips: G05 G07 G09 G15 G16 G20 G22 T02 T11 T12 T19, BK-G04 BK-T01 BK-T03; BK-A01 |
| backend-3 | run.rs, runtime.rs, draft/hear/guards.rs, hear/edit.rs, edit.rs, stops.rs | refusals, edits, reads, no answer: X05 X07 X08 X10 X13 X16 X18, E03 E07 E09 E13, W28 W51 P14 P33 N33, BK-K04 BK-L04 BK-M06 BK-E01 BK-V04 |
| backend-4 | draft/engine.rs, decide.rs, list.rs, resolve.rs, find.rs, phase_b.rs, phase_c.rs, close.rs, state.rs, action.rs, mod.rs | parties, lists, new accounts: S08 S15 L15 W27 M04 M13 M16 K11 K14 K18 K27 K33 N10 N11 N13 N29 N34 N37, BK-L05 BK-M05 |

Each teammate puts its new tests in its own new file: `tests/every_box_1.rs` to `every_box_4.rs`.

**Minor rows.** Most are allowed by the bank ("may ask ...") or by Umar's own rule (a near name is always asked: W21, W25, V14, Y rows). They are not failures. Drop a minor question only where the fact is certain: `ans` in a وصولی is the buyer Ans, for example, is not certain when an الگ کھاتہ has the same name.

**Checks.** Each teammate runs its own test file, the touched test files and the replay. Only `backend` runs the whole crate, once, when all four are done.

## 20. Every card can be finished and saved (Umar's bug, 17-12-2026)

**Bug.** "aik bijli ka kharcha add krdo" asks "بجلی: کتنی رقم؟". Umar typed 30000 and محفوظ کریں stayed locked. `DraftQuestion.tsx` sends a typed answer only on Enter (form submit). Nothing on the card says so, so to the card the amount is still missing. Every question with a typed box has this, on the single card and on list rows. `NameQuestion.tsx` is the same kind.

**Why no test caught it.** Every unit test that types an answer also presses Enter. The live bank scores the first card only, never the answer and the save.

**Rule (FR-7.98, FR-7.99).** What he typed counts. He never has to know about Enter.

1. While a question box holds text, محفوظ کریں is pressable (if nothing else blocks it). Save, or F10, first sends every typed answer that is not sent yet, in order, then goes on.
2. If every typed amount is plain digits (what he sees is what is saved), the card is complete and there is no warning and no "is this right?", the same press saves. One press, one entry.
3. Otherwise (text such as "30 hazar" or "dhai lakh", a warning, a near name, a refusal, another question) the press does not save. The card shows what was read, and he presses Save again. The app never saves a figure he has not seen.
4. Enter works as before. Leaving the box (Tab, or a click elsewhere) also sends the answer.
5. An answer is never sent twice, and a double press never saves twice (NFR-REL-1). Text he changes while an answer is on its way is not lost.
6. Save never looks dead with no reason: while it is locked, the card says in one short line what is missing.

**Tasks**

| # | Task | Owner |
|---|---|---|
| F1 | The rule above on the single card, the list rows and the name question; words in ur and en | frontend |
| F2 | Audit: every card form and every question kind (typed, buttons, names, reason, sign, partner code, date, shares, list row, edit card, queued entry) finished with the mouse only, and with the keyboard without Enter. Fix what is stuck | frontend |
| Q1 | Backend end to end: for every bank row whose card asks something, give the missing answers through `assistant_draft_answer`, save through the real service, and check the saved row, the amount and the balanced journal | robustness |
| Q2 | Frontend end to end: the same on the real components, mouse only, both languages, all card kinds; a test fails if a filled card cannot be saved | robustness |

Q1 and Q2 are tests for this bug class, not the review gate.

**Acceptance.** Umar's exact case in both languages: type 30000, click محفوظ کریں once, one shop expense of 30,000 under بجلی is saved. No card kind can be left filled and unsavable.

## 21. More from Umar's own test (17-12-2026)

1. **"usman name ki capital add krdo" asks which party.** Usman is a partner and is named. Right answer: سرمایہ جمع, partner عثمان, asks only the amount. "name ki", "naam ki", "ke naam pe", "ke naam se", "wale ki", "sahab", "bhai" are words around a name, never part of it and never a reason to ask. Owner: backend-4, with a line for backend (frame.rs) or backend-2 (hear.rs) where needed. It must work for every party kind, not only a partner.
2. **The largest amount.** Today the assistant stops above 1 crore (FR-7.99) and every screen takes up to 1,000 crore (Code Standards, Money). Umar wants a maximum such as 5 crore. **Umar's answer: the whole app** (PRD v1.78: FR-6.4, FR-7.99, A105, E109). Task L1, owner `backend`, after its own hand-off, with the money-calculations agent before and after:
   - `core::money`: a new `MAX_TYPED_RUPEES` = 50,000,000 for `parse_rupees`, the result of `parse_sum`, and the `max` value of `ERR_AMOUNT_TOO_LARGE` on a typed value. `MAX_RUPEES` (1,000 crore) stays for calculated amounts, amounts in words, figures, forecasts and exports. Check each use and say which of the two it needs.
   - The assistant's entry limit: default 5 crore (`DEFAULT_ENTRY_LIMIT_PAISA`), the setting takes at most 5 crore. With both at 5 crore the Owner sees one clear message. A typed amount above 5 crore says the most is 5 crore and does **not** point to the full form, because the form refuses it too. The full form is offered only when the form would take the entry: the Owner set a lower limit, or an entry of several lines has a total above the limit.
   - Worked numbers: 5,00,00,000 accepted; 5,00,00,001 refused, `max` 50,000,000; "3,00,00,000+2,00,00,000" accepted; "3,00,00,000+2,00,00,001" refused; a بکری of two lines of 3 crore each gives a total of 6 crore and saves; a saved amount above 5 crore still opens, prints and reports.
   - Tests that expect 10,00,00,00,000 as the typed limit change to the new limit. This is Umar's requirement change. No golden number (Code Standards 9.2) changes.
   - Bank rows N26, W36, P23, V24, K22, L14, G14, T18 say 2 or 5 crore, which is allowed now: `robustness` changes them to 6 crore.
3. **A fresh bank (Q3, robustness).** The 349 rows are now the rows we tune on, so their score is no longer an honest measure. Write 200 new messages in Umar's own style (`scripts/ai-eval/fresh-bank.tsv`): short, filler words, "krdo", no amount, "name ki", mixed script, misspelt, two things at once; every entry kind. The builders do not see it before its first live run. Each row says what must be on the card and what it may ask.
4. **"aik naya gahaq ali naam ka khata bana do us main 50k add krdo"** gave Umar a card about an advance or lent money and asked the amount. On the test books the same message gives the right card (new buyer Ali, opening 50,000, asks only the side), alone and after other messages. So the fault is in something the test world does not hold: his own books (a name that already exists, a person with two roles) or the older build he ran. He tries it again on the newest build and sends the picture.
5. **Live probe** (15 messages in Umar's style and 8 pairs in one chat, $0.004; saved in `~/MandiEvalArchive/umar-probes/`): 14 of 15 gave a sensible card. UM-14 "ali naam ka naya banda add kro jis ne udhar lena hai 5000" ends in `not_understood` after three calls: it must open a new ادھار رقم person. Owner: backend-4.
6. **Test world (robustness, with Q3).** The fresh bank also runs on books like Umar's: one name in two roles (a partner who is also a buyer; "ali" that exists as a seller when a new buyer Ali is asked), and 30 rows are the second or third message of one chat, some with a card still open.
7. **Umar's decision (PRD v1.79, FR-7.98).** The amount given with a new account is its opening balance: بنام for a گاہک, جمع for a بیوپاری, no question, the card says in words who owes whom. His own words win. Another kind of account, or no role said: ask. Owner: backend-4 (the side) and frontend (the words on the card, if missing). Bank: N17 is a ready card, بنام; N13 asks only the role, and the side follows from the answer.
8. **Bank rows changed by Umar's two decisions** (checked by the lead against PRD v1.78 and v1.79): amounts N26 W36 P23 V24 K22 L14 G14 T18, text only S11; side not asked U02 N13 N17 N19 N20. Scores of older runs are compared only after they are scored again with the new rows.
9. **Follow-ups from backend-3's money review** (older behaviour, not part of this round):
   - A receipt filled by the "whole balance" button is not compared with the live balance again at save. If another receipt of that buyer is saved in between, the extra stays as his credit.
   - A buyer and an الگ کھاتہ with the same name: the app takes the buyer and does not ask.
10. **Finish test (robustness, Q1 and Q2, 17-12-2026).** Screens: 92 of 92 card cases saved by mouse in ur and en (the code before F1 failed 90 of 92); 184 of 188 pass, the 4 others wait for L1. Backend: 133 asking cards, 121 saved, no double save, books balance. Not saved: 4 edits that need the sign, 6 with no right answer in the test books, 2 real bugs (V21, W31: Cash Buyer offered as a close name, then refused). Lead decisions:
    - An amount above the limit typed into an open card keeps the card; the refusal stands under the box (E109). Owner: backend-4.
    - A choice that the save refuses is never offered. Owner: backend-4.
    - Follow-up, minor: "ehsan ki wasooli 20k" offers Abdul Rehman, which is not a close name.
11. **The kind comes from his words** (found by backend-3). "karim ki peshgi 18000 kar do" with an empty kind from the model opened ادائیگی. That is a money fault: an open advance lowers the partners' totals (PRD FR-17.13). Rule: with one kind word in his message, that kind wins over an empty or another kind from the model; with two kinds for one entry, ask. Owner: backend, before the final pass.
12. **Next step, with L1** (contract changes, agreed by the lead):
    - `AskReply.closed_draft: Option<String>`: the draft id that the chat has just closed ("faraz wali hata do" with one open card). The panel takes that card away and shows one short line. Owners: backend-3, then frontend.
    - "faraz wali rehne do" takes a row off an open list, as hata do and nikal do. Owner: backend-4.
    - Any of backend-4's items that are not in at the freeze: over the limit in an open card or list row, no stock, the reason of a bad amount.
13. **Fill only when sure** (lead decision after two money reviews found wrong cards that all tests had passed). Lists of exception words always miss one, so the rule is turned around:
    - One number of a message has one use.
    - Trip freight, the total of a garden or trip sale, and "the whole balance" are filled only from a closed set of sure forms in which the app knows every word (PRD FR-7.81). Any other word, unit, fraction or percent beside the number: the box is asked and nothing is filled. A freight he named is never silently 0. Nothing is multiplied.
    - The check is the same for the app's own reading and for the model's value, in whatever box it comes.
    - Paid and not paid in one message: a card only for the part that is clearly done. In doubt no card, and `assistant-one-at-a-time` says why.
    - Adaigi to a name that is only an expense head is a دکان خرچہ. Peshgi with money going out is always پیشگی (FR-15.7).
    - Short cards show what is saved before Save can be pressed: a جنرل shows each line with its side and amount.
14. **From backend-4's money review (clean).** L1 also covers: "0 rupay", a Unicode minus and "6 crore" typed in a card box each give their own reason, not "not a number". Follow-ups, minor: "naqdi mandi se 5000 wasooli" says not found but not why; an expense head matched only by sound is taken without a question (the card shows it).
15. **Decided while fixing point 13.** A message that mixes a done and a not-done part gives no card and `assistant-one-at-a-time`, with no model call ("plan B": two versions of a part rule failed the money review). "akram ne 5000 diye, 3000 baaki hai" is different: one card of 5,000. Plan words (hogi, dega, karega, wada, pending, baad mein) mean not done yet, never in a question. Next step, with L1:
    - "pura baqaya" that must be asked shows a "پورا بقایا" button with his figure (a new choice, and a text in the frontend). Owners: backend-3, frontend.
    - "akram se 5000 wasooli, rasid nahi di" gets no card today, because the app cannot tell safely what the "nahi" belongs to. Look at it again when the message holds one number only.
16. **Accepted on 17-12-2026.** A freight, labour or other cost he types as 0 in its box is "none" and is taken; every other amount still needs more than 0. A plan word stops a card only when it speaks about the number ("3000 wasooli kal hogi"), never when the money has moved ("5000 liye, agle mahine wapas karega"). Every party the app offers is one the save accepts, tested over all seed accounts. Next step: a پیشگی to a name that is only an الگ کھاتہ says who he is ("انس الگ کھاتہ ہے") with a fix, not only "not found" (backend-4, text by frontend).
17. **Next step, small.** The purchase preview gives the total cost per line only. Backend adds one whole-entry total cost beside "paid now" (money-calculations agent first, the sum of the lines' total costs, nothing else), and the short خریداری card shows it. The frontend never adds the lines itself.
18. **First items of the next step: money that has not moved, part 2.** Plan and worked messages before code, then the money review. Open today:
    - "akram ko 3000 dene hain", "ali se 5000 lene hain": owed, not paid. No payment card. But with a new khata the same words are the opening balance ("naya gahak ali, 5000 lene hain").
    - "3000 mein se 1000 diye": the payment is 1,000, never 3,000.
    - "5000 ka cheque bounce ho gaya": no receipt; say what he can do.
    - "agar ... to likho": no card for a condition.
    - With a card or a list open, a mixed message is refused in words, but the done amount must be named in that line, so it is not lost.
    The whole balance fills by itself only when the name stands first ("haroon ne pura baqaya de diya"). Other orders ask the amount; the "پورا بقایا" button of point 15 makes that one press.
19. **More cases for point 18** (fourth money check, 250 inputs). Still give a card today: "arshad 3000 jama karwa dega", "3000 hafte mein dega", "3000 de ke jayega", "3000 ka wada diya", "ke 3000 udhar hain", "ke 3000 agle hafte". Wrong reason today, safe: "5000 ka wada nibhaya", "5000 pending tha, aaj aa gaya", "akram se 5000 wasooli, rasid kal dunga". A word list for plans can never be complete, so the next step looks for a positive rule instead: a payment card needs a done verb or an order that belongs to the amount.
20. **The next step's rule for points 18 and 19** (proposal by backend-3, decided by the lead). Built only after the first live score of the unseen bank.
    - For kinds that move money, a card needs a done verb or an order that belongs to the amount, or his short daily form: name, amount, the entry's noun ("akram 5000 wasooli", "bijli 2000"). Every word beside the amount must be known. So dega, hogi, wada, pending, dene hain, hafte mein and baaki need no list.
    - A clear plan, debt or condition (agar, jab): no card, and the line says why. A word that is only unclear, like a note after the amount ("usman zaati kharcha 3000 shadi"): the card opens with one question, "has this money moved?", and two buttons, yes and not yet. This needs a new reply type: the lead writes the contract.
    - "3000 mein se 1000 diye" is 1,000. A correction in the message is read on the corrected text. A new khata is not touched: "naya gahak ali, 5000 lene hain" stays the opening balance, بنام.
    - Cost on the known banks: under 2 percent of the rows with an amount get one more question.
    - Where: a pure function in guards.rs, called in prepare.rs per row, after the size, minus and date checks. Money review before the hand-off.
    - Also here: the refused answer in an asked money box says "پوری رقم لکھیں، مثلاً 4,500۔ ایک نگ کا ریٹ یہاں نہیں چلے گا۔" / "Write the whole amount, for example 4,500. A price for one cannot be used here."
    - Note on the test: on 17-12-2026 backend-3 read the unseen bank while writing this, after its code was finished (07:10). The first live score must run on this round's code, before this step is built.
21. **State after the money review of 17-12-2026, 09:15.** 199 garden and trip wordings, each with the model's number in every box (5,249 runs): wrong 1,055 before the closed rule, 83 after it, 0 is the bar. Decisions for this round:
    - A free word is never taken as a name: "dono bagh ka kiraya 1500" became a cost. Names come only from his books, in the next step. Until then a garden or trip message with a name asks its freight or total. RU-T12, BK-T03 and "pump bagh ... 5 peti 6000" ask the total; they stay counted as faults.
    - An owed number is left out only when the message ends at "baaki". "arshad ne baaki 3000" is money paid and is never dropped.
    - A question about a person ("faisal gahak ka bakaya") never shows a figure when two accounts of different names fit: the app asks which one. One person who is both, under one name, is settled by the role word.
    - Next step, names from his books: items, packings, parties, gardens and trips, both scripts, exact whole words; only after "N peti" and before bagh or safar. The shop's name before "wali dukan" needs a closed check too (harek, aadhi, dono). Everyday words come from the 349 bank, the break bank and the PRD only.
22. **Done on 17-12-2026 (backend-3).** One person who is seller and buyer under one name keeps his pre-read and is settled by the role word. Two accounts of different names are never settled by it: the app asks which one, with no figure.
23. **Design of "money that has not moved" (backend-3, 17-12-2026; replaces the word rules of points 18 to 20 when built, after the first live score).** Each money number has its own clause.
    - **Card at once:** a done verb (diya, mila, jama, ada ...), an order to the app (kar do, likho, add ...), or his daily form: name, amount and entry noun, every other word known.
    - **No card, a line:** only short plain shapes of a plan or a debt, such as "3000 baaki hai".
    - **Question:** everything else, and a plan word together with a done verb or an unknown word. A word missing from a list costs one question, never a lost number or a wrong card.
    - **The question:** one per row, one at a time. «ہاں، ہو چکا» makes it an ordinary card; Save is still the next press. «ابھی نہیں» drops the row and shows its line. The focus starts on «ابھی نہیں». A new message while the question is open counts as «ابھی نہیں» and keeps the line. No model call.
    - **Left-out lines:** every money number of 100 or more ends in exactly one place: a card, an empty box that asks, the question, or a line with its reason (still owed, not yet, part of a whole, already on the card). Example: "3,000 نہیں لکھے: ابھی باقی ہیں". No number is left out in silence.
    - **What goes away:** `owed_numbers`, `stated_numbers`, `done_numbers`, `what_is_said` and their word lists. W9 (one number, one use) stays.
    - **Cost, counted roughly on one saved run:** of 290 rows with an amount, 6 clear rows would get a new question (2.1%), all "entry noun + amount + a note word", such as "usman zaati kharcha 3000 shadi".
    - **Lead's decision on those 6:** they give their card at once, because flow F1 is first. A note word after a cost noun and its amount is accepted when (a) the word goes into the note or reason box of the card, so he sees it before Save, and (b) the clause has no plan or debt word and no word with a future ending (-ga, -gi, -ge, گا، گی، گے). Otherwise the question. The real count is made on the saved runs when it is built; bar: no clear row of the bank gets a new question.
    - **First test:** the wordings of the money reviews (25, 12 and 5), each with a card, a question or a line.
    - **An empty box excuses a number only when the card really asks for it** (it stands in `missing`). Found on 17-12-2026: the optional opening balance of a new account excused every lost amount ("naya gahak bilal banao, limit 50000, pehle ka baqaya 12000" lost the 12,000 when the model gave only the limit). Fixed at once for that box; the general rule comes with this point.
24. **Final money review of this round (17-12-2026, tree of 11:36:19).** 199 main wordings, 5,249 runs: right 579, asked 4,290, refused 380, wrong 0 (before: 1,055, then 83, then 3). Repeats (W9) 0 of 376, expense words 0 of 836, lost second amounts 0 of 234. Wider probes: nothing new of weight.
    - **Open, next batch (backend-2):** two numbers of the same value are treated as one. "kiraya 1500, mazdoori 1500" beside a purchase loses the labour without a word (40 of 60 runs); "1500 rate ... kiraya 1500" queues a second 1500. Fix by place, not by value.
    - **Open, first tests of point 23 (backend-3):** o1 "akram ne 5000 diye, 3000 baaki hai, arshad ne 3000 diye" when the model points at the owed 3000; o2 "... 3000 baaki hai, akram ne de diye" with one row.
    - **Open, later:** "do" (two or give) beside a number; "2 qistein 5000 ki".
25. **Contract: a number that is on no box of the card (approved by the lead, 17-12-2026).** Built in this round by backend-3 (prepare.rs, frame.rs, core error code, and these lines of state.rs and engine.rs `shown_card`) and frontend (text only).
    - **When:** the model was told once that a number of the message is in no box, and its second answer loses the same number. The app stops asking the model. The card comes as it is, after 2 calls at most. Before: 6 calls (about 15 seconds) and no answer. It holds for every kind of card and for a row of a list.
    - **Contract:** one new `ErrorCode`: `ErrAssistantNumberLeftOut`, sent as a warning in `DraftCard.warnings`, field = none of the boxes (the card itself), value `line` = the part of his message with the number, as he typed it. It stays on the card when the card is read again, and it goes when the number stands in a box. No new field, no new command.
    - **Text:** ur "آپ کے پیغام کا یہ حصہ اس کارڈ میں نہیں آیا: {$line}", en "This part of your message is not on this card: {$line}". Shown as the amber note of every warning; Save asks "ہاں، پھر بھی محفوظ کریں" as for every warning (FR-7.99).
    - **With it:** the optional boxes (opening balance, weight, paid now) no longer excuse a lost number, and "limit 50000, pehle ka baqaya 12000" puts 50,000 in the limit and 12,000 in the opening balance in one call.
26. **L1, the 5 crore limit: decisions (lead, 17-12-2026, after the money review on paper).**
    - A typed sum is checked by its result (FR-6.4): "6,00,00,000-2,00,00,000" is accepted.
    - The check is on what is typed. The paid amount of a cash buyer in a بکری edit is calculated (it can pass 5 crore through commission), so it is not checked. The paid box of a buyer who may pay less is checked.
    - Edit of an old account or garden header: an amount equal to the stored one is not typed, so it is accepted. Old entries above 5 crore are cancelled, not edited.
    - "Whole balance" above 5 crore fills nothing: the box is asked and the reason says the most is 5 crore.
    - A number above 5 crore after cheque, bill, parchi, phone, truck, account (closed list, both scripts) is no amount and stops nothing.
    - The Owner's stored lower limit stays; a stored higher one reads as 5 crore. A limit that was typed as exactly 1 crore, the old default, was never stored, so it becomes 5 crore.
    - Later: its own text for a calculated line above the largest total.
    - Open for Umar: two document lines (money agent Section 3.1, Code Standards 4.2) should say the same as FR-6.4 and the code.
    - **After the build (lead, 18-12-2026).** An entry saved earlier above 5 crore can be cancelled, not edited, except where the amount is untouched in an account, the opening grid or a garden rent. The "whole balance" and "oldest bill" buttons of the voucher screens can fill a balance above 5 crore; Save refuses it with the limit. Both are accepted: no such entry is expected in this shop. A money word after a cheque number makes it money ("cheque 60000000 rupay" is refused, "cheque number 87654321" is in no box). Bank rows above 5 crore now expect the refusal "the most is 5 crore" (N26, W36, P23, V24, K22, L14, G14, T18, where the amount is above it).
    - **Open, found on the way:** "akram se 25000 wasooli cheque 12345" is read as a change of a saved entry, because a second number follows "wasooli". A reference number must not count there. Owner: backend, right after L1.
27. **Contract: the totals of a list count only what "save all" saves (lead, 17-12-2026).** Owner: backend-4 (list.rs and the two inputs), frontend (sends the field).
    - `AssistantListRefreshInput` and `AssistantDraftAnswerInput` get `confirmed: string[]`, the draft ids of the rows he said "ہاں، پھر بھی" to. Empty when missing.
    - A row is counted in `totals` (count, money in, money out, cash after) only when it is ready and has no warning, or its id is in `confirmed`. An unknown id is ignored. `confirmed` changes only the totals; the save checks the warnings again by itself.
    - The screen sends the ids of the rows with his yes after each yes and each answer. It never adds or subtracts money.
   - **Addition (lead, 18-12-2026): `held: string[]`** on the same two inputs, `#[serde(default)]`. Some stops are known only to the form on the screen: cash below zero, a payment above what is payable, capital above the balance, a preview error. The screen sends the draft IDs of the rows it holds back for such a reason and that have no yes of his. The backend counts no row in `held`; `held` wins over `confirmed`; unknown IDs are ignored. A preview that is still reading is not held: it would make the totals jump. Example: cash 58,484 and a payment of 70,000 with no yes: count 0, money out 0, cash after 58,484. After his yes the row leaves `held` and stands in `confirmed`: money out 70,000, cash after -11,516. The screen asks for the list again when either set changes.
   - The five old list tests keep their numbers by sending the yes for the warned rows, and also assert the numbers before the yes (backend-4, 18-12-2026). These are not golden tests.

### 21.x Step 1 of 18-12 (committed fc441274): results and open items

- probe_money3 over the 199 bank, 5,249 runs: RIGHT 549, ASKED 4,074, NOTE 516, REFUSED 110, WRONG 0, ERROR 0, silent loss 0. Against mr9 (579 / 4,290 / 380): 270 refused runs now give a card with a note, and 246 asked or right runs now also carry a note.
- Open, never a loss or a wrong card (step 1b, after step 2):
  1. A number whose own box is asked is also on the note (178 of 512 note cards: qty or rate asked and "30" or "900" noted). One place only: the note skips a number whose own box asks.
  2. "30 peti ka kiraya 4500": the repeated 30 gets a note on a right card (111 cards).
  3. Button-filled boxes count in the amount check (a hit needs two equal values by chance).
  4. Urdu plurals of the count words (آدمیوں, مزدوروں).
  5. A cost on card B held by a different value on card A is not seen.
  6. Lines cut at names are not given back (false notes only); waiting-entry texts are not fully filtered.
- By design: a vehicle count ("kiraya 2 trolley 1500") owes no box and no note.
