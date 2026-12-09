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
The same short lines, one per entry, numbered. Ready lines show ✓, lines with a question show the question right under them. A totals line (ready count, money in, money out, cash after) stays fixed with the header. سب محفوظ کریں (`F10`) saves the ready lines in order. Up to 30 lines per message as now [A] (open question 1).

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
4. A missing input asks only that input, on its line. A list of 30 with one unclear row asks only on that row.
5. The panel grows to the large size for a write and goes back after.
6. مکمل فارم opens the real screen with the values filled.
7. E2E-71, E2E-76, E2E-80, E2E-82, E2E-83 numbers unchanged. All golden tests pass; no expected number changed.
8. Urdu and English, 1366x768 and 1024x600: no cut text, no horizontal scroll.
9. The live write bank: no wrong card, no amount the Owner did not type.
10. **Convenience, measured (Umar, 10-12-2026: "our purpose to make the convenience or easiness for commission agent must be fulfilled in a perfect accurate way").** Counted from the message sent to the entry saved:
    - a clear single entry: 1 press (`F10`), nothing else;
    - a clear list of any length up to 30: 1 press;
    - one missing input: type the answer + Enter, then 1 press;
    - one choice ("کون سا؟"): 1 click on the right name, then 1 press;
    - an edit: type the reason and the sign, then 1 press;
    - never a scroll to find the save button, never a form to read through.
    The app's reply with the short lines comes within the NFR 10a time for one model round (no extra round only to draw a card).
11. **The lead's own check in the real app before any report to Umar.** The lead runs Umar's two messages and one message for each section (انڈکس, روکڑ tabs, سرمایہ, باغات, مارکیٹ سفر, one edit) in the running app, counts the presses of item 10, and attaches the screenshots. Any extra press or wrong line goes back to the owner before Umar sees it.

## 9. Out of scope

New accounts from a voucher line (U4). Saving without the press (U1). Lists over 30 lines (open question 1). Windows checks are LOCAL-ONLY in the Mac phase.

## 10. Open questions for Umar

1. Umar said "we can add even hundreds of wasooli at a time". One message now takes up to 30 lines [A]. More than 30 asks to send the rest in another message. Raise it to 100? The model's reply grows with each line, so a 100-line message is slower (about 20 to 30 seconds) and costs more.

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
| L5 | More than 30 lines | The first 30, and "باقی اگلے پیغام میں بھیجیں" (until open question 1 is answered). |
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
| C7 | Panel closed, app locked | Unsaved lines closed, nothing saved. |
| C8 | No internet, model down or slow | What the app reads alone still becomes lines; the rest says the model is not reachable, try again. Write chips work. |
| C9 | Daily limit reached | App-read writes still work (not counted); the rest gets the limit words. |
| C10 | The backend refuses on save | The line shows the screen's own error on the named input. |
| C11 | Books changed between the line and the press | The save checks again; the effect line is refreshed before saving. |
| C12 | واپس لیں within 10 seconds after a save | That entry is reversed, per line. |
| C13 | English mode | The same lines, left to right, English names. |

### 11.5 Every section

For each of انڈکس, every روکڑ tab, سرمایہ, باغات and مارکیٹ سفر: one clear message (S1), one with a missing input (S2 or S6), one with a name not found (S9), and one edit (E3). Umar's two messages of 10-12-2026 are bank rows as they were typed.
