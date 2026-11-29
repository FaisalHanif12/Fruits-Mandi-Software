// The warning before new cloud details are saved (plan 105 4.4 and 4.5): the cloud place already keeps
// another shop's copies, or old copies whose shop cannot be told. Three ways on: bring that data back,
// use a different bucket (nothing is saved), or carry on (those copies are not deleted). The safe way,
// a different bucket, has the focus. Every count and day is the backend's.

import { Localized } from '@fluent/react';
import { isoDayToDisplay } from '../../../shared/format';
import { ChoiceDialog, Num } from '../../../shared/ui';
import type { BackupCloudCheck } from '../types';

/** True when the check found something to warn about. */
export function cloudPlaceIsTaken(found: BackupCloudCheck): boolean {
  return found.other_shop_days > 0 || found.unlabelled_copies > 0;
}

interface OtherShopBoxProps {
  /** What the check found; the box shows while there is something. */
  found: BackupCloudCheck | null;
  /** The box closed, after a choice or with Esc. */
  onClose: () => void;
  onBringBack: () => void;
  onOtherBucket: () => void;
  onCarryOn: () => void;
  /** Called as the box closes, to put the focus somewhere (see ChoiceDialog). */
  onCloseFocus: (event: Event) => void;
}

export function OtherShopBox({
  found,
  onClose,
  onBringBack,
  onOtherBucket,
  onCarryOn,
  onCloseFocus,
}: OtherShopBoxProps) {
  if (found === null) return null;
  const days = found.other_shop_days;
  return (
    <ChoiceDialog
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      onCloseFocus={onCloseFocus}
      title={
        <Localized
          id={days > 0 ? 'backup-other-shop-title' : 'backup-other-shop-unlabelled-title'}
        />
      }
      description={
        <>
          {days > 0 ? (
            <Localized
              id="backup-other-shop-found"
              vars={{
                count: days,
                days: String(days),
                day:
                  found.other_shop_newest_day === null
                    ? ''
                    : isoDayToDisplay(found.other_shop_newest_day),
              }}
              elems={{ num: <Num inherit /> }}
            >
              <p />
            </Localized>
          ) : null}
          {/* With only old copies of an unknown shop, the title says so already. */}
          {days > 0 && found.unlabelled_copies > 0 ? (
            <Localized id="backup-other-shop-unlabelled">
              <p />
            </Localized>
          ) : null}
          <Localized id="backup-other-shop-help">
            <p />
          </Localized>
        </>
      }
      choices={[
        {
          id: 'restore',
          label: <Localized id="backup-other-shop-restore" />,
          onChoose: onBringBack,
        },
        {
          id: 'other-bucket',
          // The safe way: nothing is saved.
          focused: true,
          variant: 'primary',
          label: <Localized id="backup-other-shop-other-bucket" />,
          onChoose: onOtherBucket,
        },
        {
          id: 'carry-on',
          label: <Localized id="backup-other-shop-carry-on" />,
          onChoose: onCarryOn,
        },
      ]}
    />
  );
}
