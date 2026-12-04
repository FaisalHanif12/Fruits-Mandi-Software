// The vouchers of the type on the form, in a list under it (PRD 15.1, FR-15.3): by default today's,
// with the day range and the account as filters. ↑ ↓ and Page Up and Page Down move between rows,
// Enter (or a double click) opens the row to edit it while its day is open, and the buttons above
// the list edit or cancel the row that has focus. Print opens the box of this list (plan 112): the row
// that has focus, every entry of the list on screen, or other days. A cancelled voucher stays in the list,
// marked in words. Four states: loading, an error with a retry, nothing to list, and the rows.
// The amounts are the stored sums and the total under them is the backend's figure.

import { Localized, useLocalization } from '@fluent/react';
import { FileText, ReceiptText, SearchX } from 'lucide-react';
import { useMemo, useState } from 'react';
import type { VouchersListInput } from '../../../bindings/VouchersListInput';
import { pickedOf } from '../../../shared/accounts';
import { uiErrorOf } from '../../../shared/api';
import { PagedList } from '../../../shared/grid';
import { useDebouncedValue, useListWindow } from '../../../shared/hooks';
import { SHORTCUTS, formNavigationProps } from '../../../shared/keyboard';
import {
  AccountPicker,
  Button,
  Card,
  EmptyState,
  Field,
  FilterBar,
  FormSpan,
  ListWindowBar,
  ShowClosedTick,
  type PickerValue,
  EntryActions,
} from '../../../shared/ui';
import { NO_ENTRY_FLAGS } from '../../../shared/edit';
import { VOUCHER_COLUMNS, voucherNumberText } from '../list-columns';
import { useVouchersList } from '../hooks';
import { ListPrintButton } from '../print/ListPrintButton';
import type { ListPrintRequest } from '../print/list-print';
import { voucherListSource } from '../print/voucher-list-source';
import type { ScreenType } from '../screen-type';
import type { VoucherRow } from '../types';

/** A pause so a burst of key presses in the search box asks once. */
const SEARCH_DELAY_MS = 150;

interface VoucherListSectionProps {
  type: ScreenType;
  /** Today, `YYYY-MM-DD`: the list starts with today's vouchers. */
  today: string;
  /** The voucher that has focus in the list, or null. */
  selectedId: number | null;
  onSelect: (row: VoucherRow | null) => void;
  onEdit: (row: VoucherRow) => void;
  onCancel: (row: VoucherRow) => void;
  /** The print box of this list, when open; the screen's F9 opens it too (plan 112). */
  printRequest: ListPrintRequest | null;
  onPrintRequest: (request: ListPrintRequest | null) => void;
}

export function VoucherListSection({
  type,
  today,
  selectedId,
  onSelect,
  onEdit,
  onCancel,
  printRequest,
  onPrintRequest,
}: VoucherListSectionProps) {
  const { l10n } = useLocalization();
  // The list shows 30 days at a time, the latest first (PRD FR-19.11, v1.57, plan 95 items 14 and 18). Rows of finished
  // (cancelled) vouchers are left out until the tick is on.
  const listWindow = useListWindow({
    kind: 'days',
    // The پیشگی list also holds the cash lent to a buyer (a payment voucher), so its days are those of
    // advances and of payments to buyers: the backend has its own window source for it (PRD FR-15.11).
    source: type === 'advance' ? { kind: 'advances' } : { kind: 'vouchers', voucher_type: type },
    today,
  });
  const [account, setAccount] = useState<PickerValue | null>(null);
  const [search, setSearch] = useState('');
  const [showFinished, setShowFinished] = useState(false);
  const searchText = useDebouncedValue(search.trim(), SEARCH_DELAY_MS);
  const input: Omit<VouchersListInput, 'offset' | 'limit' | 'sort'> = {
    voucher_type: type,
    // The پیشگی list also holds the cash lent to a buyer, which is saved as a payment (PRD FR-15.11).
    ...(type === 'advance' ? { advance_view: true } : {}),
    from: listWindow.range.from,
    to: listWindow.range.to,
    account_id: account?.id ?? null,
    show_finished: showFinished,
    search: searchText === '' ? null : searchText,
    // A window is 30 days: the bar under the list says which, so no month heading is drawn.
    group_by_month: false,
  };
  const list = useVouchersList(input, listWindow.ready);
  const first = list.data?.pages[0];
  // A refusal shows as the state, not as the rows of the filter before it.
  const rows = list.isError ? undefined : list.data?.pages.flatMap((page) => page.rows);
  // The kind column is in the پیشگی list, where buyers' money and the sellers' advances share one list, and in
  // the ادائیگی list, which holds a buyer's پیشگی too (PRD FR-15.11); the وصولی list has no need of it.
  const columns = useMemo(
    () =>
      type === 'receipt' ? VOUCHER_COLUMNS.filter((c) => c.field !== 'kind') : VOUCHER_COLUMNS,
    [type],
  );
  const selected = rows?.find((row) => row.id === selectedId) ?? null;
  const selectedPrint =
    selected === null
      ? null
      : {
          id: selected.id,
          numberText: voucherNumberText(selected, (id, vars) => l10n.getString(id, vars)),
          afterSaveTick: true,
        };
  const printSource = voucherListSource(`vouchers-list-title-${type}`, input, list.sort);
  const onlyToday = listWindow.isLatest && account === null && searchText === '' && !showFinished;
  const months = first === undefined || first.months.length === 0 ? undefined : first.months;

  const empty = onlyToday ? (
    <EmptyState
      icon={FileText}
      title={<Localized id={`vouchers-list-empty-${type}`} />}
      help={<Localized id="vouchers-list-empty-help" vars={{ key: SHORTCUTS.save.label }} />}
    />
  ) : (
    <EmptyState
      icon={SearchX}
      title={<Localized id="vouchers-list-no-match" />}
      help={<Localized id="vouchers-list-no-match-help" />}
      action={
        <Button
          onClick={() => {
            listWindow.latest();
            setAccount(null);
            setSearch('');
            setShowFinished(false);
          }}
        >
          <Localized id="vouchers-list-clear" />
        </Button>
      }
    />
  );
  // The total under the amount column is the backend's figure for the saved vouchers of the whole
  // filter; a cancelled voucher is in the rows but not in the total. The backend sends no total
  // (null) for a list of all types, which this screen never asks for; then only the word shows.
  const body = (
    <PagedList<VoucherRow>
      columns={columns}
      rows={rows}
      getRowId={(row) => String(row.id)}
      labelId="vouchers-list-label"
      failedId="vouchers-list-failed"
      error={list.isError ? uiErrorOf(list.error) : null}
      onRetry={() => {
        void list.refetch();
      }}
      pager={list.pager}
      onPageKey={listWindow.onPageKey}
      sort={{ value: list.sort, onChange: list.setSort }}
      months={
        months === undefined ? undefined : { months, monthOf: (row) => row.entry_date.slice(0, 7) }
      }
      empty={empty}
      onOpen={(row) => {
        if (row.can_edit) onEdit(row);
        else onSelect(row);
      }}
      onFocusRow={(rowId) => {
        onSelect(rows?.find((row) => String(row.id) === rowId) ?? null);
      }}
      focusRowId={selectedId === null ? null : String(selectedId)}
      isInactive={(row) => row.status === 'cancelled'}
      totals={
        first === undefined
          ? undefined
          : (context) => ({
              labelField: 'account',
              values: {
                account: context.text('glossary-meezan'),
                ...(first.totals.total_paisa === null
                  ? {}
                  : { amount: context.money(first.totals.total_paisa) }),
              },
            })
      }
    />
  );

  return (
    <Card compact icon={ReceiptText} title={<Localized id={`vouchers-list-title-${type}`} />}>
      <div {...formNavigationProps}>
        <FilterBar
          screen={`vouchers.list.${type}`}
          search={{ value: search, onChange: setSearch }}
          moreSet={account === null ? 0 : 1}
          more={
            <FormSpan span="two">
              <Field label={<Localized id="vouchers-list-account" />}>
                {(control) => (
                  <AccountPicker
                    {...control}
                    canAdd={false}
                    allChoice
                    scope="any"
                    showCard={false}
                    value={account}
                    onChange={(hit) => {
                      setAccount(hit === null ? null : pickedOf(hit));
                    }}
                  />
                )}
              </Field>
            </FormSpan>
          }
          extra={<ShowClosedTick checked={showFinished} onChange={setShowFinished} />}
        ></FilterBar>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <EntryActions
          flags={selected ?? NO_ENTRY_FLAGS}
          onEdit={() => {
            if (selected !== null) onEdit(selected);
          }}
          onCancel={() => {
            if (selected !== null) onCancel(selected);
          }}
        />
        <ListPrintButton
          source={printSource}
          request={printRequest}
          onOpen={() => {
            onPrintRequest({ selected: selectedPrint });
          }}
          onClose={() => {
            onPrintRequest(null);
          }}
          disabled={!listWindow.ready}
        />
        <Localized id="vouchers-list-select-help">
          <p className="type-body text-ink-muted" />
        </Localized>
      </div>
      {body}
      <ListWindowBar window={listWindow} />
    </Card>
  );
}
