// The list card of the question panel (plan 113 Section 5.3, PRD FR-7.101): many entries of one message, one row each.
// "سب محفوظ کریں" saves the ready rows one after another, each its own entry; it stops at the first one refused.
// The header (its buttons) and the totals never scroll; only the rows do (PRD FR-7.97). `F10` saves all, `Esc`
// leaves (asks first). Every total is the backend's; nothing is added up here.

import { Localized, useLocalization } from '@fluent/react';
import { X } from 'lucide-react';
import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { matchesShortcut, SHORTCUTS, useEscape } from '../../../../shared/keyboard';
import { useSmoothHeight } from '../../../../shared/hooks';
import { Button, Notice, Num } from '../../../../shared/ui';
import { useListExpiry, useListRunner, useListSync } from './hooks';
import { ListRow } from './ListRow';
import { standingOf, useListStore, type OpenList } from './list-store';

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
      if (ready) void runner.saveAll();
    }
  };

  return (
    <section
      ref={root}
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
      <footer className="flex shrink-0 flex-wrap items-center gap-2 border-t border-border px-4 py-3 short:py-1">
        {live ? (
          <span data-list-save-all="">
            <Button
              variant="primary"
              shortcut={SHORTCUTS.save}
              disabled={!ready}
              busy={runner.busy}
              onClick={() => {
                void runner.saveAll();
              }}
            >
              <Localized id="assistant-draft-list-save-all" />
            </Button>
          </span>
        ) : null}
        <Button variant="secondary" onClick={askOrLeave}>
          <Localized id={live ? 'assistant-draft-leave' : 'assistant-draft-close'} />
        </Button>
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
