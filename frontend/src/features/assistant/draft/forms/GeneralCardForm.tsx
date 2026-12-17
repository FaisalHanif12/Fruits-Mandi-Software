// The small form of a جنرل inside the entry card (plan 113 Section 13.2, PRD 16.4, FR-7.94, A103). Up to ten lines, each an
// account, the side (بنام or جمع) and an amount; lines 1 and 2 always show, then the filled ones and one blank line. The
// totals, what is wrong with which line, each account's balance after it, the partners' parts and the cash after are the
// screen's own `general_preview` (the same function as the save, Code Standards B5): this adds nothing up. A جنرل always
// needs the reason and the Owner's sign, also as a new entry: they are typed in the card's own boxes, the sign masked,
// and go only to the backend in the origin (plan 113 W5, W11). Nothing here works out money (CLAUDE.md rule 1).

import { Localized, useLocalization } from '@fluent/react';
import { useState, type ReactNode } from 'react';
import type { DraftCard } from '../../../../bindings/DraftCard';
import type { GeneralLineInput } from '../../../../bindings/GeneralLineInput';
import { usePreviewQuery } from '../../../../shared/hooks';
import { assistantOrigin } from '../../../../shared/api';
import { formNavigationProps } from '../../../../shared/keyboard';
import { displayName, useLanguage } from '../../../../shared/i18n';
import {
  Balance,
  Button,
  CashNote,
  Field,
  FreeTextInput,
  Num,
  PasswordInput,
  ShareAmounts,
  fieldError,
} from '../../../../shared/ui';
import {
  SignedNum,
  generalPreview,
  generalSave,
  previewRefusal,
  useReadAgain,
} from '../../../cashbook';
import type { GeneralInput } from '../../../../bindings/GeneralInput';
import type { GeneralPreview } from '../../../../bindings/GeneralPreview';
import { ChoiceBox, DateBox, MoneyBox, PartyBox, TextBox } from './boxes';
import { dateShown, isEmpty, recordIdOf, textOrNull, valuesOf } from './fields';
import {
  Boxes,
  CardPart,
  SaveRefusal,
  WarningNotes,
  noteWarnings,
  useStartAt,
  type BoxSpec,
} from './parts';
import { useShort } from './short';
import type { DraftFormProps } from './types';
import { useCardForm, useStable } from './useCardForm';

/** At most ten lines on a card (plan 113 Section 13.2, A103). */
const MAX_LINES = 10;
/** Lines 1 and 2 always show: an entry has at least two lines. */
const MIN_LINES = 2;
const FIELD_PATHS = ['date', 'narration', 'reason', 'sign'];

const SIDES = [
  { value: 'dr', labelId: 'assistant-draft-choice-line-side-dr' },
  { value: 'cr', labelId: 'assistant-draft-choice-line-side-cr' },
] as const;

/** The boxes of one line, by its number. */
function keysOf(n: number) {
  return {
    account: `l${String(n)}_account`,
    side: `l${String(n)}_side`,
    amount: `l${String(n)}_amount`,
    narration: `l${String(n)}_narration`,
  };
}

/**
 * The ten lines of a جنرل, for the new card and the edit card: which of them show, what the preview is asked about, the
 * boxes of the lines and the button that adds one. `error` gives what was refused at a path.
 */
export function useGeneralLines(card: DraftCard, onChange: DraftFormProps['onChange']) {
  const { l10n } = useLocalization();
  const v = valuesOf(card);
  // Which lines show: 1 and 2, every line up to the last one with something typed, and one blank line after it.
  const filled = (n: number) => {
    const k = keysOf(n);
    return [k.account, k.amount, k.narration].some((key) => !isEmpty(v[key]));
  };
  let last = 0;
  for (let n = 1; n <= MAX_LINES; n += 1) if (filled(n)) last = n;
  // The lines he asked to add with the button, beyond the ones that are filled.
  const [added, setAdded] = useState(0);
  const shown = Math.min(MAX_LINES, Math.max(MIN_LINES, last, added));
  const numbers = Array.from({ length: shown }, (_, index) => index + 1);

  // The lines the backend is asked about: the filled ones, with the number each came from (for its problems).
  const sent: { n: number; line: GeneralLineInput }[] = [];
  for (let n = 1; n <= MAX_LINES; n += 1) {
    if (!filled(n)) continue;
    const k = keysOf(n);
    const amount = (v[k.amount] ?? '').trim();
    const debit = v[k.side] === 'dr';
    const credit = v[k.side] === 'cr';
    sent.push({
      n,
      line: {
        account_id: recordIdOf(v[k.account] ?? ''),
        dr: debit ? amount : '',
        cr: credit ? amount : '',
        narration: textOrNull(v[k.narration]),
      },
    });
  }
  const lineError = (error: (path: string) => ReactNode, n: number, field: string) => {
    const at = sent.findIndex((entry) => entry.n === n);
    return at < 0 ? undefined : error(`lines[${String(at)}].${field}`);
  };
  const linesNode = (error: (path: string) => ReactNode) => (
    <div
      role="group"
      aria-label={l10n.getString('cashbook-general-lines-title')}
      className="flex flex-col gap-2"
    >
      {numbers.map((n) => {
        const k = keysOf(n);
        const first = n === 1;
        return (
          <div key={n} className="grid grid-cols-6 items-start gap-2">
            <div className="col-span-2 min-w-0">
              <PartyBox
                name={k.account}
                labelId="cashbook-general-col-account"
                scope="any"
                value={v[k.account] ?? ''}
                onChange={onChange}
                error={lineError(error, n, 'account_id')}
                hideLabel={!first}
              />
            </div>
            <div className="min-w-0">
              <ChoiceBox
                name={k.side}
                labelId="assistant-draft-form-line-side"
                options={SIDES}
                value={v[k.side] ?? ''}
                onChange={onChange}
                hideLabel={!first}
              />
            </div>
            <div className="min-w-0">
              <MoneyBox
                name={k.amount}
                labelId="cashbook-field-amount"
                value={v[k.amount] ?? ''}
                onChange={onChange}
                error={lineError(error, n, v[k.side] === 'cr' ? 'cr' : 'dr')}
                hideLabel={!first}
              />
            </div>
            <div className="col-span-2 min-w-0">
              <TextBox
                name={k.narration}
                labelId="cashbook-field-narration"
                value={v[k.narration] ?? ''}
                onChange={onChange}
                error={lineError(error, n, 'narration')}
                hideLabel={!first}
              />
            </div>
          </div>
        );
      })}
    </div>
  );
  const addButton =
    shown >= MAX_LINES ? null : (
      <Button
        variant="ghost"
        onClick={() => {
          setAdded(shown + 1);
        }}
      >
        <Localized id="cashbook-general-add-line" />
      </Button>
    );
  return { sent, linesNode, addButton };
}

export function GeneralCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const v = valuesOf(card);
  const readAgain = useReadAgain();
  const short = useShort() !== null;
  // With nothing asked, the cursor starts on the reason: the one thing the card still needs.
  const root = useStartAt(autoFocusKey ?? (card.missing.length === 0 ? 'reason' : null));
  // The reason and the sign stay in this form only: never in the card's store, a log or a message (plan 113 W11).
  const [reason, setReason] = useState('');
  const [sign, setSign] = useState('');

  const general = useGeneralLines(card, onChange);
  const { sent } = general;
  const date = dateShown(v['date'] ?? '');
  const lines = sent.map((entry) => entry.line);
  const asked = useStable(sent.length === 0 ? null : { date: date === '' ? null : date, lines });
  const { query, current, reading } = usePreviewQuery<
    { date: string | null; lines: GeneralLineInput[] },
    GeneralPreview
  >(['assistant-draft', 'general-preview'], asked, (input) => generalPreview(input));
  const preview = query.data;
  const noted = noteWarnings(preview?.warnings, card);
  const complete =
    card.fields.filter((field) => field.required).every((field) => !isEmpty(field.text)) &&
    reason.trim() !== '' &&
    sign.trim() !== '';
  const inputOf = (confirm: boolean): GeneralInput => ({
    date,
    narration: textOrNull(v['narration']),
    lines,
    confirm_cash_below_zero: confirm,
  });
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    blocked: !current || (preview?.errors.length ?? 0) > 0 || preview?.can_save === false,
    reading,
    needs: reason.trim() === '' || sign.trim() === '' ? 'assistant-draft-locked-general' : null,
    warnings: noted.map((warning) => warning.code),
    cashNeedsConfirm: preview?.cash.needs_confirm === true,
    save: async (confirmed) => {
      const saved = await generalSave(
        inputOf(confirmed),
        assistantOrigin(card.draft_id, { reason: reason.trim(), sign: sign.trim() }),
      );
      await readAgain();
      return {
        entityId: saved.voucher_id,
        number: saved.number,
        code: null,
        action: card.action,
        balanceAfter: null,
        cashAfter: preview?.cash.lowers_cash === true ? preview.cash.cash_after_paisa : null,
      };
    },
  });
  const problems = previewRefusal(preview?.errors, tried) ?? error;
  const shownError = (path: string) => fieldError(problems, path);

  const boxes: BoxSpec[] = [
    { key: 'lines', required: true, wide: true, node: general.linesNode(shownError) },
    {
      // The reason and the sign are this form's own boxes, so the short card draws them too (`proof`): without them a
      // جنرل could never be saved from the card (plan 114 Section 20). The day and "add a line" belong to the whole form.
      key: 'proof',
      required: true,
      wide: true,
      proof: true,
      node: (
        <div
          className={
            short ? 'grid grid-cols-2 items-end gap-3' : 'grid grid-cols-4 items-end gap-3'
          }
        >
          {short ? null : (
            <DateBox
              name="date"
              labelId="cashbook-field-date"
              value={v['date'] ?? ''}
              onChange={onChange}
              error={shownError('date')}
            />
          )}
          <div data-box="reason">
            <Field
              label={<Localized id="assistant-draft-form-reason" />}
              error={shownError('reason')}
            >
              {(props) => <FreeTextInput {...props} value={reason} onChange={setReason} />}
            </Field>
          </div>
          <div data-box="sign">
            <Field
              label={<Localized id="assistant-draft-form-sign" />}
              info={
                <Localized id="assistant-draft-form-sign-hint">
                  <p />
                </Localized>
              }
              error={shownError('sign')}
            >
              {(props) => (
                <PasswordInput
                  {...props}
                  value={sign}
                  onChange={setSign}
                  autoComplete="new-password"
                  canReveal={false}
                />
              )}
            </Field>
          </div>
          {short ? null : <div>{general.addButton}</div>}
        </div>
      ),
    },
    {
      key: 'narration',
      required: false,
      node: (
        <TextBox
          name="narration"
          labelId="cashbook-field-narration"
          value={v['narration'] ?? ''}
          onChange={onChange}
          error={shownError('narration')}
        />
      ),
    },
  ];

  return (
    <div ref={root} {...formNavigationProps} className="flex shrink-0 flex-col gap-2">
      <Boxes
        card={card}
        boxes={boxes}
        between={
          <CardPart titleId="assistant-draft-form-part-effect">
            {preview === undefined ? null : (
              <>
                <p className="flex flex-wrap items-baseline gap-x-6 gap-y-1 type-body">
                  {preview.is_balanced ? (
                    // The two sides are equal, so one total says both, with the accounts' balances after on the same line.
                    <>
                      <span className="flex items-baseline gap-2">
                        <Localized id="cashbook-general-totals-title" />
                        <Num paisa={preview.total_dr_paisa} />
                      </span>
                      <span className="text-ink-muted">
                        <Localized id="assistant-draft-form-general-balanced" />
                      </span>
                    </>
                  ) : (
                    <>
                      <span className="flex items-baseline gap-2">
                        <Localized id="cashbook-general-total-dr" />
                        <Num paisa={preview.total_dr_paisa} />
                      </span>
                      <span className="flex items-baseline gap-2">
                        <Localized id="cashbook-general-total-cr" />
                        <Num paisa={preview.total_cr_paisa} />
                      </span>
                      <span className="flex items-baseline gap-2">
                        <Localized id="cashbook-general-difference" />
                        <SignedNum paisa={preview.difference_paisa} />
                      </span>
                      <span className="text-warn">
                        <Localized id="cashbook-general-not-balanced" />
                      </span>
                    </>
                  )}
                  {preview.lines.map((line, index) =>
                    line.account === null || line.balance_after === null ? null : (
                      <span key={index} className="flex items-baseline gap-2">
                        <span>{displayName(line.account, language)}</span>
                        <Balance balance={line.balance_after} />
                      </span>
                    ),
                  )}
                </p>
                {preview.split.length === 0 ? null : (
                  <ShareAmounts
                    credits={preview.split}
                    label={l10n.getString('cashbook-general-split-title')}
                  />
                )}
                <CashNote cash={preview.cash} />
              </>
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={problems} fieldsShown={FIELD_PATHS} />
          </CardPart>
        }
      />
    </div>
  );
}
