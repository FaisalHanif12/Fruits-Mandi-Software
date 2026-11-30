# Plan 107: every figure says exactly what it is, and matches the words of the question

Umar, 30-11-2026: "last bikri kab thi or kitni thi or sab se ziyada kis beopari se hum ne commission hasil ki?" The answer: "24-11-2026 کی بکری میں سب سے زیادہ کمیشن احسان (0011) سے حاصل ہوا: 7,720". He read it as wrong. "Accuracy was our red line." Make the assistant exact on complex questions, with better response time.

## 1. What happened (worked from the بکری 4 print)

| Lot | Seller | خام بکری | Seller commission | Buyer commission on it | لاگا on it |
|---|---|---|---|---|---|
| پنڈی-1 | احسان | 38,000 | 2,280 | 1,080 (انس 18,000) + 1,200 (دون 20,000) = 2,280 | 0 |
| سیب-2 | احسان | 25,000 | 1,500 | 1,500 (انس 25,000) | 160 (20 × 8) |
| آم-2 | پومپ والا باغ | 30,000 | 1,800 | 1,800 (مانی) | 80 |

- احسان, commission **taken from him** (seller commission): 2,280 + 1,500 = **3,780**.
- احسان, **all commission on his goods** (view B "total comm" = seller + buyer + لاگا): 3,780 + 3,780 + 160 = **7,720**.

So 7,720 is a real figure from the books, but it answers "all commission on his goods", not "commission we took from the seller". The answer did not say which. To the Owner that is a wrong number. This is the accuracy failure: **the wrong measure, unlabelled**.

## 2. Rules (the fix)

1. **The words decide the measure.** "beopari se commission", "seller ne kitna commission diya", "beopari ka commission": seller commission. "gahak se commission", "gahak ne kitna diya": buyer commission + لاگا. "us ke maal par / us ke maal se kul commission", "total commission": seller + buyer + لاگا. "commission" alone with a seller ranking: seller commission, and the answer adds the total on his goods as a second line. Same for buyers (purchase value vs bill).
2. **The app names the measure, never the model.** Each figure from a view or report column is filled with its column's words by the app (for example "بیوپاری کمیشن 3,780 ✓" or "ان کے مال پر کل کمیشن 7,720 ✓"). An answer that cites a total column for a question whose words ask a part (or the other way) is refused and rewritten once (check.rs / scope_guard), like the sale-day guard of plan 106.
3. **Ranking by the asked measure.** The ranking (top seller, top buyer, top item) is sorted by the measure the words ask, so "who gave us most commission" ranks by seller commission, not by total.
4. **Speed.** No new model call: the app picks the measure from the words before the first call and reads that column; one rewrite only if the model cites the wrong one.

## 2b. Ask back instead of guessing (Umar, 30-11-2026)

"In that very rare case the AI assistant asks back the user a yes or no for clarification instead of putting the wrong figure."

1. **When.** Only when the app cannot tell from the words which of two readings is meant, and the two readings give different figures. Example: "ehsan se kitna commission bana" (taken from him 3,780, or all on his goods 7,720). Never when the words decide it (rule 1 of section 2), so common questions are not slowed.
2. **How.** A new answer kind `confirm`: one short question in the app language, written by the app from fixed Fluent words with the first reading filled in, for example "کیا آپ احسان سے لیا گیا کمیشن (بیوپاری کمیشن) پوچھ رہے ہیں؟", with two buttons ہاں / نہیں. ہاں answers with the first reading, نہیں with the second, at once, from the reads already made (no new model call, not counted, like a "کون سا؟" click, FR-7.77 and FR-7.81). With three or more readings, the buttons name each reading instead (like "کون سا؟").
3. **The app decides it is unclear**, not the model alone: the same word rules as section 2 return "unclear" for such wordings; the model may also return `confirm`, which the app accepts only with its two readings named.
4. **No figure is shown until the Owner chooses.** Nothing is guessed.
5. Contract: the answer type gains kind `confirm` with `options` (each a label from Fluent and the reading it runs). Backend (assistant) builds the type and runs `pnpm gen:types` (coordinate with backend so two people do not run it at once); frontend draws the question and the buttons in the panel (both languages, keyboard, the "کون سا؟" style).

## 2c. Concrete understanding, production ready (Umar, 30-11-2026)

"Make the understanding more concrete. I want the AI assistant production ready."

1. **A fixed word table, not guesswork.** One table in the app (`understand/`, data, not prose) maps the Owner's words to what they mean, in Urdu letters, Roman Urdu and English, with spelling variants:
   - measure: "se commission / ne commission diya" → seller or buyer commission by role; "us ke maal par kul" → total on goods; "bikri / bikri karwai / maal becha" → خام بکری; "khareeda / kharidari" → purchase value; "bill" → buyer total; "bakaya / zimme / lena" → balance owed to the shop; "dena / adaigi baqi" → payable;
   - role: beopari / zamindar / seller → seller; gahak / buyer / kharidar → buyer;
   - ranking: "sab se zyada / top / sab se kam";
   - period words: as FR-7.77, plus carried context (plan 106).
   Every row has a golden test. A wording not in the table is never guessed: if it changes the figure, the answer asks back (2b).
2. **The app writes down what it understood, before the model call,** as one structured record (who, role, measure, period, ranking, which بکری), and the answer shows it in one small line the Owner can check, for example "سمجھا: احسان (بیوپاری)، بیوپاری کمیشن، 24-11-2026". The model must answer that record; the guard refuses an answer that cites another measure, period or party (one rewrite).
3. **The production gate is a live run on Umar's real data.** About 40 complex questions, including Umar's own wordings and rotated versions of each, each with its expected figure worked out from the app's own reports by a script (never by the model). Pass = every figure right, or a correct ask-back; one wrong figure fails the run, gets fixed, and the run repeats. This is the NFR-AI-2 idea on his data. Cost at NFR-AI-5 prices: about $0.10 to $0.30 a run. **Approved by Umar, 30-11-2026:** "yes for sure. Make sure that it must be highly complex with double to triple sentence of the question. Don't ask only for a specific section; ask a variety of questions that cover all the sections of pages." So every question has 2 or 3 parts, and together they cover every section: بکری and past sales, party ledgers and balances, وصولی / ادائیگی / پیشگی, روکڑ and cash, خرچہ and partner kharch, ادھار رقم and الگ کھاتہ, partners and کل رقم (with the partner code), gardens, market trips, پھل, stock (باقی مال), commission and analytics by item, seller, buyer and month, dues and the dead amount, estimates, advice and app help. Mixed scripts (Urdu, Roman Urdu, English), spelling mistakes, carried context, and at least 5 questions built to need an ask-back. The run does not use the Owner's daily 20 (it runs through `scripts/ai-eval`, not the panel).

### 2d. Lead decisions (30-11-2026)

1. `confirm` is asked only when no period is named. A seller's "commission banwa kr di" with a period keeps the approved two named lines of plan 82 (nothing is guessed there), so no existing expected number changes. A no-period confirm answers "اب تک" and says so.
3. Test plan82_more D04 ("which buyer gave the most commission"): its intent stays (never the total of both sides); its two assertions change from "view C read, no view H" to "view H with side=buyer read, never view H without side=buyer", because buyer commission + لاگا has no view C column and the assistant may not add (Q5). No money value changes.
2. The question log keeps outcome `which_one` for a confirm (no migration); the reply kind is `confirm`.

## 3. Proof

- Golden questions on the بکری 4 data above (recorded replies): the exact question → احسان, بیوپاری کمیشن 3,780 (with total on his goods 7,720 as a second, labelled line); "kis beopari ke maal par sab se zyada kul commission" → احسان 7,720; "kis gahak se sab se zyada commission" → انس 2,580 + 160 = 2,740; "sab se zyada kis gahak ka bill" → انس 45,740. Plus the plan 106 golden questions still green.
- A live check on Umar's real data with the real model: about 20 complex questions, each with its expected figure worked out by the app's own reports (not by the model). Needs Umar's go-ahead (uses the OpenRouter key; at NFR-AI-5 prices about $0.05 in all).

## 4. Owner and scope

`assistant` (backend-dev): `backend/crates/assistant/**`, D6 (lead approves the diff). The prefix is at its 12,200 cap: trim to make room, or ask the lead before going over.
