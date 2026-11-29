// The status bar's notice outside the shop hours (PRD FR-21.5, plan 102): amber, with a clock, naming
// the hours, in the Urdu and the English app, while the backend says it is outside them. The day's status
// is read again once a minute, so the notice comes at the closing time and goes at the opening time.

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

const notice = () => document.querySelector<HTMLElement>('footer [data-shop-hours-over]');

describe.each(LANGUAGES)('the shop hours notice in the status bar (%s)', (language) => {
  const m = (id: string, vars: Record<string, string> = {}) => message(language, id, vars);
  const shopTime = (clock: string, part: string, meridian: string) =>
    m('common-shop-time', { clock, part, meridian });
  const words = () =>
    m('common-after-hours-title', {
      opening: shopTime('5', 'morning', 'am'),
      closing: shopTime('9', 'night', 'pm'),
    });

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

  it('shows the hours in amber with an icon while it is outside them', async () => {
    vi.mocked(appApi.dayStatus).mockResolvedValue(OUTSIDE);
    await renderApp('/day');
    await waitFor(() => {
      expect(notice()).not.toBeNull();
    });
    expect(visible(notice()?.textContent)).toBe(words());
    expect(words()).toBe(
      language === 'ur'
        ? 'دکان کا وقت ختم ہے (صبح 5 سے رات 9 بجے تک)'
        : 'Shop hours are over (5 am to 9 pm)',
    );
    expect(notice()).toHaveClass('text-warn');
    expect(notice()?.querySelector('svg[aria-hidden="true"]')).not.toBeNull();
  });

  it('is not shown inside the hours, and comes and goes as the day status is read again', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    vi.mocked(appApi.dayStatus).mockResolvedValue(DAY);
    await renderApp('/day');
    await screen.findByRole('contentinfo');
    await waitFor(() => {
      expect(appApi.dayStatus).toHaveBeenCalled();
    });
    expect(notice()).toBeNull();
    // The closing time passes: the next read says so, with no save and no reload.
    vi.mocked(appApi.dayStatus).mockResolvedValue(OUTSIDE);
    await act(() => vi.advanceTimersByTimeAsync(DAY_STATUS_POLL_MS));
    await waitFor(() => {
      expect(visible(notice()?.textContent)).toBe(words());
    });
    // The opening time passes: it goes.
    vi.mocked(appApi.dayStatus).mockResolvedValue(DAY);
    await act(() => vi.advanceTimersByTimeAsync(DAY_STATUS_POLL_MS));
    await waitFor(() => {
      expect(notice()).toBeNull();
    });
  });
});
