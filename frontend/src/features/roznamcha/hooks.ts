// The read of the day book as a hook (Code Standards F6). The rows on screen stay while the next page
// or day is on its way, so the page never flashes empty.

import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { roznamchaDay } from './api';
import type { RoznamchaDayInput } from './types';

export const ROZNAMCHA_KEY = ['roznamcha'] as const;

/** One page of one day. `input` is null while the page cannot ask yet (today not known). */
export function useRoznamchaDay(input: RoznamchaDayInput | null) {
  return useQuery({
    queryKey: [...ROZNAMCHA_KEY, input],
    queryFn: () => {
      if (input === null) throw new Error('no day to read');
      return roznamchaDay(input);
    },
    enabled: input !== null,
    placeholderData: keepPreviousData,
    // Entries are saved on other screens: opening the day book reads it again.
    refetchOnMount: 'always',
  });
}
