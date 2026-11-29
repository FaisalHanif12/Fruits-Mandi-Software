import { useQuery } from '@tanstack/react-query';
import { dayStatus } from './api';

/** How often the day's status is read again by itself, in milliseconds. */
export const DAY_STATUS_POLL_MS = 60_000;

/**
 * Today's date and whether the day is open, for the status bar, the dashboard and the entry screens.
 * It is read again after any save of an entry and once a minute, so they follow the clock: midnight,
 * and the automatic close at the closing time (PRD FR-21.5).
 */
export function useDayStatus() {
  return useQuery({
    queryKey: ['day_status'],
    queryFn: dayStatus,
    refetchInterval: DAY_STATUS_POLL_MS,
  });
}
