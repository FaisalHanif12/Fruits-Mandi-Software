// The edit card of a list record: an item, a packing, a city, a store, an expense head, an اڈا, a مارکہ, a narration or
// a staff member (plan 113 D4, PRD 10.3, FR-7.70, FR-7.95). The saved record is read with its screen's command, the
// changed boxes are laid over it, and the save is `masters_save` with the origin `assistant`.

import { useQuery } from '@tanstack/react-query';
import type { ReactNode } from 'react';
import { useSpellingFlow } from '../../../../shared/hooks';
import { displayName, useLanguage } from '../../../../shared/i18n';
import { mastersSave, type MasterKind } from '../../../masters';
import { mastersGetOne } from '../../../masters/api';
import type { BoxSpec } from '../forms/parts';
import { DraftNotSaved, type DraftFormProps, type DraftSaved } from '../forms/types';
import { editOf } from './model';
import { masterOver } from './over-record';
import { RecordEditFrame } from './RecordEditFrame';
import { useEditNames, type EditNames } from './useEditNames';

export interface MasterEditFrameProps extends DraftFormProps {
  kind: MasterKind;
  boxes: (shown: (path: string) => ReactNode, names: EditNames) => readonly BoxSpec[];
  fieldsShown: readonly string[];
  labels: Readonly<Record<string, string>>;
}

export function MasterEditFrame(props: MasterEditFrameProps) {
  const { card, kind } = props;
  const language = useLanguage();
  // A تفصیل has two texts in place of two names.
  const names = useEditNames(
    props,
    kind === 'narration' ? ['text_ur', 'text_en'] : ['name_ur', 'name_en'],
  );
  const spelling = useSpellingFlow();
  const saved = useQuery({
    queryKey: ['assistant-draft', 'edit-master', kind, card.entity_id],
    queryFn: () => mastersGetOne(kind, card.entity_id ?? 0),
    enabled: card.entity_id !== null,
    staleTime: 0,
    gcTime: 0,
  }).data;

  const nameShown =
    saved == null
      ? null
      : saved.names === null
        ? (saved.text['mark_text'] ?? saved.code)
        : displayName(saved.names, language);

  return (
    <>
      <RecordEditFrame
        card={card}
        onState={props.onState}
        registerSave={props.registerSave}
        autoFocusKey={props.autoFocusKey}
        name={nameShown}
        boxes={(shown) => props.boxes(shown, names)}
        fieldsShown={props.fieldsShown}
        labels={props.labels}
        save={async (origin): Promise<DraftSaved> => {
          if (saved == null) throw new Error('The saved record is not read yet.');
          const draft = masterOver(
            {
              id: saved.id,
              version: saved.version,
              code: saved.code,
              names:
                saved.names === null
                  ? { urdu: '', english: '' }
                  : { urdu: saved.names.name_ur, english: saved.names.name_en },
              text: saved.text,
              refs: saved.refs,
              lists: saved.lists,
            },
            card,
            editOf(card)?.version ?? saved.version,
          );
          const row = await spelling.guard(names.value, names.onChange, (confirmedWords) =>
            mastersSave(kind, draft, confirmedWords, origin),
          );
          if (row === undefined) throw new DraftNotSaved();
          const code = row.code === '' ? null : row.code;
          const result: DraftSaved & { edited: true } = {
            entityId: row.id,
            number: null,
            code,
            named: {
              name_ur: row.names?.name_ur ?? row.text['mark_text'] ?? '',
              name_en: row.names?.name_en ?? row.text['mark_text'] ?? '',
              tag: null,
              code,
            },
            action: card.action,
            balanceAfter: null,
            cashAfter: null,
            edited: true,
          };
          return result;
        }}
      />
      {spelling.dialog}
    </>
  );
}
