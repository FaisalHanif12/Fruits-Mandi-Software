// باغات اور مارکیٹ سفر (plan 111 I2 and I8, PRD FR-9.1, FR-19.11, FR-7.92) in the Urdu and the English app,
// against a fake `ventures_list` with the worked numbers (garden of E2E-40: profit 11,400; trip of E2E-34b:
// loss 1,940; both 9,460): the two tiles open the page with their kind and Back returns; rows under their
// month with profit or loss said in words and a loss in the due colour; the totals the backend sent; the
// filters sent and kept in the address; 30 rows a page with previous and next; the four states; Enter opens a
// garden or a trip and Back returns with the filters; a language switch keeps the page. Nothing is added up.

import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { VentureListRow } from '../../src/bindings/VentureListRow';
import * as dashboardApi from '../../src/features/dashboard/api';
import { LANGUAGES, type Language } from '../../src/i18n';
import { CommandError } from '../../src/shared/api';
import { resetPagerMemory } from '../../src/shared/hooks/usePager';
import { useLanguageStore } from '../../src/shared/i18n';
import { named } from '../helpers/bikri-screen';
import {
  healthyBackend,
  leaveAppWindow,
  press,
  renderApp,
  resetClientState,
  sessionUser,
  signedIn,
} from '../helpers/app';
import { fakeDashboard } from '../helpers/dashboard';
import { RECORD_ROWS, pageText, pagerButton, rangeText } from '../helpers/pager';
import { message, visible } from '../helpers/render';
import { refusal } from '../helpers/ui-error';
import { SARGODHA, SHAHPUR, noVentures, venturesPage } from '../helpers/ventures-list';

vi.mock('../../src/app/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/dashboard/api');
vi.mock('../../src/features/gardens/api');
vi.mock('../../src/features/trips/api');
vi.mock('../../src/features/purchases/api');
vi.mock('../../src/features/partners/api');

/** What the page asks when nothing is chosen. */
const PLAIN = {
  kind: 'all',
  status: 'all',
  text: null,
  from: null,
  to: null,
  page: 1,
  limit: RECORD_ROWS,
};

const lastAsk = () => vi.mocked(dashboardApi.venturesList).mock.calls.at(-1)?.[0];

beforeEach(() => {
  vi.clearAllMocks();
  resetPagerMemory();
  healthyBackend();
  fakeDashboard();
  vi.mocked(dashboardApi.venturesList).mockResolvedValue(venturesPage());
});

afterEach(() => {
  leaveAppWindow();
});

const row = (id: string) => document.querySelector<HTMLElement>(`.ag-row[row-id="${id}"]`);
const cellOf = (id: string, column: string) =>
  row(id)?.querySelector<HTMLElement>(`[col-id="${column}"]`) ?? null;
const cell = (id: string, column: string) => visible(cellOf(id, column)?.textContent);
const pinned = (column: string) =>
  visible(document.querySelector(`.ag-row-pinned [col-id="${column}"]`)?.textContent);

describe.each(LANGUAGES)('gardens and market trips (%s)', (language) => {
  beforeEach(() => {
    resetClientState(language);
    signedIn(sessionUser({ language }));
  });

  const m = (id: string, vars: Record<string, string | number> = {}) => message(language, id, vars);
  const heading = () =>
    screen.findByRole('heading', {
      level: 1,
      name: (text) => visible(text) === m('ventures-page-title'),
    });
  const loaded = () =>
    waitFor(() => {
      expect(cell('garden-1', 'code')).toBe('0080');
    });
  const open = async (path = '/ventures') => {
    const view = await renderApp(path);
    await heading();
    return { ...view, user: userEvent.setup() };
  };
  const total = (id: 'gardens' | 'trips') =>
    visible(
      screen.getByRole('main').querySelector(`dl[aria-label] [data-total="${id}"] dd`)?.textContent,
    );

  it.each([
    ['dashboard-tile-gardens', 'garden'],
    ['dashboard-tile-trips', 'trip'],
  ] as const)(
    'the tile %s opens the page with its kind chosen, and Back returns to the dashboard',
    async (labelId, kind) => {
      const user = userEvent.setup();
      const { router } = await renderApp('/');
      const tile = await waitFor(() => {
        const found = Array.from(
          document.querySelectorAll<HTMLElement>('main button[data-nav-field]'),
        ).find((candidate) => visible(candidate.textContent).startsWith(m(labelId)));
        if (found === undefined) throw new Error('no tile yet');
        return found;
      });
      await user.click(tile);
      await heading();
      expect(router.state.location.pathname).toBe('/ventures');
      expect(router.state.location.search).toEqual({ kind });
      await waitFor(() => {
        expect(lastAsk()).toEqual({ ...PLAIN, kind });
      });
      await user.click(await screen.findByRole('button', { name: m('common-back') }));
      await waitFor(() => {
        expect(router.state.location.pathname).toBe('/');
      });
    },
    60_000,
  );

  it('shows both kinds under the month with profit or loss in words and the totals the backend sent', async () => {
    await open();
    await loaded();
    expect(vi.mocked(dashboardApi.venturesList).mock.calls[0]?.[0]).toEqual(PLAIN);

    expect(cell('garden-1', 'kind')).toBe(m('glossary-bagh'));
    expect(cell('garden-1', 'name')).toBe(language === 'ur' ? 'شاہ پور باغ' : 'Shahpur Garden');
    expect(cell('garden-1', 'date')).toBe('10-10-2026');
    expect(cell('garden-1', 'status')).toBe(m('ventures-page-status-closed'));
    expect(cell('garden-1', 'result')).toContain('11,400');
    expect(cell('garden-1', 'result')).toContain(m('ventures-page-profit'));
    expect(cell('garden-1', 'commission')).toBe('8,000');
    expect(cellOf('garden-1', 'result')?.classList).not.toContain('cell-tone-due');

    // A trip shows its market, and a loss is said in words and reads in the due colour.
    expect(cell('trip-2', 'kind')).toBe(m('glossary-market-safar'));
    expect(cell('trip-2', 'name')).toBe('Sargodha');
    expect(cell('trip-2', 'status')).toBe(m('ventures-page-status-open'));
    expect(cell('trip-2', 'result')).toContain('1,940');
    expect(cell('trip-2', 'result')).toContain(m('ventures-page-loss'));
    expect(cellOf('trip-2', 'result')?.classList).toContain('cell-tone-due');

    // The month heading with the backend's count and subtotals.
    const page = visible(document.body.textContent);
    expect(page).toContain(`${m('report-month-10')} 2026`);
    expect(page).toContain('9,460');

    // Both together in the totals row; gardens and trips each under the table.
    expect(pinned('name')).toBe(m('ventures-page-total-both'));
    expect(pinned('result')).toContain('9,460');
    expect(pinned('result')).toContain(m('ventures-page-profit'));
    expect(pinned('commission')).toBe('9,200');
    expect(total('gardens')).toContain('11,400');
    expect(total('gardens')).toContain(m('ventures-page-profit'));
    expect(total('trips')).toContain('1,940');
    expect(total('trips')).toContain(m('ventures-page-loss'));

    // One page still shows the page number, with previous and next off (plan 111 I8).
    expect(page).toContain(pageText(language, 1, 1));
    expect(await pagerButton(language, 'previous')).toBeDisabled();
    expect(await pagerButton(language, 'next')).toBeDisabled();
  }, 60_000);

  it('sends the kind, the status and the search, and keeps them in the address', async () => {
    const { router, user } = await open();
    await loaded();
    await user.click(screen.getByRole('combobox', { name: named(m('ventures-page-kind')) }));
    await user.click(
      await screen.findByRole('option', { name: named(m('ventures-page-kind-trip')) }),
    );
    await user.click(screen.getByRole('combobox', { name: named(m('ventures-page-state')) }));
    await user.click(
      await screen.findByRole('option', { name: named(m('ventures-page-state-open')) }),
    );
    await user.type(screen.getByRole('textbox', { name: named(m('common-search-label')) }), 'sar');
    await waitFor(() => {
      expect(lastAsk()).toEqual({ ...PLAIN, kind: 'trip', status: 'open', text: 'sar' });
    });
    expect(router.state.location.search).toEqual({ kind: 'trip', status: 'open', text: 'sar' });
  }, 60_000);

  it('thirty rows a page, with next, previous and the page number', async () => {
    const many = (page: number): VentureListRow[] =>
      Array.from({ length: page === 1 ? 30 : 15 }, (_, place) => ({
        ...SARGODHA,
        id: (page - 1) * 30 + place + 1,
      }));
    vi.mocked(dashboardApi.venturesList).mockImplementation((input) =>
      Promise.resolve(
        venturesPage({ rows: many(input.page), total_rows: 45, page_count: 2, page: input.page }),
      ),
    );
    const { user } = await open();
    await waitFor(() => {
      expect(visible(document.body.textContent)).toContain(rangeText(language, 1, 30, 45));
    });
    expect(visible(document.body.textContent)).toContain(pageText(language, 1, 2));
    await user.click(await pagerButton(language, 'next'));
    await waitFor(() => {
      expect(visible(document.body.textContent)).toContain(rangeText(language, 31, 45, 45));
    });
    expect(lastAsk()).toEqual({ ...PLAIN, page: 2 });
    await user.click(await pagerButton(language, 'previous'));
    await waitFor(() => {
      expect(visible(document.body.textContent)).toContain(rangeText(language, 1, 30, 45));
    });
  }, 60_000);

  it('loading, then an error says so and the retry button asks again', async () => {
    let fail: (reason: unknown) => void = () => undefined;
    vi.mocked(dashboardApi.venturesList).mockImplementationOnce(
      () =>
        new Promise((_, reject) => {
          fail = reject;
        }),
    );
    const { user } = await open();
    expect((await screen.findAllByTestId('skeleton-row')).length).toBeGreaterThan(0);
    await waitFor(() => {
      expect(dashboardApi.venturesList).toHaveBeenCalledTimes(1);
    });
    act(() => {
      fail(new CommandError(refusal([{ code: 'ERR_INTERNAL' }])));
    });
    expect(
      await screen.findByText((text) => visible(text) === m('ventures-page-failed')),
    ).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: m('common-retry') }));
    await loaded();
  }, 60_000);

  it('with nothing yet it says so and has the button to start a trip', async () => {
    vi.mocked(dashboardApi.venturesList).mockResolvedValue(noVentures());
    const { router, user } = await open('/ventures?kind=trip');
    expect(
      await screen.findByText((text) => visible(text) === m('ventures-page-empty-trip')),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole('button', { name: (name) => visible(name) === m('gardens-new') }),
    ).toBeNull();
    await user.click(
      screen.getByRole('button', { name: (name) => visible(name) === m('trips-new') }),
    );
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/trips/new');
    });
  }, 60_000);

  it('a filter with no match says so and clears', async () => {
    vi.mocked(dashboardApi.venturesList).mockImplementation((input) =>
      Promise.resolve(input.text === null ? venturesPage() : noVentures()),
    );
    const { router, user } = await open('/ventures?text=zzz');
    expect(
      await screen.findByText((text) => visible(text) === m('ventures-page-no-match')),
    ).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: m('ventures-page-clear') }));
    await loaded();
    expect(router.state.location.search).toEqual({});
    expect(lastAsk()).toEqual(PLAIN);
  }, 60_000);

  it('the keyboard alone: Enter opens the garden, Back returns with the filters, Enter on a trip opens it', async () => {
    const { router, user } = await open('/ventures?status=closed');
    await loaded();
    const first = cellOf('garden-1', 'code');
    if (first === null) throw new Error('no cell');
    act(() => {
      first.focus();
    });
    await user.keyboard('{Enter}');
    await waitFor(() => {
      expect(router.state.location.pathname).toBe(`/gardens/${String(SHAHPUR.id)}`);
    });
    // Esc is Back (PRD FR-7.18, FR-7.92).
    press('Escape');
    await heading();
    expect(router.state.location.search).toEqual({ status: 'closed' });
    await loaded();
    const trip = cellOf('trip-2', 'code');
    if (trip === null) throw new Error('no cell');
    act(() => {
      trip.focus();
    });
    await user.keyboard('{Enter}');
    await waitFor(() => {
      expect(router.state.location.pathname).toBe(`/trips/${String(SARGODHA.id)}`);
    });
  }, 60_000);

  it('a language switch keeps the filters and redraws the names', async () => {
    await open('/ventures?kind=garden&text=shah');
    await loaded();
    const other: Language = language === 'ur' ? 'en' : 'ur';
    act(() => {
      useLanguageStore.setState({ language: other });
    });
    await waitFor(() => {
      expect(cell('garden-1', 'name')).toBe(other === 'ur' ? 'شاہ پور باغ' : 'Shahpur Garden');
    });
    expect(
      screen.getByRole('textbox', { name: named(message(other, 'common-search-label')) }),
    ).toHaveValue('shah');
    expect(lastAsk()).toEqual({ ...PLAIN, kind: 'garden', text: 'shah' });
    // The words of the page are the other language's.
    expect(
      within(screen.getByRole('main')).getByText(
        (text) => visible(text) === message(other, 'ventures-page-total-trips'),
      ),
    ).toBeInTheDocument();
  }, 60_000);
});
