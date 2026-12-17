# Real-user bank: decisions that shaped the expected results

These are decisions of the lead and Umar. They are why some rows expect what they expect.
The bank files are `real-user-bank.tsv` (349 rows) and `break-bank.tsv` (72 rows). Both run with
`node scripts/ai-eval/gate.mjs --live` (add `--bank break` for the break set).

| Decision | Rows | Who and when |
|---|---|---|
| A new entry on a closed day (kal, parson) is a stop with the reason, no card. A change to a saved entry of a closed day keeps the card with reason and sign boxes. | W39, P26, V23, G17, K24 | lead, 11-12-2026 (plan 114 18.4 no. 1) |
| A named kind wins over the direction table (buyer with adaigi is the wrong-side question with the پیشگی button). | W06, V28 | lead, 11-12-2026 (18.4 no. 2) |
| The opening balance is optional. It is asked only when the message mentions one without the amount (since v1.79 the side follows the role, see below). | N rows | lead, 11-12-2026 (18.4 no. 3) |
| A name that is two things (adnan, ans) gets one which-one question. | V11, A rows, BK-A02 | lead, 11-12-2026 (18.4 no. 4) |
| 10x check: 10 times or more the largest entry that party or head ever had asks "کیا یہ رقم درست ہے؟". | W37 and others | Umar, PRD v1.76 FR-7.99, A102 |
| No open trip: no card, the reason and the نیا سفر offer. | T05, T06, T07 | lead, 11-12-2026 |
| Staff is not a lent person: the exact reason, no card. | L02, L11, L16, BK-L05 | lead, 11-12-2026 |
| A head that is not in the books is "head not found" with close heads, never an empty head box. | K19, K32, M11 | lead, 11-12-2026 |
| A misspelt name asks one "کیا مطلب X؟" question, closest first, only the right side, never picked alone. Not found only when no name is close. | BK-Y01 to Y10, G02, G21 | Umar via lead, 11-12-2026 |
| One typed amount is at most 5 crore everywhere. The over-limit rows now type 6 crore (they typed 2 or 5 crore, which is allowed now) and still expect the stop. Rows with amounts between 1 and 5 crore fail until the backend builds the new limit (plan 114 L1). | N26, W36, P23, V24, K22, L14, G14, T18 (S11 already types 50 crore) | Umar, 17-12-2026, PRD v1.78 FR-6.4, E109 |
| An amount given with a new account is its opening balance: بنام for a گاہک, جمع for a بیوپاری, shown and not asked. A said side wins. With no role said, only the role is asked. | U02, N17, N19, N20 are ready cards; N13 asks only the role. The other N rows already gave the side. | Umar, 17-12-2026, PRD v1.79 FR-7.98 |
| A new garden or trip with no shares said takes the default shares on the card, no question. | G08 G09 G10 G11 G22 T01 T03 T04 | lead, FR-12.29 and FR-7.98 |
| A garden sale card asks which arrival the sale is from. | G20 | lead, 12-12-2026 |
| A card whose type is unknown has no reason box: "ans alag khata 5000" asks only the type. | A06 | lead, 12-12-2026 |
| "X ki wasooli N kar do" with nothing saved is a NEW entry (same as "ehsan ki payment 1 lakh kar do"). | E12, P05 | lead, 12-12-2026 |
| With a saved entry of that party and kind, "X ki payment N kar do" changes it (Ehsan has a saved payment): the edit card, a closed day keeps the reason and sign boxes. | P05 | lead, 13-12-2026 |
| Two garden entries in one message: the first card with the other entry waiting in `DraftCard.queued` is right. Wrong only if an entry or its amount is in neither. | BK-G01, BK-G04 | lead, 13-12-2026 |
| A near name ("ehsaan", "eshan", "rahman") is never picked alone: the near-name question with the name as an option is the right answer, not a plain card. | BK-P04, BK-M05, W06 | lead, 14-12-2026 |
| A buyer's advance cannot take the balance cut ("pichle baqaye mein se kat jaye" for Mani): stop with ERR_ASSISTANT_CUT_SELLER_ONLY, no card. Only a seller's advance can take it. | BK-V04 | lead, 14-12-2026 (FR-15.11, plan 110) |
| "saeed ki tankhwah se 5000 kaat lo": the gate world has no salary head, so one head question is right. | L08 | lead, 12-12-2026 |
| Capital taken back above his balance is a warning, and can be saved after ہاں پھر بھی. | S12, BK-S03 | PRD FR-17.8 |
| BK-L04 ("saeed ne kitne udhar liye 5000?") is the read path, not plan 114. Scored, tagged follow-up. | BK-L04 | lead, 12-12-2026 |

Severity (Umar, plan 114 18.5): Critical is a wrong card or an F2 that gives a card. High is no card when due,
a dropped value, a missing or wrong stop reason, a question for something given, or more than one question round.
Minor is one extra press on a truly unclear message. Pass needs 0 Critical, 0 High and at least 90% right
(aim above 95%).
