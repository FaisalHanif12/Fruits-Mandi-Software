// Backup settings (PRD FR-20.2 to FR-20.4, FR-20.6, Section 21 "Backup"): the folder of the local
// copies, the USB copy, the cloud account and the closing time. The cloud keys are secrets: they are
// never shown, only whether they are stored; a new one replaces the old, and "remove" deletes it. The
// closing time is one of the shop hours, so changing it asks for the Owner's password (PRD FR-21.5).
// Everything is text, as typed (CLAUDE.md rule 1); the backend checks all of it and shows every
// problem at its own field. Unsaved changes are guarded when the user leaves (FR-7.9). New cloud
// details are looked into before they are saved: another shop's copies there are warned about
// (plan 105).

import { Localized, useLocalization } from '@fluent/react';
import { useRef, useState } from 'react';
import { LeaveGuard } from '../../../app/LeaveGuard';
import { uiErrorOf } from '../../../shared/api';
import { useSingleFlight } from '../../../shared/hooks';
import { SHORTCUTS, useFormNavigation, useShortcut } from '../../../shared/keyboard';
import {
  Button,
  Card,
  Checkbox,
  Code,
  ErrorNotice,
  ErrorState,
  Field,
  LoadingState,
  PasswordInput,
  TextInput,
  fieldError,
  showToast,
} from '../../../shared/ui';
import type { UiError } from '../../../bindings/UiError';
import { useBackupSettings, useCloudCheck, useSaveBackupSettings } from '../hooks';
import { CloudAddressFix, cloudAddressPathOf } from './CloudAddressFix';
import { OtherShopBox, cloudPlaceIsTaken } from './OtherShopBox';
import type { BackupCloudCheck, BackupCloudCheckInput, BackupSettings } from '../types';
import { Settings2 } from 'lucide-react';

/** The fields this form draws, so a problem on any of them shows next to its field. */
const SETTINGS_FIELDS = [
  'local_dir',
  'usb_folder',
  'cloud_endpoint',
  'cloud_bucket',
  'cloud_region',
  'cloud_prefix',
  'closing_time',
  'password',
  'cloud_access_key_id',
  'cloud_secret_access_key',
];

/** The settings that are typed as text. */
type TextKey =
  | 'local_dir'
  | 'usb_folder'
  | 'cloud_endpoint'
  | 'cloud_bucket'
  | 'cloud_region'
  | 'cloud_prefix'
  | 'closing_time';

/** What the Owner typed for a cloud key, and whether he asked to remove the stored one. */
interface KeyEdit {
  text: string;
  remove: boolean;
}
const NO_EDIT: KeyEdit = { text: '', remove: false };

/** null keeps the stored key, an empty text removes it (the backend's contract). */
function keyToSend(edit: KeyEdit): string | null {
  if (edit.remove) return '';
  return edit.text === '' ? null : edit.text;
}

/**
 * True when saving would point the cloud copies at a new place or use new keys, so the place is looked
 * into first (plan 105). Removing a key or switching the cloud off needs no look.
 */
function cloudPlaceChanges(
  draft: BackupSettings,
  saved: BackupSettings,
  keyId: KeyEdit,
  secret: KeyEdit,
): boolean {
  if (!draft.cloud_enabled || keyId.remove || secret.remove) return false;
  return (
    !saved.cloud_enabled ||
    draft.cloud_endpoint !== saved.cloud_endpoint ||
    draft.cloud_bucket !== saved.cloud_bucket ||
    draft.cloud_region !== saved.cloud_region ||
    draft.cloud_prefix !== saved.cloud_prefix ||
    keyId.text !== '' ||
    secret.text !== ''
  );
}

/** The cloud fields as they would be saved, for the look before saving; a null key is the saved one. */
function cloudCheckInput(
  draft: BackupSettings,
  keyId: KeyEdit,
  secret: KeyEdit,
): BackupCloudCheckInput {
  return {
    cloud_endpoint: draft.cloud_endpoint,
    cloud_bucket: draft.cloud_bucket,
    cloud_region: draft.cloud_region,
    cloud_prefix: draft.cloud_prefix,
    cloud_access_key_id: keyToSend(keyId),
    cloud_secret_access_key: keyToSend(secret),
  };
}

interface SettingsCardProps {
  /**
   * "Bring back that data": the details are saved; open the restore of this cloud copy, or, with null,
   * let the Owner pick one in the cloud list (plan 105).
   */
  onBringBack: (name: string | null) => void;
}

export function SettingsCard({ onBringBack }: SettingsCardProps) {
  const { l10n } = useLocalization();
  const view = useBackupSettings();
  const save = useSaveBackupSettings();
  const check = useCloudCheck();
  // What the look into the cloud place found, while its box is open.
  const [found, setFound] = useState<BackupCloudCheck | null>(null);
  // Where the cursor goes as the box closes: the bucket when nothing was chosen (plan 105 4.4), nowhere
  // when the list of copies will take it, else back where it was.
  const afterClose = useRef<'bucket' | 'list' | 'back'>('bucket');
  const bucketBox = useRef<HTMLDivElement>(null);
  // What the Owner changed, or null while the form shows what is stored. A save drops it again.
  const [edits, setEdits] = useState<BackupSettings | null>(null);
  const [keyId, setKeyId] = useState<KeyEdit>(NO_EDIT);
  const [secret, setSecret] = useState<KeyEdit>(NO_EDIT);
  const [password, setPassword] = useState('');
  const saved = view.data?.settings;
  const draft = edits ?? saved;

  // A refusal of the look and one of the save show the same way, each on its field.
  const failed = save.error ?? check.error;
  const error = failed === null ? null : uiErrorOf(failed);
  // The cloud address was written with a path after the host: the backend names the address to use.
  const pathFix = cloudAddressPathOf(error, 'cloud_endpoint');
  const flight = useSingleFlight();
  const timeChanged =
    draft !== undefined && saved !== undefined && draft.closing_time !== saved.closing_time;
  const dirty =
    draft !== undefined &&
    saved !== undefined &&
    (JSON.stringify(draft) !== JSON.stringify(saved) ||
      keyId.text !== '' ||
      keyId.remove ||
      secret.text !== '' ||
      secret.remove);

  const saveNow = (): Promise<boolean> => {
    if (draft === undefined) return Promise.resolve(false);
    return save
      .mutateAsync({
        input: {
          settings: draft,
          cloud_access_key_id: keyToSend(keyId),
          cloud_secret_access_key: keyToSend(secret),
        },
        password: timeChanged ? password : null,
      })
      .then(() => {
        setEdits(null);
        setPassword('');
        setKeyId(NO_EDIT);
        setSecret(NO_EDIT);
        showToast('success', l10n.getString('backup-settings-saved'));
        return true;
      })
      .catch(() => false);
  };
  // New cloud details: look into the place first, and ask before saving over another shop's copies.
  const submitOnce = (): Promise<boolean> => {
    if (draft === undefined || saved === undefined) return Promise.resolve(false);
    if (!cloudPlaceChanges(draft, saved, keyId, secret)) {
      check.reset();
      return saveNow();
    }
    save.reset();
    return check
      .mutateAsync(cloudCheckInput(draft, keyId, secret))
      .then((result) => {
        if (!cloudPlaceIsTaken(result)) return saveNow();
        afterClose.current = 'bucket';
        setFound(result);
        return false;
      })
      .catch(() => false);
  };
  // One save at a time: a second F10 or Enter while one is on its way does nothing (NFR-REL-1).
  const submit = (): Promise<boolean> => flight.run(submitOnce, false);
  const submitNow = () => {
    void submit();
  };
  const navigation = useFormNavigation(submitNow);
  useShortcut(SHORTCUTS.save, submitNow);

  const change = <K extends keyof BackupSettings>(key: K, value: BackupSettings[K]) => {
    if (draft !== undefined) setEdits({ ...draft, [key]: value });
  };
  // `ltr` is for an address or a path: in an Urdu page its signs (`https://`) would jump to the other side (NFR-URD-13).
  const text = (key: TextKey, labelId: string, hintId?: string, lang?: string, dir?: 'ltr') =>
    draft === undefined ? null : (
      <Field
        label={<Localized id={labelId} />}
        hint={hintId === undefined ? undefined : <Localized id={hintId} />}
        error={fieldError(error, key)}
      >
        {(control) => (
          <TextInput
            {...control}
            lang={lang}
            dir={dir}
            value={draft[key]}
            onChange={(next) => {
              change(key, next);
            }}
          />
        )}
      </Field>
    );

  let body;
  if (view.isPending) {
    body = <LoadingState rows={3} />;
  } else if (view.isError || draft === undefined) {
    body = (
      <ErrorState
        title={<Localized id="backup-settings-failed" />}
        error={uiErrorOf(view.error)}
        onRetry={() => {
          void view.refetch();
        }}
      />
    );
  } else {
    const data = view.data;
    body = (
      <form
        {...navigation}
        onSubmit={(event) => {
          event.preventDefault();
        }}
        className="flex max-w-form flex-col gap-4"
      >
        <LeaveGuard dirty={dirty} onSave={submit} />
        {error === null ? null : <ErrorNotice error={error} fieldsShown={SETTINGS_FIELDS} />}
        <Field
          label={<Localized id="backup-set-local-dir" />}
          hint={
            <Localized
              id="backup-set-local-dir-hint"
              vars={{ folder: data.local_dir_effective }}
              elems={{ code: <Code /> }}
            >
              <span />
            </Localized>
          }
          error={fieldError(error, 'local_dir')}
        >
          {(control) => (
            <TextInput
              {...control}
              lang="en"
              value={draft.local_dir}
              onChange={(next) => {
                change('local_dir', next);
              }}
            />
          )}
        </Field>
        {text('closing_time', 'backup-set-closing-time', 'backup-set-closing-time-hint', 'en')}
        {timeChanged ? (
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
          checked={draft.usb_enabled}
          onChange={(next) => {
            change('usb_enabled', next);
          }}
          label={<Localized id="backup-set-usb-on" />}
        />
        {draft.usb_enabled
          ? text('usb_folder', 'backup-set-usb-folder', 'backup-set-usb-folder-hint', 'en')
          : null}
        <Checkbox
          checked={draft.cloud_enabled}
          onChange={(next) => {
            change('cloud_enabled', next);
          }}
          label={<Localized id="backup-set-cloud-on" />}
        />
        {draft.cloud_enabled ? (
          <>
            {text('cloud_endpoint', 'backup-set-endpoint', 'backup-set-endpoint-hint', 'en', 'ltr')}
            {pathFix === null || draft.cloud_endpoint === pathFix.address ? null : (
              <CloudAddressFix
                fix={pathFix}
                bucketEmpty={draft.cloud_bucket.trim() === ''}
                onFix={(address, bucket) => {
                  // Both boxes in one change, so the second does not undo the first; the old refusal was about
                  // the old text, so it goes (nothing is saved yet: the Owner looks, then saves).
                  save.reset();
                  check.reset();
                  setEdits({
                    ...draft,
                    cloud_endpoint: address,
                    ...(bucket === null ? {} : { cloud_bucket: bucket }),
                  });
                }}
              />
            )}
            <div ref={bucketBox}>{text('cloud_bucket', 'backup-set-bucket', undefined, 'en')}</div>
            {text('cloud_region', 'backup-set-region', 'backup-set-region-hint', 'en')}
            {text('cloud_prefix', 'backup-set-prefix', 'backup-set-prefix-hint', 'en')}
            <SecretField
              labelId="backup-set-key-id"
              fieldKey="cloud_access_key_id"
              stored={data.cloud_access_key_set}
              edit={keyId}
              onChange={setKeyId}
              error={error}
              plain
            />
            <SecretField
              labelId="backup-set-secret"
              fieldKey="cloud_secret_access_key"
              stored={data.cloud_secret_set}
              edit={secret}
              onChange={setSecret}
              error={error}
            />
          </>
        ) : null}
        <div>
          <Button
            variant="primary"
            shortcut={SHORTCUTS.save}
            busy={flight.busy || save.isPending || check.isPending}
            disabled={!dirty}
            onClick={submitNow}
          >
            <Localized id="layout-save-save" />
          </Button>
        </div>
      </form>
    );
  }
  return (
    <Card icon={Settings2} title={<Localized id="backup-set-title" />}>
      {body}
      <OtherShopBox
        found={found}
        onClose={() => {
          setFound(null);
        }}
        onBringBack={() => {
          const name =
            found !== null && found.other_shop_days > 0 ? found.other_shop_newest_name : null;
          afterClose.current = name === null ? 'list' : 'back';
          // The restore reads the saved details, so they are saved first (plan 105 4.6).
          void flight.run(
            () =>
              saveNow().then((ok) => {
                if (ok) onBringBack(name);
                return ok;
              }),
            false,
          );
        }}
        onOtherBucket={() => {
          afterClose.current = 'bucket';
        }}
        onCarryOn={() => {
          afterClose.current = 'back';
          void flight.run(saveNow, false);
        }}
        onCloseFocus={(event) => {
          if (afterClose.current === 'back') return;
          event.preventDefault();
          if (afterClose.current === 'bucket') bucketBox.current?.querySelector('input')?.focus();
        }}
      />
    </Card>
  );
}

interface SecretFieldProps {
  labelId: string;
  /** The field the backend names when it refuses this key. */
  fieldKey: 'cloud_access_key_id' | 'cloud_secret_access_key';
  /** The backend has this key stored. The key itself is never sent to the screen. */
  stored: boolean;
  edit: KeyEdit;
  onChange: (edit: KeyEdit) => void;
  error: UiError | null;
  /** The key id is not a secret, so it is drawn as plain text. */
  plain?: boolean;
}

function SecretField({
  labelId,
  fieldKey,
  stored,
  edit,
  onChange,
  error,
  plain = false,
}: SecretFieldProps) {
  const hint = edit.remove
    ? 'backup-set-key-will-remove'
    : stored
      ? 'backup-set-key-stored'
      : 'backup-set-key-none';
  return (
    <div className="flex flex-col gap-2">
      <Field
        label={<Localized id={labelId} />}
        hint={<Localized id={hint} />}
        error={fieldError(error, fieldKey)}
      >
        {(control) =>
          plain ? (
            <TextInput
              {...control}
              lang="en"
              value={edit.text}
              onChange={(next) => {
                onChange({ text: next, remove: false });
              }}
            />
          ) : (
            <PasswordInput
              {...control}
              value={edit.text}
              onChange={(next) => {
                onChange({ text: next, remove: false });
              }}
              autoComplete="new-password"
            />
          )
        }
      </Field>
      {stored && !edit.remove ? (
        <div>
          <Button
            variant="danger"
            onClick={() => {
              onChange({ text: '', remove: true });
            }}
          >
            <Localized id="backup-set-key-remove" />
          </Button>
        </div>
      ) : null}
    </div>
  );
}
