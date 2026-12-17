// The list card of the question panel (plan 113 Section 5.3, PRD FR-7.101): many entries of one message, one row each.
// "سب محفوظ کریں" saves the ready rows one after another, each its own entry; it stops at the first one refused.
// What he typed in a row's question counts (plan 114 Section 20): the press sends it first, and saves in the same press
// only when every row so answered shows what he typed.
// The header (its buttons) and the totals never scroll; only the rows do (PRD FR-7.97). `F10` saves all, `Esc`
// leaves (asks first). Every total is the backend's; nothing is added up here.

import { Localized, useLocalization } from '@fluent/react';
import { X } from 'lucide-react';
import { useEffect, useId, useRef, useState, type KeyboardEvent } from 'react';
import { matchesShortcut, SHORTCUTS, useEscape } from '../../../../shared/keyboard';
import { useSmoothHeight } from '../../../../shared/hooks';
import { Button, Notice, Num } from '../../../../shared/ui';
import { signatureOf } from '../card-fields';
import { flushTyped, keepFocus, whenRead } from '../save-press';
import { holdsTyped, useTypedStore } from '../typed';
import { useListExpiry, useListRunner, useListSync } from './hooks';
import { ListRow } from './ListRow';
import { standingOf, useListStore, waitsForYes, type OpenList } from './list-store';

function Totals({ list }: { list: OpenList }) {
  const { count, money_in: moneyIn, money_out: moneyOut, cash_after: cashAfter } = list.totals;
  return (
    <dl
      data-slot="assistant-list-totals"
      className="flex shrink-0 flex-wrap items-baseline gap-x-6 gap-y-1 border-t border-border px-4 py-1 type-body short:py-0"
    >
      <div className="flex items-baseline gap-2">
        <Localized id="assistant-draft-list-total-ready">
          <dt className="text-ink-muted" />
        </Localized>
        <dd>
          <Num>{String(count)}</Num>
        </dd>
      </div>
      <div className="flex items-baseline gap-2">
        <Localized id="assistant-draft-list-total-in">
          <dt className="text-ink-muted" />
        </Localized>
        <dd>
          <Num paisa={moneyIn} />
        </dd>
      </div>
      <div className="flex items-baseline gap-2">
        <Localized id="assistant-draft-list-total-out">
          <dt className="text-ink-muted" />
        </Localized>
        <dd>
          <Num paisa={moneyOut} />
        </dd>
      </div>
      <div className="flex items-baseline gap-2">
        <Localized id="assistant-draft-list-total-cash">
          <dt className="text-ink-muted" />
        </Localized>
        <dd>
          <Num paisa={cashAfter} />
        </dd>
      </div>
    </dl>
  );
}

function ListBody({ list }: { list: OpenList }) {
  const { l10n } = useLocalization();
  const runner = useListRunner();
  const root = useRef<HTMLElement>(null);
  useSmoothHeight(root);
  const [asking, setAsking] = useState(false);
  const standings = list.rows.map(standingOf);
  const ready = standings.includes('ready');
  const unsaved = standings.some((standing) => standing !== 'saved');
  const live = list.ended === null && unsaved;

  // A press that is sending typed answers: a second press does nothing meanwhile.
  const pressing = useRef(false);
  const [sending, setSending] = useState(false);
  const unsavedRows = list.rows.filter((view) => view.saved === null);
  const held = useTypedStore((state) =>
    unsavedRows.some((view) => holdsTyped(view.row.card, state)),
  );
  // A row the backend says is complete, whose form still reads it: the press waits for it.
  const reading = unsavedRows.some(
    (view) =>
      view.row.state === 'ready' &&
      (view.form?.reading === true ||
        (view.form?.of !== undefined && view.form.of !== signatureOf(view.row.card))),
  );
  const pressable = live && (ready || held || reading);

  const rowNow = (draftId: string) =>
    useListStore.getState().open?.rows.find((view) => view.row.card.draft_id === draftId);
  const holding = (draftId: string) => {
    const view = rowNow(draftId);
    const typed = useTypedStore.getState();
    return view !== undefined && holdsTyped(view.row.card, typed);
  };

  /** Waits until the row's form has read it. False when the row has gone or takes too long. */
  const readRow = async (draftId: string): Promise<boolean> =>
    (await whenRead(useListStore, () => {
      const view = rowNow(draftId);
      return view === undefined ? null : { card: view.row.card, form: view.form };
    })) !== null;

  /** Sends the typed answers of the rows; true when each row so answered may be saved in this press. */
  const sendHeld = async (): Promise<boolean> => {
    const answered = unsavedRows
      .map((view) => view.row.card.draft_id)
      .filter((draftId) => holding(draftId));
    for (const draftId of answered) {
      const sent = await flushTyped(
        draftId,
        () => rowNow(draftId)?.row.card,
        (key, given) => runner.answer(draftId, key, given),
      );
      if (!sent.saves) return false;
    }
    for (const draftId of answered) {
      if (!(await readRow(draftId))) return false;
      const view = rowNow(draftId);
      // Words typed after the press are not saved unseen; a warning or another question ends the press.
      if (view === undefined || holding(draftId) || standingOf(view) !== 'ready') return false;
    }
    // Every other complete row is read too, so "save all" passes none over only because it was slow.
    for (const view of unsavedRows) {
      const draftId = view.row.card.draft_id;
      if (view.row.state === 'ready' && !answered.includes(draftId)) await readRow(draftId);
    }
    return true;
  };

  const press = async () => {
    if (pressing.current || runner.busy || !live) return;
    if (!held && !reading) {
      if (ready) await runner.saveAll();
      return;
    }
    pressing.current = true;
    setSending(true);
    // What he changes in the list after this press saves no row: it is read, and he presses again (rule 5).
    const at = useTypedStore.getState().edits;
    try {
      if ((await sendHeld()) && useTypedStore.getState().edits === at) await runner.saveAll();
    } finally {
      pressing.current = false;
      setSending(false);
    }
  };

  // Why "save all" is locked, in one short line, so it never looks dead (plan 114 Section 20 rule 6).
  const locked = (): string | null => {
    if (!live || pressable || sending || runner.busy) return null;
    if (standings.includes('waiting')) return 'assistant-draft-locked-rows-question';
    return standings.includes('check') ? 'assistant-draft-locked-rows-check' : null;
  };
  // A row with a warning waits for his own yes, and "save all" passes over it: the line says so, before and after the
  // press, so he never thinks every row was saved (plan 114 Section 21 point 25 note).
  const waitingYes = list.rows.filter(waitsForYes).length;
  const stopped = locked();
  const lockedId =
    live && waitingYes > 0 && stopped !== 'assistant-draft-locked-rows-question'
      ? 'assistant-draft-list-waits-yes'
      : stopped;
  const lockedLineId = useId();

  const askOrLeave = () => {
    if (live && list.rows.length > 0) setAsking(true);
    else runner.leave();
  };
  useEscape('overlay', askOrLeave, () => root.current?.contains(document.activeElement) === true);

  // Once every row is ready the one press is under the cursor, unless the Owner is typing.
  const allReady =
    live && standings.every((standing) => standing === 'ready' || standing === 'saved');
  useEffect(() => {
    if (!allReady) return;
    const active = document.activeElement;
    if (active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement) return;
    root.current?.querySelector<HTMLElement>('[data-list-save-all] button')?.focus();
  }, [allReady]);

  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    // F10 is this card's. The screen under the panel has its own F10, which must not also fire.
    if (live && matchesShortcut(event.nativeEvent, SHORTCUTS.save)) {
      event.preventDefault();
      event.stopPropagation();
      void press();
    }
  };

  return (
    <section
      ref={root}
      onInputCapture={() => {
        useTypedStore.getState().touch();
      }}
      aria-label={l10n.getString('assistant-draft-label')}
      data-slot="assistant-list"
      onKeyDown={onKeyDown}
      className="flex max-h-full min-h-0 w-full max-w-entry-list flex-col overflow-hidden rounded-4 border border-border bg-surface shadow-overlay"
    >
      <header className="flex shrink-0 items-center justify-between gap-3 border-b border-border py-2 ps-4 pe-2 short:py-1">
        <Localized id="assistant-draft-list-heading" vars={{ count: String(list.rows.length) }}>
          <h2 className="type-label text-ink-muted" data-slot="assistant-draft-title" />
        </Localized>
        <Button
          variant="ghost"
          small
          iconOnly
          accessibleName={l10n.getString('assistant-draft-card-close')}
          title={l10n.getString(live ? 'assistant-draft-leave' : 'assistant-draft-close')}
          onClick={askOrLeave}
        >
          <X aria-hidden="true" className="size-icon-md" />
        </Button>
      </header>
      <div
        data-slot="assistant-draft-body"
        className="flex min-h-0 flex-1 flex-col overflow-y-auto px-4 shortest:px-2"
      >
        {list.ended === 'expired' ? (
          <Notice tone="info">
            <Localized id="assistant-draft-expired">
              <span />
            </Localized>
          </Notice>
        ) : (
          <>
            {list.tooMany ? (
              <Notice tone="warn">
                <Localized id="assistant-draft-list-too-many">
                  <span />
                </Localized>
              </Notice>
            ) : null}
            {list.unread.map((line, index) => (
              <Notice key={`${String(index)}-${line}`} tone="warn">
                <Localized id="assistant-draft-list-unread" vars={{ line }}>
                  <span />
                </Localized>
              </Notice>
            ))}
            <ol className="flex flex-col">
              {list.rows.map((view) => (
                <ListRow
                  key={view.row.card.draft_id}
                  view={view}
                  stopped={list.stoppedAt === view.row.number}
                  runner={runner}
                />
              ))}
            </ol>
            {unsaved || list.rows.length === 0 ? null : (
              <Notice tone="info">
                <Localized id="assistant-draft-list-done">
                  <span />
                </Localized>
              </Notice>
            )}
          </>
        )}
      </div>
      {live && list.rows.length > 0 ? <Totals list={list} /> : null}
      {/* What stops the save or asks before leaving stands by the buttons it is about. */}
      <div className="flex shrink-0 flex-col gap-2 px-4 empty:hidden">
        {asking && live ? (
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
                    root.current
                      ?.querySelector<HTMLElement>('[data-list-save-all] button')
                      ?.focus();
                  }}
                >
                  <Localized id="assistant-draft-leave-no" />
                </Button>
              </span>
            }
          >
            <Localized id="assistant-draft-list-leave-ask">
              <span />
            </Localized>
          </Notice>
        ) : null}
        {list.stoppedAt === null ? null : (
          <Notice tone="warn">
            <Localized id="assistant-draft-list-stopped" vars={{ number: String(list.stoppedAt) }}>
              <span />
            </Localized>
          </Notice>
        )}
      </div>
      <footer
        onMouseDownCapture={keepFocus}
        className="flex shrink-0 flex-wrap items-center gap-2 border-t border-border px-4 py-3 short:py-1"
      >
        {live ? (
          <span data-list-save-all="">
            <Button
              variant="primary"
              shortcut={SHORTCUTS.save}
              disabled={!pressable}
              busy={runner.busy || sending}
              {...(lockedId === null ? {} : { describedBy: lockedLineId })}
              onClick={() => {
                void press();
              }}
            >
              <Localized id="assistant-draft-list-save-all" />
            </Button>
          </span>
        ) : null}
        <Button variant="secondary" onClick={askOrLeave}>
          <Localized id={live ? 'assistant-draft-leave' : 'assistant-draft-close'} />
        </Button>
        {lockedId === null ? null : (
          <Localized id={lockedId} vars={{ count: waitingYes }} elems={{ num: <Num /> }}>
            <p
              id={lockedLineId}
              data-slot="assistant-draft-locked"
              className="min-w-0 grow basis-locked-line type-label text-ink-muted"
            />
          </Localized>
        )}
      </footer>
    </section>
  );
}

export function ListCardView() {
  const list = useListStore((state) => state.open);
  useListExpiry();
  useListSync();
  // A new list starts with no old leave-box and no old saves: the key makes it a new body.
  return list === null ? null : <ListBody key={list.listId} list={list} />;
}
