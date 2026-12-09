// The one command of the list card that the single card has no use for (plan 113 Section 5.3): the list again, with
// new totals, after a row was saved or removed. Rows are answered and closed by the single card's commands.

import type { AskReply } from '../../../../bindings/AskReply';
import type { AssistantListRefreshInput } from '../../../../bindings/AssistantListRefreshInput';
import { callCommand } from '../../../../shared/api';

export function assistantListRefresh(input: AssistantListRefreshInput): Promise<AskReply> {
  return callCommand<AskReply>('assistant_list_refresh', { input });
}
