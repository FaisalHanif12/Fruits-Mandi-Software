// The body of one reply (PRD FR-7.74, FR-7.76, FR-7.77, FR-7.79, FR-7.81, FR-7.82), one design for each
// outcome: an answer (also an estimate and advice), "do you mean ...?", which one, not found, need dates, need party,
// locked, outside the books, change refused, not understood, checks failed, records differ, limit
// reached, offline and error. The words of every state that is not an answer are the panel's own, from
// Fluent (NFR-URD-4). The model's words only appear inside an answer, under the checks of FR-7.76.

import { Localized, useLocalization } from '@fluent/react';
import { useEffect, useRef } from 'react';
import type { AskReply } from '../../../bindings/AskReply';
import type { DraftAction } from '../../../bindings/DraftAction';
import type { EntryScreen } from '../../../bindings/EntryScreen';
import type { EntryRoute } from '../../../bindings/EntryRoute';
import type { FailureKind } from '../../../bindings/FailureKind';
import type { PickChoice } from '../../../bindings/PickChoice';
import type { StopReason } from '../../../bindings/StopReason';
import { fullFormRefusesToo, uiErrorOf } from '../../../shared/api';
import { displayName, useLanguage } from '../../../shared/i18n';
import { Button, ErrorNotice, Notice, PartnerLockedBox, RUNNING_NUMBER } from '../../../shared/ui';
import { usePartnerCodeStatus } from '../../partners';
import { isMainScreen, useAssistantNavigation } from '../navigation';
import type { DockEntry } from '../store';
import { AnswerBlock } from './AnswerBlock';
import { ConfirmChoices } from './ConfirmChoices';
import { AnswerTableView } from './AnswerTableView';
import { AnswerText } from './AnswerText';
import { NameWithCode } from './AnswerText';
import { OptionsList } from './OptionsList';
import { SourceButtons } from './SourceFooter';
import { Figure } from './Figure';
import { StepLines } from './StepLines';
import { AccountMadeLine } from '../draft/DraftChatLine';
import { EditRefusalView } from '../draft/edit/EditRefusalView';
import { ListChatLine } from '../draft/list/ListChatLine';
import { refusalOf } from '../draft/edit/model';
import { useListContext } from '../../analytics';

/** The reviewed words for a failed model call (D6 Section 2, `FailureKind`). */
export function failureMessageId(kind: FailureKind): string {
  return `assistant-failure-${kind.replaceAll('_', '-')}`;
}

interface ReplyBodyProps {
  entry: DockEntry;
  /** A suggested next question, or "ask again": sent as a new question. */
  onAsk: (text: string) => void;
  /** A choice for a question that waits. */
  onPick: (entryId: number, choice: PickChoice) => void;
  /** A write chip: the "make a new account" button of a name that is in no account (plan 113 X1). */
  onWrite?: (action: DraftAction) => void;
  /** Any question is being worked on. */
  busy: boolean;
}

/** The partner section is behind its code: the box, and when the code is given the question goes on. */
function LockedView({
  entry,
  onPick,
}: {
  entry: DockEntry;
  onPick: (entryId: number, choice: PickChoice) => void;
}) {
  const status = usePartnerCodeStatus();
  const unlocked = status.data?.unlocked === true;
  const sent = useRef(false);
  const { id } = entry;
  // After the code the paused tool calls run and the model goes on, once, with no new count.
  useEffect(() => {
    if (unlocked && !sent.current) {
      sent.current = true;
      onPick(id, { type: 'partner_code' });
    }
  }, [unlocked, id, onPick]);
  // The box is the partner section's own: "Enter the code" (PRD FR-7.82, FR-17.11).
  return <PartnerLockedBox />;
}

function Failure({ reply, retry }: { reply: AskReply; retry: (() => void) | null }) {
  const { l10n } = useLocalization();
  const kind = reply.failure?.kind;
  const status = reply.failure?.http_status ?? null;
  // Every failure says the PRD line first (FR-7.81, "no answer came, try again"), then what happened in
  // its own words: a timeout, a dropped line, a wrong key. An offline question has its own first line.
  return (
    <div className="flex flex-col gap-2">
      <Notice tone={reply.outcome === 'offline' ? 'info' : 'error'}>
        <Localized id={reply.outcome === 'offline' ? 'assistant-offline' : 'assistant-error'}>
          <span />
        </Localized>
      </Notice>
      {kind === undefined ? null : (
        <p className="type-body text-ink-muted">
          {l10n.getString(failureMessageId(kind))}
          {status === null ? null : ` (${String(status)})`}
        </p>
      )}
      {reply.outcome === 'error' && retry !== null ? (
        <div>
          <Button onClick={retry}>
            <Localized id="assistant-error-retry" />
          </Button>
        </div>
      ) : null}
    </div>
  );
}

/** A figure whose two places differ: what it is, whose it is, and both values with their places. */
function Differences({ reply }: { reply: AskReply }) {
  const { l10n } = useLocalization();
  const differences = reply.answer?.differences ?? [];
  return (
    <ul className="flex list-none flex-col gap-2">
      {differences.map((difference, index) => (
        // A difference has no id of its own; its place in the list is its key.
        <li key={index} className="flex flex-col gap-1 rounded-2 border border-border p-3">
          <p className="type-label text-ink">
            {l10n.getBundle(difference.figure_id) === null
              ? null
              : l10n.getString(difference.figure_id)}
            {difference.name === null ? null : (
              <>
                {' '}
                <NameWithCode name={difference.name} />
              </>
            )}
          </p>
          <ul className="flex list-none flex-col gap-1">
            {difference.places.map((place) => (
              <li key={place.place_id} className="type-body flex items-center gap-2">
                {l10n.getBundle(place.place_id) === null ? null : (
                  <span className="text-ink-muted">{l10n.getString(place.place_id)}</span>
                )}
                <Figure cell={place.cell} dir={null} checked={false} working={null} />
              </li>
            ))}
          </ul>
        </li>
      ))}
    </ul>
  );
}

/**
 * The button of an entry route (PRD FR-7.79, FR-7.89). It opens the entry screen with the party chosen
 * and every amount empty, or, for a help answer, a main screen as it is. A main screen never carries
 * a party, so its button names the screen and not a person.
 */
function EntryButton({ route }: { route: EntryRoute }) {
  const language = useLanguage();
  const context = useListContext();
  const navigation = useAssistantNavigation();
  if (navigation === null) return null;
  const party = route.party;
  const label = isMainScreen(route.screen)
    ? context.text('assistant-open-screen')
    : party === null
      ? context.text('assistant-open-entry')
      : context.text('assistant-open-entry-party', { name: displayName(party, language) });
  return (
    <div>
      <Button
        onClick={() => {
          navigation.openEntry(route);
        }}
      >
        {label}
      </Button>
    </div>
  );
}

/**
 * The line and the button under an answer or advice that points to a screen (PRD FR-7.79, FR-7.89,
 * plan 51 F3). It does not say "I can only tell"; that title is for a refused change. An entry screen
 * says the amount stays empty. A main screen has no amount, so it has only the button.
 */
function EntryRouteView({ route }: { route: EntryRoute }) {
  return (
    <div className="flex flex-col gap-2">
      {isMainScreen(route.screen) ? null : (
        <Localized id="assistant-entry-neutral">
          <p className="type-body text-ink-muted" />
        </Localized>
      )}
      <EntryButton route={route} />
    </div>
  );
}

/**
 * The change refused line and its button (PRD FR-7.79, E98): the app never writes, so it says so, and
 * the button opens the entry screen with the party chosen and every amount empty.
 */
function ChangeRefusedView({ route }: { route: EntryRoute | null }) {
  return (
    <div className="flex flex-col gap-2">
      <Notice tone="info">
        <Localized id="assistant-change-refused">
          <span />
        </Localized>
      </Notice>
      <Localized id="assistant-change-refused-help">
        <p className="type-body text-ink-muted" />
      </Localized>
      {route === null ? null : <EntryButton route={route} />}
    </div>
  );
}

/**
 * A question that a limit stopped after it read (plan 51 B2, PRD E96): not "I did not understand" but
 * what happened, and to ask in smaller parts, with any plain tables that were read (no figure of the
 * model's, FR-7.76). A question that ran out of time (`time`, plan 55) says so and shows the same.
 */
function StoppedView({ reply, reason }: { reply: AskReply; reason: StopReason | 'time' }) {
  const tables = reply.answer?.tables ?? [];
  return (
    <div className="flex flex-col gap-3">
      <Notice tone="warn">
        <Localized id={reason === 'time' ? 'assistant-time-limit' : `assistant-stopped-${reason}`}>
          <span />
        </Localized>
      </Notice>
      {reply.answer === null || reply.answer.parts.length === 0 ? null : (
        // A party card that was read gives his name and his checked balance (plan 55 Section 3).
        <AnswerText parts={reply.answer.parts} />
      )}
      {tables.length === 0 ? null : (
        <>
          <Localized id="assistant-stopped-tables">
            <p className="type-body text-ink-muted" />
          </Localized>
          {tables.map((table) => (
            <AnswerTableView key={table.result_id} table={table} />
          ))}
        </>
      )}
      {reply.answer === null ? null : (
        <SourceButtons
          sources={reply.answer.sources}
          showMore={reply.answer.show_more}
          print={reply.answer.print}
        />
      )}
    </div>
  );
}

/**
 * "No such name" (PRD FR-7.77, plan 52 Section 8). It says which kind of record was asked for ("no seller
 * by that name"); when the name is another role's, it says what he is instead ("This name is a buyer,
 * not a seller") and offers the follow-up for that role as a button. The question is waiting for his
 * choice (the backend holds it, as for "which one?"), so the button goes on with it as a pick: it is not
 * counted again (FR-7.81). The nearest names stay, without the person already named in the line above.
 */
/** The card that makes the record a name was not found in, by the screen the reply sends the Owner to (plan 113 X1). */
const NEW_RECORD: Readonly<Partial<Record<EntryScreen, { action: DraftAction; labelId: string }>>> =
  {
    account: { action: 'account', labelId: 'assistant-not-found-new-account' },
    udhar_raqam: { action: 'money_lent_person', labelId: 'assistant-not-found-new-person' },
    alag_khata: { action: 'khata', labelId: 'assistant-not-found-new-khata' },
    phal: { action: 'agent_shop', labelId: 'assistant-not-found-new-agent-shop' },
  };

function NotFoundView({
  reply,
  onPick,
  onWrite,
  entryId,
  busy,
}: {
  reply: AskReply;
  onPick: (entryId: number, choice: PickChoice) => void;
  onWrite?: ((action: DraftAction) => void) | undefined;
  entryId: number;
  busy: boolean;
}) {
  const language = useLanguage();
  const context = useListContext();
  const found = reply.found_as;
  const options =
    found === undefined
      ? reply.options
      : reply.options.filter((option) => option.key !== found.key);
  let lead;
  if (found !== undefined && reply.asked_role !== undefined) {
    const followUp = context.text('assistant-found-as-ask', {
      found: found.role,
      name: displayName(found.name, language),
    });
    lead = (
      <div className="flex flex-col gap-2">
        <p className="type-lead text-ink">
          {context.text('assistant-found-as-other', {
            asked: context.text(`assistant-role-${reply.asked_role}`),
            found: context.text(`assistant-role-${found.role}`),
          })}
        </p>
        <div>
          <Button
            disabled={busy}
            onClick={() => {
              onPick(entryId, { type: 'match', key: found.key });
            }}
          >
            {followUp}
          </Button>
        </div>
      </div>
    );
  } else if (reply.asked_role !== undefined) {
    lead = (
      <p className="type-lead text-ink">
        {context.text('assistant-not-found-role', { role: reply.asked_role })}
      </p>
    );
  } else {
    lead = (
      <Localized id="assistant-not-found">
        <p className="type-lead text-ink" />
      </Localized>
    );
  }
  const newRecord =
    reply.entry_route === null ? null : (NEW_RECORD[reply.entry_route.screen] ?? null);
  return (
    <div className="flex flex-col gap-2">
      {lead}
      {options.length === 0 ? null : (
        <>
          <Localized id="assistant-not-found-closest">
            <p className="type-body text-ink-muted" />
          </Localized>
          <OptionsList
            options={options}
            onPick={(key) => {
              onPick(entryId, { type: 'match', key });
            }}
          />
        </>
      )}
      {onWrite !== undefined && newRecord !== null ? (
        // A voucher asked for a name that is in no account: the new record's card is one press away (plan 113 X1).
        <div>
          <Button
            disabled={busy}
            onClick={() => {
              onWrite(newRecord.action);
            }}
          >
            <Localized id={newRecord.labelId} />
          </Button>
        </div>
      ) : null}
    </div>
  );
}

/** True for a reply with nothing to say in the conversation: only a card or a list was opened (plan 114 D3). */
export function saysNothing(entry: DockEntry): boolean {
  const { reply } = entry;
  if (entry.working || entry.error !== null || reply?.outcome !== 'draft') return false;
  if (reply.answer !== null || refusalOf(reply) !== undefined) return false;
  if (reply.list !== undefined) return reply.list.rows.length > 0;
  return !(entry.asked.type === 'write' && entry.asked.saved !== undefined);
}

/** What a "make a new one first" button says, by the card it opens (plan 114 18): the screens' own words. */
const START_LABELS: Partial<Record<DraftAction, string>> = {
  trip_new: 'trips-new',
  garden_new: 'gardens-new',
};

export function ReplyBody({ entry, onAsk, onPick, onWrite, busy }: ReplyBodyProps) {
  const navigation = useAssistantNavigation();
  const reply = entry.reply;

  if (entry.working) {
    // A question that waited and goes on (after a choice or the code) says so.
    return <StepLines steps={entry.steps} />;
  }
  if (entry.error !== null) {
    const codes = entry.error.errors.map((item) => item.code);
    const settings =
      codes.includes('ERR_ASSISTANT_OFF') || codes.includes('ERR_ASSISTANT_KEY_MISSING');
    return (
      <div className="flex flex-col gap-2">
        <ErrorNotice error={uiErrorOf(entry.error)} />
        {settings && navigation !== null ? (
          <div>
            <Button onClick={navigation.openSettings}>
              <Localized id="assistant-open-settings" />
            </Button>
          </div>
        ) : null}
      </div>
    );
  }
  if (reply === null) return null;
  // An edit that gets no card says why in fixed words, with the entry one press away (plan 113 Section 11 point 6).
  const refusal = refusalOf(reply);
  if (refusal !== undefined) {
    // A stop (plan 114 17.6 and 18) has no entry to open: the new trip or garden's card when there is none open, else
    // the full form to write it in.
    const form = refusal.entry === null ? reply.entry_route : null;
    const start = form?.start ?? null;
    const startLabel = start === null ? undefined : START_LABELS[start];
    if (start !== null && startLabel !== undefined && onWrite !== undefined) {
      return (
        <div className="flex flex-col items-start gap-2">
          <EditRefusalView refusal={refusal} />
          <Button
            disabled={busy}
            onClick={() => {
              onWrite(start);
            }}
          >
            <Localized id={startLabel} />
          </Button>
        </div>
      );
    }
    return form === null || navigation === null || fullFormRefusesToo(refusal.error) ? (
      <EditRefusalView refusal={refusal} />
    ) : (
      <div className="flex flex-col items-start gap-2">
        <EditRefusalView refusal={refusal} />
        <Button
          onClick={() => {
            navigation.openEntry(form);
          }}
        >
          <Localized id="assistant-line-full-form" />
        </Button>
      </div>
    );
  }

  switch (reply.outcome) {
    case 'answered':
    case 'estimate':
    case 'advice':
      return reply.answer === null ? null : (
        // An answer or advice that points to a screen carries its route: a help answer to a main
        // screen (FR-7.89), or a question that also asked for a change (E98). The neutral line and the
        // button come right under the answer's words. An estimate never has it.
        <AnswerBlock
          answer={reply.answer}
          outcome={reply.outcome}
          onAsk={onAsk}
          busy={busy}
          general={reply.answer.general_advice}
          afterText={
            reply.outcome === 'estimate' || reply.entry_route === null ? null : (
              <EntryRouteView route={reply.entry_route} />
            )
          }
        />
      );
    case 'confirm':
      // Which of two readings was meant: the app asks before any figure (plan 107 2b). The question
      // is the backend's words; Yes or No goes on with the same question, counted no more.
      return (
        <div className="flex flex-col gap-2">
          <AnswerText parts={reply.answer?.parts ?? []} />
          <ConfirmChoices
            options={reply.confirm ?? []}
            onPick={(key) => {
              onPick(entry.id, { type: 'match', key });
            }}
          />
        </div>
      );
    case 'which_one':
      return (
        <div className="flex flex-col gap-2">
          <Localized id="assistant-which-one">
            <p className="type-lead text-ink" />
          </Localized>
          <OptionsList
            options={reply.options}
            onPick={(key) => {
              onPick(entry.id, { type: 'match', key });
            }}
          />
          {reply.more_options ? (
            <Localized id="assistant-which-one-more">
              <p className="type-body text-ink-muted" />
            </Localized>
          ) : null}
        </div>
      );
    case 'not_found':
      return (
        <NotFoundView
          reply={reply}
          onPick={onPick}
          onWrite={onWrite}
          entryId={entry.id}
          busy={busy}
        />
      );
    case 'need_dates':
      return (
        <Notice tone="info">
          <Localized id="assistant-need-dates">
            <span />
          </Localized>
        </Notice>
      );
    case 'need_party':
      return (
        <Notice tone="info">
          <Localized id="assistant-need-party">
            <span />
          </Localized>
        </Notice>
      );
    case 'locked':
      return <LockedView entry={entry} onPick={onPick} />;
    case 'outside_books':
      return (
        <div className="flex flex-col gap-2">
          <Notice tone="info">
            <Localized id="assistant-outside-books">
              <span />
            </Localized>
          </Notice>
          {reply.answer === null || reply.answer.parts.length === 0 ? null : (
            // What the app does not keep, in a plain line (plan 55 Section 7), above the nearest thing it does.
            <AnswerText parts={reply.answer.parts} />
          )}
          {reply.answer === null || reply.answer.sources.length === 0 ? null : (
            <>
              <Localized id="assistant-outside-books-nearest">
                <p className="type-body text-ink-muted" />
              </Localized>
              <SourceButtons sources={reply.answer.sources} />
            </>
          )}
        </div>
      );
    case 'change_refused':
      return <ChangeRefusedView route={reply.entry_route} />;
    case 'not_understood':
      return reply.stop_reason === null ? (
        <Notice tone="info">
          <Localized id="assistant-not-understood">
            <span />
          </Localized>
        </Notice>
      ) : (
        <StoppedView reply={reply} reason={reply.stop_reason} />
      );
    case 'time_limit':
      // The question ran out of time after it read (plan 55 Section 3): the plain tables of what was
      // read, with their sources, and no figure of the model's.
      return <StoppedView reply={reply} reason="time" />;
    case 'checks_failed':
      // The records the model read, as plain tables with their sources and no figure of the model's.
      return (
        <div className="flex flex-col gap-3">
          <Notice tone="warn">
            <Localized id="assistant-checks-failed">
              <span />
            </Localized>
          </Notice>
          {reply.answer?.tables.map((table) => (
            <AnswerTableView key={table.result_id} table={table} />
          ))}
          {reply.answer === null ? null : (
            <SourceButtons
              sources={reply.answer.sources}
              showMore={reply.answer.show_more}
              print={reply.answer.print}
            />
          )}
        </div>
      );
    case 'records_differ':
      return (
        <div className="flex flex-col gap-3">
          <Notice tone="error">
            <Localized id="assistant-records-differ">
              <span />
            </Localized>
          </Notice>
          <Differences reply={reply} />
          {reply.answer === null ? null : (
            <SourceButtons
              sources={reply.answer.sources}
              showMore={reply.answer.show_more}
              print={reply.answer.print}
            />
          )}
        </div>
      );
    case 'limit_reached':
      return (
        <Notice tone="warn">
          <Localized
            id="assistant-limit-reached"
            vars={{ limit: String(reply.limit) }}
            elems={RUNNING_NUMBER}
          >
            <span />
          </Localized>{' '}
          <Localized id="assistant-limit-chips">
            <span />
          </Localized>
        </Notice>
      );
    case 'draft': {
      // The card is pinned above the question box; the chat only says what was opened (plan 113 S4).
      // The card is the reply: no line announces it (plan 114 Section 16 D3). Said besides it: that no list could be
      // made, and that the account a voucher waited for was made first.
      const { list } = reply;
      const prepared =
        list !== undefined ? (
          list.rows.length === 0 ? (
            <ListChatLine />
          ) : null
        ) : entry.asked.type === 'write' && entry.asked.saved !== undefined ? (
          <AccountMadeLine name={entry.asked.saved} />
        ) : null;
      if (reply.answer === null) return prepared;
      // One message asked something and wrote something (plan 114 S19): the answer, then what was prepared.
      return (
        <div className="flex flex-col gap-3">
          <AnswerBlock
            answer={reply.answer}
            outcome="answered"
            onAsk={onAsk}
            busy={busy}
            general={reply.answer.general_advice}
          />
          {prepared}
        </div>
      );
    }
    case 'offline':
    case 'error':
      return (
        <Failure
          reply={reply}
          retry={
            entry.asked.type === 'text'
              ? () => {
                  onAsk(entry.asked.type === 'text' ? entry.asked.text : '');
                }
              : null
          }
        />
      );
  }
}
