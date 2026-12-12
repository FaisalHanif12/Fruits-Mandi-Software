// The add and edit screen of an account (route /index/accounts/new and /index/accounts/<id>). It
// reads what the form needs (the account for an edit, today for a new one) and shows the four
// states: loading, error with a retry, "not found", and the form (PRD FR-7.46, F8).

import { Localized } from '@fluent/react';
import { useNavigate, useParams, useSearch } from '@tanstack/react-router';
import { SearchX } from 'lucide-react';
import { useDayStatus } from '../../../app/use-day-status';
import { uiErrorOf } from '../../../shared/api';
import { fillKey } from '../../../shared/navigation';
import { Button, EmptyState, ErrorState, LoadingState } from '../../../shared/ui';
import { useAccount } from '../../../shared/accounts';
import { parseNewAccountSearch } from '../account-search';
import { AccountForm } from '../components/AccountForm';

export function AccountFormPage() {
  const { id } = useParams({ strict: false });
  if (id === undefined) return <NewAccount />;
  const number = Number(id);
  return Number.isInteger(number) ? <EditAccount id={number} /> : <NotFound />;
}

function NewAccount() {
  const day = useDayStatus();
  // What the assistant's "مکمل فارم" fills (plan 114 U2): the side, the names, the tag, the phones, the note.
  const rawSearch: Record<string, unknown> = useSearch({ strict: false });
  const seed = parseNewAccountSearch(rawSearch);
  if (day.isPending) return <LoadingState />;
  if (day.isError) {
    return (
      <ErrorState
        title={<Localized id="accounts-load-failed" />}
        error={uiErrorOf(day.error)}
        onRetry={() => {
          void day.refetch();
        }}
      />
    );
  }
  return (
    <AccountForm
      key={`${seed.type ?? ''}-${fillKey(seed)}`}
      account={null}
      today={day.data.today}
      seed={seed}
    />
  );
}

function EditAccount({ id }: { id: number }) {
  const account = useAccount(id);
  if (account.isPending) return <LoadingState />;
  if (account.isError) {
    return (
      <ErrorState
        title={<Localized id="accounts-load-failed" />}
        error={uiErrorOf(account.error)}
        onRetry={() => {
          void account.refetch();
        }}
      />
    );
  }
  return <AccountForm key={account.data.id} account={account.data} today="" />;
}

function NotFound() {
  const navigate = useNavigate();
  return (
    <EmptyState
      icon={SearchX}
      title={<Localized id="accounts-not-found-title" />}
      help={<Localized id="accounts-not-found-help" />}
      action={
        <Button
          variant="primary"
          onClick={() => {
            void navigate({ to: '/index/accounts' });
          }}
        >
          <Localized id="common-back" />
        </Button>
      }
    />
  );
}
