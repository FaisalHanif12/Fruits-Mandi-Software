# Plan 106: the assistant keeps the day of "the last بکری" for the rest of the question

Umar, 30-11-2026: "last bikri kab thi or kitni thi or kis beopari ne sab se ziyada bikri krwaye?" The answer gave the last بکری right (بکری 4, 24-11-2026, خام بکری 93,000) but then gave the top seller of the **whole year** (احسان 451,000). From the context he meant the top seller **of that sale day**. Fix it. "Do not compromise on the accuracy along with speed and does not have the regression."

## 1. Goal

When one question first asks about the last (or a named) بکری or day, and a later part of the same question asks "who most / how much / which item" with no period of its own, that later part uses **the same day**. The answer says that day in words, so the Owner sees which period was used.

## 2. Requirements

- PRD 7.7: FR-7.75, FR-7.76 (checked figures), FR-7.77 (periods; a period not stated is not guessed), FR-7.87 (routing; R1 `bikri: "last"`), FR-7.90 (instant answers). NFR-AI-1, NFR-AI-3 (speed), NFR-AI-5.
- `docs/deliverables/D6-system-prompt.md` is the source of the prompt files (Code Standards Q11). If the fix needs a prompt change, change D6 first (Umar approved this fix on 30-11-2026) and copy it word for word; tests P1 to P7 stay green.

## 3. Worked example

Books as in Umar's app: the last بکری is بکری 4 on 24-11-2026, خام بکری 93,000.

Question: "last bikri kab thi or kitni thi or kis beopari ne sab se ziyada bikri krwaye?"

Expected answer:
- آخری بکری: بکری 4، 24-11-2026، خام بکری 93,000 ✓
- 24-11-2026 کو سب سے زیادہ بکری <seller> (code) نے کروائی: خام بکری <x> (view B, or R6, filtered to 24-11-2026, sorted by خام بکری).
- The seller figures of that day add up to at most that day's خام بکری.

Not expected: a year, month or all-time total in the second part.

Same rule, other wordings (each a golden test):
- "pichli bikri kitni thi aur sab se zyada kis gahak ne khareeda" → top buyer of that day.
- "aaj ki bikri kitni hui aur sab se zyada kaun sa maal bika" → top item today.
- A part with its own period stays as asked: "last bikri kab thi aur is saal sab se zyada kis beopari ne" → the second part is this year.

## 3b. Wider scope (Umar, 30-11-2026)

"Don't stick on it; make sure the whole AI assistant is well context aware in complex queries, so it gives the exact accurate response with speed."

The rule is general, not only for the last بکری. In a question with several parts, and in a follow-up (FR-7.78):

1. **Carry the context forward.** A part that leaves out the period, the party, the item, the بکری or the side takes it from the earlier part it plainly refers to. Example: "akram ka bakaya kitna hai aur pichle mahine kitna khareeda" → the second part is اکرم, last month. "kele ki bikri is mahine kitni aur commission?" → commission of کیلا, this month.
2. **An explicit word wins.** A part that names its own period, party or item uses that.
3. **Say what was used.** Every part of the answer names the period and party it used, so a carried context is visible.
4. **Unclear stays unclear.** When a part could refer to two earlier things, ask (FR-7.77); never guess. No default period is invented (FR-7.77).
5. **Speed.** Read the parts in one round where the tools allow it (several tool calls in one reply); no extra model call to resolve context.

Where to fix: the routing and context section of the fixed instructions in D6 (one clear rule with 2 or 3 short examples, inside the token cap of NFR-AI-5), plus any app-side read-ahead or quick path that loses the period. Golden questions: the 4 of section 3, plus 3 more for the general rule (party carried, item carried, a follow-up "aur pichle mahine?" keeping party and item). Lean: no other new suites.

## 4. Tasks

| # | Task | Owner |
|---|---|---|
| T1 | Find why the period was lost (prompt routing, read-ahead of "pichli bikri", model transcript, or quick path). Fix at the right place. | assistant (backend-dev) |
| T2 | Golden questions with recorded transcripts for the 4 wordings in section 3; every existing golden question and prompt test still green | assistant |
| T3 | Speed: the app's own part still under 300 ms a round; no extra model call for this case (NFR-AI-3) | assistant |

Owns only `backend/crates/assistant/**` and `docs/deliverables/D6-system-prompt.md` changes it needs (the lead approves the D6 text). Never touches `backend/crates/backup/**` (plan 105 is being built there) or bindings.

## 5. Acceptance

- The 4 golden questions pass with the expected figures and periods.
- `cargo test -p mandi-assistant` all green (golden_questions, prompt P1 to P7), clippy and fmt clean.
- A live run of the exact question on Umar's data (if the key and network are there) gives the day's top seller; else LOCAL-ONLY for Umar.

## 6. Out of scope

Other assistant wording issues. The NFR-AI-2 100-question live run (waits for Umar).
