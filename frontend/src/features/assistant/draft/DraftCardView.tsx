// The entry card of the question panel (plan 113 Section 6 and 7, PRD FR-7.94, FR-7.97): the assistant has
// prepared an entry and the Owner checks it here and saves it with one press. This is the shell: its header,
// the question when a compulsory input is missing, the small form of the action (`forms/`, with its boxes and
// its effect), the buttons, and the states after it (saved, left, expired).
//
// - The card is pinned above the question box, which never moves (FR-7.73): in a short window the conversation gives
//   its room to the card (the dock hides it), and the card grows to fill it, so the box stays at the bottom.
// - The buttons (Never mind, Save) are in the card's header row, which never scrolls. Only the body under it does, when
//   a card with share rows or goods lines is taller than the window (PRD FR-7.97). The panel takes its form size while
//   a card is open (`data-size='form'`, see AssistantDock).
// - Keys: `Enter` moves between boxes (the form), `F10` saves, `Esc` leaves (asks first if something was typed).
//   Backspace and Delete only delete (FR-7.91). The window never calls its own key handlers on the screen under it.
// - The focus starts on the first missing compulsory box, or on the Save button when nothing is missing; when
//   the save needs a yes (a warning, cash below zero) it starts on "Go back" (FR-6.7).
// - The card holds nothing the backend did not send or the Owner did not type (CLAUDE.md rule 11), and it
//   works out no money (rule 1). A language switch keeps every box (F39): the text is in the card store.

import { Localized, useLocalization } from '@fluent/react';
import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import type { UiError } from '../../../bindings/UiError';
import { matchesShortcut, SHORTCUTS, useEscape } from '../../../shared/keyboard';
import { Button, Notice } from '../../../shared/ui';
import { useAssistantRunner } from '../hooks';
import { ReplyBody } from '../components/ReplyBody';
import { useCardStore, type OpenCard } from './card-store';
import { useLanguage } from '../../../shared/i18n';
import { ActionForm } from './ActionForm';
import { headingOf } from './edit/heading';
import { isPicking } from './edit/model';
import { hasForm } from './form-of';
import { DraftQuestion } from './DraftQuestion';
import { shareRowOf } from './choice-words';
import { DraftSavedLine } from './DraftSavedLine';
import type { DraftSaveFn } from './forms/types';
import type { AskReply } from '../../../bindings/AskReply';
import { closeOnBackend, useCardExpiry, useCardRunner, useCardSync } from './hooks';
import { openQuestionOf, textOf } from './model';

/** The first compulsory box that is still empty, for the form to put the cursor in. */
function firstMissingKey(open: OpenCard): string | null {
  const [named] = open.card.missing;
  if (named !== undefined) return named;
  const empty = open.card.fields.find((field) => field.required && field.text === '');
  return empty?.key ?? null;
}

/** Something the Owner typed or chose in a box: leaving then asks first (plan 113 Section 7.3). */
function hasTyping(open: OpenCard): boolean {
  return open.card.fields.some((field) => field.source === 'card' && field.text !== '');
}

/** The card as it is now, with its own small state (the leave question, the reply to a question). One per draft. */
function CardBody({ open }: { open: OpenCard }) {
  const { l10n } = useLocalization();
  const language = useLanguage();
  const runner = useCardRunner();
  const chat = useAssistantRunner();
  // The voucher that waited for this new account comes back once the account is saved (plan 113 X1, PRD FR-7.94): the
  // backend kept it and its amount, and a new start of that action in this conversation gives the voucher card.
  const comesBack = useRef(false);
  const saveFn = useRef<DraftSaveFn | null>(null);
  const root = useRef<HTMLElement>(null);
  const [asking, setAsking] = useState(false);
  // What the last answer came back with besides the card: words (a name that matches nothing) or a refusal.
  const [other, setOther] = useState<{ reply: AskReply | null; error: UiError | null }>({
    reply: null,
    error: null,
  });

  const needsConfirm = open.form?.needsConfirm === true;
  const ready = open.form?.ready === true;
  const saving = open.form?.saving === true;
  const { stage } = open;
  const then = open.card.then;
  useEffect(() => {
    if (stage !== 'saved' || then === undefined || comesBack.current) return;
    comesBack.current = true;
    chat.write(then, open.saved?.named);
  }, [stage, then, chat, open.saved]);
  const nothingMissing = firstMissingKey(open) === null;

  const askOrLeave = () => {
    if (open.stage === 'open' && hasTyping(open)) setAsking(true);
    else runner.leave();
  };

  // Esc leaves the card: it asks first when something was typed. It answers before the panel's own Esc, which
  // would close the whole window (FR-7.18), because it registers later.
  useEscape(
    'overlay',
    () => {
      const current = useCardStore.getState().open;
      if (current === null) return;
      if (current.stage !== 'open' || !hasTyping(current)) runner.leave();
      else setAsking(true);
    },
    () => root.current?.contains(document.activeElement) === true,
  );

  // The focus: "Go back" when the save needs a yes, else the Save button once everything is filled.
  useEffect(() => {
    if (stage !== 'open') return;
    if (needsConfirm) root.current?.querySelector<HTMLElement>('[data-draft-back] button')?.focus();
    else if (ready && nothingMissing) {
      const active = document.activeElement;
      // Never take the focus from a box the Owner is typing in.
      if (!(active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement)) {
        root.current?.querySelector<HTMLElement>('[data-draft-save] button')?.focus();
      }
    }
    // The focus moves when the state changes, not on every typed letter.
  }, [needsConfirm, ready, nothingMissing, stage]);

  // "which one?" is only its question: there is nothing to save until the entry is picked.
  const picking = isPicking(open.card);
  const canSave = !picking && hasForm(open.card);
  const question = open.stage === 'open' ? openQuestionOf(open.card) : null;
  const doSave = (confirmed: boolean) => {
    void runner.save(saveFn.current, confirmed);
  };
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    // F10 saves this card. The screen under the panel has its own F10, which must not also fire.
    if (open.stage === 'open' && matchesShortcut(event.nativeEvent, SHORTCUTS.save)) {
      event.preventDefault();
      event.stopPropagation();
      if (ready && !saving) doSave(needsConfirm);
    }
  };

  return (
    <section
      ref={root}
      aria-label={l10n.getString('assistant-draft-label')}
      data-slot="assistant-draft"
      onKeyDown={onKeyDown}
      className="flex min-h-0 shrink flex-col gap-2 border-t border-border bg-surface px-4 py-2 short:grow short:py-1 shortest:gap-1"
    >
      {/* Fixed: only the body under it scrolls, so Save and Never mind are always in view (PRD FR-7.97). */}
      <header className="flex shrink-0 items-center justify-between gap-3">
        {/* A change reads in amber, as the band of an edit screen does. */}
        <h2
          className={open.card.mode === 'edit' ? 'type-lead text-warn' : 'type-lead text-ink'}
          data-slot="assistant-draft-title"
        >
          {headingOf(open.card, l10n, language)}
        </h2>
        {open.stage === 'open' ? (
          <div className="flex flex-wrap items-center justify-end gap-2">
            <span>
              <Button variant="secondary" onClick={askOrLeave}>
                <Localized id="assistant-draft-leave" />
              </Button>
            </span>
            {!canSave ? null : needsConfirm ? (
              <span data-draft-back="">
                <Button
                  variant="secondary"
                  onClick={() => {
                    root.current?.querySelector<HTMLElement>('input')?.focus();
                  }}
                >
                  <Localized id="assistant-draft-back" />
                </Button>
              </span>
            ) : null}
            {!canSave ? null : (
              <span data-draft-save="">
                <Button
                  shortcut={SHORTCUTS.save}
                  disabled={!ready}
                  busy={saving}
                  onClick={() => {
                    doSave(needsConfirm);
                  }}
                >
                  <Localized
                    id={needsConfirm ? 'assistant-draft-save-anyway' : 'assistant-draft-save'}
                  />
                </Button>
              </span>
            )}
          </div>
        ) : (
          <Button variant="secondary" onClick={askOrLeave}>
            <Localized id="assistant-draft-close" />
          </Button>
        )}
      </header>
      {/* Between the header and the body, so it is in view however far the body is scrolled. */}
      {asking && open.stage === 'open' ? (
        <Notice
          tone="warn"
          action={
            <span className="flex gap-2">
              <Button onClick={runner.leave}>
                <Localized id="assistant-draft-leave-yes" />
              </Button>
              <Button
                variant="secondary"
                onClick={() => {
                  setAsking(false);
                  // The focus goes back into the card, so Esc still answers here (FR-7.18).
                  root.current?.querySelector<HTMLElement>('input')?.focus();
                }}
              >
                <Localized id="assistant-draft-leave-no" />
              </Button>
            </span>
          }
        >
          <Localized id="assistant-draft-leave-ask">
            <span />
          </Localized>
        </Notice>
      ) : null}
      <div
        data-slot="assistant-draft-body"
        className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto shortest:gap-1"
      >
        {open.stage === 'saved' && open.saved !== null ? (
          <DraftSavedLine saved={open.saved} onAnother={runner.leave} />
        ) : open.stage === 'ended' ? (
          <Notice tone="info">
            <Localized
              id={open.ended === 'expired' ? 'assistant-draft-expired' : 'assistant-draft-left'}
            >
              <span />
            </Localized>
          </Notice>
        ) : !picking && !hasForm(open.card) ? (
          <Notice tone="info">
            <Localized id="assistant-draft-unsupported">
              <span />
            </Localized>
          </Notice>
        ) : (
          <>
            {question === null ? null : (
              <DraftQuestion
                question={question}
                partnerKey={textOf(open.card, `p${shareRowOf(question.key) ?? ''}_partner`)}
                onAnswer={(key, answer) => {
                  void runner.answer(key, answer).then(setOther);
                }}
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
                // A button of "which one?" or "not found" answers the card's own question.
                onPick={(_entryId, choice) => {
                  if (choice.type !== 'match') return;
                  void runner
                    .answer(question?.key ?? 'party', { choice: choice.key })
                    .then(setOther);
                }}
                busy={false}
              />
            )}
            {picking ? null : (
              <ActionForm
                card={open.card}
                onChange={(key, text) => {
                  useCardStore.getState().setField(key, text, Date.now());
                }}
                onState={useCardStore.getState().setForm}
                registerSave={(save) => {
                  saveFn.current = save;
                }}
                autoFocusKey={firstMissingKey(open)}
              />
            )}
          </>
        )}
      </div>
    </section>
  );
}

export function DraftCardView() {
  const open = useCardStore((state) => state.open);
  const waiting = useCardStore((state) => state.waiting);
  useCardExpiry();
  // What the Owner types in a box the warnings depend on is told to the backend, so they follow the card.
  useCardSync();
  // A new draft starts with no old question, no old leave-box and no old save: the key makes it a new body.
  const body = open === null ? null : <CardBody key={open.card.draft_id} open={open} />;
  if (waiting === null) return body;
  // A new write request came while a card is open (plan 113 Section 6): ask before the first is lost. The first
  // card stays on screen under the question, so the Owner sees what he would leave.
  return (
    <>
      <div className="shrink-0 border-t border-border bg-surface px-4 py-3">
        <Notice
          tone="warn"
          action={
            <span className="flex gap-2">
              <Button
                onClick={() => {
                  const left = useCardStore.getState().swapToWaiting(Date.now());
                  if (left?.stage === 'open') closeOnBackend(left.card.draft_id, 'left');
                }}
              >
                <Localized id="assistant-draft-waiting-yes" />
              </Button>
              <Button variant="secondary" onClick={useCardStore.getState().dropWaiting}>
                <Localized id="assistant-draft-waiting-no" />
              </Button>
            </span>
          }
        >
          <Localized id="assistant-draft-waiting">
            <span />
          </Localized>
        </Notice>
      </div>
      {body}
    </>
  );
}
