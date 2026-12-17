// The "check the spelling" marks of the names on an entry card (PRD FR-7.66). The name question writes the names to the
// card through the backend, and the small form that saves them asks about the marked words first, so the marks live
// here, by card, where both read them.

import { create } from 'zustand';
import type { NamePairValue } from '../../../shared/ui';

type Marks = NamePairValue['spelling'];

interface NameMarks {
  byDraft: Readonly<Record<string, Marks>>;
  set: (draftId: string, marks: Marks) => void;
}

const useStore = create<NameMarks>((set) => ({
  byDraft: {},
  set: (draftId, marks) => {
    set((now) => ({ byDraft: { ...now.byDraft, [draftId]: marks } }));
  },
}));

/** The marks of one card's names, and how to keep new ones. */
export function useNameMarks(draftId: string): [Marks, (marks: Marks) => void] {
  const marks = useStore((state) => state.byDraft[draftId]);
  const set = useStore((state) => state.set);
  return [
    marks,
    (next) => {
      set(draftId, next);
    },
  ];
}

/** Keeps the marks of the names a question sends, from outside a component. */
export function keepNameMarks(draftId: string, marks: Marks): void {
  useStore.getState().set(draftId, marks);
}
