// The cloud backup on the backup screen (PRD FR-20.3, FR-20.6, NFR-BAK-10, plan 111 I3): one card
// that says what is true now, in plain words: being sent, in the cloud with the day and the time,
// waiting for the internet, or failed with the reason and a button to try again. Colour is only for a
// result: green when the entries are in the cloud, red only when a copy really failed or is too old;
// every other state is plain, with its own icon and words (NFR-USE-12). Under it are the quiet facts of
// the other places: the last copy on this computer, the USB drive while it is on, and the last test
// restore once there is one. Every day, time and reason is the backend's.

import { Localized, useLocalization } from '@fluent/react';
import {
  CircleAlert,
  CircleCheck,
  Cloud,
  CloudOff,
  CloudUpload,
  LoaderCircle,
  RotateCw,
  type LucideIcon,
} from 'lucide-react';
import type { ReactNode } from 'react';
import { utcToLocalDisplay } from '../../../shared/format';
import { Button, Card, Num } from '../../../shared/ui';
import { cardViewOf, cloudWords, type CloudWords } from '../cloud-words';
import type { BackupStatus, CloudState } from '../types';

interface CloudCardProps {
  status: BackupStatus;
  /** A copy that this screen asked for is being made and sent now. */
  asked: boolean;
  /** "Try again" on a copy that failed or is too old. */
  onRetry: () => void;
}

const LOOKS: Record<CloudState, { icon: LucideIcon; className: string }> = {
  uploading: { icon: LoaderCircle, className: 'text-primary' },
  off: { icon: CloudOff, className: 'text-ink-muted' },
  uploaded: { icon: CircleCheck, className: 'text-money-in' },
  new_entries: { icon: CloudUpload, className: 'text-ink' },
  waiting: { icon: CloudUpload, className: 'text-ink' },
  failed: { icon: CircleAlert, className: 'text-due' },
  old: { icon: CircleAlert, className: 'text-due' },
};

/** The main line of the card. */
function headlineId(view: CloudState, words: CloudWords, offline: boolean): string {
  switch (view) {
    case 'waiting':
      return offline ? 'backup-card-offline' : 'backup-card-waiting';
    case 'old':
      return words.day === '' ? 'backup-card-never' : 'backup-card-old';
    case 'uploading':
    case 'off':
    case 'uploaded':
    case 'failed':
      return `backup-card-${view}`;
    case 'new_entries':
      return 'backup-card-new-entries';
  }
}

/** A line of help under the main line, when the state needs one. */
const HELP: Partial<Record<CloudState, string>> = {
  uploading: 'backup-card-uploading-help',
  off: 'backup-card-off-help',
  new_entries: 'backup-card-new-entries-help',
};

/**
 * "Last upload: up to 28-11-2026 ✓ (1:08 am)", or nothing when none was ever confirmed. The tick
 * only when that upload holds everything.
 */
function LastUpload({ words, complete }: { words: CloudWords; complete: boolean }) {
  const { l10n } = useLocalization();
  if (words.day === '' || words.time === null) return null;
  return (
    <Localized
      id={complete ? 'backup-card-last' : 'backup-card-last-earlier'}
      vars={{ day: words.day, time: l10n.getString('common-shop-time', words.time) }}
      elems={{ num: <Num inherit />, time: <bdi /> }}
    >
      <p className="type-body text-ink-muted" data-last-upload="" />
    </Localized>
  );
}

/** One quiet fact of another place: what it is, then when. */
function Fact({ labelId, children }: { labelId: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-baseline gap-x-2">
      <Localized id={labelId}>
        <dt className="text-ink-muted" />
      </Localized>
      <dd className="flex flex-wrap items-baseline gap-x-2">{children}</dd>
    </div>
  );
}

function When({ at }: { at: string | null }) {
  return at === null ? (
    <Localized id="backup-state-never">
      <span />
    </Localized>
  ) : (
    <span className="whitespace-nowrap">
      <Num>{utcToLocalDisplay(at)}</Num>
    </span>
  );
}

function OtherPlaces({ status }: { status: BackupStatus }) {
  return (
    <dl className="flex flex-wrap gap-x-6 gap-y-1 border-t border-border pt-2 type-body">
      <Fact labelId="backup-state-local">
        <When at={status.last_local_at} />
      </Fact>
      {status.usb_enabled ? (
        <Fact labelId="backup-state-usb">
          <When at={status.last_usb_at} />
          {status.usb_present ? null : (
            <Localized id="backup-state-usb-missing">
              <span className="text-ink-muted" />
            </Localized>
          )}
        </Fact>
      ) : null}
      {status.last_test_restore_at === null ? null : (
        <Fact labelId="backup-state-last-test">
          <When at={status.last_test_restore_at} />
        </Fact>
      )}
    </dl>
  );
}

export function CloudCard({ status, asked, onRetry }: CloudCardProps) {
  const { l10n } = useLocalization();
  const view = cardViewOf(status, asked);
  const words = cloudWords(status);
  const offline = status.cloud_failure?.reason === 'offline';
  const { icon: Icon, className } = LOOKS[view];
  const help = HELP[view];
  const bad = view === 'failed' || view === 'old';
  return (
    <Card compact icon={Cloud} title={<Localized id="backup-cloud-card-title" />}>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div role="status" className="flex min-w-0 flex-1 items-start gap-3" data-cloud-card={view}>
          <Icon aria-hidden="true" className={`size-icon-md shrink-0 ${className}`} />
          <div className="flex min-w-0 flex-col gap-1">
            <Localized
              id={headlineId(view, words, offline)}
              vars={{ day: words.day }}
              elems={{ num: <Num inherit /> }}
            >
              <p className={`type-section ${className}`} />
            </Localized>
            {bad && words.problemId !== null ? (
              <p className="type-body text-due">{l10n.getString(words.problemId)}</p>
            ) : null}
            {help === undefined ? null : (
              <Localized id={help}>
                <p className="type-body text-ink-muted" />
              </Localized>
            )}
            {view === 'off' || view === 'uploading' ? null : (
              <LastUpload words={words} complete={view === 'uploaded'} />
            )}
          </div>
        </div>
        {bad ? (
          <Button onClick={onRetry}>
            <RotateCw aria-hidden="true" className="size-icon-md" />
            <Localized id="backup-retry" />
          </Button>
        ) : null}
      </div>
      <OtherPlaces status={status} />
    </Card>
  );
}
