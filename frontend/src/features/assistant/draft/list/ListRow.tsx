// One row of the list card (plan 113 Section 5.3, PRD FR-7.101): its place, how it stands, its kind, its party with
// the code, its amount and its own buttons. A problem shows on this row only. Its boxes are the single card's own
// form of the action, kept mounted (hidden until asked for) so each row has the screen's preview and save.

import { Localized, useLocalization } from '@fluent/react';
import { Check, CircleCheck, CircleHelp, TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { Button, Code, Notice, Num, StatusChip } from '../../../../shared/ui';
import { ReplyBody } from '../../components/ReplyBody';
import { ActionForm } from '../ActionForm';
import { shareRowOf } from '../choice-words';
import { DraftQuestion } from '../DraftQuestion';
import { WarningNotes } from '../forms/parts';
import { openQuestionOf, textOf, titleIdOf } from '../model';
import type { ListRunner, RowAnswer } from './hooks';
import { standingOf, useListStore, type ListRowView, type RowStanding } from './list-store';

function Mark({ standing, number }: { standing: RowStanding; number: number | null }) {
  switch (standing) {
    case 'saved':
      return (
        <StatusChip tone="muted" icon={CircleCheck}>
          {number === null ? (
            <Localized id="assistant-draft-list-saved-plain" />
          ) : (
            <Localized id="assistant-draft-list-saved" vars={{ number: String(number) }}>
              <span />
            </Localized>
          )}
        </StatusChip>
      );
    case 'ready':
      return (
        <StatusChip tone="primary" icon={Check}>
          <Localized id="assistant-draft-list-ready" />
        </StatusChip>
      );
    case 'waiting':
      return (
        <StatusChip tone="warn" icon={CircleHelp}>
          <Localized id="assistant-draft-list-needs" />
        </StatusChip>
      );
    case 'check':
      return (
        <StatusChip tone="warn" icon={TriangleAlert}>
          <Localized id="assistant-draft-list-check" />
        </StatusChip>
      );
    case 'reading':
      return null;
  }
}

export function ListRow({
  view,
  open,
  runner,
}: {
  view: ListRowView;
  /** Its boxes are shown. */
  open: boolean;
  runner: ListRunner;
}) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const [other, setOther] = useState<RowAnswer>({ reply: null, error: null });
  const { row } = view;
  const { card } = row;
  const draftId = card.draft_id;
  const number = String(row.number);
  const standing = standingOf(view);
  const saved = standing === 'saved';
  const question = saved ? null : openQuestionOf(card);
  const confirms = open && view.form?.needsConfirm === true;
  const name = row.name === null ? row.unknown_name : displayName(row.name, language);
  const openRowAt = useListStore((state) => state.openRowAt);
  const answer = (key: string, given: { text: string } | { choice: string }) => {
    void runner.answer(draftId, key, given).then(setOther);
  };

  return (
    <li
      aria-label={l10n.getString('assistant-draft-list-row', { number })}
      data-slot="assistant-list-row"
      className="flex shrink-0 flex-col gap-1 border-b border-border py-1"
    >
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <Num>{number}</Num>
        <Mark standing={standing} number={view.saved?.number ?? null} />
        <span className="type-body text-ink-muted">
          <Localized id={titleIdOf(card.action)} />
        </span>
        <span className="flex min-w-0 flex-1 items-baseline gap-2 type-body text-ink">
          {row.name?.code == null ? null : <Code>{row.name.code}</Code>}
          <span className="min-w-0">{name}</span>
        </span>
        {row.amount === null ? null : <Num paisa={row.amount} />}
        {saved ? null : (
          <span className="flex items-center gap-2">
            <Button
              variant="secondary"
              accessibleName={l10n.getString(
                open ? 'assistant-draft-list-hide-row' : 'assistant-draft-list-change-row',
                { number },
              )}
              onClick={() => {
                openRowAt(open ? null : draftId, Date.now());
              }}
            >
              <Localized id={open ? 'assistant-draft-list-hide' : 'assistant-draft-list-change'} />
            </Button>
            <Button
              variant="secondary"
              accessibleName={l10n.getString('assistant-draft-list-remove-row', { number })}
              disabled={runner.busy}
              onClick={() => {
                void runner.remove(draftId);
              }}
            >
              <Localized id="assistant-draft-list-remove" />
            </Button>
            <Button
              {...(confirms
                ? {}
                : { accessibleName: l10n.getString('assistant-draft-list-save-row', { number }) })}
              disabled={
                runner.busy ||
                (standing !== 'ready' && standing !== 'check') ||
                view.form?.ready !== true
              }
              onClick={() => {
                // A warned row is opened first, so the yes is given with the warning in view (PRD FR-7.99).
                if (standing === 'check' && !open) openRowAt(draftId, Date.now());
                else void runner.saveRow(draftId);
              }}
            >
              <Localized id={confirms ? 'assistant-draft-save-anyway' : 'assistant-draft-save'} />
            </Button>
          </span>
        )}
      </div>
      {saved ? null : (
        <>
          {row.state === 'not_found' && row.unknown_name !== null ? (
            <Notice tone="warn">
              <Localized id="assistant-draft-list-unknown" vars={{ name: row.unknown_name }}>
                <span />
              </Localized>
            </Notice>
          ) : null}
          {question === null ? null : (
            <DraftQuestion
              question={question}
              partnerKey={textOf(card, `p${shareRowOf(question.key) ?? ''}_partner`)}
              onAnswer={answer}
            />
          )}
          {other.reply === null && other.error === null ? null : (
            <ReplyBody
              entry={{
                id: -1,
                asked: { type: 'text', text: '' },
                working: false,
                steps: [],
                reply: other.reply,
                questionId: other.reply?.question_id ?? null,
                error: other.error,
              }}
              onAsk={() => undefined}
              onPick={(_entryId, choice) => {
                if (choice.type === 'match')
                  answer(question?.key ?? 'party', { choice: choice.key });
              }}
              busy={false}
            />
          )}
          {/* Open, the form shows its own warnings. */}
          {open ? null : <WarningNotes warnings={card.warnings ?? []} />}
          <div hidden={!open} data-slot="assistant-list-row-boxes">
            <ActionForm
              card={card}
              onChange={(key, text) => {
                useListStore.getState().setField(draftId, key, text, Date.now());
              }}
              onState={(form) => {
                useListStore.getState().setForm(draftId, form);
              }}
              registerSave={(save) => {
                runner.register(draftId, save);
              }}
              autoFocusKey={null}
            />
          </div>
        </>
      )}
    </li>
  );
}
