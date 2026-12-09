// An edit of an entry whose day is closed (plan 113 X9, PRD FR-21.4): the day is reopened with the same reason and sign,
// the one save runs, and the day closes again whether the save went through or not.

import { assistantOrigin } from '../../../../shared/api';
import { dayFixCloseFromCard, dayFixOpenFromCard } from './api';
import type { Proof } from './proof';

/** `day` is the day to reopen (`YYYY-MM-DD`), or null when the day is open: then the save just runs. */
export async function withDayOpen<Saved>(
  day: string | null,
  draftId: string,
  proof: Proof,
  save: (origin: ReturnType<typeof assistantOrigin>) => Promise<Saved>,
): Promise<Saved> {
  // The reopening is marked with the origin; the partner code goes only to the save that checks it.
  const mark = assistantOrigin(draftId, proof);
  const withCode = proof.code === undefined ? mark : { ...mark, code: proof.code };
  const fix = day === null ? null : await dayFixOpenFromCard(day, proof.reason, proof.sign, mark);
  try {
    return await save(withCode);
  } finally {
    if (fix !== null) await dayFixCloseFromCard(fix.token, mark);
  }
}
