// The edit card of an account: a party, a person who can borrow, a الگ کھاتہ or another shop, and its opening balance
// (plan 113 D4, PRD 10.2, FR-7.70, FR-7.95). The saved account is read as its screen reads it, the changed boxes are
// laid over it, and the save is the screen's own `accounts_save` with the origin `assistant`. The names go through the
// spelling check like every save of a name, and an opening that takes cash below zero asks first (PRD FR-6.7).

import { useQuery } from '@tanstack/react-query';
import { useState, type ReactNode } from 'react';
import type { Paisa } from '../../../../shared/format/money';
import { accountsGet, useSaveAccount } from '../../../../shared/accounts';
import { cashAfterOfRefusal } from '../../../../shared/api';
import { useGrouping } from '../../../../shared/format';
import { useSpellingFlow } from '../../../../shared/hooks';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { accountValuesOf } from '../../../masters/account-draft';
import type { BoxSpec } from '../forms/parts';
import { DraftNotSaved, type DraftFormProps, type DraftSaved } from '../forms/types';
import { editOf } from './model';
import { accountOver } from './over-record';
import { RecordEditFrame } from './RecordEditFrame';
import { useEditNames, type EditNames } from './useEditNames';

export interface AccountEditFrameProps extends DraftFormProps {
  boxes: (shown: (path: string) => ReactNode, names: EditNames) => readonly BoxSpec[];
  fieldsShown: readonly string[];
  labels: Readonly<Record<string, string>>;
}

export function AccountEditFrame(props: AccountEditFrameProps) {
  const { card } = props;
  const language = useLanguage();
  const grouping = useGrouping();
  const names = useEditNames(props);
  const spelling = useSpellingFlow();
  const saveAccount = useSaveAccount();
  // The cash the backend named when it refused the opening for the cash question.
  const [cashRefused, setCashRefused] = useState<Paisa | null>(null);
  const saved = useQuery({
    queryKey: ['assistant-draft', 'edit-account', card.entity_id],
    queryFn: () => accountsGet(card.entity_id ?? 0),
    enabled: card.entity_id !== null,
    staleTime: 0,
    gcTime: 0,
  }).data;

  return (
    <>
      <RecordEditFrame
        card={card}
        onState={props.onState}
        registerSave={props.registerSave}
        autoFocusKey={props.autoFocusKey}
        name={saved === undefined ? null : displayName(saved, language)}
        boxes={(shown) => props.boxes(shown, names)}
        fieldsShown={props.fieldsShown}
        labels={props.labels}
        cashNeedsConfirm={cashRefused !== null}
        save={async (origin, confirmed): Promise<DraftSaved> => {
          if (saved === undefined) throw new Error('The saved account is not read yet.');
          const draft = accountOver(
            accountValuesOf(saved, grouping),
            card,
            editOf(card)?.version ?? saved.version,
          );
          try {
            const row = await spelling.guard(names.value, names.onChange, (confirmedWords) =>
              saveAccount.mutateAsync({
                draft,
                confirmedWords,
                confirmCashBelowZero: confirmed,
                origin,
              }),
            );
            if (row === undefined) throw new DraftNotSaved();
            const result: DraftSaved & { edited: true } = {
              entityId: row.id,
              number: null,
              code: row.code,
              named: {
                name_ur: row.name_ur,
                name_en: row.name_en,
                tag: row.tag ?? null,
                code: row.code,
              },
              action: card.action,
              balanceAfter: row.balance,
              cashAfter: null,
              edited: true,
            };
            return result;
          } catch (failure: unknown) {
            const after = cashAfterOfRefusal(failure);
            if (after !== null) setCashRefused(after);
            throw failure;
          }
        }}
      />
      {spelling.dialog}
    </>
  );
}
