// What he typed in a card's question box and the app has not read yet (plan 114 Section 20, PRD FR-7.98, FR-7.99). It
// lives here, above the card, so a language switch or a closed panel loses nothing (Code Standards F39), and Save can
// send it: what he typed counts, he never has to know about Enter. An answer is sent once (NFR-REL-1), one after
// another, because the backend reads one at a time. Money is only ever the text he typed (CLAUDE.md rule 1). The sign
// and the partner code are never here: they stay in their masked boxes (FR-7.100).

import { create } from 'zustand';
import type { AskReply } from '../../../bindings/AskReply';
import type { DraftCard } from '../../../bindings/DraftCard';
import type { DraftQuestion } from '../../../bindings/DraftQuestion';
import type { UiError } from '../../../bindings/UiError';
import type { NamePairValue } from '../../../shared/ui';
import { answerName } from './answer-in-turn';
import { keepNameMarks } from './name-marks';
import { drawnQuestions, nameStemOf, openQuestionsOf, textOf, type NameStem } from './model';

/** What came of an answer: the reply to show beside the card (words, not a card), or what the backend refused. */
export interface Answered {
  reply: AskReply | null;
  error: UiError | null;
}

/** One typed answer to one box. */
export interface NameAnswer {
  key: string;
  text: string;
}

const slot = (draftId: string, key: string) => `${draftId} ${key}`;

/** The words he has typed in the question boxes of the cards, and the questions those boxes were asked for. */
export interface TypedBoxes {
  /** The words of each question box, by draft and key. */
  texts: Readonly<Record<string, string>>;
  /** The two spellings of a name question, by draft and stem. */
  names: Readonly<Record<string, NamePairValue>>;
  /** The question of each box in `texts`: the box stays on screen until its words are read. */
  questions: Readonly<Record<string, DraftQuestion>>;
}

interface TypedStore extends TypedBoxes {
  /** Counts his changes to a card: a press of Save that sees it move saves nothing (plan 114 Section 20 rule 5). */
  edits: number;
  touch: () => void;
  setText: (draftId: string, question: DraftQuestion, text: string) => void;
  setNames: (draftId: string, stem: NameStem, names: NamePairValue) => void;
}

export const useTypedStore = create<TypedStore>((set) => ({
  texts: {},
  names: {},
  questions: {},
  edits: 0,
  touch: () => {
    set((now) => ({ edits: now.edits + 1 }));
  },
  setText: (draftId, question, text) => {
    const id = slot(draftId, question.key);
    set((now) => ({
      texts: { ...now.texts, [id]: text },
      questions: { ...now.questions, [id]: question },
      edits: now.edits + 1,
    }));
  },
  setNames: (draftId, stem, names) => {
    set((now) => ({
      names: { ...now.names, [slot(draftId, stem)]: names },
      edits: now.edits + 1,
    }));
  },
}));

export function typedText(draftId: string, key: string): string {
  return useTypedStore.getState().texts[slot(draftId, key)] ?? '';
}

export function typedNames(draftId: string, stem: NameStem): NamePairValue | undefined {
  return useTypedStore.getState().names[slot(draftId, stem)];
}

export const textSlot = slot;

/** The spellings of a name question that differ from what the card holds. */
export function nameAnswers(card: DraftCard, stem: NameStem, names: NamePairValue): NameAnswer[] {
  return [
    { key: `${stem}_ur`, text: names.urdu.trim() },
    { key: `${stem}_en`, text: names.english.trim() },
  ].filter((answer) => answer.text !== '' && textOf(card, answer.key) !== answer.text);
}

/**
 * The boxes a card draws: what it asks now, and before them every box that still holds his words though the card has
 * moved on (he changed them while they were being read). `emptied` is such a box with nothing left in it: what the
 * card holds is then not what the box shows, so nothing is saved.
 */
export function boxesOf(
  card: DraftCard,
  typed: TypedBoxes,
): { questions: DraftQuestion[]; emptied: DraftQuestion | undefined } {
  const open = drawnQuestions(openQuestionsOf(card));
  const mine = `${card.draft_id} `;
  const kept = Object.entries(typed.questions)
    .filter(([id, question]) => id.startsWith(mine) && !open.some((o) => o.key === question.key))
    .map(([, question]) => question);
  for (const id of Object.keys(typed.names)) {
    if (!id.startsWith(mine)) continue;
    const stem = id.slice(mine.length) as NameStem;
    if (!open.some((question) => nameStemOf(question.key) === stem)) {
      kept.push({ key: `${stem}_ur`, ask: 'assistant-ask-name', choices: [] });
    }
  }
  const emptied = kept.find((question) => {
    const stem = nameStemOf(question.key);
    if (stem === null) return (typed.texts[slot(card.draft_id, question.key)] ?? '').trim() === '';
    const names = typed.names[slot(card.draft_id, stem)];
    return names !== undefined && `${names.urdu}${names.english}`.trim() === '';
  });
  return { questions: [...kept, ...open], emptied };
}

/** True while a box of the card holds words the app has not read yet. */
export function holdsTyped(card: DraftCard, typed: TypedBoxes): boolean {
  return boxesOf(card, typed).questions.some((question) => {
    const stem = nameStemOf(question.key);
    if (stem !== null) {
      const names = typed.names[slot(card.draft_id, stem)];
      return names !== undefined && nameAnswers(card, stem, names).length > 0;
    }
    return (
      question.choices.length === 0 &&
      (typed.texts[slot(card.draft_id, question.key)] ?? '').trim() !== ''
    );
  });
}

/** True while a box of the card shows something other than what the card holds: such a card is not saved. */
export function unread(card: DraftCard, typed: TypedBoxes): boolean {
  return holdsTyped(card, typed) || boxesOf(card, typed).emptied !== undefined;
}

// The order of the answers of one card: the backend reads one at a time and refuses a second while it is busy.
const turns = new Map<string, Promise<void>>();

/** Runs `work` after what the card already has on its way. */
export function inTurn<T>(draftId: string, work: () => Promise<T>): Promise<T> {
  const before = turns.get(draftId);
  const next = before === undefined ? work() : before.then(work);
  const settle = () => undefined;
  const tail = next.then(settle, settle);
  turns.set(draftId, tail);
  void tail.then(() => {
    if (turns.get(draftId) === tail) turns.delete(draftId);
  });
  return next;
}

// The boxes whose words are on their way now, what he asked to send after them, and what the app could not read, by box.
const flights = new Map<string, Promise<Answered>>();
const wanted = new Map<string, string>();
const refused = new Map<string, string>();

function without<T>(all: Readonly<Record<string, T>>, id: string): Record<string, T> {
  return Object.fromEntries(Object.entries(all).filter(([key]) => key !== id));
}

/** The box's words are read, or it was left empty: it goes (without counting as his change). */
function drop(id: string): void {
  useTypedStore.setState((now) => ({
    texts: without(now.texts, id),
    questions: without(now.questions, id),
  }));
}

function dropNames(id: string): void {
  useTypedStore.setState((now) => ({ names: without(now.names, id) }));
}

/** One flight per box at a time: it reads whatever the box holds when its answer comes, so nothing goes twice. */
function fly(id: string, work: () => Promise<Answered>): Promise<Answered> {
  const done = work().finally(() => {
    if (flights.get(id) !== done) return;
    flights.delete(id);
    wanted.delete(id);
  });
  flights.set(id, done);
  return done;
}

/**
 * Sends the typed words of a box: null when there is nothing to send. If he changes them while they are on their way,
 * the box stays with the new words until the app has read them (NFR-REL-1, rule 5). They go next only if he asks
 * (Enter, leaving the box, Save), so a half typed figure is never read. `left` is the send of leaving the box, which
 * does not ask the app again about words it has just said it cannot read.
 */
export function sendTyped(
  draftId: string,
  key: string,
  send: (given: { text: string }) => Promise<Answered>,
  left = false,
): Promise<Answered> | null {
  const id = slot(draftId, key);
  const first = typedText(draftId, key).trim();
  const going = flights.get(id);
  if (going !== undefined) {
    wanted.set(id, first);
    return going;
  }
  if (first === '' || (left && refused.get(id) === first)) return null;
  return fly(id, async () => {
    let text = first;
    for (;;) {
      const result = await send({ text });
      if (result.error === null) refused.delete(id);
      else refused.set(id, text);
      const now = typedText(draftId, key).trim();
      // Words of the app's own ("which one?") end it here; what he typed since stays in the box.
      if (now !== '' && now !== text && wanted.get(id) === now && result.reply === null) {
        text = now;
        continue;
      }
      if (result.error === null && now === text) drop(id);
      return result;
    }
  });
}

const spelt = (names: NamePairValue) => `${names.urdu.trim()}\n${names.english.trim()}`;

/** Sends the two spellings of a name question (one answer fills both, `answerName`). Null when there is nothing. */
export function sendNames(
  card: DraftCard,
  stem: NameStem,
  send: (key: string, given: { text: string }) => Promise<Answered>,
  current: () => DraftCard | undefined,
  left = false,
): Promise<Answered> | null {
  const id = slot(card.draft_id, stem);
  const first = typedNames(card.draft_id, stem);
  const going = flights.get(id);
  if (going !== undefined) {
    if (first !== undefined) wanted.set(id, spelt(first));
    return going;
  }
  if (first === undefined || nameAnswers(card, stem, first).length === 0) return null;
  if (left && refused.get(id) === spelt(first)) return null;
  return fly(id, async () => {
    let names = first;
    let result: Answered = { reply: null, error: null };
    for (;;) {
      const answers = nameAnswers(current() ?? card, stem, names);
      if (answers.length > 0) {
        // The words the spelling rules made are asked about before the save (PRD FR-7.66).
        keepNameMarks(card.draft_id, names.spelling);
        result = await answerName(answers, send, current);
      }
      if (result.error === null) refused.delete(id);
      else refused.set(id, spelt(names));
      const now = typedNames(card.draft_id, stem);
      if (now === undefined) return result;
      if (spelt(now) !== spelt(names) && wanted.get(id) === spelt(now) && result.reply === null) {
        names = now;
        continue;
      }
      if (result.error === null && spelt(now) === spelt(names)) dropNames(id);
      return result;
    }
  });
}

/** He left a box with nothing in it: there is nothing to keep it for. */
export function leaveEmpty(draftId: string, key: string): void {
  const id = slot(draftId, key);
  if (!flights.has(id) && typedText(draftId, key).trim() === '') drop(id);
}

export function leaveEmptyNames(draftId: string, stem: NameStem): void {
  const id = slot(draftId, stem);
  const names = typedNames(draftId, stem);
  if (!flights.has(id) && names !== undefined && `${names.urdu}${names.english}`.trim() === '') {
    dropNames(id);
  }
}

/** Forgets everything of a card that has left the screen. */
export function forgetTyped(draftId: string): void {
  const mine = <T>(all: Readonly<Record<string, T>>) =>
    Object.fromEntries(Object.entries(all).filter(([id]) => !id.startsWith(`${draftId} `)));
  useTypedStore.setState((now) => ({
    texts: mine(now.texts),
    names: mine(now.names),
    questions: mine(now.questions),
  }));
  for (const map of [flights, wanted, refused]) {
    for (const id of [...map.keys()]) if (id.startsWith(`${draftId} `)) map.delete(id);
  }
  turns.delete(draftId);
}

// Whether the mouse button is down now: leaving a box by a click must let the click finish first.
let pressed = false;
window.addEventListener('mousedown', () => (pressed = true), true);
window.addEventListener('mouseup', () => (pressed = false), true);

/**
 * Runs after the click that is going on, or one turn later when there is none. An answer redraws the card, so sending it
 * in the middle of a click would move the button from under the mouse and lose the press.
 */
export function afterPress(run: () => void): void {
  const later = () => window.setTimeout(run, 0);
  if (pressed) window.addEventListener('mouseup', later, { capture: true, once: true });
  else later();
}
