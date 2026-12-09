// The Urdu and English name of a record on an edit card, with the marks of the spelling check (PRD FR-7.24, FR-7.66).
// The texts live on the card; the marks live here so a redraw does not lose them.

import { useState } from 'react';
import type { NamePairValue } from '../../../../shared/ui';
import { valuesOf } from '../forms/fields';
import type { DraftFormProps } from '../forms/types';

export interface EditNames {
  value: NamePairValue;
  onChange: (next: NamePairValue) => void;
}

export function useEditNames(
  { card, onChange }: Pick<DraftFormProps, 'card' | 'onChange'>,
  keys: readonly [string, string] = ['name_ur', 'name_en'],
): EditNames {
  const [marks, setMarks] = useState<NamePairValue['spelling']>(undefined);
  const v = valuesOf(card);
  const value: NamePairValue = {
    urdu: v[keys[0]] ?? '',
    english: v[keys[1]] ?? '',
    spelling: marks,
  };
  return {
    value,
    onChange: (next) => {
      setMarks(next.spelling);
      // The two names are told to the shell one after the other: it applies each change to the card as it is then.
      if (next.urdu !== value.urdu) onChange(keys[0], next.urdu);
      if (next.english !== value.english) onChange(keys[1], next.english);
    },
  };
}
