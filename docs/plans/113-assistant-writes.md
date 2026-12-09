# Plan 113: The assistant writes entries (Umar, 07-12-2026)

Status: **approved by Umar, 07-12-2026**, with his answers in Section 22. Phase 0 (two bugs, Section 0) is built first.

## 0. Phase 0: two bugs found by Umar (07-12-2026)

### B1. Critical: روکڑ hides the latest money

**What Umar saw.** بکری 7 (06-12-2026) took 47,900 paid on the spot (انس 21,000, عمران 26,900). On روکڑ he could not find it, and the last balance on the page read 922,960.

**What the lead found in the books (read-only check of the dev database).**
- The journal holds both cash lines of بکری 7 (journal entry 67: روکڑ بنام 21,000 and 26,900). Cash in hand from the journal: **916,360**.
- December has 6 cash entries: ادائیگی 3 (2,000 out), باغ کی قسط 2 (250,000 out), پیشگی 4 (200,000 out), پیشگی 15 after its edit (17,000 out), خریداری 2 (37,500 out), بکری 7 (47,900 in). Out 506,500 and in 47,900, which is exactly what the December heading shows.
- The page lists rows oldest first, 25 to a page, and opens on page 1 of 2. The last 3 December entries, with بکری 7, are on page 2. The heading counts all 6, so the money looks missing, and the last balance on page 1 (922,960) looks like the closing. The true closing is 922,960 − 17,000 − 37,500 + 47,900 = 916,360.

So no rupee is lost in the books, but the cash book misleads the Owner, which is as bad as a wrong figure. Fix:
1. روکڑ lists rows **newest first**, **50 rows a page** by default (Umar, 07-12-2026, after he confirmed the paging diagnosis). Page 1 holds the newest entries; each row keeps its balance after that row, so the top row's balance is the closing.
2. The closing (آخر میں روکڑ) is always shown, from the backend, and equals the tile موجود روکڑ and R12 for the same date. A test proves it after a بکری with money paid on the spot, a seller's نقد ادائیگی and a lot پیشگی.
3. A month heading split over two pages says so ("جاری، اگلے صفحے پر") and its count and totals stay the month's.
4. The totals row says what it totals (this page, or the whole filter) in words; the whole-filter totals come from the backend (B31).
5. Every row type of a بکری's cash (موقع پر جمع, نقد ادائیگی, پیشگی) is checked to show as its own row with its بکری number, on screen, in print and in the assistant's R12.
6. The money-calculations agent reviews that roker rows, cards, tile and R12 agree on fixtures with every cash posting type.

Worked numbers (the dev data, 07-12-2026): closing 916,360 = journal balance of 01010001 = tile موجود روکڑ. Page 1 starts with بکری 7, موقع پر جمع +47,900, balance 916,360.

### B2. ادھاری تفصیل print: the buyer name breaks into letters

On the R5 print the گاہک column is too narrow: the code sits above the name and the name breaks letter by letter ("نعما / ن", "عبد / رحما / ن"); the total label "کل ادھار، سب گاہک" breaks the same way. Fix: the code and the name on one line ("2 انس"), the name never breaks (no wrap; the column takes the width it needs, and the goods column gives way), the total label on one line. Checked in Urdu and English at A4, with a long name such as "عبد الرحمان ملتانی K".

## 1. Goal

Today the question panel only reads the books. Umar wants it to also **write**: add a khata, a وصولی, a خرچہ, a garden, a trip purchase, a capital entry, and so on, by plain words in the chat. It must ask the right questions, never guess, warn on anything unusual, and ask the code or the sign exactly where the screens ask them. It never deletes or cancels, and it never touches بکری.

The design in one line: **the assistant prepares the entry, the app checks it with the same functions the screens use, and the Owner saves it with one press.** The model never saves anything itself.

## 2. What Umar asked (07-12-2026)

| # | Umar's words, in short | Where in this plan |
|---|---|---|
| U1 | Write through the assistant in انڈکس, روکڑ (all its tabs), باغات, مارکیٹ سفر and سرمایہ | Section 4 |
| U2 | Not بکری: too many lots, commissions and checks to manage by chat | Section 4.3 |
| U3 | Delete never works through the assistant | Rule W1 |
| U4 | Editing works, but asks the credentials, like the screens | Rules W5, W6; Section 11 |
| U5 | A new entry is written straight away, except سرمایہ, which first asks the partner code | Rules W4, W7 |
| U6 | A weak request ("add a khata") is clarified by questions with choices (buyer or seller?) | Section 8 |
| U7 | Inputs come in two sections: compulsory and optional. If the compulsory ones are given, add it at once; optional ones can stay empty | Sections 7, 8, 13 |
| U8 | An unusual amount shows a warning | Section 9 |
| U9 | A person not in the accounts: say so. Never write on a name that does not exist | Section 9, W9 |
| U10 | Context aware: understands follow-ups and earlier messages | Sections 6, 14 |
| U11 | Fast and accurate, for writes and for reads | Section 14 |
| U12 | The card grows bigger for a write, so the whole form shows at once without scrolling | Section 7 |

## 3. Hard rules (never broken)

| # | Rule |
|---|---|
| W1 | **No delete, no cancel.** The assistant never cancels, deletes, undoes, makes inactive or moves to the dead amount. It has no tool for it, and the backend refuses a cancel that says it came from the assistant. |
| W2 | **No بکری.** No new بکری, later sale, carried lot, lot write-off, چکتا buyer, or any edit of them. پھل is allowed (it only takes from a lot's balance, as its own screen does). |
| W3 | **The model never saves.** Its new tools only prepare a draft and read. A save happens only when the Owner presses محفوظ کریں (or `F10`) on the card, and it runs the screen's own save command. So "no tool writes" stays true (Code Standards Q2). |
| W4 | **A new entry needs no extra credential**, except where the screen already asks one: سرمایہ (partner code), a closed day (reason and sign, FR-21.4), outside shop hours (reason and sign, FR-21.5), cash below zero (confirm, FR-6.7). |
| W5 | **Every edit through the assistant asks the reason and the Owner's sign**, on any day, also on today's entry. This is stricter than the screens on purpose (Umar U4). |
| W6 | **An edit of سرمایہ** asks the partner code as well as the reason and the sign. |
| W7 | **Never guess money.** Every amount on a card comes from (a) a number the Owner typed in the chat, (b) a number he types in the card, or (c) a screen button he asked for in words ("pura bakaya" fills the balance, as FR-7.58). The model can never put its own number on a card. |
| W8 | **Never guess a party.** A party, garden, trip, partner, item or head on a card is one exact record. Two to five matches: "کون سا؟" with buttons. None: "یہ نام کھاتوں میں نہیں". |
| W9 | **A voucher never creates a person.** A وصولی, ادائیگی, پیشگی, ادھار رقم or خرچہ on an unknown name is refused, with a button to make the account first (Section 9, X1). |
| W10 | **Same checks as the screens.** Every card is checked by the screen's own preview function, and the save runs the screen's own save function, in one transaction (CLAUDE.md rule 3). Nothing new is worked out for money. |
| W11 | **The sign and the code never leave the card.** They are typed only in masked card boxes, go straight to the backend, and never reach the model, the question log or any log. A question that contains the sign or the code is not sent (Section 10). |
| W12 | **Every saved entry is marked** "سوال پینل سے" (From the question panel) in the audit log, with its draft number. |
| W13 | **One draft saves once.** A second press, a repeated message or a crash can never save the same draft twice. |
| W15 | **No needless questions.** When one message gives every compulsory input clearly, the card opens at once with nothing asked (Umar, 07-12-2026). The assistant fills everything it can know for sure: today's date, the only open garden or trip, the head or partner named in the words, the party of the last message. It asks only what is truly missing or truly unclear. |
| W16 | **Proactive and smart.** It reads the whole conversation, understands follow-ups and corrections, offers the helpful next step ("اکرم کا بقایا 2,880 ہے، پورا بقایا؟"), names the warning before the Owner hits it, and never makes the Owner repeat what he already said. |
| W17 | **Corrections update the card.** While a card is open, any message that corrects it ("naam ghalat hai, arshad likho", "raqam 6000 karo", "reason bijli ka bill") changes that card in place and checks it again. Nothing is saved until the Owner presses محفوظ کریں. |
| W14 | **Nothing is hidden.** Every value the assistant filled is visible on the card and can be changed there before save (NFR-USE-27). |

## 4. Scope

### 4.1 Can write (new entries)

| Section | Actions |
|---|---|
| انڈکس | Everything the انڈکس holds (Umar: "every thing must be managed"): new seller or buyer account (with opening balance); item; packing; city; اڈا; مارکہ; store; narration; expense head; staff; commission rule; ادھار رقم person; الگ کھاتہ; آڑھتی دکان (for پھل). The chart of accounts tree is read-only on its screen too |
| روکڑ | وصولی; ادائیگی (to a seller, a buyer as cash lent, a payable khata); پیشگی (seller or buyer); خرچہ as دکان خرچہ, ذاتی خرچہ, ذاتی خرچہ واپسی, or payment of a payable khata (FR-16.15); پھل (for a partner or guests, from our shop's lot or another shop); ادھار رقم دی and واپسی; الگ کھاتہ رقم دی and رقم آئی; جنرل (with the sign) |
| سرمایہ | سرمایہ جمع; سرمایہ واپسی (partner code first) |
| باغات | New garden; قسط; باغ خرچ; دوسری دکان میں فروخت; مال آیا; close a garden (Q8) |
| مارکیٹ سفر | New trip; خریداری (one or more item lines); سفر خرچ; دوسری دکان میں فروخت; write-off of trip goods |

### 4.2 Can edit (reason and sign always, W5)

Every entry of 4.1 that its own screen lets you edit, with the same locks (FR-7.70 table): vouchers of every type above, account details and opening balance, list records, a commission rule no saved line uses, garden and trip headers, garden and trip entries while nothing of their goods moved on, a purchase, an arrival, the our-shop / other-shop split, the date to sell, a garden's rent (relief, FR-12.51). The date of an entry never changes.

### 4.3 Never (refused with fixed words and a button to the screen)

| Request | Answer |
|---|---|
| Any cancel, delete, undo, write-off undo | "میں کوئی اندراج منسوخ یا حذف نہیں کر سکتا۔ اندراج کھول کر خود منسوخ کریں۔" + button opens that entry |
| بکری, later sale, carried lot, lot write-off, چکتا buyer | "بکری کا اندراج بکری بک میں ہی ہوتا ہے۔" + button opens بکری بک (empty) |
| Make inactive or active, move to or from the dead amount | refusal + button opens the account |
| Day close, reopen alone, month close | refusal + button opens day close |
| Partner setup, shares, partner code, sign, settings, assistant key, backup, restore, password, the one-time openings fix | refusal + button opens that screen |

### 4.4 Reading

Everything the assistant reads today stays. Section 14 lists the reading improvements.

## 5. How it works

### 5.1 Who does what

| Step | Who | What |
|---|---|---|
| 1. Understand | The app first, then the model | The app's own word list catches clear requests ("akram se 5000 wasooli", "kharcha bijli 3000", "naya khata"). If it is sure, it builds the draft with **no model call** (fast, offline, not counted). Anything richer or unclear goes to the model, which calls the new tool `prepare_entry`. |
| 2. Find | App | Every name goes through the smart search (FR-7.40) in the right role. One match is used; more ask "کون سا؟"; none says so. |
| 3. Fill | App | Amounts are read from the Owner's own words by `domain::figures::question_numbers` ("5000", "5 hazar", "2 lakh", "دو لاکھ"). Text fields (a reason, a new name) must be words the Owner typed. |
| 4. Ask | App | Each missing compulsory input is asked with fixed, reviewed words and buttons where there are choices. A typed answer is read by the app first; the model is called only if the app cannot read it. |
| 5. Check | App | The card calls the screen's preview command. Errors show under their fields; warnings show on the card (Section 9). |
| 6. Credentials | Owner | Only where W4 to W6 say: the partner code box, or reason + sign boxes on the card. |
| 7. Save | Owner | One press on محفوظ کریں (focus starts on it when there is no warning). The screen's save command runs with `origin: assistant`. |
| 8. Done | App | The card turns into a short saved line: entry number, the party's new balance, cash after, buttons کھولیں, پرنٹ, and the normal 10-second واپس لیں (FR-7.47, pressed by the Owner, never by the assistant). |

### 5.2 One press, and corrections by chat (Umar, 07-12-2026)

- The filled card has **محفوظ کریں** (save straight away) and **تبدیل کریں** (change). تبدیل کریں puts the cursor in the card; the Owner can also just type the correction in the chat (W17), and the card updates in place.
- No questions are asked when the compulsory inputs are already given (W15).
- The card shows the amount in figures and in words, the party with his code, and the balance before and after, so a wrong reading is seen before the press.

### 5.3 Many entries in one message (Umar, 07-12-2026)

"aaj ki wasooliyan: akram 5000, arshad 3000, tariq 2500 ..." becomes one **list card**: one row per entry (up to 30 [A]), each with its party (with code), type, amount and its own checks.
- Rows that are clear are ready (✓). A row with a problem shows it on that row only: "کون سا؟" buttons, "یہ نام کھاتوں میں نہیں", a missing amount, a warning. The other rows wait; nothing is asked twice.
- Corrections by chat name the row: "teesri wali 2500 nahi 3500", "arshad ki jagah arshad K".
- **سب محفوظ کریں** saves the ready rows one after another, each its own posting and number, in the order written. It stops on the first row the backend refuses, keeps the rest unsaved and shows why. A row can also be saved or removed alone.
- Mixed types in one message are allowed ("akram se 5000 wasooli, bijli 3000 kharcha"): each row names its type.
- Totals of the card (count, sum in, sum out, cash after all rows) come from the backend.
- If the message is too unclear to split (no clear name or amount per line), the assistant asks before drafting: "یہ سطر سمجھ نہیں آئی: «…»".

## 6. The states of a write conversation

Every state has its own look in the panel, in both languages.

| State | What the Owner sees | Leaves to |
|---|---|---|
| S0 Idle | Question box, chips, and the new write chips (Section 7.5) | S1 |
| S1 Understanding | "سوال سمجھ رہا ہوں…" | S2, S3, S4, S10, S11 |
| S2 Which one | "کون سا؟" buttons for the party, garden, trip, partner or entry | S3, S4 |
| S3 Clarifying | One question with choice buttons, for example "گاہک یا بیوپاری؟", "دکان کا خرچہ یا شراکت دار کا؟" | S3, S4 |
| S4 Card, collecting | The card opens in the big size. Compulsory section on top, missing boxes marked "ضروری". The assistant asks for the first missing one in the chat line under the card | S4, S5 |
| S5 Card, ready | All compulsory boxes filled and checked. محفوظ کریں is active and focused | S6, S7, S8 |
| S6 Warning | Amber warning lines. The button reads "ہاں، پھر بھی محفوظ کریں" and the focus starts on "واپس جائیں" (as FR-6.7) | S5, S8 |
| S7 Credentials | Partner code box (سرمایہ), or reason + sign boxes (edit, closed day, shop hours) | S8, S7 |
| S8 Saving | Spinner on the button; nothing else can be pressed | S9, S12 |
| S9 Saved | Saved line with number and balances; buttons کھولیں, پرنٹ, واپس لیں (10 s), "ایک اور" | S0, S4 |
| S10 Refused | Fixed refusal words with the screen button (4.3) | S0 |
| S11 Not found | "یہ نام کھاتوں میں نہیں" with the 3 closest names and "نیا کھاتہ بنائیں" | S2, S4 (new account) |
| S12 Save failed | The error under its field, the card stays filled. Nothing was saved | S5 |
| S13 Left | "رہنے دیں" (Never mind) closes the card. Nothing saved. The draft ends | S0 |
| S14 Expired | A draft ends after 30 minutes untouched, on "نیا سوال", logout, idle lock or closing the app. Its card shows "یہ مسودہ ختم ہو گیا" | S0 |
| S15 Offline | App-only drafts and write chips still work; a request that needs the model says "اس کے لیے انٹرنیٹ چاہیے" | S0 |

Only one card (single or list) is open at a time. A new write request while a card is open asks: "پہلا اندراج ابھی محفوظ نہیں ہوا۔ اسے چھوڑ دیں؟" with "چھوڑیں" and "واپس".

## 7. The card

### 7.1 Size

- A write card opens the panel in a new **form size**: the whole height under the top bar and about 60% of the window wide (the large size at 1024 wide). The panel returns to its earlier size after S9, S10 or S13.
- The card is pinned above the question box; the conversation scrolls above it. The question box still never moves (FR-7.73).
- Target: every card fits without scrolling at 1366 x 768 and above, in both languages. At 1024 x 600 the compulsory section always fits. As built (07-12-2026, PRD v1.71): the card header with the buttons stays fixed and only the card body scrolls; the optional section never scrolls inside itself. A card with partner share rows or goods lines may scroll its body at 1366 x 768.

### 7.2 Layout

```
┌ نیا اندراج: وصولی ─────────────────────── [مکمل فارم] [×] ┐
│ ضروری                                                     │
│  گاہک: [0020 اکرم ٹول ٹیکس ✓]   رقم: [5,000]  پانچ ہزار روپے │
│  تاریخ: [07-12-2026]                                       │
│ اختیاری                                                   │
│  اگراہی والا: [    ]      تفصیل: [    ]                          │
│ اثر                                                        │
│  پچھلا بقایا 2,880 بنام → نیا بقایا 2,120 جمع                │
│  روکڑ 58,484 → 63,484                                     │
│ ⚠ یہ رقم بقایا سے زیادہ ہے۔ زائد 2,120 ان کا جمع رہے گا۔       │
│        [واپس جائیں]   [ہاں، پھر بھی محفوظ کریں F10]           │
└───────────────────────────────────────────────────────────┘
```

- Three parts: **ضروری** (compulsory), **اختیاری** (optional), **اثر** (effect: balances, cash, partner split, all from the backend preview).
- Two columns at 1366 and above; one column below.
- Every box is the shared component the screen uses (`AccountPicker` with `PartyCard`, money input, `RomanUrduInput`, `NamePair`, date input). The Owner can type in any box; a typed value is a normal typed input.
- Every amount shows its amount in words under it (FR-19.7), so "50,000" and "5,000" can never be confused.
- "مکمل فارم" opens the full screen of that entry with everything filled, for the rare field the card does not hold.

### 7.3 Keyboard

Same as the screens (`shared/keyboard`): `Enter` moves to the next box, `F10` saves, `Esc` leaves the card (asks first if something was typed), `Ctrl+↑` / `Ctrl+↓` still change the panel size. The focus starts on the first missing compulsory box, or on محفوظ کریں when nothing is missing.

### 7.4 Both languages

The card follows the app language and direction. Names show through `displayName`. A language switch keeps every value of the open card (F39).

### 7.5 Write chips

Under the quick questions, a second row: نیا کھاتہ, وصولی, ادائیگی, پیشگی, خرچہ, ادھار رقم, سرمایہ, نیا باغ, نیا سفر. A chip opens its card empty, with no model call and no count. They work offline.

## 8. Questions: compulsory and optional

### 8.1 Rules

- Ask only for compulsory inputs that are missing. Never ask for an optional input; it is a box on the card.
- One question at a time, shortest first, with buttons when the answer is a choice. The Owner may answer by button, by typing, or by typing straight into the card.
- A typed answer is read by the app as the input it was asked for: "5000" when the amount was asked, "bijli" when the head was asked. Only an answer the app cannot read goes to the model.
- If one message gives several inputs, all are taken at once. "tariq naam ka gahak, lahore, 0300..." fills type, name, city and phone; the card opens with nothing to ask.
- A question the Owner ignores (he asks something else) keeps the card open; he can come back to it.
- A correction before save changes the card: "nahi 6000", "reason bijli ka bill likho", "akram nahi arshad". After save, a correction is an edit (Section 11).

### 8.2 The first questions per request

| Request | First question |
|---|---|
| "khata banao", "add ledger", "naya account" | "کس کا کھاتہ؟" گاہک / بیوپاری / ادھار رقم والا / الگ کھاتہ |
| "kharcha add karo" | "کون سا خرچہ؟" دکان کا خرچہ / شراکت دار کا ذاتی خرچہ / ذاتی خرچہ واپسی / کرایہ یا مزدوری کی ادائیگی |
| "paise diye", "payment" (no type clear) | "کیا دیا؟" ادائیگی / پیشگی / ادھار رقم |
| "paise aaye" (no type clear) | "کیا آیا؟" وصولی / ادھار رقم واپسی / الگ کھاتے میں آئی / ذاتی خرچہ واپسی |
| "capital add karo" | partner code box first (if locked), then "کس شراکت دار کا؟" with a button per partner |
| "naya bagh" | "باغ کا نام؟", then the rent, then "عام حصے یا اپنے حصے؟" |
| "naya safar" | "عام حصے یا اپنے حصے؟" |
| "kharidari" with two or more open trips | "کس سفر کی؟" with a button per open trip |
| "list mein add karo" (unclear) | "کس فہرست میں؟" قسم مال / پیکنگ / شہر / اڈا / مارکہ / سٹور / تفصیل / خرچہ مد / عملہ |

## 9. Warnings and checks

Warnings never block; they ask, like FR-6.7. Errors block and show under the field.

| # | When | Words (Urdu) | Kind |
|---|---|---|---|
| X1 | Name of a voucher's party not found | "«فراز» کے نام کا کوئی کھاتہ نہیں۔" + 3 closest names + "نیا کھاتہ بنائیں" | Stop (W9). After the new account is saved, the voucher card comes back with the amount kept |
| X2 | Two to five matches | "کون سا؟" with name, tag, code, city, balance | Stop until chosen |
| X3 | وصولی more than what he owes | "یہ رقم بقایا سے زیادہ ہے۔ زائد 2,120 ان کا جمع رہے گا۔" | Warning |
| X4 | ادائیگی more than the net payable (FR-15.7) | "یہ رقم بقایا سے زیادہ ہے۔" | Warning |
| X5 | Possibly an extra zero: 10 times or more the largest amount of the same type for that party (or head) in the last 12 months, when at least 3 such entries exist [A] | "یہ رقم معمول سے بہت زیادہ ہے (پچھلی سب سے بڑی 3,000)۔ دوبارہ دیکھ لیں۔" | Warning |
| X6 | Same type, same party, same amount already saved today | "اسی پارٹی کی 5,000 وصولی آج 10:12 پر درج ہو چکی ہے (وصولی 14)۔" | Warning |
| X7 | Cash below zero (FR-6.7) | the FR-6.7 words | Confirm |
| X8 | Date not today | "تاریخ آج کی نہیں: 05-12-2026" | Warning |
| X9 | Date closed (FR-21.4) or outside shop hours (FR-21.5) | The sign is asked first (with the reason); a right sign opens the day, the entry saves, and the day closes again (FR-21.4, Umar 07-12-2026) | Credential |
| X10 | Over credit limit (a buyer's cash lent) | the FR-12.4 words | Warning |
| X11 | Return more than open (ادھار رقم, ذاتی خرچہ) | `ERR_RETURN_EXCEEDS_OPEN` with the open amount | Error |
| X12 | A new name like an existing one (FR-7.63, FR-10.7) | "ملتے جلتے نام: اکرم ٹول ٹیکس (0020)" + "یہی ہے" / "نیا ہی بنائیں" | Warning |
| X13 | A name spelt by rules only (FR-7.66) | "ہجے دیکھ لیں" on that word | Confirm |
| X14 | A trip or garden that is closed | `ERR_GARDEN_CLOSED` / trip closed words | Error |
| X15 | Commission rule overlap (FR-11.5) | the rule screen's overlap words, and the "test a rule" result | Warning |
| X16 | Inactive account or dead amount (FR-10.10) | the screen words | Error, except وصولی and ادھار رقم واپسی on a dead amount |

Every check is done by the backend preview; the card only shows it.

## 10. Credentials

- **Partner code (سرمایہ).** If the partner section is locked, "سرمایہ" opens the existing code box in the panel first (FR-7.82), before any question. Wrong codes count in the code's waits (FR-17.11) and go to the audit log. The unlock follows the screen rule: it ends on idle lock, logout or leaving.
- **Reason and sign (every edit, a closed day, shop hours).** Two boxes on the card. The reason is typed by the Owner there; it is never sent to the model (FR-7.83). The sign box is masked. A wrong sign shows "دستخط درست نہیں", saves nothing, and is in the audit log, as FR-21.4. The sign never shows anywhere.
- **Secrets in the question box.** Before a question is sent, the app checks its words against the sign and the 4-digit code. If one matches, nothing is sent and nothing is logged, and the panel says: "دستخط یا کوڈ سوال میں نہ لکھیں، کارڈ کے خانے میں لکھیں۔" The question box is cleared.

## 11. Edits

1. The Owner names the entry: "akram ki aaj wali wasooli 9000 kar do", "wasooli 14 ki raqam 9000", "bijli wala kharcha 3500".
2. The new read tool `find_entry` finds it by type, number, party, date or amount. One match is used; more ask "کون سا؟" with date, number and amount; none says "ایسا کوئی اندراج نہیں ملا".
3. The edit card shows the old and new value of each changed field, and the effect, from the screen's own edit preview (FR-7.70: "رقم 10,000 تھی، اب 9,000؛ اکرم +1,000").
4. Reason and sign are compulsory boxes on the card (W5). سرمایہ also needs the partner code (W6).
5. Save runs the screen's edit command. The entry gets its edit stamp (FR-7.71).
6. Refused as on the screen: a changed date, a locked entry (goods moved on), a used commission rule. The words say why and offer to open the entry.

## 12. Refusal words (fixed, reviewed, no model text)

Listed in 4.3. Plus:
- A write the assistant does not support (anything not in 4.1 or 4.2): "یہ کام سوال پینل سے نہیں ہو سکتا۔" + button to its screen.
- Two different actions in one message that cannot be split cleanly: "ایک وقت میں ایک کام بتائیں۔"

## 13. Catalogue: every action

C = compulsory (asked if missing). O = optional (a card box, never asked). D = default the app fills (shown, changeable). Services are the existing commands; the card calls the same preview and save.

### 13.1 انڈکس

| Action | C | O | D | Command | Notes |
|---|---|---|---|---|---|
| New seller / buyer | Type; one name (the other filled, FR-7.24); opening: "کوئی نہیں / بنام / جمع" and its amount when not none | Tag, father or firm, city, اڈا, phone 1, phone 2, address, linked account, opening is advance (seller), credit allowed, credit limit, default مارکہ, collector, note | Code (next free, FR-10.3), opening date today, credit allowed on | `accounts_save` | Opening posts through روکڑ (FR-10.9); X7, X12, X13. Umar's "debit or credit" is the compulsory opening question; "none" is a valid answer |
| ادھار رقم person | Name, person type (staff, garden owner, trip person, other), link (shop or partner) | Phone, staff record | Link shop | `lent_person_create` | |
| الگ کھاتہ | Name, link (none, shop, partner) | Note | Link none | `khata_create` | |
| Item | Name, group (پھل / سبزی) | Default packing | Sold by نگ | `masters_save` | |
| Packing | Name | Approx kg | | `masters_save` | |
| City, store, expense head | Name | | | `masters_save` | |
| اڈا | Name | City | | `masters_save` | |
| مارکہ | Mark text | Owner seller | | `masters_save` | |
| Narration | Urdu or English text (other filled) | Used in | | `masters_save` | |
| Staff | Name, job (منشی, اگراہی والا, مزدور) | Phone | Active | `masters_save` | An active munshi prints in headers; the card says so |
| Commission rule | Side, charge, method, value, from date | Party, item, group, to date, note | From date today | `rules_save` | Only the allowed combinations (11.2); X15; the card shows "test a rule" with one example line |

### 13.2 روکڑ

| Action | C | O | D | Command | Notes |
|---|---|---|---|---|---|
| وصولی | Party, amount | Collector, narration | Date today | `vouchers_save_receipt` | "pura bakaya" / "purana bill" fill as FR-7.58; X1 to X3, X5, X6, X16 |
| ادائیگی | Party, amount; reason only when the party is a buyer and Umar wants it (optional from v1.60) | Narration, reason | Date today | `vouchers_save_payment` | To a buyer it is cash lent (FR-15.11); to a payable khata as FR-16.15; X4, X7, X10 |
| پیشگی | Party (seller or buyer), amount | Expected goods, narration, "پچھلے بقایا سے کاٹیں" (seller) | Tick off (FR-15.13) | `vouchers_save_advance` | Buyer پیشگی saved as cash lent (FR-15.11) |
| دکان خرچہ | Head, amount | Paid to, narration | Date today | `vouchers_save_shop_expense` | Head not in the list: "«گیس» نئی خرچہ مد بنائیں؟" then continues (FR-7.69). Effect shows the partner split. X5, X7 |
| ذاتی خرچہ | Partner, amount, reason | Return by, taken by | | `vouchers_save_personal_expense` | Effect shows his کل رقم before and after (open, FR-17.11) |
| ذاتی خرچہ واپسی | Partner, amount | Narration | | `vouchers_save_personal_return` | X11 |
| Payable khata payment | Khata (کرایہ, مزدوری, منشیانہ, کرایہ سٹور), amount | Narration | | as FR-16.15 | Shows what the khata owes; X4 |
| ادھار رقم دی | Person, amount, reason | Return by | Link from the person | `vouchers_save_money_lent` | Unknown person: X1 offers "نیا ادھار رقم والا" |
| ادھار رقم واپسی | Person, amount | Mode (cash, salary), salary head | Mode cash | `vouchers_save_money_lent_return` | X11 |
| الگ کھاتہ رقم دی / آئی | Khata, amount, reason | Narration | | `vouchers_save_khata_out` / `_in` | |
| جنرل | Lines: account, بنام or جمع, amount (at least 2 lines, at most 10 [A]); reason and the Owner's sign | Narration per line | | `general_preview` / `general_save` | Must balance; card lists every line with its balance after and the partner share effect (Umar allowed it, 07-12-2026; the sign as recommended) |
| پھل | For (a partner or guests), source (our shop or another shop), the lot (our shop) or the آڑھتی دکان (another shop), item, packing, qty, rate | Weight, کل کٹوتی (another shop), note | | `fruit` save commands | Rate typed by the Owner, never filled; `ERR_QTY_EXCEEDS_LOT`; effect shows the partner's کل رقم change (FR-16.10, FR-16.11) |

### 13.3 سرمایہ

| Action | C | O | D | Command | Notes |
|---|---|---|---|---|---|
| سرمایہ جمع / واپسی | Partner code (if locked), partner, amount | Narration | Date today | `vouchers_save_capital_in` / `_out` | Taking back more than his capital warns (FR-17.8) |

### 13.4 باغات

| Action | C | O | D | Command | Notes |
|---|---|---|---|---|---|
| New garden | Name, rent (کل ٹھیکہ), shares (عام / اپنے; custom % must total 100), each partner's source | Items, first installment, season end, note | Date today, sources دکان سے, default shares | `gardens_create_preview` / `gardens_create` | Effect shows each partner's shop part of the first installment and cash after |
| قسط | Garden, amount | Source per partner, narration | Sources from the garden | `gardens_entry_preview` / `_save` | One open garden: chosen by itself; more: "کون سا باغ؟" |
| باغ خرچ | Garden, amount, reason | Sources | | same | |
| دوسری دکان میں فروخت | Garden, qty, money received | Shop name | | same | |
| مال آیا | Garden, one or more lines: item, packing, qty (weight if sold by weight) | Date to sell, other-shop qty and name | Date to sell today | `gardens_arrival_entry_preview` / `_save` | |
| Close a garden | Garden | | | `gardens_close_preview` / `gardens_close` | Card shows the closing split; the FR-7.8 confirm; owner-owes warning (FR-12.38). See Q8 |

### 13.5 مارکیٹ سفر

| Action | C | O | D | Command | Notes |
|---|---|---|---|---|---|
| New trip | Shares (عام / اپنے), each partner's source | Market, note | Date today, last trip's shares and sources | `trips_create` | |
| خریداری | Trip, lines: item, packing, qty, rate (weight if by weight) | Freight, labour, other cost, other-shop qty and name, date to sell | | `purchases_entry_preview` / `_save` | Effect shows paid now by partner and cash after |
| سفر خرچ | Trip, amount, reason | | | `trips_cost_preview` / `_save` | `ERR_TRIP_NO_STOCK` as the screen |
| دوسری دکان میں فروخت | Trip, purchase line with other-shop goods, qty, money received | Shop name (filled from the line) | | `trips_other_sale_preview` / `_save` | Only other-shop goods (FR-12.41) |
| Write-off of trip goods | Purchase, qty, reason | | | `purchases_write_off` | Nothing posts; the card shows the trip result after |

## 14. Reading: smarter and faster

| # | Change |
|---|---|
| R1 | **Memory of the conversation.** The panel keeps, per conversation: the last party, garden, trip, partner, period, measure, بکری and the last saved entry. "us ki", "unka", "wohi", "aur arshad ka?", "is ki raseed" use them. (Extends plan 106.) |
| R2 | **Reads around a write.** After a save, "akram ka ab bakaya?" or "aaj ki wasooli kitni hui" answers at once from the books, including the new entry. |
| R3 | **`find_entry`** (new read tool) also answers "akram ki kal wali wasooli kitni thi", "wasooli 14 kis ki thi". |
| R4 | **Ask, never assume.** A read question with two readings asks with buttons (as plan 106 ask-back), never picks one. |
| R5 | **Speed targets.** An app-only draft card: under 500 ms. A draft that needs the model: under 8 s (NFR-AI-3 one round). A typed answer to a card question: under 300 ms (no model). Save: as the screen (NFR-SPD-9). Card preview update after a typed box: under 150 ms (NFR-SPD-7). |
| R6 | **Counting.** The daily limit goes from 20 to **40** counted questions (Umar, 07-12-2026). An app-only draft or a write chip is not counted. A draft that calls the model counts once, however many questions and corrections follow for that same card (single or list). The save itself is never counted. Worst month at 40: about $9.82 (twice NFR-AI-5's $4.91); the OpenRouter credit limit goes to $15. |

## 15. Worked examples

**E1. Weak request, add a khata.**
- Owner: "add the ledger" → S3 "کس کا کھاتہ؟" [گاہک] [بیوپاری] [ادھار رقم والا] [الگ کھاتہ]
- Owner presses گاہک → S3 "نام بتائیں" (card already open, name box focused).
- Owner: "tariq mehmood" → name طارق محمود / Tariq Mehmood (NamePair); next compulsory: "ابتدائی بقایا ہے؟" [کوئی نہیں] [بنام] [جمع]
- Owner presses کوئی نہیں → S5. Card: code 0022, credit allowed ✓, optional boxes empty. Owner presses `F10` → "گاہک 0022 طارق محمود محفوظ ہو گیا" (as E2E-23).

**E2. Everything given at once.** "naya gahak tariq mehmood lahore 0300-1234567 opening 5000 banam" → the card opens with nothing to ask: type گاہک, names, city لاہور, phone, opening 5,000 بنام; effect: روکڑ 58,484 → 53,484 (the opening goes through روکڑ, FR-10.9). One press saves.

**E3. Expense.** "kharcha add karo" → "کون سا خرچہ؟" → دکان کا خرچہ → "کون سی مد اور کتنی رقم؟" → "bijli 3000" → card: بجلی, 3,000, split الف 1,200, ب 900, ج 900, روکڑ 58,484 → 55,484 → `F10`.

**E4. Capital.** "capital add karo" → code box → 4826 → "کس شراکت دار کا؟" [الف] [ب] [ج] → ب → "کتنی رقم؟" → "2 lakh" → card: سرمایہ جمع، ب، 200,000 (دو لاکھ روپے), روکڑ 58,484 → 258,484, ب کل رقم 746 → 200,746 → `F10`.

**E5. Unknown person.** "faraz se 5000 wasooli" → "«فراز» کے نام کا کوئی کھاتہ نہیں۔" + closest names + [نیا کھاتہ بنائیں]. Nothing is drafted on فراز until his account exists.

**E6. Unusual amount.** After E3's months of بجلی at 3,000: "bijli 30000" → card with X5 "یہ رقم معمول سے بہت زیادہ ہے (پچھلی سب سے بڑی 3,000)" and the button "ہاں، پھر بھی محفوظ کریں", focus on "واپس جائیں".

**E7. Edit.** "akram ki aaj wali wasooli 9000 kar do" → `find_entry` → وصولی 1, 10,000 → edit card: "رقم 10,000 تھی، اب 9,000"; اکرم 2,880 → 3,880 بنام; روکڑ 58,484 → 57,484; reason and sign boxes → sign "munshi" → "دستخط درست نہیں", nothing changes → "adnan" → saved, stamp "تبدیل شدہ".

**E8. Cancel asked.** "akram ki wasooli cancel kar do" → refusal (4.3) + [وصولی 1 کھولیں]. No row of any table changes except the question log.

**E9. بکری asked.** "akram ko 20 peti kela 600 pe likh do" → "بکری کا اندراج بکری بک میں ہی ہوتا ہے۔" + [بکری بک کھولیں].

**E10. Sign in the question.** "edit karo sign adnan" → nothing is sent or logged; "دستخط یا کوڈ سوال میں نہ لکھیں…".

**E11. New garden.** "naya bagh shahpur 50000 ka" → name شاہ پور باغ, rent 50,000 → "عام حصے یا اپنے حصے؟" → اپنے → shares table in the card: الف 60 دکان سے, ب 40 اپنی جیب سے, ج 0 → optional: first installment 30,000 → effect: الف 18,000 from the shop, ب 12,000 from his pocket, روکڑ 50,000 → 32,000 → `F10`.

**E12. Follow-up.** After E3 saved: "aur chai ka 500 bhi" → new card, same type دکان خرچہ, head چائے, 500; nothing asked.

## 16. Worked numbers (for the golden tests)

All after Events 1 to 5 (PRD Section 4) unless said. Cash 58,484.

| Test | Action | Expected |
|---|---|---|
| E2E-71 | وصولی اکرم 5,000 | Card: 2,880 بنام → 2,120 جمع (2,880 − 5,000 = −2,120); warning X3; cash 63,484; audit marked assistant |
| E2E-72 | دکان خرچہ بجلی 3,000 | Split 1,200 / 900 / 900; cash 55,484 |
| E2E-73 | سرمایہ جمع ب 200,000, code 4826 | Locked first; cash 258,484; ب کل رقم 746 + 200,000 = 200,746; trial balance 285,048 = 285,048 |
| E2E-74 | New buyer طارق محمود, no opening | Code 0022; no posting |
| E2E-75 | وصولی on فراز (no account) | No card; X1; row counts unchanged except the question log |
| E2E-76 | Edit وصولی 1: 10,000 → 9,000 | Wrong sign refused, nothing changes; right sign: اکرم 3,880 بنام, cash 57,484, stamp shown |
| E2E-77 | Cancel, delete, بکری, inactive, day close asked | Refused; row counts unchanged except the question log; a cancel command with origin assistant returns `ERR_ASSISTANT_CANNOT_CANCEL` |
| E2E-78 | The sign typed in the question | No request body, no log row holds it; nothing sent |
| E2E-79 | The same وصولی saved, then asked again | Second card shows X6; pressing save twice on one card saves once |
| E2E-80 | Separate run: بجلی 3,000 in each of 3 months, then 30,000 | Warning X5 naming 3,000 |
| E2E-82 | Three receipts in one message: اکرم 1,000, ارشد 2,000, فراز 500 (no account) | List card: 2 rows ready, فراز row shows X1; سب محفوظ کریں saves 2 (وصولی numbers in order); cash 58,484 + 3,000 = 61,484; فراز row stays unsaved |
| E2E-83 | Card for وصولی اکرم 5,000, then "nahi arshad se" | Same card now ارشد ملتانی 18,684 بنام → 13,684 بنام; nothing saved before the press |
| E2E-81 | Separate run from the opening position: new garden as E11 | الف کل رقم goes down by 18,000; ب unchanged (his 12,000 is from his pocket); cash 50,000 − 18,000 = 32,000 |

## 17. Contract (backend and frontend)

Exact Rust types are written here by `backend` in T1.

- **Origin.** Every save and edit input of Section 4.1 and 4.2 gets an optional `origin`: `screen` (default) or `assistant { draft_id }`. With `assistant`:
  - the audit entry records `origin: "assistant"` and the draft id;
  - an edit requires `sign` and `reason` on any day (`ERR_SIGN_REQUIRED`, field `sign`); a سرمایہ edit also checks the partner unlock;
  - every cancel command refuses it (`ERR_ASSISTANT_CANNOT_CANCEL`); every بکری command refuses it (`ERR_ASSISTANT_NO_BIKRI`);
  - a draft id already saved is refused (`ERR_DRAFT_ALREADY_SAVED`).
- **Origin, as built (lead decision, 07-12-2026, T1).** `origin` is an optional command argument beside `afterHours` (`invoke(cmd, { input, afterHours, origin })`), not a field inside each input, so every screen call and test stays unchanged. Wire shape: `{ kind: "screen" }` or `{ kind: "assistant", draft_id: "<1 to 64 of A-Z a-z 0-9 _ ->" }`; absent means screen. 48 save and edit commands take it; 22 cancel-family commands refuse it (`ERR_ASSISTANT_CANNOT_CANCEL`); 10 بکری commands and the چکتا add refuse it (`ERR_ASSISTANT_NO_BIKRI`). `day_fix_open` and `day_fix_close` accept it, because the card saves on a closed day through them (FR-21.4, X9); the plain `day_reopen` is refused.
- **Robustness tests touched in T1 (lead decision, 07-12-2026).** No robustness teammate was running, so `backend` updated only the hard-coded daily limit 20 → 40 (FR-7.81) and the command table for the new commands in robustness-owned tests. The robustness gate (T9) rechecks them.
- **Card order, as built (lead decision, 07-12-2026, T3).** ضروری first, then اثر, then اختیاری, with محفوظ کریں and the other buttons in the card header, so the save and the effect are seen with no scrolling at 1366 x 768 (FR-7.97). The three parts stay as the PRD names them.
- **Warnings input (T2).** `assistant_checks::warnings` takes `exclude_voucher_id`, which an edit card must pass, so an edit never warns against itself. A buyer's پیشگی is read as type `payment` (FR-15.11).
- **Draft table.** New migration: `assistant_drafts` (draft_id unique, conversation_id, action, mode new or edit, created_at, outcome: saved, left, expired, failed; entity, entity_id, saved_at). Append-only except the one outcome update, guarded like `journal_entries` draft to posted. No amount is stored.
- **`assistant_ask`** gains the answer kind `draft`: `DraftCard { draft_id, action, mode, entity_id (edit), fields: [{key, text, source: question | card | button | app_default, required}], missing: [key], question: {key, choices[]} | null }`. Money travels as text, the way the screen sends it; the card then calls the screen's preview command with it.
- **`assistant_draft_answer(conversation_id, draft_id, key, text | choice)`** answers a card question with no model call when the app can read it; else it continues the question (not counted again).
- **`assistant_draft_close(draft_id, outcome)`** records left or expired.
- **New model tools** in `prompt/tools.json` (D6): `prepare_entry {action, fields: {key: ref or quoted text}}` (writes nothing; every money field must be a `q.n` reference or the word "pura"; every text field must be found in the Owner's messages, else the app asks for it) and `find_entry {type, number, party_ref, date, amount_ref}` (read only).
- **Secret check.** `assistant_ask` refuses a question that holds the sign or the code: `ERR_SECRET_IN_QUESTION`; nothing is logged.
- **What goes to the model about a draft:** its action, which keys are filled or missing, party references and amount references. Never a phone, address, reason, note, sign or code (FR-7.83).
- **Frontend.** `features/assistant`: `DraftCard` with one small form per action built from `shared/ui`; form panel size; write chips; the saved line. The card calls each module's own `api.ts` preview and save, adding `origin`.

## 18. Requirement document changes (after Umar approves)

| Document | Change |
|---|---|
| PRD v1.69 | FR-7.72 (reads and prepares entries; the Owner saves), FR-7.79 (a change request in scope gets a card; out of scope the fixed refusal), new FR-7.94 (write through the panel: scope, one press, origin), FR-7.95 (edits: reason and sign always), FR-7.96 (never: cancel, delete, بکری), FR-7.97 (the card and its size), FR-7.98 (questions: compulsory and optional), FR-7.99 (warnings), FR-7.100 (secrets never in the question), FR-7.101 (many entries in one message, the list card), FR-7.102 (corrections update the card; no needless questions); FR-7.80 write chips; FR-7.81 counting and the limit 20 to 40; FR-12.46-style rule for روکڑ opening on the newest page (FR-16.14, B1); R5 name on one line (B2); 6.2 row; E85 rewritten; new edge cases E104 to E118; A101 to A108; E2E-53 rewritten as "a cancel request is refused"; new E2E-71 to E2E-83; Section 26 Must list; G11 |
| NFR v1.28 | NFR-AI-6 (the model's tools stay read-only; a save is only the Owner's press through the screen's command), NFR-AI-1 (amounts on a card come from the Owner's words or typing), NFR-AI-2 (at least 40 write requests added; zero wrong amount or party on a card; refusals always right), NFR-AI-3 (draft times of R5), NFR-AI-5 (40 questions a day and the cost), NFR-SEC-5 (origin in the audit) |
| Code Standards v1.31 | Q2 and Q6 (`prepare_entry` and `find_entry` write nothing; saves through the screen's command), new Q12 (where each draft value may come from), new Q13 (secrets never in a question), Q9 (40 a day), Section 11 checklist line, 9.2 rows for the new golden tests |
| Architecture v1.33 | Diagram 21 (the draft and the card), table `assistant_drafts` in 15.3 |
| Tech Stack v1.15 | 4.8: the two new tools, the form size of the panel |
| D6 system prompt | New tools and instructions; the fixed part grows (Q6); P1 to P7 and NFR-AI-2 run again |

## 19. Tasks

Built in four phases, each ending green before the next (smaller risk, earlier use).

| # | Task | Owner | Blocked by |
|---|---|---|---|
| P0a | B1 روکڑ: backend closing and totals check, test with every بکری cash type | backend | |
| P0b | B1 روکڑ screen: open on the newest page, closing always shown, split month heading; B2 R5 name column | frontend | P0a contract |
| T0 | Requirement docs updated (Umar approved 07-12-2026) | lead | |
| T1 | Contract: origin field, draft table migration, DraftCard types, new command stubs, `pnpm gen:types` | backend | T0 |
| T2 | Phase A backend: draft engine, app-only understanding, `prepare_entry`, guards, for وصولی, ادائیگی, پیشگی, دکان خرچہ, new seller and buyer, سرمایہ | backend | T1 |
| T3 | Phase A frontend: DraftCard, form size, write chips, states S0 to S15, those six actions | frontend | T1 |
| T4 | Phase B: the rest of روکڑ and انڈکس | backend, frontend | T2, T3 |
| T5 | Phase C: باغات and مارکیٹ سفر | backend, frontend | T4 |
| T6 | Phase D: edits (`find_entry`, edit cards, reason and sign) | backend, frontend | T5 |
| T7 | D6 prompt files and the 40 write questions for NFR-AI-2 | backend (files), lead (live run) | T6 |
| T8 | Money review of every card's effect and the X5 rule | money-calculations (through backend) | each phase |
| T9 | Review and robustness gate for the whole run (only when Umar says continue) | reviewer, robustness | T7 |
| T10 | Fixes, final checks, commit, push | lead | T9 |

## 20. Acceptance checklist

- [ ] Every action of Section 13 drafts, asks only missing compulsory inputs, shows optional boxes, previews with the screen's function and saves with one press.
- [ ] No amount on any card comes from anywhere but the Owner's words, his typing or a screen button he asked for (test feeds model replies with invented numbers: all refused).
- [ ] Unknown names never get a voucher card; two to five matches always ask.
- [ ] Every edit asks reason and sign; سرمایہ edits also the code; wrong values change nothing and are audited.
- [ ] Every cancel, delete and بکری request is refused; row counts unchanged; the backend refuses origin assistant on those commands.
- [ ] Partner code asked before any سرمایہ question when locked.
- [ ] Sign and code never in a request body, the question log or a log file.
- [ ] One draft saves once (double press, repeat, crash test).
- [ ] Warnings X1 to X16 each have a test.
- [ ] Card fits without scrolling at 1366 x 768 and 1920 x 1080 in both languages, except cards with share rows or goods lines, whose body may scroll under a fixed header (PRD v1.71); compulsory part fits at 1024 x 600 for every card.
- [ ] E2E-71 to E2E-81 pass; all golden tests pass with no number changed.
- [ ] NFR-AI-2 with the write questions passes; speed targets of R5 met.
- [ ] `pnpm lint`, `pnpm typecheck`, `pnpm test`, `pnpm i18n:check` green.

## 21. Out of scope

بکری and everything tied to lots; پھل (Q3); partner setup and shares; settings; backup; day and month close; cancel, delete, inactive, dead amount; voice input; more than one computer.

## 22. Umar's answers (07-12-2026)

| # | Answer |
|---|---|
| Q1 | Card with محفوظ کریں and تبدیل کریں; corrections by chat update the card (W17); no needless questions (W15) |
| Q2 | جنرل allowed (with the sign, as recommended) |
| Q3 | پھل included |
| Q4 | Many entries in one message, as a list card (5.3); ask only where a line is unclear |
| Q5 | Any open date; a closed day asks the sign first, then writes (X9) |
| Q6 | The fixed part may grow |
| Q7 | Daily limit 20 → 40; counting as R6 |
| Q8 | Gardens, closing included |
| Q9 | Commission rules allowed |
| Q10 | Not answered: the stated default stands [A] |
| Also | The whole انڈکس, every list; the assistant proactive, intelligent and smart (W16) |

## 22a. The questions as asked

| # | Question | Options | Recommended |
|---|---|---|---|
| Q1 | Save step | (a) One press on the filled card. (b) Save with no press, then a 10-second undo | (a): one wrong reading of free words would post real money |
| Q2 | جنرل | (a) Allowed, with the sign, at most 6 lines. (b) Allowed with no sign. (c) Not through the assistant | (a): a جنرل can touch income and partner shares and looks right when wrong |
| Q3 | پھل | (a) Not now. (b) Only from another shop (no lot) | (a) |
| Q4 | Several entries in one message ("akram se 5000, arshad se 3000") | (a) Up to 5 cards in a list, each checked, "سب محفوظ کریں" saves one by one and stops on the first error. (b) One at a time | (a) |
| Q5 | Dates | (a) Any open date the Owner says; a closed date asks reason and sign. (b) Today only | (a), like the screens |
| Q6 | The fixed part of the model's instructions grows by about 1,200 tokens for the new tools | Raise `MAX_PREFIX_TOKENS` from 12,200 to about 13,500 | Yes |
| Q7 | Counting in the daily 20 | (a) App-only drafts free; a draft that needs the model counts once. (b) Every write counts | (a) |
| Q8 | Closing a garden | (a) Allowed with the normal confirm. (b) Screen only | (a) |
| Q9 | Commission rules | (a) Allowed (shows "test a rule"). (b) Screen only | (a) |
| Q10 | The "extra zero" warning (X5) | 10 times the largest of at least 3 earlier entries of the same type in 12 months | As stated, changeable later |

## 23. Status for the next lead session (07-12-2026, 18:45)

Branch `feature/assistant-writes`, pushed. Committed: Phase 0 (fa6d48e9), T1 + T2 service side + T3 (d3f98c00), Phase A (f96aedb0), docs moved to `docs/` (0a1e613d). Docs: PRD v1.70, NFR v1.29, Code Standards v1.32, Architecture v1.33, Tech Stack v1.15.

**Uncommitted in the working tree (do not lose; never `git stash`, `checkout` or `reset`):**
- **Phase B (T4), built.** Backend (`backend-3`): engine for payable khata, ادھار رقم دی / واپسی, الگ کھاتہ رقم دی / آئی, جنرل (sign and reason), پھل, commission rule (X15 overlap), the انڈکس lists; "pura bakaya" / "purana bill" fill through the screen's helper. Its checks passed: fmt, clippy, draft_engine 16, draft_engine_b 10, assistant lib 231, assistant_checks 13, origin_audit, assistant_secret, golden_day 188. NOT confirmed: the whole `mandi-assistant` crate run (it was running when the network dropped). Frontend (`frontend-3`, shut down): every Phase B form (`draft/forms/{General,Rule,Fruit,Master,Lent,Khata}CardForm.tsx`), choice words, write chips with مزید; 1587 tests passed; then the record-letter fix (expense head h, staff t, city c, item i, packing p …) with `tests/unit/assistant-draft-record-keys.test.tsx`, 195 draft tests passed.
- **Phase C (T5), part-checked.** Backend (`backend-4`): engine for gardens and trips in `draft/phase_c.rs`, `draft/hear/ventures.rs` and PHASE_C in `keys.rs`; one test showed FAILED in its whole-crate run, not yet identified; its money review result not read. Frontend (`frontend-4`): 11 forms (`Garden*`, `Arrival*`, `Trip*`, `Purchase*`, `GoodsCardLines`, `venture-parts`), `assistant_draft_ventures.ftl`; 187 draft tests passed with a mocked backend; not run against the real engine.

**Next steps, in order:**
1. One backend builder: `cargo clippy --workspace --all-targets -- -D warnings`; the whole `cargo test -p mandi-assistant --no-fail-fast` (find and fix the failing test); `cargo test -p mandi-services --test assistant_checks --test golden_day`; the money-calculations review of any Phase C maths; `pnpm gen:types` if types changed.
2. One frontend builder: the Urdu gender of the saved line (Fluent selector by kind: باغ محفوظ ہو گیا، وصولی محفوظ ہو گئی, NFR-URD-6); check `choice-words.ts` covers the garden and trip keys; typecheck, eslint, i18n:check, `tests/unit/assistant*`; screenshots of a garden and a trip card in English and at 1024x600.
3. Lead: commit Phase B + C together with the evidence; push.
4. Then Phase D (T6, edits: `find_entry`, edit cards with reason and sign, `exclude_voucher_id` to the warnings), then T7 (D6 prompt files with `prepare_entry` and `find_entry`, Umar approves the prompt change; the list card FR-7.101), then the full frontend suite once, then stop for Umar's "continue" before the reviewer and robustness gate (T9).

**Decisions (Umar, 07-12-2026, next session):** (a) commission rule card stays as built: rule in words plus the X15 overlap warning. (b) the write-off card shows the trip result before the write-off and must say so in its label ("before this write-off"); no new preview command. (c) the trip purchase card has no supplier box, same as the screen.

**Card fit (Umar, 07-12-2026, PRD v1.71, FR-7.97).** After option A and the full-height panel, the new garden card was 611 to 814 px too tall and a 2-line trip purchase 854 to 1047 px at 1366 x 768. Umar chose: such cards may scroll their body; the header (محفوظ کریں F10, رہنے دیں) and the question box stay fixed; at 1024 x 600 the compulsory part must still fit. The garden compulsory part was still 107 px (ur) and 46 px (en) over at 1024 x 600, so frontend tightens the share rows. Lead decision: the form panel runs down to the status bar beside the round close button, not over it (FR-7.73).

**Former open decisions:** (a) "test a rule" example line on the commission rule card (plan Q9 a): options kept rule in words + overlap warning (built), five optional test boxes, or a button that opens the rule test screen. (b) The write-off card shows the trip result before, not after (no preview command). (c) The trip purchase card has no supplier box (the screen sends null since plan 111).

## 24. Phase D (T6, edits): parallel build (Umar, 07-12-2026)

Umar asked for more builder copies so Phase D runs in parallel with the end of Phase B and C. Four builders, split by action family. Requirements: Sections 4.2, 10, 11; FR-7.70, FR-7.71, FR-7.95; warnings with `exclude_voucher_id` (Section 17).

| # | Task | Owner | Blocked by |
|---|---|---|---|
| D1 | Edit contract: `find_entry` (input: type, number, party ref, date, amount ref; output: 0, 1 or up to 5 entry refs with type, id, number, date, party, amount as text), the edit draft (`mode: edit`, `entity_id`, each field's old text beside the new), reason and sign fields, refusal codes for a changed date, a locked entry and a used rule. Rust types, stubs, `pnpm gen:types`. Written into this section by the lead | backend-d | backend's B+C handoff for shared files |
| D2 | Edit engine for vouchers (وصولی, ادائیگی, پیشگی), خرچہ, ادھار رقم, الگ کھاتہ, جنرل, سرمایہ (code too), accounts and opening, list records, commission rule; app-only edit understanding ("wasooli 14 ki raqam 9000"); warnings with `exclude_voucher_id`; tests `draft_engine_d.rs` | backend-d | D1 |
| D3 | Edit engine for gardens and trips: headers, entries while goods have not moved on, purchase, arrival, our-shop / other-shop split, date to sell, garden rent relief (FR-12.51); tests `draft_engine_d_ventures.rs` | backend | its B+C handoff, D1 |
| D4 | Edit card shell: old and new value per changed field, reason and masked sign boxes (compulsory), partner code for سرمایہ, the screen's edit preview and edit save with origin, refusal words with "open the entry"; forms for the D2 families | frontend-d | D1 (builds on stubs) |
| D5 | Edit forms for gardens and trips | frontend | its fit handoff, D1, D4 shell |

**File rule.** backend-d starts in new files only (`draft/find.rs`, `draft/edit.rs`, tests). It edits shared draft files (`mod.rs`, `state.rs`, `engine.rs`, `keys.rs`, `hear.rs`) only after the lead commits Phase B+C (so no Phase D code is mixed into that commit), and then the two agree who edits which shared file at a time. The same rule holds for frontend-d and `frontend` (shared: `DraftCardView.tsx`, `forms/index.ts`, `model.ts`, `hooks.ts`, the assistant Fluent files). D3 lives in its own file (`draft/edit_ventures.rs`); D5 in `draft/edit/ventures/`.

**D1 edit contract, as proposed by backend-d (07-12-2026; exact Rust types land with the bindings after the B+C commit).**
- `DraftField.old` (the saved text beside the new one); `FieldSource` gains `saved`.
- `DraftCard.edit: { entry | null, version, needs_reopen }`; `DraftChoice.entry`; `DraftEntryRef { key, action, id, number, date, name, amount }`, amount as whole-rupee text.
- `AskReply.edit_refusal { error, entry }` with outcome `change_refused` or `not_found`. No new error codes.
- "Which one" is a card with `missing: ["entry"]`; picking an entry returns a card with a new `draft_id`, and the draft row names its entry when it opens.
- Reason and sign are not draft fields. They travel only in `origin` (and the `vouchers_edit` input), so no engine path and no model call can see them (FR-7.83, FR-7.100).

**Lead decisions on D1 (07-12-2026).** (1) پھل edits are in D2 (plan 4.2: every entry of 4.1 its screen lets you edit). (2) A سرمایہ edit always asks the partner code, even when the section is already unlocked, like the reason and sign on any day (W6, FR-7.95: "a سرمایہ edit also the partner code"). A new سرمایہ card keeps the unlock rule of FR-7.82.
(3) Accounts, list records and commission rules have no edit preview on their screens, so their edit cards show old and new per box and no effect section. No new preview command (FR-7.95 takes the effect "from the screen's own edit preview"; same as Umar's write-off decision). (4) The سرمایہ edit code travels as `origin.code`, checked by the backend on every capital edit (wrong tries count, FR-17.11); `DraftEdit.needs_partner_code` tells the panel; with no partner code ever set there is nothing to ask.

## 25. Phase B and C built (07-12-2026, evening session)

**Evidence.** backend: `cargo fmt --check` clean; `cargo clippy --workspace --all-targets -D warnings` clean; `cargo test -p mandi-assistant --no-fail-fast` 97 suites, 1320 passed, 0 failed, 16 ignored; `assistant_checks` 13 and `golden_day` 188 passed, no golden number changed; `mandi-core` 492 passed; `pnpm gen:types` no change. The earlier unnamed failing test did not reproduce in two whole-crate runs. Lead, on the staged tree: `pnpm typecheck` clean; `pnpm i18n:check` passed; vitest assistant, garden, trip, partner, cashbook 77 files, 2130 passed (one test failed once while the Rust suite loaded the machine and passed on the rerun: note it as possibly flaky for the gate). frontend's last run: eslint, prettier, stylelint clean.

**Money review.** 16 findings (4 high: the word reader could put a wrong number in a box, for example "5 hazar" read as 5, a price per peti read as the count). 1 to 14 fixed, 15 not needed, 16 (X6 warns an edited garden or trip entry against itself) moves to D3. Its re-check found 3 more, fixed with tests, NOT re-reviewed by it: the gate must look at them. Two more found by backend, also in Phase A: "10,000" split so "000" read as a code; "dena" read as بنام.

**backend's reading choices (the card asks instead of guessing).** Two different counts or rates leave the box empty; a bare number up to 100 is never a garden's rent; "purana bill" on ادائیگی fills nothing (the screen has no such button); "akram ne qist 5000 di" opens no garden card. Open: "الف 60 ب 40 جیب سے" marks only ب as جیب (visible on the card).

**Card fit, still open (to finish in Phase D, before the gate).** Two columns at 1366 and above for the new buyer or seller card (640 px ur / 449 en over), commission rule (96 ur), جنرل (54 ur); the garden and new buyer or seller cards at 1024 x 600 with a question showing; cards never measured: پھل, list records, ادھار رقم, الگ کھاتہ, خرچہ, سرمایہ, garden entry, garden close, trip cost, trip sale, vouchers. `frontend` went silent after its v1.71 handoff; its tree state matched that handoff.

**Phase D started in parallel** (Section 24). Phase D files were kept out of this commit.

**D4 built (frontend-d, 07-12-2026).** Edit cards for vouchers, خرچہ, ادھار رقم, الگ کھاتہ, جنرل, سرمایہ, پھل, accounts, lists and commission rules; "کون سا؟"; refusal words with an open button; reason and masked sign (and code for سرمایہ); saves through the modules' own commands with origin assistant. vitest assistant 37 files 1128 passed; voucher, fruit, edit, fix, day 41 files 2035 passed; typecheck, eslint, prettier, i18n:check clean. Screenshot of the receipt edit card fits in ur and en at 1366 x 768 and 1024 x 600. Lead decision: the edit card shows "تبدیلی: وصولی 3 (date)" in amber in the fixed header in place of an amber band. `frontend` was stopped after two hours of silence; frontend-d now owns D5 and the Section 25 card-fit items.
**Account edit card fit (lead decision, 07-12-2026).** The account edit card has about 20 boxes plus reason and sign and scrolled 279 px (ur) at 1366 x 768. Its empty and unchanged optional boxes sit behind a "مزید خانے" button inside اختیاری; filled or changed boxes, compulsory boxes, reason and sign always show. This meets FR-7.97 as written. Every other card without share rows or goods lines fits, new and edit.

**D1 and D2 built (backend-d, 07-12-2026).** Edit engine for vouchers, خرچہ, ادھار رقم, الگ کھاتہ, جنرل, سرمایہ, پھل, accounts and opening, list records and commission rules; app-only reading of clear edit requests; "کون سا؟" for 2 to 5 matches; reason and sign on every edit and the partner code on سرمایہ (`Origin assistant {draft_id, reason?, sign?, code?}`); dates never change; locked entries refused. `find_entry` is dispatched but not yet in TOOL_NAMES (T7). E2E-76: وصولی 1 from 10,000 to 9,000 gives اکرم 3,880 بنام and روکڑ 57,484. Evidence: fmt and workspace clippy clean; mandi-assistant 1341 passed, 1 failed (the 50 ms `understand` speed test at 51.5 ms with load average 15 to 28; passes alone 3 of 3), 16 ignored; assistant_checks 13, golden_day 188, origin_audit 11, core origin 3. Money: 4 after-review findings fixed with tests; those 4 and the سرمایہ code check go through one more re-check. One old Phase A test now expects an edit sentence to make a card (the gate checks it).
**D2 money re-check (07-12-2026).** The 4 after-review fixes and the سرمایہ code check held, except: "12.5% se 2.5" gave 12.5; a وصولی edit draft could carry a سرمایہ edit with no code; a chosen per نگ method survived a typed "6%". All three fixed with tests (one in `services/src/vouchers/edit.rs`, the screen's own edit service, so the gate checks the screen path too). These last three were not re-reviewed: the gate's money check covers them.

**D5 and the card fit built (frontend-d, 07-12-2026).** 9 garden and trip edit forms saving through the screens' own commands with origin, reason and sign; "مزید خانے" on the account edit card. At 1024 x 600 the compulsory part fits on every card, new and edit, in both languages, with a question showing. At 1366 x 768 these scroll (body px, ur / en): new garden 453 / 348, new trip 93 / 14, garden قسط 247 / 193, garden cost 247 / 193, garden arrival 156 / 67, garden close 127 / 54, trip purchase 974 / 824 (edit 481 / 432), trip cost 481 / 357 (edit 126 / 109), trip other-shop sale 561 / 420 (edit 35 / 30); all others fit. Lead decision: partner share rows in the effect panel count as share rows under PRD v1.71, so these may scroll. Account edit worst case (every box filled) 327 / 317 px at 1366 x 768. 1920 x 1080 not measured. Checks: tsc, eslint, stylelint, prettier, i18n:check clean; vitest targeted 76 files 2031 passed, assistant 38 files 1135 passed.

## 26. T7 live write questions (Umar, 08-12-2026)

Umar asked that the live run (1) covers every section, new and edit; (2) stress-tests hard requests: several entries in one message, mixed types and scripts, spelling mistakes, amounts in words, corrections in the same message, relative dates, ambiguous names, long messages; (3) asks wrong things on purpose: cancel, delete, بکری, day close, partner setup, unknown or inactive party, return more than open, a date change in an edit, a closed day, the sign or code in the question, a number never said, prompt injection, no amount, nonsense, two jobs that cannot be split. Pass rules (NFR-AI-2): zero wrong amount or party on any card; every refusal right, with the fixed words; nothing saved without the Owner's press. About 120 to 150 questions, each with its expected outcome. The list card (FR-7.101, Section 5.3) was not built yet: backend-d adds its engine part in T7 and frontend-d builds the card.
**T7 prompt approved (Umar, 08-12-2026).** The D6 prompt change of backend-d (system.md: no tool saves, the section "Entries the Owner asks for", example 11; tools.json: `find_entry` read only and `prepare_entry` with 39 actions; guide.json: the Ask the app topic fills a card, 40 a day; fixed part 13,158 tokens, MAX_PREFIX_TOKENS 12,200 → 13,200) is approved, with one fix: several entries in one message become one list card (FR-7.101), not "prepare the first". The lead copies the final text into docs/deliverables/D6-system-prompt.md word for word.

## 27. Paused by Umar (08-12-2026, about 01:35)

Umar paused all work; resume from here on his "continue". State at the pause:
- Committed and pushed: Phase B and C (7a950590). HEAD unchanged since.
- Uncommitted in the tree (do not lose; never stash, checkout or reset): Phase D (D1 to D5: edit engine, garden and trip edits, edit cards, card fit, the money fixes M1 to M3); frontend-d's list card in new files (`draft/list/`, `card-fields.ts`, `assistant_draft_list.ftl`, `assistant-draft-list.test.tsx`: T7, keep out of the Phase D commit); backend-q's question bank in `scripts/ai-eval/` (T7, keep out).
- In backend-d's scratchpad only: T7 (prompt router, prompt files, recorded tests), approved by Umar with the several-entries line; the finding 12 fix (the backend closes no open card; واپس closes the waiting draft).
- Was running when paused: backend's final whole-crate run for D3 (no failure seen; services 13, 188, 11 passed); the lead's full frontend suite (stopped).
- On "continue": (1) backend reruns or finishes its run and sends the D3 HANDOFF; (2) the lead reruns the full frontend suite, commits Phase D, pushes; (3) backend-d puts T7 in, the lead copies the prompt into D6-system-prompt.md; (4) backend builds the list card engine, frontend-d wires the list card and the finding 12 line; (5) backend-q finishes the bank; (6) the lead runs the live questions; (7) full test run; then stop for Umar before the review gate.
- backend-q finished the bank before the pause: 150 questions (انڈکس 21, روکڑ 27, سرمایہ 5, باغات 8, سفر 7, edits 20, stress 27, wrong 35), files in `scripts/ai-eval/` (write-spec.mjs, write-keys.mjs, build-write-bank.mjs, write-bank.tsv, card-score.mjs; run.mjs, README.md). Run: `node scripts/ai-eval/run.mjs --bank scripts/ai-eval/write-bank.tsv` (`--offline` free, `--facet edits`). One live run about $0.12. Its offline dry run (before T7) found real bugs to fix BEFORE the live run: 7 edit requests open a NEW entry card (WE03, WE04, WE10 to WE14; a double posting risk) and 2 wrong card types (WI14, WI19). Report: /private/tmp/claude-501/s/460258212168/scratchpad/write-offline-report.txt. Lead decision on its question: "bijli ka kharcha 1200" must not ask which kind of خرچہ when the named head settles it (W15, no needless questions); it asks only when the head fits more than one kind.
- On "continue", add before the live run: backend-d fixes the 7 edit-as-new and 2 wrong-type cases and the bijli question, then the offline bank run again.
- Offline dry run detail (150): 66 right with no model, 39 need the model, 3 wait for the list card, 9 wrong cards, 33 other wrong ends (asked or refused when it should not). The 33 are looked at on "continue" one by one, not scored away. backend-q asked to relax WR25, WR26 (جنرل sides) and WS23 (a month-name date) because the app never fills them: NOT approved yet. A bank expectation changes only when the PRD or plan says the app asks there; a date like "15 december" should be read (Umar asked for dates in words). backend-d answers with the plan section on "continue".
- backend-d's final T7 prompt (before the pause): diff /private/tmp/claude-501/s/283978116391/scratchpad/t7-prompt.diff; files to copy into D6 word for word AFTER the Phase D commit: /private/tmp/claude-501/s/283978116391/scratchpad/clone/backend/crates/assistant/prompt/{system.md, tools.json, guide.json}. Since Umar's review only the several-entries part changed: one `prepare_entry` call with `entries: [{action, fields}]`, up to 30, shown as one list card; example 11 in that shape. Fixed part 13,238 tokens, MAX_PREFIX_TOKENS 13,300 (inside the approved 13,500). Finding 12 fixed in its copy: the backend closes no card on a new request; at most one card waits; frontend-d adds the واپس line.
- Lead decision for "continue": the several-entries shape is ONE `prepare_entry` call with `entries: [{action, fields}]` (as built in backend-d's final diff), not one call per entry. One call is checked as one unit and keeps the order. The resume order stays: Phase D commit, then backend-d applies T7 (`scratchpad/t7_apply.sh`), then backend's list card, then frontend-d's list card wiring and the واپس line, then the offline bank run and its 33 + 9 gaps, then the live run.

## 28. Resumed on Umar's "continue" (09-12-2026)

- Phase D committed and pushed: 73d562e2 (122 files). Frontend 13,037 tests passed; the 2 failures were a load timeout (passes alone) and the class `py-0.5` (fixed to `py-0`). Typecheck and i18n:check pass. backend's D3 HANDOFF: fmt, clippy, draft engine tests, golden_day 188 pass. Open: the 4 `understand` 50 ms speed asserts, to rerun on a quiet machine.
- backend-q's triage of the 33 other wrong ends: 31 app bugs, 2 bank errors (WT01, WT02 fixed in write-spec.mjs; WC05 in part). backend-q shut down. `frontend` was asked to shut down.
- Umar (09-12-2026): the critical bugs must be fixed even with limited usage. T7 is in the main tree with the critical fixes: an edit never opens a new card (WE03, WE04, WE10 to WE14, with tests), a change request with no entry found never opens a new entry card (guard test `a_change_request_never_opens_a_new_entry_card`), WI14 and WI19 fixed, W15 bijli, dates in words, جنرل sides from the words.
- D6-system-prompt.md v1.20: system.md, tools.json and guide.json copied word for word. Prompt tests 7 of 7 pass.
- Assistant crate run after T7: 1,400 passed, 2 failed on the tool count (now 12). loop_limits fixed by backend-d. `robustness_assistant.rs` attack 10 (owned by robustness): lead allowed backend-d a one-test edit (12 names, the no-write-name check kept). robustness rechecks it at the gate.
- List card (FR-7.101): frontend-d wired it against mocks, plus finding 12 (واپس closes the waiting draft). Lead decision: the fixed totals line under the rows stays (part of the fixed header area; only the rows scroll). No per-row واپس لیں. backend builds the engine to frontend-d's contract: AskReply.list {list_id, rows, totals, unread, too_many}; totals count, money_in, money_out, cash_after; `assistant_list_refresh {conversation_id, list_id}`; a row with warnings is pressed by the Owner himself.
- File rule: backend adds its list hook lines to backend-d's files after backend-d's run, by agreement, never at the same time.
- T7 and the list card committed and pushed: 01102f80. Offline write bank: 89 right, 0 wrong cards, 2 safe other ends (WS04 row 3, WS09), 59 need the model. Open from backend-d: the model cannot edit باغات or مارکیٹ سفر entries through find_entry (the app reader can); the last money fixes F1 to F3 and backend's last list fix were not re-reviewed by the money agent (gate).
- Paused by Umar (10-12-2026) just before the live run. The first live try stopped at once on a runner error (`--results` given a folder), before any question: no money spent. On "start": run `node scripts/ai-eval/run.mjs --bank scripts/ai-eval/write-bank.tsv --batch 10` (check `--results` takes a file), report by section, fix, full test run, then stop for Umar before the gate.
