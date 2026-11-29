# roznamcha (plan 103)

روزنامچہ, the day book. PRD FR-19.18, FR-19.11, FR-19.3, FR-19.13, FR-7.19, FR-7.92.

| Route                | Screen                                               | Page                      |
| -------------------- | ---------------------------------------------------- | ------------------------- |
| `/reports/roznamcha` | One day of the books: a block for each journal entry | `pages/RoznamchaPage.tsx` |

The dashboard button and the روزنامچہ card of the reports page open it. The old report screen
`/reports/R11` redirects here, to the last day of its range; a party in the old link stays as the
filter. R11 itself is unchanged for the assistant (FR-7.87) and its print.

- The backend sends everything: cash, the debit = credit check, the types with counts and totals, the
  blocks and their totals (`roznamcha_day`). The screen adds up and compares nothing.
- The day and the filters live in the address (`search.ts`), so a language switch, a reload and Back
  from an opened entry keep them.
- Keys: `Page Up` / `Page Down` move a day, never past today; `↑` `↓` move between block headers and
  `Enter` opens the entry; `F9` shows the print; `Esc` leaves it.
- Print and PDF: `print/RoznamchaPrintDocument.tsx`, the same page in the preview and in the hidden
  print window (`print=roznamcha`). One table for the day; an entry is not split across pages.
- Excel: `tables_export_excel` with the source `roznamcha`, from the shared export button.

Tests: `tests/unit/roznamcha-page.test.tsx` (the worked day of 10-10-26 in Urdu and English).
Test data: `tests/helpers/roznamcha-data.ts`. Development page: `/dev/roznamcha`.
