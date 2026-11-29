// What a khata payment on the خرچہ screen will do, before it is saved (PRD FR-16.15, plan 101): what
// the khata owes now and after it, and a note that no partner is affected, because this money was
// already taken from the sellers on their sales. Before there is an amount it shows what the khata owes
// (the خرچہ مد box's own figure). Every figure is the backend's; the screen works out nothing
// (CLAUDE.md rule 1).

import { Localized } from '@fluent/react';
import { HandCoins } from 'lucide-react';
import type { PayableKhata } from '../../../bindings/PayableKhata';
import type { VoucherPreview } from '../../../bindings/VoucherPreview';
import { displayName, useLanguage } from '../../../shared/i18n';
import { Balance, Card, Fact, Notice } from '../../../shared/ui';

interface KhataPaymentCardProps {
  khata: PayableKhata;
  /** The backend's preview of the payment, or undefined while there is no amount. */
  preview: VoucherPreview | undefined;
}

export function KhataPaymentCard({ khata, preview }: KhataPaymentCardProps) {
  const language = useLanguage();
  return (
    <Card compact icon={HandCoins} title={<span>{displayName(khata, language)}</span>}>
      <dl className="grid grid-cols-2 gap-3" data-khata-payment>
        <Fact stat label={<Localized id="cashbook-khata-owes-now" />}>
          <Balance inherit balance={preview?.current_balance ?? khata.owes} />
        </Fact>
        <Fact stat label={<Localized id="cashbook-khata-owes-after" />}>
          {preview === undefined ? null : <Balance inherit balance={preview.new_balance} />}
        </Fact>
      </dl>
      <Notice tone="info">
        <Localized id="cashbook-khata-no-partner" />
      </Notice>
    </Card>
  );
}
