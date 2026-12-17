// Closing a garden inside the entry card (plan 113 Section 13.4 and Q8, PRD FR-12.38, FR-12.51, FR-7.8, FR-7.94): which
// garden and the closing day, then the closing split from the screen's own `gardens_close_preview` (money in, total cost,
// result, what each partner gets). Save asks the same confirm box as the garden screen, with Back focused so a stray
// Enter never closes a garden, and while the owner still owes money back the second box shows the amount. The save is
// the screen's own `gardens_close` with the origin `assistant`. Nothing here works out money.

import { Localized, useLocalization } from '@fluent/react';
import { useQueryClient } from '@tanstack/react-query';
import { TriangleAlert } from 'lucide-react';
import { useRef, useState } from 'react';
import type { GardenCloseInput } from '../../../../bindings/GardenCloseInput';
import type { GardenClosePreview } from '../../../../bindings/GardenClosePreview';
import { assistantOrigin, uiErrorOf } from '../../../../shared/api';
import {
  formatPaisa,
  isNegativePaisa,
  paisaOfErrorValue,
  useGrouping,
  type Paisa,
} from '../../../../shared/format';
import { usePreviewQuery } from '../../../../shared/hooks';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { formNavigationProps } from '../../../../shared/keyboard';
import {
  ConfirmDialog,
  Notice,
  Num,
  PartnerLockedBox,
  ShareAmounts,
  fieldError,
} from '../../../../shared/ui';
import { previewRefusal } from '../../../cashbook';
import {
  GardenPartnersCard,
  gardensClose,
  gardensClosePreview,
  readAgainAfterGarden,
} from '../../../gardens';
import { DateBox } from './boxes';
import { dateShown, isEmpty, recordIdOf, valuesOf } from './fields';
import {
  Boxes,
  CardPart,
  SaveRefusal,
  WarningNotes,
  noteWarnings,
  useStartAt,
  type BoxSpec,
} from './parts';
import { DraftNotSaved, type DraftFormProps } from './types';
import { useCardForm, useStable } from './useCardForm';
import { VentureBox, useOpenGardens } from './venture-parts';

/** The question on screen: the closing itself, or that the owner still owes money back. */
type Question = { kind: 'close' } | { kind: 'owes'; owes: Paisa };

export function GardenCloseCardForm({
  card,
  onChange,
  onState,
  registerSave,
  autoFocusKey,
}: DraftFormProps) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const grouping = useGrouping();
  const v = valuesOf(card);
  const root = useStartAt(autoFocusKey);
  const queryClient = useQueryClient();
  const gardens = useOpenGardens();
  const gardenId = recordIdOf(v['garden'] ?? '');
  const garden = gardens.rows.find((row) => row.id === gardenId);
  const date = dateShown(v['date'] ?? '');

  const [question, setQuestion] = useState<Question | null>(null);
  const answer = useRef<((yes: boolean) => void) | null>(null);
  /** Asks the box and waits for the Owner. "Back" and Esc answer no. */
  const ask = (next: Question): Promise<boolean> =>
    new Promise((resolve) => {
      answer.current = resolve;
      setQuestion(next);
    });
  const settle = (yes: boolean) => {
    const resolve = answer.current;
    answer.current = null;
    setQuestion(null);
    resolve?.(yes);
  };

  const inputOf = (): GardenCloseInput => ({
    id: garden?.id ?? 0,
    version: garden?.version ?? 0,
    date,
  });
  const asked = useStable(garden === undefined || date === '' ? null : inputOf());
  const { query, current, reading } = usePreviewQuery<GardenCloseInput, GardenClosePreview>(
    ['assistant-draft', 'garden-close-preview'],
    asked,
    gardensClosePreview,
  );
  const preview = asked === null ? undefined : query.data;
  const numbers = preview?.numbers ?? null;
  const noted = noteWarnings(preview?.warnings, card);
  const complete =
    card.fields.filter((field) => field.required).every((field) => !isEmpty(field.text)) &&
    garden !== undefined &&
    date !== '';
  const { error, tried } = useCardForm({
    onState,
    registerSave,
    complete,
    blocked: !current || numbers === null || (preview?.errors.length ?? 0) > 0,
    reading,
    warnings: noted.map((warning) => warning.code),
    cashNeedsConfirm: false,
    save: async () => {
      if (!(await ask({ kind: 'close' }))) throw new DraftNotSaved();
      const input = inputOf();
      const origin = assistantOrigin(card.draft_id);
      const closed = await gardensClose(input, false, origin).catch(async (failure: unknown) => {
        const debt = uiErrorOf(failure).errors.find(
          (item) => item.code === 'ERR_OWNER_OWES_NOT_CONFIRMED',
        );
        const owes = debt === undefined ? null : paisaOfErrorValue(debt.values['owes_paisa']);
        if (owes === null) throw failure;
        if (!(await ask({ kind: 'owes', owes }))) throw new DraftNotSaved();
        return gardensClose(input, true, origin);
      });
      await readAgainAfterGarden(queryClient);
      return {
        entityId: closed.row.id,
        number: closed.row.number,
        code: closed.row.code,
        action: card.action,
        balanceAfter: null,
        cashAfter: null,
      };
    },
  });
  const problems = previewRefusal(preview?.errors, tried) ?? error;
  const loss = numbers !== null && isNegativePaisa(numbers.result_paisa);

  const boxes: BoxSpec[] = [
    {
      key: 'garden',
      required: true,
      node: (
        <VentureBox
          kind="garden"
          value={v['garden'] ?? ''}
          rows={gardens.rows}
          pending={gardens.pending}
          failed={gardens.failed}
          onChange={onChange}
          error={fieldError(problems, 'id')}
        />
      ),
    },
    {
      key: 'date',
      required: true,
      node: (
        <DateBox
          name="date"
          labelId="gardens-close-date"
          value={v['date'] ?? ''}
          onChange={onChange}
          error={fieldError(problems, 'date')}
        />
      ),
    },
  ];

  const figure = (labelId: string, paisa: Paisa, extra = '') => (
    <div className={`flex items-center justify-between gap-3 border-b border-border py-1 ${extra}`}>
      <Localized id={labelId}>
        <dt />
      </Localized>
      <dd className="value-col">
        <Num paisa={paisa} />
      </dd>
    </div>
  );

  return (
    <div ref={root} {...formNavigationProps} className="flex shrink-0 flex-col gap-2">
      <Boxes
        card={card}
        boxes={boxes}
        between={
          <CardPart titleId="assistant-draft-form-part-effect">
            {numbers === null ? (
              <Localized id="gardens-close-numbers-empty">
                <p className="type-body text-ink-muted" />
              </Localized>
            ) : (
              <>
                <dl className="flex flex-col type-body text-ink">
                  {figure('gardens-close-money-in', numbers.money_in_paisa)}
                  {figure('gardens-close-total-cost', numbers.total_cost_paisa)}
                  {figure(
                    loss ? 'glossary-tijarati-nuqsan' : 'glossary-tijarati-munafa',
                    numbers.result_paisa,
                    loss ? 'type-label text-due' : 'type-label',
                  )}
                  {figure('gardens-close-balance', numbers.balance_paisa)}
                </dl>
                {loss ? (
                  <p className="flex items-center gap-2 type-body text-due">
                    <TriangleAlert aria-hidden="true" className="size-icon-sm shrink-0" />
                    <Localized id="gardens-close-loss-note">
                      <span />
                    </Localized>
                  </p>
                ) : null}
                {numbers.posts_entry ? (
                  <ShareAmounts
                    credits={numbers.credits}
                    label={l10n.getString('gardens-close-credits-title')}
                  />
                ) : (
                  <Notice tone="info">
                    <Localized id="gardens-close-nothing-posted" />
                  </Notice>
                )}
                {numbers.partners_locked ? (
                  <PartnerLockedBox />
                ) : (
                  <GardenPartnersCard results={numbers.partner_results} closed bare />
                )}
              </>
            )}
            <WarningNotes warnings={noted} />
            <SaveRefusal error={problems} fieldsShown={['date', 'id']} />
          </CardPart>
        }
      />
      <ConfirmDialog
        open={question?.kind === 'close'}
        onOpenChange={(open) => {
          // "Yes" has already answered by now; this is Back or Esc.
          if (!open && answer.current !== null) settle(false);
        }}
        tone="danger"
        title={<Localized id="gardens-close-confirm-title" />}
        description={
          numbers === null || garden === undefined ? null : (
            <Localized
              id="gardens-close-confirm-text"
              vars={{
                name: displayName(garden, language),
                date,
                balance: formatPaisa(numbers.balance_paisa, { grouping }),
              }}
            >
              <span />
            </Localized>
          )
        }
        confirmLabel={<Localized id="gardens-close-confirm" />}
        onConfirm={() => {
          settle(true);
        }}
      />
      <ConfirmDialog
        open={question?.kind === 'owes'}
        onOpenChange={(open) => {
          if (!open && answer.current !== null) settle(false);
        }}
        tone="danger"
        title={<Localized id="gardens-close-owes-title" />}
        description={
          question?.kind !== 'owes' || garden === undefined ? null : (
            <Localized
              id="gardens-close-owes-text"
              vars={{
                name: displayName(garden, language),
                owes: formatPaisa(question.owes, { grouping }),
              }}
            >
              <span />
            </Localized>
          )
        }
        confirmLabel={<Localized id="gardens-close-owes-confirm" />}
        onConfirm={() => {
          settle(true);
        }}
      />
    </div>
  );
}
