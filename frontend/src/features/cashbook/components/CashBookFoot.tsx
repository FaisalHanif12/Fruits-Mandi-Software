// What stands under the page buttons of the روکڑ بک (PRD FR-16.14, FR-19.11, plan 113 B1): the closing cash, always,
// and, when the book has more than one page, what the rows of THIS page add up to. Umar could not find the latest
// money because the book was oldest first and the last balance on screen looked like the closing. The book is now
// newest first, so the top row's balance is the closing, and the closing also stands right under the rows, where the
// eye ends, whatever page is on screen. The totals row under the columns is for every page of the filter; the page
// line is for this page only, so the two can be told apart.
// Every figure is the backend's (`closing_paisa`, `page_totals`): nothing is added up here (CLAUDE.md rule 1).

import { Localized } from '@fluent/react';
import { Num } from '../../../shared/ui';
import type { Cashbook } from '../types';
import { SignedNum } from './SignedNum';

export function CashBookFoot({ book }: { book: Cashbook }) {
  return (
    <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1">
      <p className="flex items-baseline gap-2 type-body text-ink">
        <Localized id="cashbook-closing">
          <span className="font-semibold" />
        </Localized>
        <span className="font-semibold">
          <SignedNum paisa={book.closing_paisa} />
        </span>
      </p>
      {/* On a one-page book the page is the whole filter: the totals row already says it. */}
      {book.page_count <= 1 ? null : (
        <p className="flex flex-wrap items-baseline gap-x-4 gap-y-1 type-body text-ink-muted">
          <Localized id="cashbook-page-totals" />
          <span className="flex items-baseline gap-2">
            <Localized id="cashbook-col-in" />
            <Num paisa={book.page_totals.in_paisa} />
          </span>
          <span className="flex items-baseline gap-2">
            <Localized id="cashbook-col-out" />
            <Num paisa={book.page_totals.out_paisa} />
          </span>
        </p>
      )}
    </div>
  );
}
