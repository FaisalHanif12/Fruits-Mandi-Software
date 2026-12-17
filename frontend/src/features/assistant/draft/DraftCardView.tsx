// The entry of the question panel as one short line (plan 114 Section 5, PRD FR-7.94, FR-7.97, FR-7.98): the assistant
// has prepared an entry and the Owner checks it here and saves it with one press. The panel never shows the entry's
// form. The line says what it is (its kind, who it is about, the amount, the date when it is not today, what else the
// app read), the next line what it does (the balance before and after, cash), and a question stands alone under it when
// something is missing. "مکمل فارم" opens the entry's own screen filled in. An edit shows its old and new values and only
// the reason and the masked sign (FR-7.100).
//
// - The form of the action stays mounted, in its short mode: it runs the screen's own preview and save, and draws only
//   the effect, the warnings and what a save refused (`forms/short.tsx`).
// - The card is pinned above the question box, which never moves (FR-7.73). The line and its buttons never scroll away:
//   only the body between them scrolls, when an effect is long.
// - Keys: `F10` saves, `Esc` leaves. Backspace and Delete only delete (FR-7.91). The window never calls its own key
//   handlers on the screen under it.
// - A warned entry is saved only after the Owner's own "ہاں، پھر بھی" (FR-7.99), on the line of the warning.
// - The card holds nothing the backend did not send or the Owner did not type (CLAUDE.md rule 11), and it works out no
//   money (rule 1). A language switch keeps everything (F39): the text is in the card store and in `typed.ts`.
// - What he typed counts (plan 114 Section 20): Save first sends the typed answers, and saves in the same press only
//   when what he sees is what is saved. A locked Save says in one line what is missing.

import { Localized, useLocalization } from '@fluent/react';
import { X } from 'lucide-react';
import { useEffect, useId, useMemo, useRef, useState, type KeyboardEvent } from 'react';
import type { AskReply } from '../../../bindings/AskReply';
import type { UiError } from '../../../bindings/UiError';
import { matchesShortcut, SHORTCUTS, useEscape } from '../../../shared/keyboard';
import { fullFormRefusesToo } from '../../../shared/api';
import { useSmoothHeight } from '../../../shared/hooks';
import { Button, LinkButton, Notice } from '../../../shared/ui';
import { useAssistantRunner } from '../hooks';
import { useAssistantNavigation } from '../navigation';
import { ReplyBody } from '../components/ReplyBody';
import { useCardStore, type OpenCard } from './card-store';
import { checkCovers, isConfirmed, signatureOf } from './card-fields';
import { useLanguage } from '../../../shared/i18n';
import { ActionForm } from './ActionForm';
import { headingOf } from './edit/heading';
import { isPicking } from './edit/model';
import { OpenEntry } from './edit/OpenEntry';
import { hasForm } from './form-of';
import { DraftQuestion } from './DraftQuestion';
import { shareRowOf } from './choice-words';
import { DraftSavedLine, SavedLinks } from './DraftSavedLine';
import { ShortProvider } from './forms/short';
import type { DraftSaveFn } from './forms/types';
import { useCardExpiry, useCardRunner, useCardSync } from './hooks';
import { EntryLine } from './line/EntryLine';
import { QueuedEntries } from './line/QueuedEntries';
import { Yes } from './line/Yes';
import {
  AMOUNT_CHECK,
  figureOf,
  isRecordAction,
  nameStemOf,
  nextOnLeave,
  textOf,
  titleIdOf,
  waitsOnChoice,
} from './model';
import { NameQuestion } from './NameQuestion';
import { flushTyped, keepFocus, missingWordsOf, savesNow, whenRead } from './save-press';
import { boxesOf, holdsTyped, unread, useTypedStore, type Answered } from './typed';

/** The first compulsory box that is still empty, for the question to know what is missing. */
function firstMissingKey(open: OpenCard): string | null {
  const [named] = open.card.missing;
  if (named !== undefined) return named;
  const empty = open.card.fields.find((field) => field.required && field.text === '');
  return empty?.key ?? null;
}

/** The button that opens the entry's own screen: filled in for a new entry, the saved entry for a change. */
function FullFormButton({ open, send }: { open: OpenCard; send: () => Promise<void> }) {
  const navigation = useAssistantNavigation();
  const [failed, setFailed] = useState(false);
  const { card } = open;
  // A kind that was not said has no screen yet: the question below it is the only way on (plan 114 S8).
  if (navigation === null || isPicking(card) || card.action === 'entry') return null;
  if (card.mode === 'edit') {
    return card.entity_id === null ? null : (
      <span className="ms-auto">
        <OpenEntry quiet target={{ id: card.entity_id, action: card.action }} />
      </span>
    );
  }
  return (
    <span className="ms-auto flex flex-col items-end gap-1">
      <LinkButton
        onClick={() => {
          // What he typed goes to the full form too.
          void send()
            .then(() => navigation.openCard(useCardStore.getState().open?.card ?? card))
            .then((opened) => {
              setFailed(!opened);
            });
        }}
      >
        <Localized id="assistant-line-full-form" />
      </LinkButton>
      {failed ? (
        <Localized id="assistant-line-open-failed">
          <span className="type-label text-warn" />
        </Localized>
      ) : null}
    </span>
  );
}

/** The card as it is now, with its own small state (the reply to a question). One per draft. */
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
  useSmoothHeight(root);
  // How many warning lines on the screen carry the "ہاں، پھر بھی" button themselves (none: the footer does).
  const [claims, setClaims] = useState(0);
  const inline = claims > 0;
  // What the last answer came back with besides the card: words (a name that matches nothing) or a refusal.
  const [other, setOther] = useState<{ reply: AskReply | null; error: UiError | null }>({
    reply: null,
    error: null,
  });
  // A press of Save that is sending typed answers: a second press does nothing meanwhile.
  const pressing = useRef(false);
  const [sending, setSending] = useState(false);

  const needsConfirm = open.form?.needsConfirm === true;
  const confirmed = isConfirmed(open.yes, open.card);
  // "Is this amount right?" is on screen: its one yes is also the yes to the warnings about the amount.
  const covered = checkCovers(open.card, open.form);
  const ready = open.form?.ready === true && !waitsOnChoice(open.card);
  const saving = open.form?.saving === true;
  // The form still reads what is on the card (or has not yet spoken about the card as it is now).
  const reading =
    open.form?.reading === true ||
    (open.form?.of !== undefined && open.form.of !== signatureOf(open.card));
  // The boxes of the card: what it asks, and every box that still holds his words though the card has moved on.
  const texts = useTypedStore((state) => state.texts);
  const names = useTypedStore((state) => state.names);
  const askedBoxes = useTypedStore((state) => state.questions);
  const typedNow = { texts, names, questions: askedBoxes };
  // A question box holds words the app has not read: Save sends them.
  const held = open.stage === 'open' && holdsTyped(open.card, typedNow);
  const { questions, emptied } = useMemo(
    () =>
      open.stage === 'open'
        ? boxesOf(open.card, { texts, names, questions: askedBoxes })
        : { questions: [], emptied: undefined },
    [open.stage, open.card, texts, names, askedBoxes],
  );
  const { stage } = open;
  const then = open.card.then;
  // "رہنے دیں": the card ends. The next entry of the same message still comes (plan 114 batch 3).
  const leave = () => {
    const now = useCardStore.getState().open;
    const next = now?.stage === 'open' ? nextOnLeave(now.card) : null;
    runner.leave();
    if (next !== null) chat.write(next);
  };
  useEffect(() => {
    if (stage !== 'saved' || then === undefined || comesBack.current) return;
    comesBack.current = true;
    chat.write(then, open.saved?.named);
  }, [stage, then, chat, open.saved]);
  const nothingMissing = firstMissingKey(open) === null;
  // The questions on the card now, as one string, so the focus goes to the first of them when one is answered.
  const asked =
    questions.length === 0
      ? undefined
      : questions.map((question) => `${question.key}:${question.ask}`).join(' ');
  // The box last answered: "which one?" under the card answers that one again.
  const answered = useRef<string | null>(null);
  // The last answer was sent by leaving its box: he has gone somewhere, and the card does not pull him back.
  const leftByHim = useRef(false);

  // Esc leaves the card (nothing is saved). It answers before the panel's own Esc, which would close the whole window
  // (FR-7.18), because it registers later.
  useEscape(
    'overlay',
    () => {
      leave();
    },
    () => root.current?.contains(document.activeElement) === true,
  );

  // The focus: the "ہاں، پھر بھی" button when the entry has a warning, else the Save button once nothing is missing, so
  // the one press (Enter or F10) is under the cursor the moment the line is ready (plan 114 item 10).
  useEffect(() => {
    if (stage !== 'open') return;
    const active = document.activeElement;
    if (leftByHim.current && active !== document.body) return;
    // Never take the focus from a box the Owner is typing in. An empty box (the question box after his message was
    // sent) is not typing: the focus goes to the button that is the one press, and a key he types goes to the
    // question box again (the dock sends it there).
    const typing =
      (active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement) &&
      active.value !== '';
    if (typing) return;
    // "No, the amount is not right": the amount to type again comes before anything else.
    const retype =
      answered.current === AMOUNT_CHECK
        ? root.current?.querySelector<HTMLElement>('[data-draft-question="amount"]')
        : null;
    if (retype === null && needsConfirm && !confirmed && !covered) {
      root.current?.querySelector<HTMLElement>('[data-yes] button')?.focus({ preventScroll: true });
    } else if (asked !== undefined) {
      // The card asks something: its box, or its first button (plan 114 Section 16 D6).
      const first = retype ?? root.current?.querySelector<HTMLElement>('[data-draft-question]');
      (
        first?.querySelector<HTMLElement>('input') ?? first?.querySelector<HTMLElement>('button')
      )?.focus({ preventScroll: true });
    } else if (ready && nothingMissing) {
      root.current
        ?.querySelector<HTMLElement>('[data-draft-save] button')
        ?.focus({ preventScroll: true });
    }
    // The focus moves when the state changes, not on every typed letter.
  }, [needsConfirm, confirmed, covered, ready, nothingMissing, stage, asked]);

  // "which one?" is only its question: there is nothing to save until the entry is picked.
  const picking = isPicking(open.card);
  // "Receipt, payment or advance?": a card with no form that only asks (plan 114 S8, the action `entry`).
  const asksKind = open.card.action === 'entry';
  const canSave = !picking && hasForm(open.card);
  // A warned entry waits for his yes: the press that saves is then his second, and it is on the screen (FR-7.99).
  const canPress = ready && (!needsConfirm || confirmed) && !saving;
  // Only the reading is left: nothing is asked, no yes is owed and the form names nothing it misses.
  const onlyReading =
    reading &&
    nothingMissing &&
    questions.length === 0 &&
    open.form?.needs === undefined &&
    (!needsConfirm || confirmed);
  // Save is pressable when the card is ready, while a box holds what he typed, and while the card is still read. A box
  // he emptied while it was being read locks it: what the card holds is then not what he sees.
  const pressable =
    !saving && !sending && emptied === undefined && (canPress || held || onlyReading);
  // The answer of a question or of a name box, and what came back besides the card.
  const answerFor = (
    key: string,
    given: { text: string } | { choice: string },
    left = false,
  ): Promise<Answered> => {
    answered.current = key;
    leftByHim.current = left;
    return runner.answer(key, given).then((result) => {
      setOther(result);
      return result;
    });
  };
  const draftId = open.card.draft_id;
  const cardNow = () => {
    const now = useCardStore.getState().open;
    return now?.stage === 'open' && now.card.draft_id === draftId ? now : null;
  };
  /** Sends what he typed; true when it may be saved in the same press. */
  const sendHeld = () => flushTyped(draftId, () => cardNow()?.card, answerFor);
  // One press: what he typed is sent first, and saved in the same press only when what he sees is what is saved
  // (plan 114 Section 20 rules 1 to 3).
  const press = async () => {
    if (pressing.current || saving || !canSave || emptied !== undefined) return;
    if (!held && !reading) {
      if (canPress) await runner.save(saveFn.current, needsConfirm);
      return;
    }
    pressing.current = true;
    setSending(true);
    // What he changes on the card after this press is not saved by it: it is read, and he presses again (rule 5).
    const at = useTypedStore.getState().edits;
    try {
      const sent = await sendHeld();
      const after = cardNow();
      if (!sent.saves || after === null) return;
      const read = await whenRead(useCardStore, () => cardNow());
      const last = cardNow();
      if (read === null || last === null) return;
      // Looked at again right before the save: what is saved is exactly what the card shows now.
      const typed = useTypedStore.getState();
      if (typed.edits !== at || unread(read.card, typed)) return;
      if (signatureOf(read.card) !== signatureOf(after.card)) return;
      if (savesNow(read, last.yes)) await runner.save(saveFn.current, read.form.needsConfirm);
    } finally {
      pressing.current = false;
      setSending(false);
    }
  };
  // Why Save is locked, in one short line, so it never looks dead (rule 6).
  const locked = (): string | null => {
    if (pressable || saving || sending || !canSave) return null;
    const [first] = questions;
    if (first !== undefined) return missingWordsOf(first.key);
    if (needsConfirm && !confirmed) return 'assistant-draft-locked-yes';
    if (open.form === null || reading) return null;
    if (open.form.needs !== undefined) return open.form.needs;
    if (!nothingMissing) return 'assistant-draft-locked-form';
    return open.form.ready ? null : 'assistant-draft-locked-fix';
  };
  const lockedId = locked();
  // Nothing sends him to a form that refuses the same amount (plan 114 Section 21 point 2).
  const noForm = [...(open.card.warnings ?? []), ...(other.error?.errors ?? [])].some(
    fullFormRefusesToo,
  );
  const lockedLineId = useId();
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    // F10 saves this card. The screen under the panel has its own F10, which must not also fire.
    if (open.stage === 'open' && matchesShortcut(event.nativeEvent, SHORTCUTS.save)) {
      event.preventDefault();
      event.stopPropagation();
      void press();
    }
  };
  const yes = useMemo(
    () =>
      needsConfirm && !covered ? (
        <Yes
          given={confirmed}
          onYes={() => {
            useCardStore.getState().confirm();
          }}
        />
      ) : null,
    [needsConfirm, confirmed, covered],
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

  const title =
    open.card.mode === 'edit' || picking ? (
      headingOf(open.card, l10n, language)
    ) : isRecordAction(open.card.action) || asksKind ? (
      <Localized id={titleIdOf(open.card.action)} />
    ) : (
      l10n.getString('assistant-draft-title-new-entry', {
        kind: l10n.getString(titleIdOf(open.card.action)),
      })
    );

  return (
    <section
      ref={root}
      onInputCapture={() => {
        useTypedStore.getState().touch();
      }}
      aria-label={l10n.getString('assistant-draft-label')}
      data-slot="assistant-draft"
      onKeyDown={onKeyDown}
      // Compact, and wider while it asks several things (plan 114 Section 16 D8).
      className={`flex max-h-full min-h-0 w-full flex-col overflow-hidden rounded-4 border border-border bg-surface shadow-overlay transition-grow ${
        questions.length > 1 ? 'max-w-entry-list' : 'max-w-dialog'
      }`}
    >
      {/* Fixed: what the card is and what it is about stay in view; only the body under them scrolls (FR-7.97). */}
      <header className="flex shrink-0 flex-col">
        <div className="flex items-center justify-between gap-3 border-b border-border py-2 ps-4 pe-2 short:py-1 shortest:py-0">
          <h2
            className={`type-label min-w-0 ${open.card.mode === 'edit' ? 'text-warn' : 'text-ink-muted'}`}
            data-slot="assistant-draft-title"
          >
            {title}
          </h2>
          <span onMouseDownCapture={keepFocus}>
            <Button
              variant="ghost"
              small
              iconOnly
              accessibleName={l10n.getString('assistant-draft-card-close')}
              title={l10n.getString('assistant-draft-leave')}
              onClick={leave}
            >
              <X aria-hidden="true" className="size-icon-md" />
            </Button>
          </span>
        </div>
        {open.card.mode === 'edit' || picking ? null : (
          <div className="px-4 pt-3 short:pt-2 shortest:pt-1 empty:hidden">
            <EntryLine card={open.card} />
          </div>
        )}
      </header>
      <div
        data-slot="assistant-draft-body"
        // At 1024 x 600 an edit card has no pixel to spare; a new entry gets a little more under its last line.
        className={`flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-4 py-3 short:gap-2 short:py-2 shortest:gap-1 shortest:pt-1 ${
          open.card.mode === 'edit' ? 'shortest:pb-1' : 'shortest:pb-2'
        }`}
      >
        {open.stage === 'saved' && open.saved !== null ? (
          <DraftSavedLine saved={open.saved} />
        ) : open.stage === 'ended' ? (
          <Notice tone="info">
            <Localized
              id={open.ended === 'expired' ? 'assistant-draft-expired' : 'assistant-draft-left'}
            >
              <span />
            </Localized>
          </Notice>
        ) : !picking && !asksKind && !hasForm(open.card) ? (
          <Notice tone="info">
            <Localized id="assistant-draft-unsupported">
              <span />
            </Localized>
          </Notice>
        ) : (
          <>
            {picking ? null : (
              <ShortProvider value={short}>
                <ActionForm
                  card={open.card}
                  onChange={(key, text) => {
                    useCardStore.getState().setField(key, text, Date.now());
                  }}
                  onState={useCardStore.getState().setForm}
                  registerSave={(save) => {
                    saveFn.current = save;
                  }}
                  autoFocusKey={null}
                />
              </ShortProvider>
            )}
            {questions.map((question) => {
              const stem = nameStemOf(question.key);
              return stem === null ? (
                <DraftQuestion
                  key={question.key}
                  // Several at once: each keeps its own heading, drawn tighter so they are all in view (plan 114 17.6).
                  dense={questions.length > 1}
                  draftId={draftId}
                  question={question}
                  about={{ name: open.card.name, action: open.card.action }}
                  figure={figureOf(open.card, question.key)}
                  partnerKey={textOf(open.card, `p${shareRowOf(question.key) ?? ''}_partner`)}
                  onAnswer={answerFor}
                />
              ) : (
                <NameQuestion
                  key="names"
                  card={open.card}
                  stem={stem}
                  onAnswer={answerFor}
                  current={() => cardNow()?.card}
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
                // A button of "which one?" or "not found" answers the card's own question.
                onPick={(_entryId, choice) => {
                  if (choice.type !== 'match') return;
                  void runner
                    .answer(answered.current ?? questions[0]?.key ?? 'party', {
                      choice: choice.key,
                    })
                    .then(setOther);
                }}
                busy={false}
              />
            )}
          </>
        )}
      </div>
      {open.stage === 'open' ? <QueuedEntries card={open.card} /> : null}
      {/* Fixed under the body: Save and Never mind are always in view, whatever the effect's length (plan 114 item 10). */}
      <footer
        // A press on a button here leaves the cursor in a box that holds words, so they are not sent by leaving it:
        // Save sends them itself, and "never mind" sends nothing.
        onMouseDownCapture={keepFocus}
        className="flex shrink-0 flex-wrap items-center gap-2 border-t border-border px-4 py-3 short:py-2 shortest:py-1"
      >
        {open.stage !== 'open' ? (
          <>
            {open.stage === 'saved' ? (
              <Button variant="primary" onClick={leave}>
                <Localized id="assistant-draft-another" />
              </Button>
            ) : null}
            <Button variant="secondary" onClick={leave}>
              <Localized id="assistant-draft-close" />
            </Button>
            {open.stage === 'saved' && open.saved !== null ? (
              <SavedLinks saved={open.saved} />
            ) : null}
          </>
        ) : (
          <>
            {/* A warning with no line of its own (cash below zero): the yes stands here. */}
            {needsConfirm && !inline && canSave ? yes : null}
            {canSave ? (
              <span data-draft-save="">
                <Button
                  variant="primary"
                  shortcut={SHORTCUTS.save}
                  disabled={!pressable}
                  busy={saving || sending}
                  {...(lockedId === null ? {} : { describedBy: lockedLineId })}
                  onClick={() => {
                    void press();
                  }}
                >
                  <Localized id="assistant-draft-save" />
                </Button>
              </span>
            ) : null}
            <Button variant="secondary" onClick={leave}>
              <Localized id="assistant-draft-leave" />
            </Button>
            {lockedId === null ? null : (
              <Localized id={lockedId}>
                <p
                  id={lockedLineId}
                  data-slot="assistant-draft-locked"
                  className="min-w-0 grow basis-locked-line type-label text-ink-muted"
                />
              </Localized>
            )}
            {noForm ? null : (
              <FullFormButton
                open={open}
                send={async () => {
                  if (held) await sendHeld();
                }}
              />
            )}
          </>
        )}
      </footer>
    </section>
  );
}

export function DraftCardView() {
  const open = useCardStore((state) => state.open);
  useCardExpiry();
  // What the Owner types in a box the warnings depend on is told to the backend, so they follow the card.
  useCardSync();
  // A new draft starts with no old question and no old save: the key makes it a new body.
  return open === null ? null : <CardBody key={open.card.draft_id} open={open} />;
}
