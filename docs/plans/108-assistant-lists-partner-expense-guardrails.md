# Plan 108: long lists, partner personal expense, off-topic questions

Umar, 30-11-2026, after testing plan 107: "everything is completely aligned, I found two issues", plus strong guardrails.

## 1. Long lists: a few recent rows, then "مزید دیکھیں"

Example: "abhi tak hum kitne din ke bikri kr chukay hai?" The answer listed every date (4 today) and a full trend table. With years of data that cannot fit in the panel.

Rule, for every section (sales, بکری, ledgers, vouchers, روکڑ, expenses, ادھار رقم, الگ کھاتہ, gardens, trips, پھل, stock, partners, analytics):
- **Text:** a count or total first ("اب تک 4 دن بکری ہوئی"), then up to the **20 most recent** items by name or date (Umar, 30-11-2026: "5 is very less", was 5), then "اور N مزید" when there are more. The text stays inside the 130-word cap (FR-7.76): if 20 items would not fit, it names as many as fit and the table carries the 20.
- **Table:** at most 20 rows (Umar, 30-11-2026: "at least 15 to 20"; A82 was 7), newest first, with the source's totals over the whole filter (FR-19.11).
- **Button:** "مزید دیکھیں" (Show more) whenever rows or items were left out. It opens the relevant section's screen with the same filters (FR-7.74 button, the existing open-report path). When nothing was left out, the normal "پوری رپورٹ کھولیں" stays.
- Counts and totals come from the tool's totals over the whole filter, never from the rows shown.
- A "how many" question answers the count (a reference to the source's count), not only a list.

## 2. A partner's personal expense never asks the partner code

PRD FR-17.11 (v1.61) and NFR-SEC-14: a partner's personal expense (ذاتی خرچہ and its واپسی, and his کل رقم before and after an entry on the خرچہ screen), the partner part of the kharch page and of view M, are open without the code. Umar tested: a personal expense question still asked for the code.

Rule: every read of a partner's ذاتی خرچہ or واپسی answers without the code, whatever source the assistant uses for it (view M partner part, the personal part of R29, the خرچہ list of personal expenses, R12 rows). His کل رقم total, profit shares, R30, R31 and view F stay behind the code. Find which source was locked in Umar's test and open it there.

## 3. Strong guardrails for questions outside the app

Examples: "mosam kaisa hai", "snake game ka code batao", "AI ki definition batao", news, cricket, recipes, general knowledge, programming, translation, jokes.

- Answer only with the fixed words "یہ سوال کھاتوں یا ایپ سے باہر ہے، براہ کرم ایپ سے متعلق پوچھیں" (en: "This question is outside the books and the app. Please ask about the app.") from Fluent. No figure, no other text.
- **The app decides first, before any model call** (fast, free, not counted): a question with clear off-topic words and no word of the books or the app (no party, item, section, glossary word, report, money or app-help word) is refused at once.
- **The model is second:** an `outside_books` answer from the model is shown with the same fixed words; the model may never answer such a question in its own words (a guard refuses any text answer whose question has no books or app content).
- Not blocked: questions about the books, app help (FR-7.89), and general shop advice (FR-7.88, "sale kaise barhayen", "udhar kaise kam karun"), which is about the shop's work.
- PRD FR-7.79 changes: the nearest-report button is dropped for these questions; the fixed words above are shown instead (Umar, 30-11-2026). Lead updates the PRD.

## 3b. A print button that fits the question (Umar, 30-11-2026)

"The print button should also be along with the response, according to the question."

- Every answer with figures from the books has one main **پرنٹ** button, chosen by the app from what was asked (the understanding record of plan 107), with the same filters (party, dates, بکری, item):

| Question about | Prints |
|---|---|
| ادھار / what buyers owe today | R5 ادھاری تفصیل |
| a بکری / sales of a day | R1 the sale print (پوری بکری), the day or that بکری |
| one party | that party's statement print (FR-12.47) for the period asked, or R13 |
| expenses | R29 |
| وصولی / ادائیگی / پیشگی | R23 / R25 / R26 |
| روکڑ | R12 |
| a garden / a trip | R36 / R33 |
| پھل | R37 |
| stock | R10 |
| dues | R20 (buyers) / R24 (sellers) / R38 (dead amount) |
| partners (with the code) | R31 |
| analytics figures | the view's own print |

- The print uses the existing print path (FR-19.3, the print box with language and paper); the assistant never builds its own print.
- Other sources read for the answer keep their "پوری رپورٹ کھولیں" buttons; only the main one carries پرنٹ, so the Owner is not offered prints that do not fit.
- No print button for an ask-back, a refusal, app help or advice without figures.
- A partner print while locked asks the code, as on its screen.

## 4. Owners

- `assistant` (backend-dev): `backend/crates/assistant/**`, D6 if needed (lead approves the diff), bindings.
- `frontend`: the "مزید دیکھیں" button label and the fixed refusal words in Fluent, if not already there.

## 5. Proof (lean)

Golden tests: the "kitne din ki bikri" question with 20 days of sales (count, 5 recent dates, "اور 15 مزید", 7 rows, مزید دیکھیں button); one long list in 3 other sections (vouchers, expenses, ledger); a partner personal expense question while locked (answered, no code); 6 off-topic questions refused with 0 model calls; 3 shop-advice and app-help questions still answered. The live 48-question run then includes 3 of each new case.
