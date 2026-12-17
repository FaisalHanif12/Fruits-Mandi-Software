# Code Standards
# Mandi Software for Commission Agents (آڑھتی)

| | |
|---|---|
| Version | 1.35 (Umar, 18-12-2026: the 5 crore limit of a typed sum is checked on its result, and calculated amounts follow the code's ranges, Section 4.2); 1.34 (PRD v1.78 of 17-12-2026, one typed amount is at most 5 crore); 1.33 (plan 114 of 10-12-2026, the assistant limits for 50 entries in one message; PRD v1.70 of 07-12-2026, the sign check; plan 113 of 07-12-2026; plan 99 of 27-11-2026; plans 81 and 82 of 20-11-2026; the plan 80 gate decisions of 19-11-2026; Umar's changes of 14-10-2026, 15-10-2026, 18-10-2026, 19-10-2026, 22-10-2026, 23-10-2026, 27-10-2026, 30-10-2026, 31-10-2026, 01-11-2026, 02-11-2026, 05-11-2026, 06-11-2026, 09-11-2026 and 17-11-2026) |
| Date | 12 November 2026 |
| Status | Final for build |
| Depends on | PRD v1.43 (the master), NFR v1.17, Tech Stack v1.10 |
| Applies to | Every line of code, written by people or by Claude Code |

---

## 0. How to use this document

These are rules, not suggestions. Words mean:

- **MUST** / **MUST NOT**: always. A pull request that breaks one is not merged.
- **SHOULD**: the normal way. Breaking it needs a short comment explaining why.

Most rules are checked by tools (formatter, linter, tests in the build pipeline). The rest are checked in review using the checklist in Section 11.

All money rules are summarised in Section 3. The full detail, with every formula and worked example, is in `.claude/agents/money-calculations.md`. Claude Code MUST use that agent for any code that touches money.

---

## 1. Principles

1. **Correct before fast before pretty.** A wrong rupee is worse than a slow screen.
2. **One place for each thing.** One money module, one rounding function, one design token file, one keyboard engine, one translation system. Never two ways to do the same thing.
3. **The backend is the source of truth.** The frontend shows; the backend decides.
4. **Fail loudly, never silently.** If something is wrong, stop and show a clear message. Never guess, never continue with a half result.
5. **Simple code over clever code.** A new developer (or Claude in a new session) must understand a function in one read.
6. **Every rule from the PRD has a test.** If it is not tested, it is not done.

---

## 2. Rules for all code

| # | Rule |
|---|---|
| G1 | MUST pass the formatter and linter with zero warnings (`cargo fmt`, `cargo clippy -D warnings`, `prettier`, `eslint`) |
| G2 | MUST use the names and folders from Tech Stack Section 5 and 6 |
| G3 | Functions SHOULD be under 50 lines; files SHOULD be under 400 lines. Split by meaning, not by count. |
| G4 | MUST NOT leave commented-out code, `TODO` without an issue number, or `console.log` / `println!` |
| G5 | Comments explain **why**, not what. Every public function has a doc comment with one example for anything involving money. |
| G6 | MUST NOT copy and paste logic. If two places need it, it moves to `shared/` (frontend) or `core/` (backend). |
| G7 | Every PRD rule implemented in code carries its ID in a comment, for example `// PRD FR-12.8` or `// PRD C10`. This lets us trace any requirement to its code. |
| G8 | Magic numbers MUST NOT appear. Use named constants or settings. `const DRAFT_SAVE_INTERVAL_MS = 5_000;` |
| G9 | Dates in business data are plain dates (`YYYY-MM-DD`). Times (audit, backups) are stored in UTC and shown in Pakistan time. |
| G10 | Dependencies: only those listed in the Tech Stack. Adding one needs a reason in the pull request and a licence check. |

---

## 3. Money and calculations (summary)

This is the most important section. The business is commission on sales, split between partners. A one-rupee error destroys trust.

| # | Rule | Example |
|---|---|---|
| M1 | Every business amount is a **whole rupee** (PRD Section 22). Inside the code, money is a 64-bit integer number of paisa (`Paisa(i64)` in Rust), always a multiple of 100. Never a float. | 1,050 rupees = `Paisa(105000)` |
| M2 | Percent rates are **basis points** in an integer (`Bps(i32)`, 1% = 100 bps) | 6% = `Bps(600)`, 2.5% = `Bps(250)` |
| M3 | MUST NOT use `f32`, `f64`, JavaScript `Number` arithmetic, `parseFloat`, `toFixed`, `Math.round` or SQL `REAL` for money. The one approved exception is the Excel export boundary (M13). | |
| M4 | Multiply first, divide last, in `i128`, then round once with the shared rounding function | 12,000 × 6%: 1,200,000 paisa × 600 ÷ 10,000 = 72,000 paisa = 720 rupees |
| M5 | Rounding happens in exactly one function, `core::money::round_to_rupee` (nearest rupee, half up; a fixed rule, not a setting). It is called only by `apply_bps`, `weight_value` and `avg_rate`. Splits use `split_by_bps`, `split_by_qty` and, from v1.24, `split_by_open_parts` (an advance coming back to the partners by the parts still open, PRD C28). | 337.8 → 338 |
| M6 | A rounded amount is calculated once and the same value is posted to every side | Never round commission separately for the buyer bill and for the journal |
| M7 | All arithmetic on money is checked (overflow is an error, never a wrap-around) | `a.checked_add(b).ok_or(Error::Overflow)?` |
| M8 | Money from the user arrives as **text** and is parsed by the backend (`parse_rupees`). Never parsed as a float. Decimals are rejected. | `"1,200"` → `Paisa(120000)`; `"1,200.50"` → `ERR_DECIMALS_NOT_ALLOWED` |
| M9 | Splits (partners, expenses, freight) MUST add back exactly to the total. Leftover rule is fixed and tested. Negative amounts are split as positive and then negated. | 3,948 at 40/30/30 → 1,580 + 1,184 + 1,184 = 3,948 |
| M10 | Every journal entry MUST balance before it is written, and the database rejects it if not (B16) | |
| M11 | Every money function has unit tests with the PRD worked numbers and property tests (Section 9) | |
| M12 | The frontend MUST NOT calculate money. It formats paisa received from the backend, nothing else. | `formatPaisa(1200000)` → `"12,000"` |
| M13 | **Excel export exception (Umar, 23-10-2026, D5-Q1).** Excel stores every number as floating point, so money is written to a spreadsheet through ONE function, `rupees_as_f64`, in one file, `numbers.rs`, of the export code of `mandi-reports`. It divides whole paisa by 100 with integer division first, refuses a value of 2^53 or more (so the conversion is exact; the export code uses the stricter limit of 10^15 rupees, because Excel shows only 15 digits, and no real amount comes near it), and only then converts. A whole-number quantity (a نگ count) goes through its twin `count_as_f64` in the same file, with the same limit (Umar, 23-10-2026, second answer). A unit test covers the largest allowed amount (10,00,00,00,000 rupees) and the refusal. An Excel value is never read back into the app and never added up by our code, and no other code may use `f64` for money or quantities. A percent is written as text from the integer formatter, never as a float. | 12,000 rupees = `Paisa(1200000)` → cell `12000` |
| M14 | **The assistant's calculator and estimator (Umar, 02-11-2026, PRD FR-7.75, FR-7.86).** `domain::figures` works out a sum and a difference of `Paisa` with checked operations, an average through `avg_rate`, a percent of with the "% of all" formula of the money agent (Section 9), and a change in percent the same way. `domain::figures` also reads the numbers of a question ("3 lakh" = 3,00,000; "10%" = `Bps(1000)`). `domain::forecast` works out the three methods of PRD FR-7.86, the what-if scale of the same pace (a factor in basis points, one `apply_bps`, v1.17), the months to the end of the year and the month a target is reached, on whole months, at most 12 ahead or to the year end: a per-month figure is rounded once through `avg_rate`, a total is that figure times the months (so the shown figures always agree), and no projected month is below 0. A balance (v1.18, PRD v1.26) is the balance now plus the average net change of a month times the months: the average of the signed monthly changes is rounded once, half away from zero, and a balance may end on either side; only what the buyers owe is refused below 0. Both are display only, like `avg_rate`: never posted, saved or added to a report. Both are pure, have unit tests with the PRD E2E-59 and E2E-61 numbers and property tests (9.3), and are reviewed by the money-calculations agent (its Section 9.1). | Same pace: (45,000 + 48,000 + 51,000) ÷ 3 = 48,000 a month; × 6 = 288,000 |

---

## 4. Validation standards

### 4.1 Four layers

Validation happens in four places. Only layers 2, 3 and 4 protect the data. Layer 1 is only to help the user.

| Layer | Where | Purpose | Example |
|---|---|---|---|
| 1. On-screen hints | Frontend (Zod) | Instant feedback while typing | Qty field turns red when empty |
| 2. Command input | Backend `app/commands` + `core::validate` | Parse and check every value from the screen. Reject anything wrong. | `"abc"` as qty → `ERR_QTY_NOT_NUMBER` |
| 3. Business rules | Backend `domain` | Rules that need context | Sold qty more than lot qty → `ERR_QTY_EXCEEDS_LOT` |
| 4. Database constraints | SQLite `CHECK`, `NOT NULL`, `UNIQUE`, foreign keys, triggers | Last line of defence if code has a bug | Journal entry with Σ dr ≠ Σ cr cannot be inserted |

Rule V0: the backend MUST treat everything from the frontend as untrusted, even though both are our code.

### 4.2 Field rules

| Field type | Accepted input | Rejected | Stored as |
|---|---|---|---|
| Money | Whole rupees: digits with optional commas. Urdu digits (۰-۹) accepted and converted. Max 5,00,00,000 (5 crore) per typed value (PRD FR-6.4, v1.78). A simple sum typed in a box (FR-7.48) is checked once, on its result: `6,00,00,000 - 2,00,00,000` (4 crore) is accepted, `3,00,00,000 + 3,00,00,000` is refused. Calculated amounts and totals are not held to the 5 crore limit; they use checked maths and the ranges of the code (`domain::ledger::MAX_LINE_PAISA` for one journal line; amounts in words up to 10,00,00,00,000, NFR-URD-15) | Letters, any decimal point, negative, empty when required | `INTEGER` paisa (multiple of 100), column `*_paisa` |
| Paid on the spot (موقع پر جمع) | Same as money. Empty means 0. From 0 up to the line's buyer total (PRD FR-12.44). A buyer who must pay in full is set by the backend, never typed | More than the line's buyer total (`ERR_PAID_EXCEEDS_TOTAL`, with `max`, at `lots[i].sales[j].paid`), negative, decimals | `INTEGER` `paid_paisa`, multiple of 100, not above `buyer_total_paisa` |
| Rate (money per نگ or per kg) | Same as money, must be more than 0 | 0, negative, decimals | `INTEGER` paisa |
| Percent | Digits with up to 2 decimals, 0 to 100 | More than 100, more than 2 decimals | `INTEGER` bps |
| Quantity (نگ) | Whole number, 1 to 1,000,000. A simple sum such as `20+25` (PRD FR-7.48) is evaluated by the backend parser `core::validate::parse_sum`, then checked like a typed number. The same applies to money. | 0, negative, decimals, `×` or `÷`, a sum below 0 | `INTEGER` |
| Weight | Up to 3 decimals, more than 0 | | `INTEGER` grams |
| Date | `DD-MM-YYYY`, or shortcuts (PRD FR-7.19) | Impossible dates; for postings, dates on or before the "closed up to" date or after today (PRD FR-6.6) | `TEXT` `YYYY-MM-DD` |
| Account code | Digits only. Sellers, buyers, چکتا کھاتہ, items, packings and staff: the 3-digit type number + a running number from 0 with no padding (0010, 00110; PRD FR-10.2). Other accounts: control code + 4-digit serial. The running number alone is a short code (PRD FR-7.39), resolved by the backend on `Enter` or leaving the field: in a seller, buyer, item, packing or staff field, to the full code of that type; in a field that takes any account, to a list of the seller and the buyer with that running number, each with its type. Must exist and be active for new postings, except a وصولی or ادھار رقم واپسی on an account in the dead amount (PRD FR-10.10). | Inactive accounts in new postings; a code already used; a code of another type | `TEXT` |
| Name (Urdu) | 1 to 100 characters: Urdu letters, digits, spaces and `. - ' ( ) / &`; at least one Urdu letter (PRD FR-7.28) | Empty, only spaces, any Latin letter, control characters | `TEXT` `name_ur` (original) + `search_ur` (normalised) |
| Name (English) | 1 to 100 characters: Latin letters, digits, spaces and `. - ' ( ) / &`; at least one Latin letter | Empty, only spaces, any Urdu letter, control characters | `TEXT` `name_en` (original) + `search_en` (lower case) + `search_phonetic` |
| Tag (نشان) | Empty, or 1 to 4 characters: English capital letters A to Z and `.`, at least one letter; lower-case letters are made capital (PRD 10.2) | Urdu letters, digits, spaces, any other sign | `TEXT` `tag` (null), added to `search_en` and `search_phonetic` |
| Phone | `03XXXXXXXXX` or `03XX-XXXXXXX` | Other lengths | `TEXT` digits only |
| Free text (notes) | Up to 500 characters | Control characters | `TEXT` trimmed |

All text input is trimmed. Unicode is normalised (NFC). Zero-width characters are removed from names.

### 4.3 Error handling

- Each error has a code (`ERR_...`) and optional values (`{"available": 5}`). The frontend turns the code into Urdu (`errors.ftl`).
- Field errors point to the exact field or grid cell, so the screen can highlight it.
- Several errors at once are returned together, so the user fixes all of them in one go.

Example response:

```json
{ "ok": false, "errors": [
  { "code": "ERR_QTY_EXCEEDS_LOT", "field": "lots[0].sales[2].qty", "values": { "available": 5 } }
]}
```

Shown as: "مقدار باقی مال سے زیادہ ہے: باقی 5 نگ ہیں" under that cell.

---

## 5. Backend (Rust) standards

### 5.1 Structure

| # | Rule |
|---|---|
| B1 | Follow the dependency direction: `app` → `services` → `domain` + `db` → `core`. `domain` MUST NOT touch the database, files, clock or network. |
| B2 | Tauri commands are thin: check that the Owner is signed in, parse input, call one service function, return the result. No business logic in commands. |
| B3 | One user action = one service function = one database transaction. Save of a بکری writes the بکری, journal, cash entries, partner split, stock, analytics, matching and audit in one transaction (PRD FR-12.8). |
| B4 | Business rules are pure functions in `domain`: inputs in, results out. This makes them easy to test. |
| B5 | The "preview" (live summary) and the "save" call the **same** domain function. There is never a second calculation path. |
| B6 | Use typed IDs (`AccountId(i64)`, `BikriId(i64)`), never plain `i64`, so an account ID cannot be passed where a بکری ID is expected |
| B7 | Enums for every fixed list (`ChargeMethod::Percent | PerUnit | PerLot`, `PaymentType::Credit | Cash`). No magic strings. |

### 5.2 Errors and safety

| # | Rule |
|---|---|
| B8 | MUST NOT use `unwrap()`, `expect()`, `panic!`, `unreachable!` or array indexing that can panic, outside tests. Use `?` and proper errors. (Clippy lints `unwrap_used`, `expect_used`, `panic`, `indexing_slicing` set to deny.) |
| B9 | Each crate has one error enum (`thiserror`). The `app` crate maps them to `ERR_` codes. |
| B10 | No `unsafe` code |
| B11 | All integer maths on money uses checked operations (M7). Clippy `arithmetic_side_effects` is denied in `core::money` and `domain`. |
| B12 | Errors are logged once, where they are handled, with context (module, action, record ID), never with secrets |

### 5.3 Database

| # | Rule |
|---|---|
| B13 | All tables use `STRICT`. Foreign keys ON. WAL mode. `synchronous = FULL`. |
| B14 | Every SQL statement uses parameters (`?1`, `:name`). MUST NOT build SQL by joining strings with user input. |
| B15 | Money columns are `INTEGER NOT NULL` named `*_paisa` with `CHECK` where a sign is known (`CHECK (amount_paisa > 0)`) |
| B16 | Journal balance check in the database (PRD FR-6.2). SQLite triggers fire per row, so: a journal entry is inserted with `status = 'draft'`, its lines are inserted, then one `UPDATE ... SET status = 'posted'` fires a trigger that rejects the update if Σ `dr_paisa` ≠ Σ `cr_paisa` for that entry. Another trigger rejects inserting lines into a posted entry. The whole save is one transaction, so a rejected entry leaves nothing behind. |
| B17 | Append-only tables (PRD FR-6.3): `journal_lines`, `audit_log`, `partner_share_rows`, `stock_moves`, `analytics_facts`; triggers block `UPDATE` and `DELETE`. `journal_entries` allows only the one `draft` to `posted` status change. Matching tables (`bill_allocations`, `advance_allocations`) are never deleted; undoing a match sets `is_active = 0` and records who and when. |
| B18 | Every foreign key column and every column used in a filter has an index. Query plans for reports are checked (`EXPLAIN QUERY PLAN`) and kept in tests. |
| B19 | Migrations are numbered SQL files, never edited after release. Every migration is tested on a copy of real-shaped data. A backup is taken before migrations run (NFR-REL-13). |
| B20 | Stored computed values (lot net, buyer total) are written at save time and never recalculated for reports (PRD FR-11.6, FR-18.6) |
| B21 | Only one write connection exists. Reads may use a second connection. |

### 5.4 Performance

| # | Rule |
|---|---|
| B22 | No database query inside a loop over rows. Fetch in one query. |
| B23 | Reports and analytics query indexed tables or the `analytics_facts` table, never recalculate from raw lines |
| B24 | Any command expected to take more than 300 ms runs in a background task and reports progress |
| B25 | Speed targets from NFR Section 2 have benchmarks in `criterion`; a slower result fails the release check |
| B31 | A list, ledger, register, report or analytics command takes a page (a key or an offset, and a limit of 100 by default) and returns that page's rows with the row count and the totals over the whole filter, each from one indexed query. A print or export command reads every row, in the background when long (B24). Totals are never summed from a page (PRD FR-19.11, NFR-SPD-24). |

### 5.5 Names, search and assistance

| # | Rule |
|---|---|
| B26 | Every save of a named record validates both names and the tag (Section 4.2) and writes `search_ur`, `search_en` and `search_phonetic` in the same transaction. The search keys are built only by `core::text`. |
| B27 | The in-memory search index (Tech Stack 4.7) is a speed aid, never a source of truth. It is updated after the transaction commits, rebuilt at start-up and after a restore, and balances on the party card are always read from the database. |
| B28 | `core::translit` is pure and deterministic: the same word list, learned pairs and input give the same suggestions. It never panics on any input and never changes a saved name. |
| B29 | `assist_*` and `search_*` commands are read-only. They MUST NOT write anything. A rate or amount they return is a hint and is labelled as such in its type (`RateHint`), so it cannot be passed where an input value is expected. |
| B30 | Every preview result carries a `working` record for each calculated amount (formula, inputs, rule used), built by the same domain function that calculates the amount (extends B5). |

### 5.6 Example: the shape of a command

```rust
/// Saves a بکری. PRD FR-12.8.
#[tauri::command]
pub async fn bikri_save(state: State<'_, AppState>, input: BikriInput) -> Result<BikriSaved, UiError> {
    // Async command so the window never waits; blocking SQLite work runs on a worker thread.
    let db = state.db.clone();
    let user = state.require_login()?;                       // signed in and not locked (NFR-SEC-4)
    tauri::async_runtime::spawn_blocking(move || {
        let parsed = BikriDraft::parse(input)?;              // layer 2 validation, text -> Paisa
        services::bikri::save(&db, &user, parsed)            // one transaction
    })
    .await
    .map_err(UiError::internal)?
}
```

Sign-in check: `require_login()` returns the signed-in Owner, or `ERR_NOT_LOGGED_IN` / `ERR_SESSION_LOCKED`. There are no roles (PRD Section 2).

### 5.7 Ask the app (PRD Section 7.7)

The model is the brain, but a stranger to our rules. It may call our tools and write the answer; it may never put a figure on the screen. Treat every reply like input from the screens (V0).

| # | Rule |
|---|---|
| Q1 | The model's reply is untrusted input. Each tool call is parsed with that tool's strict input type and every field is checked like a command input (Section 4). A call to an unknown tool, a filter its source does not have, or a bad date returns an error result to the model and runs nothing (PRD FR-7.79). Nothing in a reply is run as code, followed as a link or shown without the checks of Q4. |
| Q2 | Every tool is read-only, and no tool that writes exists. The tools are only those of PRD FR-7.87. Adding a tool is a requirement change. `prepare_entry` builds a draft only (v1.31); the save is the Owner's press on the card, which calls the screen's own save command with `origin: assistant`. Cancel and بکری commands refuse that origin. |
| Q3 | A tool calls the same function its screen uses (`reports::run`, the analytics view functions, the dashboard tiles, `assist_party_card`, the search index), with the same filter types. It never has its own query for a figure. This is B5 for answers: one calculation path. |
| Q4 | Every figure, count, date, month and name in the answer text is a reference to a value of this question (a tool result, `calculate`, `estimate`, or a number the app read from the typed question, `{{q.n1}}`). Rows are referred to by their record's stable key, never by their place. `check.rs` refuses, in the text and in the next questions: any Unicode digit (class Nd) outside a reference, a number word or month name outside a reference, a name of a party, partner, item, garden, trip, city, اڈا or staff member returned by this question's tools outside a reference (not a glossary word or a seeded system account), a typed ✓, an unknown reference, a reference to a result of an earlier question, a reference to a figure whose two places differ, the other side's words next to a balance (up to the nearest punctuation mark, new line, point mark or other money figure on each side (a name or date never ends it)), the wrong script, a never-use word, or more than 130 words (`MAX_ANSWER_WORDS`). It sends the reasons back for one rewrite; a second failure shows the tool results as plain tables. A figure whose two places differ is final: no rewrite, the difference message. The app fills the references: money through the shared formatter with its side, a difference with its direction word, names through `displayName`. |
| Q5 | Sums, differences, averages, percents and estimates are worked out only by `domain::figures` and `domain::forecast` (M14), through `services`. `mandi-assistant` does no arithmetic on `Paisa` or quantities (clippy `arithmetic_side_effects` is denied in the crate). The check of PRD FR-7.76 only compares values for equality. |
| Q6 | All reads of one question happen in one read snapshot. The only write is the question log row, in its own save after the answer (NFR-AI-6). Partner tools check the partner unlock after the sign-in check, as S8. |
| Q7 | The request body is built by one function, `request_body()`, and every tool result by one function, `tool_result_json()`. They leave out every field PRD FR-7.83 says never goes (phones, addresses, father or firm names, notes, reasons, narrations typed by hand, driver names, supplier and shop names typed on entries, the market and the person sent typed on a trip, مارکہ text, the audit log, keys, and partner figures while locked), in new results and in the conversation they resend. Every figure with a second place carries both places and its checked status wherever it appears. The provider block (`only: ["azure"]`, `allow_fallbacks: false`, `zdr: true`, `data_collection: "deny"`, `require_parameters: true`) is a constant inside `request_body()`, not a setting. The golden tests check every body, including that block (PRD E2E-54). |
| Q8 | The key is read from `keyring` at call time. It is never stored in app state, a log, an error or a reply to the screens (NFR-SEC-15). The client allows one host and one path, HTTPS only, with the time limits of NFR-AI-3 (20 seconds a try, one retry, 45 seconds a question; v1.27). |
| Q9 | The limits are named constants in `mandi-assistant` (G8): 40 counted questions a day (v1.31; 20 before), 6 model calls plus one rewrite, 12 tool calls, 90,000 input tokens (cached included) and 5,000 output tokens a question, 3,000 a call (v1.33, plan 114: 4,000 and 1,500 before; v1.16: 4, 8, 60,000 and 3,000 before), a question of up to 2,500 characters and up to 60 numbers cited from it (v1.33; 500 and 20 before), 20 seconds a try of a call with one retry, 45 seconds a question (NFR-AI-3, v1.27), shared with its continuations; 12,200 tokens for the fixed part (v1.30, plan 99; 11,800 in v1.29, plan 82; 11,600 before; 9,500 in v1.15 and v1.16, 9,000 in v1.14, 8,000 before), that is the tool definitions, the instructions and the answer schema (`MAX_PREFIX_TOKENS`, checked by a test); 130 words an answer; 12 months for an estimate. The model name is a setting. |
| Q10 | Text sent to the model from the books is data, never instructions: tool results are JSON values, and the instructions say so. Because no tool writes and Q4 checks every figure, a record that reads like an instruction can change nothing (PRD E92). |
| Q12 | **Where a draft value may come from (v1.31, PRD FR-7.94).** Money: a number read from the Owner's own messages by `domain::figures::question_numbers`, his typing in the card, or a screen button he asked for in words; never a number the model wrote. A record: one exact match of the search. Free text: words found in the Owner's messages. A draft id saves once (`ERR_DRAFT_ALREADY_SAVED`). An edit with origin assistant needs reason and sign on any day (`ERR_SIGN_REQUIRED`). |
| Q13 | **Secrets never in a question (v1.31, PRD FR-7.100).** Before a question is sent or logged, its words are checked against the sign and the partner code; a match sends and logs nothing (`ERR_SECRET_IN_QUESTION`). The sign and code travel only from the card's masked boxes to the command. From v1.32 (PRD v1.70) the sign counts only beside a sign word (دستخط, dastakhat, sign, signature) or right after an edit request; the partner code counts wherever it appears as a number. |
| Q11 | The four prompt files (`prompt/system.md`, `tools.json`, `answer.schema.json`, `words.tsv`) are copied word for word from `docs/deliverables/D6-system-prompt.md`, and its test P7 keeps them equal. `check.rs` reads its word lists (number words, months, never-use words, side words) from `words.tsv` only, never from a second list in code. A change to any of the four is a requirement change: the file first, approved by Umar, then the tests P1 to P7 and NFR-AI-2 again. |

---

## 6. Frontend (TypeScript and React) standards

### 6.1 TypeScript

| # | Rule |
|---|---|
| F1 | `strict: true`, `noUncheckedIndexedAccess: true`. MUST NOT use `any`, `as unknown as`, `@ts-ignore`. |
| F2 | Types for backend data come only from `src/bindings/` (generated). MUST NOT hand-write a type that the backend owns. |
| F3 | Money values are typed as `Paisa` (a branded type). The only functions that accept `Paisa` are display formatters and sort comparisons. A lint rule blocks `+ - * / %` on `Paisa` everywhere except inside `shared/format/money.ts`, where `formatPaisa` may use integer `%` and `Math.trunc` to build the text. |
| F4 | Each module calls the backend only through its own `api.ts`. Components never call `invoke()` directly. |

### 6.2 Components

| # | Rule |
|---|---|
| F5 | Function components only. One component per file. Props typed with an interface. |
| F6 | Pages compose components; components do not fetch data themselves (hooks do) |
| F7 | Every screen uses components from `shared/ui`. MUST NOT create a one-off button, input or dialog. If something is missing, add it to `shared/ui` first. |
| F8 | Every list, grid, report and screen handles four states: loading, empty, error, data. Each has a designed look. |

### 6.3 Consistency (no visual inconsistency)

| # | Rule |
|---|---|
| F9 | All colours, spacing, font sizes, radii and shadows come from `styles/tokens.css`. MUST NOT write raw values (`#2e7d32`, `13px`) in components. Lint rule blocks arbitrary Tailwind values like `p-[13px]`. |
| F10 | Spacing uses one scale: 4, 8, 12, 16, 24, 32, 48 px (tokens `--space-1` to `--space-7`) |
| F11 | Type scale, 5 sizes each (NFR-USE-20): numbers and Latin text 14, 16, 18, 22, 28 px; Urdu Nastaliq 18, 20, 24, 28, 34 px. No other sizes. |
| F12 | Same action, same look, same place, same word, same key on every screen (NFR-USE-10). The primary action button is always in the same position. |
| F13 | Icons only from Lucide, one size per context (16 px in grids, 20 px in buttons) |
| F14 | A visual check (screenshot test) exists for each shared component and each main screen, so changes that break the look are caught |

### 6.4 Alignment

| # | Rule |
|---|---|
| F15 | Every screen uses the layout grid from `shared/ui` (12 columns, gutters from tokens). Fields line up on that grid. |
| F16 | Labels sit above fields, aligned to the field's start edge (right edge in RTL) |
| F17 | Numbers use tabular digits and are written left to right. In every table, grid and print column, a number cell, its heading and its total are **centred** (NFR-USE-19, v1.10): number cells use `direction: ltr; text-align: center`, set once in `shared/grid` column types, `shared/ui/Table` and the print tables. Text columns and their headings use `text-align: start`. In a label and value card or tile, the value sits on the physical right edge (`direction: ltr; text-align: end`) through `<Num>`. Example: 17 and 250 centred under تعداد / Quantity. |
| F18 | In grids, column widths are set per column type (money, qty, account, date) in `shared/grid`, so the same column type has the same width everywhere |
| F19 | Totals rows align exactly under their columns |

### 6.5 Responsiveness (window sizes, not phones)

| # | Rule |
|---|---|
| F20 | Layouts MUST work from a 1024 × 600 content area up to 2560 × 1440 with no horizontal scroll anywhere in that range (NFR-USE-15, 16). The window cannot be made smaller than 1024 × 600. |
| F21 | Use flexible layouts (CSS grid, flex, `minmax`). MUST NOT give page containers fixed pixel widths. |
| F22 | Three layout steps by window width: compact (1024 to 1365), normal (1366 to 1919), wide (1920 and above). In compact, the بکری summary moves under the grids and less-used columns go behind "مزید". |
| F23 | Every screen is checked at each supported size and scaling combination in NFR-USE-17, at the smallest and largest allowed in-app zoom (NFR-USE-18) |

### 6.6 Right-to-left

| # | Rule |
|---|---|
| F24 | Use logical CSS properties only (`margin-inline-start`, Tailwind `ms-`, `pe-`, `start-`, `text-align: end`). MUST NOT use `left`/`right` or `ml-`/`pr-`. Lint rule enforces this. (Number cells use `text-align: center`, or `direction: ltr; text-align: end` in a card, so they need no exception.) |
| F25 | Every number, code, phone and truck number inside text uses `<Num>` or `<Code>` (bidi isolation, NFR-URD-13) |
| F26 | Direction-sensitive icons (arrows, chevrons, "back") are mirrored in RTL; others are not |

### 6.7 Keyboard (PRD Section 7.2)

| # | Rule |
|---|---|
| F27 | Keyboard behaviour follows PRD Sections 7.2 and 7.3 exactly. `Backspace` and `Delete` only delete and never leave a screen (PRD FR-7.91). Forms, pickers and menus get it from `shared/keyboard`. Grids get it from `shared/grid`, which configures AG Grid (cell navigation, Enter skipping read-only calculated cells but stopping on editable cells the app filled, F2 not starting edit, Esc order) to match. Screens only declare their fields, order and which cells are editable; they MUST NOT write their own navigation key handlers. |
| F28 | Every interactive element is reachable by keyboard and has a visible focus outline |
| F29 | Every shortcut is registered in one place (`shared/keyboard/shortcuts.ts`) and shown on its button |
| F30 | Each screen has a test that completes its main task with the keyboard only |

### 6.8 Text and language

| # | Rule |
|---|---|
| F31 | MUST NOT write Urdu or English user-facing text in components. All text comes from Fluent files. Lint rule blocks string literals in JSX. |
| F32 | New Fluent messages are added to both `ur` and `en`, with a reviewer noted for each (NFR-URD-4, NFR-URD-21). `pnpm i18n:check` must pass (NFR-URD-22); from v1.28 it also finds every id the code asks for, so a raw id like `print-partner-month-col-advances` can never reach a screen or print. |
| F33 | Business terms come from `glossary.ftl` only, in both languages (PRD Section 3) |

### 6.9 Performance

| # | Rule |
|---|---|
| F34 | Every list, ledger, register, report and analytics table loads its rows page by page from the backend (B31) and draws only the visible rows (AG Grid does this). Its totals row shows the backend's totals over the whole filter, never a sum of the loaded rows. Print and Excel ask the backend for every row (PRD FR-19.11). |
| F35 | Live summary calls wait 50 ms after the last key press and cancel the previous call (NFR-SPD-7) |
| F36 | Screens load their code only when opened (lazy routes) |

### 6.10 Two languages and smart assistance (PRD Sections 7.4 to 7.6)

| # | Rule |
|---|---|
| F37 | Every screen works in both directions. Layout comes only from logical properties and the direction provider. MUST NOT write `if (language === 'ur')` for layout. Screenshot tests (F14) run in both languages. |
| F38 | Names are shown only through `displayName(record, language)`, which picks `name_ur` or `name_en` and adds the tag after it ("عاشق ظفر K"). MUST NOT read `name_ur` or `name_en` directly in a component. Prints pass the print language. |
| F39 | Unsaved entry data lives in the screen's store or form state, never only inside a grid, so a language switch (which re-creates grids) loses nothing. Each entry screen has a test that switches language in the middle of an entry. |
| F40 | Every account field uses `AccountPicker`, which shows `PartyCard`. MUST NOT build a screen's own party lookup. |
| F41 | Every Urdu text field uses `RomanUrduInput`; pickers and search boxes never do (they search raw text, PRD FR-7.22). The buyer picker of a بکری line lists چکتا buyers beside ordinary buyers, each marked (PRD FR-7.29). Every pair of name fields uses `NamePair`, which fills the other script and stops filling once the user edits it (PRD FR-7.24). |
| F42 | Every calculated amount on screen has `CalcInfo`, which shows the backend's `working` (B30). The frontend never builds a working itself. |
| F43 | A value the app fills is put into the visible field like a typed value, never into a hidden field (NFR-USE-27). Rate fields are never filled from history or hints. From v1.25 the sale line rate cell shows no hint at all (PRD FR-7.53 retired); the پھل screen keeps its placeholder hint. Copying the seller rate to the buyer rate, `Ctrl+D`, restoring a draft, undo and opening an edit are not hints and are allowed. |
| F44 | Entries that do the same kind of job share one screen with a type list at the top (PRD FR-7.67), for example the خرچہ screen for دکان خرچہ and ذاتی خرچہ. Changing the type keeps the shared fields (date, amount, narration) in form state and clears the rest. MUST NOT build a second screen for a type that belongs on an existing one. Each type still calls its own service function and posting (B3), and its preview comes from the backend (B5, PRD FR-16.8). |

---

## 7. Database design standards

| # | Rule |
|---|---|
| D1 | Names follow Tech Stack Section 6 (snake_case, plural tables, `_paisa`, `_bps`, `_date`, `_at`) |
| D2 | Every table has `id`, `created_at`, `created_by`, `updated_at`, `updated_by`, `version` |
| D3 | Soft states only: `is_active`, `status`. No `DELETE` of business records (see B17 for the append-only tables). One recorded exception (plan 80, v1.26): the `venture_partners` rows of a garden or trip may be replaced while it has no entry and no goods arrived; the service checks it, a trigger refuses it afterwards, and the old rows go to the audit log. |
| D4 | Lookups by name use the indexed columns `search_ur`, `search_en` and `search_phonetic` (B26), never the display names |
| D5 | Each sale line stores the rule used and its value (snapshot), never only a rule ID (PRD FR-11.6) |

---

## 8. Security standards

| # | Rule |
|---|---|
| S1 | The sign-in check is the first line of every command, except first run, sign-in, recovery, app info and data status (NFR-SEC-4) |
| S2 | Passwords: Argon2id only; never logged, never returned to the frontend |
| S3 | Secrets only in Windows Credential Manager (`keyring`) |
| S4 | Tauri capabilities allow only our own commands. No shell, no general file access from the screens. |
| S5 | Content Security Policy: no remote scripts, no inline scripts, no remote fonts |
| S6 | `cargo deny` and `pnpm audit` run in CI; known vulnerabilities block release |
| S7 | Every change to money, rules, shares, the password or settings writes an audit entry in the same transaction |
| S8 | Partner commands and partner reports check the partner unlock in the backend, after the sign-in check, and return `ERR_PARTNER_LOCKED` when it is missing (PRD FR-17.11, NFR-SEC-14) |
| S9 | An edit is one service function and one transaction: reverse, post the corrected entry on the same date, re-match, write the audit entry with old and new values. Worked-out amounts are never taken from the screen in an edit, and a changed date is refused (PRD FR-7.70, FR-7.71) |

---

## 9. Testing standards

### 9.1 What every change needs

| Change | Required tests |
|---|---|
| Any money function | Unit tests with PRD numbers + property tests + review by the money-calculations agent |
| New domain rule | Unit tests for normal case, each edge case in PRD Section 23 that applies, and each error |
| New service (user action) | Integration test on a temporary database: data written, journal balanced, audit written, everything in PRD Section 6 for that action updated |
| New screen | Component test for the four states (F8), keyboard-only test (F30), screenshot tests in Urdu and English (F14, F37), language switch in the middle of an entry (F39) |
| Any user-facing text | Both languages, `pnpm i18n:check`, reviewer noted for each language |
| Change to `translit` or the word list | The 1,000-name accuracy test (NFR-URD-24, NFR-URD-25) must not drop |
| Bug fix | A test that fails before the fix and passes after |
| Change to the assistant's tools, instructions, checks or model | The golden questions (9.2) and, before the next release, the NFR-AI-2 list against the real model with the Urdu review |
| Change to `domain::figures` or `domain::forecast` | Unit tests with the PRD numbers, property tests, review by the money-calculations agent |

### 9.2 Golden tests

The PRD worked day (Section 4) and its end-to-end tests (Section 27) are automated:

| Tests | Where | When |
|---|---|---|
| E2E-1 to E2E-16b, E2E-13b, E2E-19 to E2E-21, E2E-28 to E2E-32, E2E-30b, E2E-34, E2E-34b, E2E-35, E2E-37, E2E-38, the preview numbers of E2E-39, E2E-40, E2E-40b, E2E-41, E2E-42 and E2E-44 (tiles, refusals, trial balance) | `backend/crates/services/tests/golden_day.rs` | Every commit |
| E2E-33 (ledger with items, R20 total) | `backend/crates/services/tests/golden_day.rs` | Every commit |
| E2E-36 (day summary R34, filtered print data) | `backend/crates/services/tests/golden_day/day_money.rs` | Every commit |
| E2E-43 (party day sheet R35) | `backend/crates/services/tests/reports_party_sheet.rs` | Every commit |
| E2E-70 (lot names, and old lots numbered by the migration) | `backend/crates/services/tests/lot_names.rs`, `backend/crates/db/tests/migration.rs` | Every commit |
| E2E-44 (R20, R21, R22 and R38 rows) | `backend/crates/services/tests/reports_dead.rs` | Every commit |
| E2E-45 (edit of a closed day through reopen and fix, and its stamp) | `backend/crates/services/tests/golden_day.rs` | Every commit |
| E2E-46 (partner code) | `backend/crates/services/tests/partner_code.rs` | Every commit |
| E2E-47 to E2E-63 (ask the app: figures, the check from two places, which one, change refused, privacy, limit, offline, wrong tool calls, follow-up, estimates, references, the calculator, the same question in other words, advice), with recorded model transcripts and no network | `backend/crates/assistant/tests/golden_questions.rs` | Every commit |
| The prompt files: size, catalogue, glossary, words, the 15 examples, schemas, word for word (`D6-system-prompt.md` P1 to P7) | `backend/crates/assistant/tests/prompt.rs` | Every commit |
| E2E-64 and E2E-65 (D8: the sale line figures of image 1, paid on the spot) | `backend/crates/services/tests/golden_day.rs` | Every commit |
| E2E-66 (D8: old data keeps its numbers) | `backend/crates/db/tests/migration.rs` | Every commit |
| E2E-67 (D8: party ledgers) | `backend/crates/services/tests/party_ledgers.rs` | Every commit |
| E2E-68 (D8: a change of buyer, and back) | `backend/crates/services/tests/bikri_find_edit.rs` | Every commit |
| E2E-69 (no Urdu digits in the Urdu PDFs of R1, R5 and R35) | Mac phase: the PDFs of plan 63, with their text extracted | Before every release |
| E2E-59 and E2E-61 numbers (the estimator and the calculator) | `backend/crates/domain/tests/figures_forecast.rs` | Every commit |
| NFR-AI-2 (the 100-question list against the real model, and the Urdu review of its answers) | `scripts/ai-eval/` | Before every release and before a new model name is used at the shop |
| E2E-18 (backup and restore) | `backend/crates/backup/tests/round_trip.rs` | Every commit |
| E2E-17 (draft after closing the app), E2E-39 (the خرچہ screen) and a full keyboard run of Section 4 | Windows end-to-end suite (WebdriverIO + `tauri-driver`) | Before every release |
| E2E-22 to E2E-27, backend parts (conversion and new code in E2E-23, party card and short codes in E2E-24, seller memory and the lot name in E2E-25, remaining qty, no rate hint and working in E2E-26, open payables in E2E-27) | `backend/crates/services/tests/assist.rs` | Every commit |
| E2E-22 to E2E-27, full screen runs (including the language switch of E2E-22) | Windows end-to-end suite | Before every release |

They MUST pass. Their expected numbers MUST NOT be changed without a PRD change.

### 9.3 Property tests (money)

With `proptest`, for thousands of random inputs:

- Partner split parts always add up to the total.
- For any random sequence of postings, Σ partner share rows = income − expenses of head 05 (PRD FR-6.5, FR-17.3).
- Every built journal entry balances.
- For any sequence of sales (in بکری or another shop) and write-offs of one trip purchase, the cost released never exceeds its total cost and equals it once nothing is left (PRD C21).
- For any garden or trip: the parts of every payment add up to the payment (C23); the money credited to its partners equals its sales money (trip, C25) or its account balance at closing (garden, C26); a garden's account is 0 after closing; once a garden or a trip is closed, Σ over its partners of (money credited − parts paid from the shop − parts paid from pockets) = its result.
- Guest fruit parts add up to the value, and every part is at least the value ÷ the number of partners, rounded down (C27).
- For any random sequence of postings, Σ partner کل رقم + ابتدائی سرمایہ = the firm's equity in the trial balance (PRD FR-17.9, C22).
- Parse then format then parse gives the same paisa.
- Commission is never negative and never more than the line value for percent rules up to 100%.
- Reversal of an entry plus the entry gives zero on every account.
- Amount in words (Urdu and English) returns text for every amount from 0 to the maximum and never panics.
- `domain::figures`: a sum equals the sum of its parts, a difference plus its second figure gives the first, and nothing overflows silently. `domain::forecast`: a series of equal months gives that same figure by every method; no projected month is below 0.
- `translit` and the search key builders never panic on any Unicode input, and always return at most 3 suggestions.

### 9.4 Coverage gates

| Area | Minimum |
|---|---|
| `core::money`, `domain` | 100% of lines |
| `core::translit`, `core::text`, `core::urdu_words`, `core::english_words` | 95% of lines |
| Rest of backend | 80% |
| Frontend `shared/` | 80% |

---

## 10. Git and pull requests

| # | Rule |
|---|---|
| P1 | `main` is always releasable. Work happens on branches (`feature/...`, `fix/...`). |
| P2 | Commit messages follow Conventional Commits: `feat(bikri): ...`, `fix(partners): ...`, `test(money): ...` |
| P3 | One pull request per goal run (for example D1 and D2 together), opened after the final review and robustness gate passes. It lists every plan in it. Commits inside it stay small: one per plan step, Conventional Commits. |
| P4 | The pull request description lists the PRD IDs it implements and how it was tested |
| P5 | CI must be green before merge |

---

## 11. Review checklist (Definition of Done)

A change is done only when every box is ticked:

- [ ] Implements the PRD IDs listed, nothing more, nothing less
- [ ] Formatter and linters clean, no warnings
- [ ] No floats, no JS arithmetic on money; rounding only through `core::money::round_to_rupee`; splits only through `split_by_bps` / `split_by_qty` / `split_by_open_parts`; all amounts whole rupees
- [ ] Splits add back exactly; journals balance; audit written
- [ ] Backend validates every input; errors have codes and point to fields
- [ ] One transaction per user action; preview and save share the same function
- [ ] No `unwrap`, `expect`, `panic` outside tests
- [ ] UI uses only `shared/ui` components and tokens; aligned on the grid; tabular numbers
- [ ] Works at 1366 × 768 and 1920 × 1080, 100% and 150% scaling
- [ ] Correct in Urdu (right-to-left) and English (left-to-right); numbers isolated with `<Num>`/`<Code>`; names only through `displayName`
- [ ] Keyboard-only path works; focus visible
- [ ] All text from Fluent in both languages; Urdu and English reviewed; `i18n:check` passes
- [ ] Tests added as in Section 9; golden tests still pass
- [ ] Speed targets still met (for screens and commands on the NFR list)
- [ ] Assistant code: read-only tools only, no arithmetic in `mandi-assistant`, every shown figure a checked reference, nothing left out by Q7 in a request, the prompt files equal to `D6-system-prompt.md` (Q1 to Q11)
- [ ] Module README and doc comments updated

---

## 12. Change log

| Version | Date | Change |
|---|---|---|
| 1.0 | 10-10-2026 | Pre-build drafts and reviews: Umar's requirements, analysis of the old software video, research, client review comments and full cross-document reviews. |
| 1.1 | 10-10-2026 | **Final baseline for build.** From the start of development, every change raises the version (1.2, 1.3 ...) and adds a line here. |
| 1.2 | 12-10-2026 | PRD v1.2: sign-in check instead of roles (B2, 5.6, S1, S7); golden tests E2E-28 to E2E-33 (9.2); one pull request per goal run (P3). |
| 1.3 | 15-10-2026 | PRD v1.3: golden tests E2E-34 to E2E-38 (9.2); property tests for the cost of own goods and the partner total (9.3). |
| 1.4 | 15-10-2026 | PRD v1.4: related entries share one screen (F44); E2E-39 (9.2). |
| 1.5 | 19-10-2026 | Approved by Umar (PRD v1.6): lists page by page (B31, F34); no mode among the shared fields (F44); golden tests E2E-40 to E2E-43 (9.2); property tests for gardens, trips and guest fruit, and the trip purchase cost (9.3). |
| 1.6 | 22-10-2026 | Approved by Umar (PRD v1.7): the tag field (4.2, B26, F38). |
| 1.7 | 23-10-2026 | Approved by Umar (D5-Q1): one exception to the no-float rule, at the Excel export boundary only (M3, M13). |
| 1.8 | 23-10-2026 | Approved by Umar: the same exception also covers whole-number quantities, through `count_as_f64` in the same file (M13). |
| 1.9 | 27-10-2026 | Approved by Umar (PRD v1.8): account and master codes by type, short code = running number (4.2). |
| 1.10 | 30-10-2026 | Approved by Umar (PRD v1.9): number cells, their headings and totals centred in table columns; values in cards stay on the right edge (F17, F24). |
| 1.11 | 30-10-2026 | Approved by Umar (PRD v1.10): golden test E2E-44, the dead amount (9.2); a وصولی or ادھار رقم واپسی may post on an account in the dead amount (4.2). |
| 1.12 | 31-10-2026 | Approved by Umar (PRD v1.13): the partner code check (S8) and one edit model (S9); golden tests E2E-45 and E2E-46 (9.2). |
| 1.13 | 01-11-2026 | Approved by Umar (PRD v1.16): ask the app (5.7); golden questions and the NFR-AI-2 list (9.2); review checklist (11). Amended 02-11-2026 before release (Umar): every request goes only to the zero-retention Azure endpoint, with no fallback; the model is the brain with read-only tools, and every figure it shows is a checked reference (5.7, Q1 to Q10); the calculator and estimator (M14, 9.1, 9.2, 9.3). Further amended 02-11-2026 (Umar): the prompt files and their tests (Q11, 9.2), the fixed part measured (Q9), the ✓, earlier-question and side-word checks (Q4), advice in the golden questions (9.2). |
| 1.14 | 02-11-2026 | Approved by Umar (NFR v1.9): `MAX_PREFIX_TOKENS` is 9,000 (Q9). |
| 1.15 | 02-11-2026 | Approved by Umar (NFR v1.11): `MAX_PREFIX_TOKENS` is 9,500 (Q9). |
| 1.16 | 02-11-2026 | Approved by Umar (NFR v1.12, plan 52): the new question limits in Q9. |
| 1.17 | 03-11-2026 | Approved by Umar (PRD v1.20, NFR v1.13): `MAX_PREFIX_TOKENS` is 11,000 (Q9); the what-if scale and the year end in M14. |
| 1.18 | 05-11-2026 | Approved by Umar (PRD v1.26): a balance estimate in M14. |
| 1.19 | 06-11-2026 | Approved by Umar (NFR v1.15): `MAX_PREFIX_TOKENS` is 11,500 (Q9). |
| 1.20 | 06-11-2026 | Approved by Umar (NFR v1.16): `MAX_PREFIX_TOKENS` is 11,600 (Q9). |
| 1.21 | 09-11-2026 | PRD v1.32, approved by Umar through D8: the field rule for paid on the spot (4.2); چکتا کھاتہ in the account code rule (4.2) and F41; `Backspace` and `Delete` (F27); golden tests E2E-64 to E2E-69 (9.2), and E2E-21 replaced. |
| 1.22 | 10-11-2026 | Correction from the D8 end gate: the files of golden tests E2E-64 to E2E-68 in 9.2. No rule changed. |
| 1.35 | 18-12-2026 | Umar: Section 4.2 Money row matches PRD FR-6.4. A typed sum is checked on its result; calculated amounts are not held to 5 crore and follow the code's ranges (one journal line up to `MAX_LINE_PAISA`; words up to 1,000 crore). The old text said calculated amounts stop at 1,000 crore, which the ledger does not do. |
| 1.34 | 17-12-2026 | PRD v1.78 (Umar): the typed money limit is 5 crore (4.2); calculated amounts keep 1,000 crore. |
| 1.33 | 10-12-2026 | Plan 114 (PRD v1.72 FR-7.101, 50 entries in one message): Q9 limits raised: output 5,000 tokens a question and 3,000 a call, a question of up to 2,500 characters, up to 60 numbers cited from it. Other free text stays 500 characters. |
| 1.32 | 07-12-2026 | PRD v1.70 (Umar): the sign is matched in a question only beside a sign word or after an edit request (Q13). |
| 1.31 | 07-12-2026 | Plan 113 (Umar): `prepare_entry` and the card save (Q2), draft values (Q12), secrets (Q13), 40 a day (Q9). |
| 1.30 | 27-11-2026 | Plan 99 (Umar): `MAX_PREFIX_TOKENS` is 12,200 (Q9). |
| 1.29 | 20-11-2026 | Approved by Umar (plan 82, NFR v1.23): `MAX_PREFIX_TOKENS` is 11,800 (Q9). |
| 1.28 | 20-11-2026 | Plan 81: i18n:check reads the code for message ids (F32). |
| 1.27 | 20-11-2026 | Plan 82: the assistant's time limits follow NFR-AI-3 v1.22 (Q8, Q9). |
| 1.26 | 19-11-2026 | The plan 80 gate: the assistant's time limits follow NFR-AI-3 v1.21 (Q8, Q9); the real files of E2E-33, E2E-36 and E2E-43 and a row for E2E-70 (9.2); one recorded exception to D3 for `venture_partners` before the first entry. No rule of money changed. |
| 1.25 | 18-11-2026 | PRD v1.44, approved by Umar (plan 79): the sale line rate hint is retired (F43, 9.2). |
| 1.24 | 17-11-2026 | PRD v1.43, approved by Umar (plan 78 B4): a third split function, `split_by_open_parts`, for an advance coming back to the partners by the parts still open (M5, Section 11, PRD C28). |
| 1.23 | 12-11-2026 | PRD v1.34, approved by Umar (plan 71): E2E-25 tests the seller memory and the lot name; truck memory is retired (9.2). |
