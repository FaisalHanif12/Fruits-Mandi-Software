// The edit card of a commission rule (plan 113 D4, PRD 11, FR-7.70, FR-7.95). The saved rule is read with `rules_get`,
// the changed boxes are laid over it, and the save is the screen's own `rules_save` with the origin `assistant`. A rule
// that saved lines were charged by takes only a new last date and its active switch; the backend refuses the rest.

import { useLocalization } from '@fluent/react';
import { useQuery } from '@tanstack/react-query';
import type { ReactNode } from 'react';
import { rulesSave } from '../../../rules';
import { rulesGet } from '../../../rules/api';
import { ruleDraftOf } from '../../../rules/draft';
import type { BoxSpec } from '../forms/parts';
import type { DraftFormProps, DraftSaved } from '../forms/types';
import { savedTitleIdOf } from '../model';
import { editOf } from './model';
import { ruleOver } from './over-record';
import { RecordEditFrame } from './RecordEditFrame';

export interface RuleEditFrameProps extends Pick<
  DraftFormProps,
  'card' | 'onState' | 'registerSave' | 'autoFocusKey'
> {
  boxes: (shown: (path: string) => ReactNode) => readonly BoxSpec[];
  fieldsShown: readonly string[];
  labels: Readonly<Record<string, string>>;
}

export function RuleEditFrame(props: RuleEditFrameProps) {
  const { card } = props;
  const { l10n } = useLocalization();
  const saved = useQuery({
    queryKey: ['assistant-draft', 'edit-rule', card.entity_id],
    queryFn: () => rulesGet(card.entity_id ?? 0),
    enabled: card.entity_id !== null,
    staleTime: 0,
    gcTime: 0,
  }).data;

  return (
    <RecordEditFrame
      card={card}
      onState={props.onState}
      registerSave={props.registerSave}
      autoFocusKey={props.autoFocusKey}
      // A rule has no name of its own: the line says what kind of record it is.
      name={saved === undefined ? null : l10n.getString(savedTitleIdOf(card.action))}
      boxes={props.boxes}
      fieldsShown={props.fieldsShown}
      labels={props.labels}
      save={async (origin): Promise<DraftSaved> => {
        if (saved === undefined) throw new Error('The saved rule is not read yet.');
        const draft = ruleOver(ruleDraftOf(saved), card, editOf(card)?.version ?? saved.version);
        await rulesSave(draft, origin);
        const result: DraftSaved & { edited: true } = {
          entityId: saved.id,
          number: null,
          code: null,
          action: card.action,
          balanceAfter: null,
          cashAfter: null,
          edited: true,
        };
        return result;
      }}
    />
  );
}
