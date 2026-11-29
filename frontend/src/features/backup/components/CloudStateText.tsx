// The state of the cloud copy in words (plan 104): "28-11-2026 تک ✓ (رات 1:08)" when it is uploaded,
// else what it waits for or why it failed, with the reason after it. Used by the status bar and the
// backup screen, so both say the same.

import { Localized, useLocalization } from '@fluent/react';
import { Num } from '../../../shared/ui';
import type { CloudWords } from '../cloud-words';

export function CloudStateText({ words }: { words: CloudWords }) {
  const { l10n } = useLocalization();
  // The time as the edit stamp writes it: "رات 1:08" in Urdu, "1:08 am" in English.
  const time = words.time === null ? '' : l10n.getString('common-shop-time', words.time);
  return (
    <>
      <Localized
        id={words.messageId}
        vars={{ day: words.day, time }}
        elems={{ num: <Num inherit />, time: <bdi /> }}
      >
        <span />
      </Localized>
      {words.problemId === null ? null : (
        <>
          {' '}
          <Localized id="backup-cloud-reason" vars={{ reason: l10n.getString(words.problemId) }}>
            <span />
          </Localized>
        </>
      )}
    </>
  );
}
