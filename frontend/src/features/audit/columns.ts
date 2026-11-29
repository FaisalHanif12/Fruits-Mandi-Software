// The columns of the audit list and of the fields of one entry (PRD FR-21.3, NFR-USE-15, Code
// Standards F18, F22). A list never scrolls sideways, so the less used columns come with the wider
// layout steps. Everything shown is what the backend sent; the screen works out nothing.

import { isoToDisplayDate } from '../../shared/format';
import type { ListColumn } from '../../shared/grid';
import { fieldName } from './field-names';
import { actionWord, clockWords, entityWord, valueText, type Say } from './words';
import type { AuditChange, AuditRow } from './types';

/**
 * When an entry was made: the Pakistan day and time the backend worked out, on the 12 hour clock with
 * the part of the day, in the same words as an edit stamp and without seconds (PRD FR-7.71, plan 101
 * T6). Example: 28-11-2026 12:36 رات, in English 12:36 am.
 */
export function whenText(row: AuditRow, say: Say): string {
  return `${isoToDisplayDate(row.date)} ${clockWords(row.time, say)}`;
}

/** How many fields changed; a trailing plus says the backend listed only the first ones. */
export function fieldsText(row: AuditRow): string {
  return `${String(row.changes.length)}${row.changes_truncated ? '+' : ''}`;
}

export const AUDIT_COLUMNS: readonly ListColumn<AuditRow>[] = [
  {
    field: 'when',
    type: 'moment',
    headerId: 'audit-col-when',
    sortKey: 'at',
    value: (row, context) => whenText(row, context.text),
  },
  {
    field: 'user',
    type: 'text',
    headerId: 'audit-col-user',
    sortKey: 'user',
    grow: true,
    value: (row, context) => row.user?.display_name ?? context.text('audit-system-user'),
  },
  {
    // An action is a few words ("Save refused: the day is closed"), so it grows and wraps.
    field: 'action',
    type: 'text',
    headerId: 'audit-col-action',
    sortKey: 'action',
    grow: true,
    wrap: true,
    value: (row, context) => actionWord(row.action, context.text),
  },
  {
    field: 'entity',
    type: 'text',
    headerId: 'audit-col-entity',
    sortKey: 'entity',
    grow: true,
    value: (row, context) => entityWord(row.entity, context.text),
  },
  {
    field: 'record',
    type: 'number',
    headerId: 'audit-col-record',
    sortKey: 'entity_id',
    from: 'normal',
    value: (row) => (row.entity_id === null ? '' : String(row.entity_id)),
  },
  {
    field: 'fields',
    type: 'count',
    headerId: 'audit-col-fields',
    value: (row) => fieldsText(row),
  },
  {
    field: 'reason',
    type: 'text',
    headerId: 'audit-col-reason',
    sortKey: 'reason',
    from: 'wide',
    grow: true,
    wrap: true,
    value: (row) => row.reason ?? '',
  },
];

/** One changed field in the detail grid: its place in the entry is its key. */
export interface ChangeRow {
  key: string;
  change: AuditChange;
}

export const CHANGE_COLUMNS: readonly ListColumn<ChangeRow>[] = [
  {
    field: 'path',
    type: 'text',
    headerId: 'audit-detail-field',
    grow: true,
    wrap: true,
    value: (item, context) => fieldName(item.change.path, context.text),
  },
  {
    field: 'old',
    type: 'text',
    headerId: 'audit-detail-old',
    grow: true,
    wrap: true,
    value: (item, context) => valueText(item.change.old, context),
  },
  {
    field: 'new',
    type: 'text',
    headerId: 'audit-detail-new',
    grow: true,
    wrap: true,
    value: (item, context) => valueText(item.change.new, context),
  },
];
