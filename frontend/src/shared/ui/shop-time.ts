// A shop time in words for the notices about the shop hours (PRD FR-21.5, plan 102): "صبح 5" and
// "رات 9" in Urdu, "5 am" and "9 pm" in English. The minutes show only when they are not 00. Display
// only: the backend decides whether it is inside the hours.

import { useLocalization } from '@fluent/react';
import { clockPartsOf } from '../edit';

export function useShopTimeText(): (time: string) => string {
  const { l10n } = useLocalization();
  return (time) => {
    const parts = clockPartsOf(time);
    if (parts === null) return time;
    const clock = parts.minute === '00' ? parts.hour : `${parts.hour}:${parts.minute}`;
    return l10n.getString('common-shop-time', {
      clock,
      part: parts.part,
      meridian: parts.meridian,
    });
  };
}
