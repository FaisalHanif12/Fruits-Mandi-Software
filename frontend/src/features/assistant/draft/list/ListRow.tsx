// One row of the list card (plan 113 Section 5.3, PRD FR-7.101): its place, how it stands, its kind, its party with
// the code, its amount and its own buttons. A problem shows on this row only. Its boxes are the single card's own
// form of the action, kept mounted (hidden until asked for) so each row has the screen's preview and save.

import { Localized, useLocalization } from '@fluent/react';
import { Check, CircleCheck, CircleHelp, TriangleAlert, X } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { fullFormRefusesToo } from '../../../../shared/api';
import { displayName, useLanguage } from '../../../../shared/i18n';
import {
  Button,
  Code,
  ErrorMessage,
  LinkButton,
  Notice,
  Num,
  StatusChip,
} from '../../../../shared/ui';
import { ReplyBody } from '../../components/ReplyBody';
import { useAssistantNavigation } from '../../navigation';
import { ActionForm } from '../ActionForm';
import { checkCovers, isConfirmed } from '../card-fields';
import { shareRowOf } from '../choice-words';
import { DraftQuestion } from '../DraftQuestion';
import { isEmpty, valuesOf } from '../forms/fields';
import { ShortProvider } from '../forms/short';
import { WHO, useTail } from '../line/EntryLine';
import { Joined } from '../line/Sep';
import { ValueText } from '../line/ValueText';
import { Yes } from '../line/Yes';
import { AMOUNT_CHECK, figureOf, isStop, nameStemOf, textOf, titleIdOf } from '../model';
import { NameQuestion } from '../NameQuestion';
import { boxesOf, unread, useTypedStore, type Answered } from '../typed';
import type { ListRunner } from './hooks';
import { standingOf, useListStore, type ListRowView, type RowStanding } from './list-store';

const NOTHING: Answered = { reply: null, error: null };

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
  stopped,
  runner,
}: {
  view: ListRowView;
  /** A save of this row was refused: its line says why. */
  stopped: boolean;
  runner: ListRunner;
}) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const navigation = useAssistantNavigation();
  // Words or a refusal that came back for this row, shown under it (the list keeps them: "save all" answers too).
  const other = useListStore((state) => state.open?.said[view.row.card.draft_id]) ?? NOTHING;
  // How many warning lines carry the "ہاں، پھر بھی" button themselves (none: this row's buttons do).
  const [claims, setClaims] = useState(0);
  const inline = claims > 0;
  const { row } = view;
  const { card } = row;
  const draftId = card.draft_id;
  const number = String(row.number);
  const stands = standingOf(view);
  const saved = stands === 'saved';
  // A row whose box shows something the app has not read is not ready, whatever it held before.
  const unreadWords = useTypedStore((state) => !saved && unread(card, state));
  const standing: RowStanding = unreadWords ? 'waiting' : stands;
  // What the row asks, and every box that still holds his words though the row has moved on.
  const texts = useTypedStore((state) => state.texts);
  const names = useTypedStore((state) => state.names);
  const asked = useTypedStore((state) => state.questions);
  const questions = saved ? [] : boxesOf(card, { texts, names, questions: asked }).questions;
  const tail = useTail(card);
  const needsConfirm = view.form?.needsConfirm === true;
  const noted = saved ? [] : (card.warnings ?? []);
  // The stops of this line: said under it, with no "yes" (plan 114 17.6).
  const stops = noted.filter((warning) => isStop(warning.code));
  // Nothing sends him to a form that refuses the same amount (plan 114 Section 21 point 2).
  const noForm = [...noted, ...(other.error?.errors ?? [])].some(fullFormRefusesToo);
  const warned = needsConfirm || noted.length > stops.length;
  const covered = checkCovers(card, view.form);
  const confirmed = isConfirmed(view.yes, card);
  const name = row.name === null ? row.unknown_name : displayName(row.name, language);
  // The row always names who or what it is about: with no name from the backend, the card's own record is read (S16).
  const values = valuesOf(card);
  const who = WHO.find((key) => !isEmpty(values[key]));
  // The box last answered: "which one?" under the row answers that one again.
  const answered = useRef<string | null>(null);
  // "No, the amount is not right": the cursor goes to the amount to type again.
  const line = useRef<HTMLLIElement>(null);
  const retype = questions.some((question) => question.key === 'amount');
  useEffect(() => {
    if (answered.current !== AMOUNT_CHECK || !retype) return;
    line.current?.querySelector<HTMLElement>('[data-draft-question="amount"] input')?.focus();
  }, [retype]);
  const answer = (key: string, given: { text: string } | { choice: string }): Promise<Answered> => {
    answered.current = key;
    return runner.answer(draftId, key, given);
  };
  // The effect, the warnings and what a save refused show on the line only when there is something to say: a clear row
  // is one short line (plan 114 Section 5.3). A row to be checked says why, so "save all" is never locked with no
  // reason to read (plan 114 Section 20 rule 6).
  const refused = standing === 'check' && view.form?.reading !== true;
  const detail = !saved && (warned || stopped || refused);
  const yes = useMemo(
    () =>
      warned && !covered ? (
        <Yes
          given={confirmed}
          onYes={() => {
            useListStore.getState().confirm(draftId);
          }}
        />
      ) : null,
    [warned, covered, confirmed, draftId],
  );
  const short = useMemo(
    () => ({
      yes,
      claimYes: (delta: 1 | -1) => {
        setClaims((now) => now + delta);
      },
    }),
    [yes],
  );

  return (
    <li
      ref={line}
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
        <span className="flex min-w-0 flex-1 flex-wrap items-baseline gap-x-2 type-body text-ink">
          <Joined
            parts={[
              name === null || name === '' ? (
                who === undefined ? null : (
                  <span key="who" className="inline-flex items-baseline gap-2">
                    <ValueText fieldKey={who} text={values[who] ?? ''} />
                  </span>
                )
              ) : (
                <span key="who" className="inline-flex items-baseline gap-2">
                  {row.name?.code == null ? null : <Code>{row.name.code}</Code>}
                  <span className="min-w-0">{name}</span>
                </span>
              ),
              row.amount === null ? null : <Num key="amount" paisa={row.amount} />,
              ...(saved ? [] : tail),
            ]}
          />
        </span>
        {saved ? null : (
          <span className="flex items-center gap-2">
            {navigation === null || noForm ? null : (
              <LinkButton
                accessibleName={l10n.getString('assistant-line-full-form-row', { number })}
                onClick={() => {
                  void navigation.openCard(card);
                }}
              >
                <Localized id="assistant-line-full-form" />
              </LinkButton>
            )}
            {warned && !inline && !confirmed ? yes : null}
            {/* A small cross, not a word: "save all" is the one press, so a row only has "full form" and this. */}
            <Button
              variant="ghost"
              small
              iconOnly
              accessibleName={l10n.getString('assistant-draft-list-remove-row', { number })}
              title={l10n.getString('assistant-draft-list-remove')}
              disabled={runner.busy}
              onClick={() => {
                void runner.remove(draftId);
              }}
            >
              <X aria-hidden="true" className="size-icon-md" />
            </Button>
          </span>
        )}
      </div>
      {saved ? null : (
        <>
          {/* The question carries the words he typed ("“انس” نام کا کوئی کھاتہ نہیں"); this line stands only when it is not there. */}
          {row.state === 'not_found' && row.unknown_name !== null && questions.length === 0 ? (
            <Notice tone="warn">
              <Localized id="assistant-draft-list-unknown" vars={{ name: row.unknown_name }}>
                <span />
              </Localized>
            </Notice>
          ) : null}
          {stops.map((stop) => (
            <Notice key={stop.code} tone="warn">
              <ErrorMessage item={stop}>
                <span />
              </ErrorMessage>
            </Notice>
          ))}
          {questions.map((question) => {
            const stem = nameStemOf(question.key);
            return stem === null ? (
              <DraftQuestion
                key={question.key}
                compact
                draftId={draftId}
                about={{ name: card.name ?? row.name, action: card.action }}
                figure={figureOf(card, question.key)}
                question={question}
                partnerKey={textOf(card, `p${shareRowOf(question.key) ?? ''}_partner`)}
                onAnswer={answer}
              />
            ) : (
              <NameQuestion
                key="names"
                card={card}
                stem={stem}
                onAnswer={answer}
                current={() =>
                  useListStore
                    .getState()
                    .open?.rows.find((entry) => entry.row.card.draft_id === draftId)?.row.card
                }
              />
            );
          })}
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
                if (choice.type === 'match') {
                  void answer(answered.current ?? questions[0]?.key ?? 'party', {
                    choice: choice.key,
                  });
                }
              }}
              busy={false}
            />
          )}
          {/* The row's form runs the screen's own preview and save; it draws only what needs saying (short mode). */}
          <div
            hidden={!detail}
            data-slot="assistant-list-row-detail"
            className="flex flex-col gap-1"
          >
            <ShortProvider value={short}>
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
            </ShortProvider>
          </div>
        </>
      )}
    </li>
  );
}
