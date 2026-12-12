// The answer of the name box (plan 114 Section 17 W4). One answer fills both spellings on the backend, so only the first
// box is sent; the second goes only when the spelling he saw differs from the one the backend made, so his own correction
// is not lost.

import type { DraftCard } from '../../../bindings/DraftCard';
import { textOf } from './model';
import type { NameAnswer } from './NameQuestion';

export async function answerName<Result extends { error: unknown }>(
  answers: readonly NameAnswer[],
  send: (key: string, given: { text: string }) => Promise<Result>,
  /** The card as it is after an answer. */
  current: () => DraftCard | undefined,
): Promise<Result> {
  const [first, ...rest] = answers;
  if (first === undefined) throw new Error('A name question answers at least one box.');
  const result = await send(first.key, { text: first.text });
  const card = current();
  if (result.error !== null || card === undefined) return result;
  const differs = rest.find((answer) => textOf(card, answer.key) !== answer.text);
  return differs === undefined ? result : send(differs.key, { text: differs.text });
}
