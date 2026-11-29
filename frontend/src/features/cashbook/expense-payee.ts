// The records of the خرچہ مد box of دکان خرچہ (PRD FR-16.15, plan 101): the expense heads, then the
// four payable khatas (کرایہ, مزدوری, منشیانہ, کرایہ سٹور), each with what it owes. A khata is paid as
// an ادائیگی, so it is not an expense head: its account id can be the same number as a head's id, and
// its row carries the id as a negative one, so the two never mix. Both lists come from the backend;
// the khatas it matches by the text typed.

import type { PayableKhata } from '../../bindings/PayableKhata';
import type { PickedAccount } from '../../shared/accounts';
import { searchMasters, searchTouch, type PickerSource, type SearchHit } from '../../shared/search';
import type { PickerHit } from '../../shared/ui';
import { vouchersPayableKhatas } from './api';

/** A row of the box: an expense head, or a payable khata (`khata` set, a negative id). */
export interface PayeeHit extends PickerHit {
  readonly khata?: PayableKhata | undefined;
}

/** Enough for every expense head of a shop: the box shows them all, then the four khatas. */
const HEAD_LIMIT = 200;

const KHATA_KIND = 'khata';

export function khataHit(khata: PayableKhata): PayeeHit {
  return {
    id: -khata.account_id,
    code: khata.code,
    name_ur: khata.name_ur,
    name_en: khata.name_en,
    extra_ur: '',
    extra_en: '',
    is_active: true,
    kind: KHATA_KIND,
    khata,
  };
}

/** The picked khata as the value of the box. */
export function khataValue(khata: PayableKhata): PickedAccount {
  const hit = khataHit(khata);
  return { id: hit.id, code: hit.code, name_ur: hit.name_ur, name_en: hit.name_en };
}

async function payees(text: string, withKhatas: boolean): Promise<PayeeHit[]> {
  const [heads, khatas] = await Promise.all([
    searchMasters({ scope: 'expense_head', text, limit: HEAD_LIMIT }),
    withKhatas ? vouchersPayableKhatas(text) : Promise.resolve({ rows: [] }),
  ]);
  return [...(heads satisfies SearchHit[]), ...khatas.rows.map(khataHit)];
}

/** The box's source. With `withKhatas` false (editing a shop expense) it offers the heads only. */
export function expensePayeeSource(withKhatas: boolean): PickerSource<PayeeHit> {
  return {
    key: ['search', 'expense_payee', withKhatas ? 'khatas' : 'heads'],
    search: (text) => payees(text, withKhatas),
    // With nothing typed the backend lists the recent heads first, then the rest by code (FR-7.41).
    recent: () => payees('', withKhatas),
    touch: (id) => (id < 0 ? Promise.resolve(null) : searchTouch({ scope: 'expense_head', id })),
  };
}
