// The totals of the gardens and of the market trips under the page باغات اور مارکیٹ سفر (plan 111 I2): the
// profit or loss of each kind over the whole filter, from the backend (never added up from the rows,
// CLAUDE.md rule 1). Both together are in the totals row of the table above. A loss keeps its minus sign,
// reads in the due colour and says "نقصان" / "Loss" (NFR-USE-12).

import { Localized, useLocalization } from '@fluent/react';
import type { VenturesListTotals } from '../../../bindings/VenturesListTotals';
import { isNegativePaisa, type Paisa } from '../../../shared/format';
import { Num } from '../../../shared/ui';

function Line({ id, labelId, paisa }: { id: string; labelId: string; paisa: Paisa }) {
  const loss = isNegativePaisa(paisa);
  return (
    <div data-total={id} className="flex items-baseline gap-3 type-body text-ink">
      <dt className="type-label text-ink-muted">
        <Localized id={labelId} />
      </dt>
      <dd className={`flex items-baseline gap-2 type-label ${loss ? 'text-due' : ''}`}>
        <Num inherit paisa={paisa} />
        <Localized id={loss ? 'ventures-page-loss' : 'ventures-page-profit'}>
          <span />
        </Localized>
      </dd>
    </div>
  );
}

export function VentureTotals({ totals }: { totals: VenturesListTotals }) {
  const { l10n } = useLocalization();
  return (
    <dl
      aria-label={l10n.getString('ventures-page-totals-label')}
      className="flex shrink-0 flex-wrap items-center gap-x-6 gap-y-2 rounded-3 border border-border bg-surface px-3 py-2"
    >
      <Line
        id="gardens"
        labelId="ventures-page-total-gardens"
        paisa={totals.gardens_result_paisa}
      />
      <Line id="trips" labelId="ventures-page-total-trips" paisa={totals.trips_result_paisa} />
    </dl>
  );
}
