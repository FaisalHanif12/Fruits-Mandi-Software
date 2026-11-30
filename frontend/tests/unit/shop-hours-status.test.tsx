// Outside the shop hours the status bar shows no line about them (Umar, 30-11-2026: "remove that
// line"). A save then still asks for a reason and the sign (PRD FR-21.5, after-hours.test.tsx). The
// day's status is still read again once a minute, so the open or closed day follows the clock.

import { act, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as appApi from '../../src/app/api';
import { DAY_STATUS_POLL_MS } from '../../src/app/use-day-status';
import { LANGUAGES } from '../../src/i18n';
import {
  DAY,
  healthyBackend,
  leaveAppWindow,
  renderApp,
  resetClientState,
  sessionUser,
  signedIn,
} from '../helpers/app';
import { message, visible } from '../helpers/render';

vi.mock('../../src/app/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/settings/api');

const OUTSIDE = { ...DAY, outside_hours: true };

describe.each(LANGUAGES)('the status bar outside the shop hours (%s)', (language) => {
  const m = (id: string, vars: Record<string, string> = {}) => message(language, id, vars);
  const footer = () => document.querySelector<HTMLElement>('footer');

  beforeEach(() => {
    vi.resetAllMocks();
    healthyBackend();
    resetClientState(language);
    signedIn(sessionUser({ language }));
  });

  afterEach(() => {
    vi.useRealTimers();
    leaveAppWindow();
  });

  it('has no line about the shop hours', async () => {
    vi.mocked(appApi.dayStatus).mockResolvedValue(OUTSIDE);
    await renderApp('/day');
    await waitFor(() => {
      expect(visible(footer()?.textContent)).toContain(m('layout-status-day-open'));
    });
    const words = language === 'ur' ? 'دکان کا وقت ختم' : 'Shop hours are over';
    expect(visible(footer()?.textContent)).not.toContain(words);
    expect(footer()?.querySelector('[data-shop-hours-over]')).toBeNull();
  });

  it('shows a day closed by itself at the next read, with no save and no reload', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    vi.mocked(appApi.dayStatus).mockResolvedValue(DAY);
    await renderApp('/day');
    await screen.findByRole('contentinfo');
    await waitFor(() => {
      expect(visible(footer()?.textContent)).toContain(m('layout-status-day-open'));
    });
    vi.mocked(appApi.dayStatus).mockResolvedValue({ ...OUTSIDE, today_open: false });
    await act(() => vi.advanceTimersByTimeAsync(DAY_STATUS_POLL_MS));
    await waitFor(() => {
      expect(visible(footer()?.textContent)).toContain(m('layout-status-day-closed'));
    });
  });
});
