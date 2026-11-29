import { useQuery } from '@tanstack/react-query';
import { dayStatus } from './api';

/** How often the day's status is read again by itself, in milliseconds. */
export const DAY_STATUS_POLL_MS = 60_000;

/**
 * Today's date, whether the day is open and whether it is outside the shop hours, for the status bar
 * and the dashboard. It is read again after any save of an entry and once a minute, so the shop hours
 * notice comes and goes at the opening and closing times (PRD FR-21.5).
 */
export function useDayStatus() {
  return useQuery({
    queryKey: ['day_status'],
    queryFn: dayStatus,
    refetchInterval: DAY_STATUS_POLL_MS,
  });
}
