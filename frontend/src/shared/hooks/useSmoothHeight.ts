// A card that grows and shrinks with what it holds (plan 114 Section 16 D8, PRD FR-7.97): when its height changes, it
// moves from the old height to the new one in the motion time of the design, and jumps for a person whose system asks
// for no motion. The sizes are watched, not the renders, so words that arrive late (a preview) move smoothly too.

import { useEffect, type RefObject } from 'react';
import { tokenMs } from './tokenPx';

const STILL = '(prefers-reduced-motion: reduce)';

export function useSmoothHeight(ref: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const element = ref.current;
    if (element === null || typeof ResizeObserver !== 'function') return undefined;
    if (typeof element.animate !== 'function') return undefined;
    let last = element.offsetHeight;
    let moving = false;
    const observer = new ResizeObserver(() => {
      // The sizes in between are the movement itself.
      if (moving) return;
      const before = last;
      const next = element.offsetHeight;
      last = next;
      if (before === next || before === 0 || window.matchMedia(STILL).matches) return;
      moving = true;
      const movement = element.animate(
        [{ blockSize: `${String(before)}px` }, { blockSize: `${String(next)}px` }],
        { duration: tokenMs('--motion-fast', 0), easing: 'ease-out' },
      );
      const settle = () => {
        moving = false;
        last = element.offsetHeight;
      };
      movement.addEventListener('finish', settle);
      movement.addEventListener('cancel', settle);
    });
    observer.observe(element);
    return () => {
      observer.disconnect();
    };
  }, [ref]);
}
