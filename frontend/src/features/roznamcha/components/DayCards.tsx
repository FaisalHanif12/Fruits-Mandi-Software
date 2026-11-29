// The top of the day (PRD FR-19.18): cash at the start of the day, cash in, cash out, cash at the end,
// and the check "debit = credit". The check is a tick with the word "equal", or, if the two ever
// differ, a warning triangle with the words in the card and a warning line under the cards with both
// figures, so colour is never the only signal (NFR-USE-12). Every figure and the verdict are the
// backend's; nothing is added or compared here (CLAUDE.md rule 1).

import { Localized } from '@fluent/react';
import { AlertTriangle, CheckCircle2 } from 'lucide-react';
import { SignedNum } from '../../cashbook';
import { Fact, Notice, Num } from '../../../shared/ui';
import type { RoznamchaSummary } from '../types';

function BalanceCheck({ summary }: { summary: RoznamchaSummary }) {
  const Icon = summary.balanced ? CheckCircle2 : AlertTriangle;
  return (
    <div
      className={`flex min-w-0 flex-col gap-1 rounded-2 border px-3 py-2 ${
        summary.balanced ? 'border-border bg-surface' : 'border-due bg-due-soft'
      }`}
      data-balance-check={summary.balanced ? 'equal' : 'different'}
    >
      <dt className="type-label text-ink-muted">
        <Localized id="roznamcha-check-label" />
      </dt>
      <dd
        className={`type-section flex flex-wrap items-center gap-x-2 ${
          summary.balanced ? 'text-money-in' : 'text-due'
        }`}
      >
        <Icon aria-hidden="true" className="size-icon-md shrink-0" />
        <Localized id={summary.balanced ? 'roznamcha-check-equal' : 'roznamcha-check-different'}>
          <span />
        </Localized>
        {summary.balanced ? (
          // The one total of both sides. At the smallest window the card holds the word only, so
          // every card stays two lines tall; the blocks below still show their totals.
          <span className="type-number hidden text-ink normal:inline">
            <Num paisa={summary.dr_total_paisa} />
          </span>
        ) : null}
      </dd>
    </div>
  );
}

/** The warning line when debit and credit differ: both figures, each with its word. */
function DifferenceWarning({ summary }: { summary: RoznamchaSummary }) {
  return (
    <Notice tone="error">
      <span className="flex flex-wrap items-center gap-x-4">
        <Localized id="roznamcha-check-warning">
          <span />
        </Localized>
        <span className="inline-flex gap-1">
          <Localized id="glossary-banaam" />
          <Num inherit paisa={summary.dr_total_paisa} />
        </span>
        <span className="inline-flex gap-1">
          <Localized id="glossary-jama" />
          <Num inherit paisa={summary.cr_total_paisa} />
        </span>
      </span>
    </Notice>
  );
}

export function DayCards({ summary }: { summary: RoznamchaSummary }) {
  return (
    <>
      <dl className="grid shrink-0 grid-cols-5 gap-3" data-roznamcha-cards="">
        <Fact stat label={<Localized id="roznamcha-card-cash-start" />}>
          <SignedNum inherit paisa={summary.cash_start_paisa} />
        </Fact>
        <Fact stat label={<Localized id="roznamcha-card-cash-in" />}>
          <Num inherit paisa={summary.cash_in_paisa} />
        </Fact>
        <Fact stat label={<Localized id="roznamcha-card-cash-out" />}>
          <Num inherit paisa={summary.cash_out_paisa} />
        </Fact>
        <Fact stat label={<Localized id="roznamcha-card-cash-end" />}>
          <SignedNum inherit paisa={summary.cash_end_paisa} />
        </Fact>
        <BalanceCheck summary={summary} />
      </dl>
      {summary.balanced ? null : <DifferenceWarning summary={summary} />}
    </>
  );
}
