// What the forms of a voucher-style entry have in common (plan 113 Section 13.2, Code Standards G6): the screen's own
// preview of the entry (the same function as the save, B5), the warnings of the preview and of the card, the problems
// of the preview and of the last save, and the save itself through the screen's own save command. The form says only
// which entry it is and how it is saved. This works nothing out (CLAUDE.md rule 1).

import { usePreviewQuery } from '../../../../shared/hooks';
import type { DraftCard } from '../../../../bindings/DraftCard';
import type { VoucherSaved } from '../../../../bindings/VoucherSaved';
import { fieldError } from '../../../../shared/ui';
import { previewRefusal, useReadAgain } from '../../../cashbook';
import { vouchersPreview, type VoucherEntry, type VoucherPreview } from '../../../vouchers';
import { isEmpty } from './fields';
import { noteWarnings } from './parts';
import type { DraftFormProps, DraftSaved } from './types';
import { useCardForm, useStable } from './useCardForm';

interface VoucherCardOptions extends Pick<DraftFormProps, 'card' | 'onState' | 'registerSave'> {
  /** The entry to preview, or null while the form cannot build one yet (the person is not chosen). */
  entry: VoucherEntry | null;
  /** Saves with the screen's own command and the origin `assistant`. */
  save: (confirmed: boolean) => Promise<VoucherSaved>;
  /** Warnings the form draws itself, so the card's own note of them is left out. */
  own?: readonly string[];
  /** Extra codes of the form's own warnings (they make the save ask for a yes). */
  extraWarnings?: readonly string[];
  /** More boxes the card must have filled than the card says: none by default. */
  incomplete?: boolean;
}

export function useVoucherCard(options: VoucherCardOptions) {
  const { card } = options;
  const readAgain = useReadAgain();
  const entry = useStable(options.entry);
  const { query, current, reading } = usePreviewQuery<VoucherEntry, VoucherPreview>(
    ['assistant-draft', 'voucher-preview'],
    entry,
    (asked) => vouchersPreview(asked, null),
  );
  const preview = query.data;
  const noted = noteWarnings(preview?.warnings, card, options.own);
  const complete =
    options.incomplete !== true &&
    card.fields.filter((field) => field.required).every((field) => !isEmpty(field.text));
  const { error, tried } = useCardForm({
    onState: options.onState,
    registerSave: options.registerSave,
    complete,
    blocked: !current || (preview?.errors.length ?? 0) > 0,
    reading,
    warnings: [...noted.map((warning) => warning.code), ...(options.extraWarnings ?? [])],
    cashNeedsConfirm: preview?.cash.needs_confirm === true,
    save: async (confirmed) => {
      const saved = await options.save(confirmed);
      await readAgain();
      const result: DraftSaved = {
        entityId: saved.voucher_id,
        number: saved.number,
        code: null,
        action: card.action,
        balanceAfter: saved.new_balance,
        cashAfter: preview?.cash.lowers_cash === true ? preview.cash.cash_after_paisa : null,
      };
      return result;
    },
  });
  const problems = previewRefusal(preview?.errors, tried) ?? error;
  return { preview, noted, error, shown: (path: string) => fieldError(problems, path) };
}

/** The card's own text of a box, for a form that reads it straight from `card.fields`. */
export function textIn(card: DraftCard, key: string): string {
  return card.fields.find((field) => field.key === key)?.text ?? '';
}
