// The Day group of Settings (PRD Section 21, FR-21.1, FR-21.5): the shop's opening and closing times and
// the automatic close, and under them the daily books check (NFR-OBS-5). Outside the two times an entry is
// saved only with a reason and the sign (FR-21.5, plan 102), so changing either asks for the Owner's
// password, in a box that shows as soon as a time differs. The closing time is the same value as on the
// backup screen (the daily cloud and USB copy runs at it). With the automatic close on, the app closes the
// day by itself at the closing time and waits while a draft is unsaved (FR-21.1); the screen says so,
// and says what off means. The times are sent as typed; the backend checks them (ERR_OUT_OF_RANGE, the
// opening before the closing) and is the final word.

import { Localized, useLocalization } from '@fluent/react';
import { useState } from 'react';
import type { DaySettings } from '../../../bindings/DaySettings';
import { LeaveGuard } from '../../../app/LeaveGuard';
import { uiErrorOf } from '../../../shared/api';
import { useFormState, useSingleFlight } from '../../../shared/hooks';
import { SHORTCUTS, useFormNavigation, useShortcut } from '../../../shared/keyboard';
import {
  Button,
  Checkbox,
  ErrorNotice,
  ErrorState,
  Field,
  LoadingState,
  Notice,
  PasswordInput,
  TextInput,
  fieldError,
  showToast,
} from '../../../shared/ui';
import { useDaySettings, useSetDaySettings } from '../maintenance-hooks';
import { BooksCheck } from './BooksCheck';

function DayForm({ saved }: { saved: DaySettings }) {
  const { l10n } = useLocalization();
  const { values, setField } = useFormState({
    opening_time: saved.opening_time,
    closing_time: saved.closing_time,
  });
  const [autoClose, setAutoClose] = useState(saved.auto_day_close);
  // The password is kept only here and goes only to the save (never to a store or a log).
  const [password, setPassword] = useState('');
  const save = useSetDaySettings();
  const error = save.error === null ? null : uiErrorOf(save.error);
  const timesChanged =
    values.opening_time.trim() !== saved.opening_time ||
    values.closing_time.trim() !== saved.closing_time;
  const dirty =
    values.opening_time !== saved.opening_time ||
    values.closing_time !== saved.closing_time ||
    autoClose !== saved.auto_day_close;

  const submitOnce = (): Promise<boolean> =>
    save
      .mutateAsync({
        settings: {
          opening_time: values.opening_time.trim(),
          closing_time: values.closing_time.trim(),
          auto_day_close: autoClose,
        },
        password: timesChanged ? password : null,
      })
      .then(() => {
        setPassword('');
        showToast('success', l10n.getString('settings-saved'));
        return true;
      })
      .catch(() => false);
  // One save at a time: a second F10 or Enter while one is on its way does nothing (NFR-REL-1).
  const flight = useSingleFlight();
  const submit = (): Promise<boolean> => flight.run(submitOnce, false);
  const submitNow = () => {
    void submit();
  };
  const navigation = useFormNavigation(submitNow);
  useShortcut(SHORTCUTS.save, submitNow);

  return (
    <form
      {...navigation}
      onSubmit={(event) => {
        event.preventDefault();
      }}
      className="flex max-w-dialog flex-col gap-4"
    >
      <LeaveGuard dirty={dirty} onSave={submit} />
      <Localized id="settings-day-title">
        <h2 className="type-section" />
      </Localized>
      {error === null ? null : (
        <ErrorNotice error={error} fieldsShown={['opening_time', 'closing_time', 'password']} />
      )}
      <Field
        label={<Localized id="settings-day-opening-time" />}
        hint={<Localized id="settings-day-opening-time-hint" />}
        error={fieldError(error, 'opening_time')}
      >
        {(control) => (
          <TextInput
            {...control}
            lang="en"
            value={values.opening_time}
            onChange={setField('opening_time')}
          />
        )}
      </Field>
      <Field
        label={<Localized id="settings-day-closing-time" />}
        hint={<Localized id="settings-day-closing-time-hint" />}
        error={fieldError(error, 'closing_time')}
      >
        {(control) => (
          <TextInput
            {...control}
            lang="en"
            value={values.closing_time}
            onChange={setField('closing_time')}
          />
        )}
      </Field>
      {timesChanged ? (
        <Field
          label={<Localized id="settings-day-password" />}
          hint={<Localized id="settings-day-password-hint" />}
          error={fieldError(error, 'password')}
        >
          {(control) => (
            <PasswordInput
              {...control}
              value={password}
              onChange={setPassword}
              autoComplete="current-password"
            />
          )}
        </Field>
      ) : null}
      <Checkbox
        checked={autoClose}
        onChange={setAutoClose}
        label={<Localized id="settings-day-auto-close" />}
      />
      <Notice tone="info">
        <span className="block">
          <Localized id="settings-day-auto-close-help" />
        </span>
        {autoClose ? null : (
          <span className="block">
            <Localized id="settings-day-auto-close-off-note" />
          </span>
        )}
      </Notice>
      <div>
        <Button
          variant="primary"
          shortcut={SHORTCUTS.save}
          busy={flight.busy || save.isPending}
          disabled={!dirty}
          onClick={submitNow}
        >
          <Localized id="layout-save-save" />
        </Button>
      </div>
    </form>
  );
}

export function DayTab() {
  const day = useDaySettings();
  if (day.isPending) return <LoadingState />;
  if (day.isError) {
    return (
      <ErrorState
        title={<Localized id="settings-load-failed" />}
        error={uiErrorOf(day.error)}
        onRetry={() => {
          void day.refetch();
        }}
      />
    );
  }
  return (
    <div className="flex max-w-reading flex-col gap-6">
      {/* A new saved value starts the form again, so what the backend kept replaces what was typed. */}
      <DayForm
        key={`${day.data.opening_time}|${day.data.closing_time}|${String(day.data.auto_day_close)}`}
        saved={day.data}
      />
      <BooksCheck />
    </div>
  );
}
