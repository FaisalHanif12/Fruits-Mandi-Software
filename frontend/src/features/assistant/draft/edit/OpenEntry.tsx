// "Open the entry" under a refusal of an edit (plan 113 Section 11 point 6, PRD FR-7.95): the saved voucher opens on
// the screen of its kind; a record opens its list. The panel stays open, and a screen with unsaved work asks first, as
// any other way out of it. Where no router exists (a component test) no button shows.

import { Localized } from '@fluent/react';
import { useRouter } from '@tanstack/react-router';
import type { DraftAction } from '../../../../bindings/DraftAction';
import type { VoucherType } from '../../../../bindings/VoucherType';
import { useOpenVoucher } from '../../../../shared/edit';
import { Button, LinkButton } from '../../../../shared/ui';

/** The voucher type an action saves, or null when it is no voucher. A payable khata's payment is a payment. */
export function voucherTypeOf(action: DraftAction): VoucherType | null {
  switch (action) {
    case 'receipt':
    case 'payment':
    case 'advance':
    case 'shop_expense':
    case 'personal_expense':
    case 'personal_return':
    case 'money_lent':
    case 'money_lent_return':
    case 'khata_out':
    case 'khata_in':
    case 'general':
    case 'capital_in':
    case 'capital_out':
      return action;
    case 'payable_khata_payment':
      return 'payment';
    default:
      return null;
  }
}

/** The list a record of this kind is opened from. */
function listOf(
  action: DraftAction,
): '/index' | '/index/accounts' | '/index/rules' | '/gardens' | '/trips' | null {
  switch (action) {
    case 'garden_new':
    case 'garden_installment':
    case 'garden_cost':
    case 'garden_other_sale':
    case 'garden_arrival':
      return '/gardens';
    case 'trip_new':
    case 'trip_purchase':
    case 'trip_cost':
    case 'trip_other_sale':
      return '/trips';
    case 'account':
    case 'money_lent_person':
    case 'khata':
    case 'agent_shop':
      return '/index/accounts';
    case 'commission_rule':
      return '/index/rules';
    case 'item':
    case 'packing':
    case 'city':
    case 'store':
    case 'expense_head':
    case 'adda':
    case 'marka':
    case 'narration':
    case 'staff':
      return '/index';
    default:
      return null;
  }
}

interface Target {
  id: number;
  action: DraftAction;
}

interface OpenEntryProps {
  target: Target;
  /** Drawn as a link, in the footer of a card, where it stands for "مکمل فارم" (plan 114 Section 16 D4). */
  quiet?: boolean;
  /** Other words for it, as a Fluent id: "کھولیں" on a saved card. */
  labelId?: string;
}

export function OpenEntry({ target, quiet, labelId }: OpenEntryProps) {
  const router = useRouter({ warn: false }) as ReturnType<typeof useRouter> | undefined;
  if (router === undefined) return null;
  return <Routed target={target} quiet={quiet === true} labelId={labelId} />;
}

function Routed({
  target,
  quiet,
  labelId,
}: {
  target: Target;
  quiet: boolean;
  labelId: string | undefined;
}) {
  const openVoucher = useOpenVoucher();
  const router = useRouter();
  const type = voucherTypeOf(target.action);
  const list = listOf(target.action);
  if (type === null && list === null) return null;
  const go = () => {
    if (type !== null) openVoucher({ id: target.id, voucher_type: type });
    else if (list !== null) void router.navigate({ to: list });
  };
  const label = (
    <Localized id={labelId ?? (type === null ? 'assistant-open-screen' : 'assistant-open-entry')} />
  );
  return quiet ? (
    <LinkButton onClick={go}>{label}</LinkButton>
  ) : (
    <Button variant="secondary" onClick={go}>
      {label}
    </Button>
  );
}
