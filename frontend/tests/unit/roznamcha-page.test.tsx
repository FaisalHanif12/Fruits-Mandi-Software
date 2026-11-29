// The day book page (plan 103, PRD FR-19.18, FR-19.11, FR-7.92) in the Urdu and the English app,
// against a fake backend with the worked day of 10-10-26 (tests/helpers/roznamcha-data.ts): cash at
// the start 50,000, in 22,800, out 14,316, at the end 58,484; بکری 2, وصولی 1, ادائیگی 1, خرچہ 2;
// the block of بکری 1 totals 36,564. The ways in (the dashboard button, the old R11 address), the day
// buttons, the go-to box and Page Up and Page Down, never past today; the type chips, the history
// switch and the number box sent to the backend; a block header that opens its entry, with the keyboard
// too; the four states; the check that warns; the print with F9; a language switch that loses nothing.
// The screen adds nothing up: every figure is the backend's.

import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as appApi from '../../src/app/api';
import * as reportsApi from '../../src/features/reports/api';
import * as roznamchaApi from '../../src/features/roznamcha/api';
import type { RoznamchaDay } from '../../src/bindings/RoznamchaDay';
import { LANGUAGES, type Language } from '../../src/i18n';
import * as dialog from '../../src/shared/api/dialog';
import * as events from '../../src/shared/api/events';
import { utcToLocalTime } from '../../src/shared/format';
import { useLanguageStore } from '../../src/shared/i18n';
import {
  DAY,
  fail,
  healthyBackend,
  leaveAppWindow,
  press,
  renderApp,
  resetClientState,
  sessionUser,
  signedIn,
} from '../helpers/app';
import { fakeDashboard } from '../helpers/dashboard';
import { message, visible } from '../helpers/render';
import {
  AKRAM,
  BIKRI_1,
  RECEIPT_1,
  WORKED_SUMMARY,
  emptyDay,
  roznamchaDayOf,
  rupees,
} from '../helpers/roznamcha-data';
import { roznamchaPrintDataOf } from '../helpers/roznamcha-print-data';

/** The item at `index`; a test fails here, not later, when the list is too short. */
function at<T>(list: readonly T[], index: number): T {
  const item = list[index];
  if (item === undefined) throw new Error(`no item ${String(index)}`);
  return item;
}

vi.mock('../../src/app/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/dashboard/api');
vi.mock('../../src/features/reports/api');
vi.mock('../../src/shared/api/dialog');
vi.mock('../../src/shared/api/events');
vi.mock('../../src/features/roznamcha/api');

const read = () => vi.mocked(roznamchaApi.roznamchaDay);
const lastRead = () => read().mock.calls.at(-1)?.[0];

/** The first request of the page: today, every type, no history, the first page. */
const PLAIN = { date: '2026-10-10', filters: {}, show_history: false, offset: 0, limit: 25 };

/** The backend's answer: the worked day for 10-10-26, an empty day for any other. */
function answer(date: string | undefined): RoznamchaDay {
  return date === '2026-10-10'
    ? roznamchaDayOf()
    : emptyDay(date ?? '2026-10-10', { day_state: 'closed', next_date: '2026-10-10' });
}

beforeEach(() => {
  vi.clearAllMocks();
  healthyBackend();
  fakeDashboard();
  vi.mocked(appApi.dayStatus).mockResolvedValue({ ...DAY, first_entry_date: '2026-08-31' });
  vi.mocked(events.listenEvent).mockResolvedValue(() => undefined);
  vi.mocked(events.emitEvent).mockResolvedValue(undefined);
  read().mockImplementation((input) => Promise.resolve(answer(input.date)));
  vi.mocked(roznamchaApi.roznamchaPrintData).mockImplementation((input) =>
    Promise.resolve(roznamchaPrintDataOf(input)),
  );
});

afterEach(() => {
  leaveAppWindow();
});

describe.each(LANGUAGES)('the day book (%s)', (language: Language) => {
  beforeEach(() => {
    resetClientState(language);
    signedIn(sessionUser({ language }));
  });

  const m = (id: string, vars: Record<string, string | number> = {}) => message(language, id, vars);
  const heading = () =>
    screen.findByRole('heading', {
      level: 1,
      name: (text) => visible(text) === m('roznamcha-title'),
    });
  const open = async (path = '/reports/roznamcha') => {
    const result = await renderApp(path);
    await heading();
    return result;
  };
  const blocks = () => Array.from(document.querySelectorAll<HTMLElement>('[data-entry]'));
  const waitForBlocks = async (count: number) => {
    await waitFor(() => {
      expect(blocks()).toHaveLength(count);
    });
    return blocks();
  };
  const header = (block: HTMLElement) => {
    const button = block.querySelector<HTMLButtonElement>('h3 button');
    if (button === null) throw new Error('no header button');
    return button;
  };
  const button = (id: string) =>
    screen.getByRole('button', { name: (text) => visible(text).includes(m(id)) });
  const chip = (type: string) => {
    const group = screen.getByRole('group', { name: m('roznamcha-types-label') });
    return within(group).getByRole('button', {
      name: (text) => visible(text).startsWith(m(type)),
    });
  };
  const historyBox = () => screen.getByRole('checkbox', { name: m('roznamcha-show-history') });
  const numberBox = () => screen.getByLabelText(m('roznamcha-filter-number'));

  it('R1: the dashboard button opens the day book and Back returns to the dashboard', async () => {
    const user = userEvent.setup();
    const { router } = await renderApp('/');
    const dayBook = await screen.findByRole('button', {
      name: (text) => visible(text) === m('dashboard-open-daybook'),
    });
    await user.click(dayBook);
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/reports/roznamcha');
    });
    await heading();
    await user.click(await screen.findByRole('button', { name: m('common-back') }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/');
    });
  }, 60_000);

  it('R2: the old day book report (R11) opens this page, on the last day of its range', async () => {
    const { router } = await renderApp('/reports/R11?from=01-10-2026&to=09-10-2026');
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/reports/roznamcha');
    });
    await waitFor(() => {
      expect(lastRead()?.date).toBe('2026-10-09');
    });
    expect(router.state.location.search).toEqual({ date: '2026-10-09' });
  });

  it('R2b: R11 with no dates opens on today', async () => {
    const { router } = await renderApp('/reports/R11');
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/reports/roznamcha');
    });
    await waitFor(() => {
      expect(lastRead()).toEqual(PLAIN);
    });
  });

  it('R3: the worked day shows the cash, the check, the types and every block', async () => {
    await open();
    const first = at(await waitForBlocks(6), 0);
    expect(read().mock.calls[0]?.[0]).toEqual(PLAIN);
    const cards = document.querySelector('[data-roznamcha-cards]');
    const text = visible(cards?.textContent);
    for (const figure of ['50,000', '22,800', '14,316', '58,484', '81,480']) {
      expect(text).toContain(figure);
    }
    expect(text).toContain(m('roznamcha-check-equal'));
    // The day is open and its date is the heading.
    expect(visible(document.querySelector('[data-day-bar]')?.textContent)).toContain('10-10-2026');
    expect(visible(document.querySelector('[data-day-bar]')?.textContent)).toContain(
      m('roznamcha-day-open'),
    );
    // The types, each with its count and total from the backend.
    for (const [type, count, total] of [
      ['roznamcha-type-bikri', '2', '62,164'],
      ['roznamcha-type-receipt', '1', '10,000'],
      ['roznamcha-type-payment', '1', '4,316'],
      ['roznamcha-type-expense', '2', '5,000'],
    ] as const) {
      const words = visible(chip(type).textContent);
      expect(words).toContain(count);
      expect(words).toContain(total);
    }
    // خرچہ 2: دکان 1, ذاتی 1 (the tip of the chip).
    expect(visible(chip('roznamcha-type-expense').getAttribute('title'))).toContain(
      `${m('roznamcha-entry-shop-expense')} 1`,
    );
    // Block 1: بکری 1, its 12 lines and its total 36,564 on both sides.
    const lines = within(first).getAllByRole('row');
    expect(lines).toHaveLength(1 + BIKRI_1.lines.length + 1);
    expect(visible(first.textContent).split('36,564')).toHaveLength(3);
    expect(visible(first.textContent)).toContain(
      m('report-doc-number', { kind: m('roznamcha-entry-bikri'), number: '1' }),
    );
    // The shop expense names its head and the drawing its partner and note.
    expect(visible(blocks()[4]?.textContent)).toContain(language === 'ur' ? 'بجلی' : 'Electricity');
    expect(visible(blocks()[5]?.textContent)).toContain('گھر کا خرچ');
  });

  it('R4: the time reads hour first, the hour and minute kept as one run', async () => {
    await open();
    const first = at(await waitForBlocks(6), 0);
    const time = first.querySelector('[data-entry-time]')?.textContent ?? '';
    const clock = utcToLocalTime(BIKRI_1.saved_at);
    const [hours = '0', minutes = '00'] = clock.split(':');
    const twelve = Number(hours) % 12 === 0 ? 12 : Number(hours) % 12;
    expect(visible(time).startsWith(`${String(twelve)}:${minutes}`)).toBe(true);
    // No direction mark between the hour and the minute, which would turn them round in Urdu.
    expect(time).toContain(`${String(twelve)}:${minutes}`);
  });

  it('R5: Page Up and Page Down move a day, never past today nor before the first day', async () => {
    const { router } = await open();
    await waitForBlocks(6);
    press('PageDown');
    expect(lastRead()?.date).toBe('2026-10-10');
    press('PageUp');
    await waitFor(() => {
      expect(lastRead()?.date).toBe('2026-10-09');
    });
    expect(router.state.location.search).toEqual({ date: '2026-10-09' });
    await waitFor(() => {
      expect(visible(document.querySelector('[data-day-bar]')?.textContent)).toContain(
        m('roznamcha-day-closed'),
      );
    });
    press('PageDown');
    await waitFor(() => {
      expect(router.state.location.search).toEqual({});
    });
    await waitForBlocks(6);
    // Today: the next button is off and says why.
    expect(button('period-date-later')).toBeDisabled();
    expect(button('period-date-earlier')).toBeEnabled();
  });

  it('R5b: at the first day of the books the previous button is off', async () => {
    await open('/reports/roznamcha?date=2026-08-31');
    await waitFor(() => {
      expect(lastRead()?.date).toBe('2026-08-31');
    });
    expect(button('period-date-earlier')).toBeDisabled();
    press('PageUp');
    expect(lastRead()?.date).toBe('2026-08-31');
  });

  it('R6: the go-to box takes a day (FR-7.19) and a day after today is not asked', async () => {
    const user = userEvent.setup();
    await open();
    await waitForBlocks(6);
    const box = screen.getByLabelText(m('common-goto-day'));
    await user.type(box, '9{Enter}');
    await waitFor(() => {
      expect(lastRead()?.date).toBe('2026-10-09');
    });
    await user.type(screen.getByLabelText(m('common-goto-day')), '11-10-2026{Enter}');
    expect(lastRead()?.date).toBe('2026-10-09');
  });

  it('R7: a click on a type keeps only that type; a second click and All bring all back', async () => {
    const user = userEvent.setup();
    const { router } = await open();
    await waitForBlocks(6);
    await user.click(chip('roznamcha-type-receipt'));
    await waitFor(() => {
      expect(lastRead()?.filters).toEqual({ entry_type: 'receipt' });
    });
    expect(router.state.location.search).toEqual({ type: 'receipt' });
    expect(chip('roznamcha-type-receipt')).toHaveAttribute('aria-pressed', 'true');
    await user.click(chip('roznamcha-types-all'));
    await waitFor(() => {
      expect(router.state.location.search).toEqual({});
    });
  });

  it('R8: the switch asks for old versions and reversals', async () => {
    const user = userEvent.setup();
    await open();
    await waitForBlocks(6);
    await user.click(historyBox());
    await waitFor(() => {
      expect(lastRead()?.show_history).toBe(true);
    });
  });

  it('R8b: an old version and its reversal say what they are', async () => {
    read().mockResolvedValue(
      roznamchaDayOf({
        entries: [
          { ...RECEIPT_1, entry_id: 51, status: 'reversed' },
          { ...RECEIPT_1, entry_id: 52, status: 'reversal', is_cancelled: true },
        ],
      }),
    );
    await open('/reports/roznamcha?history=true');
    const [old, back] = await waitForBlocks(2);
    expect(visible(old?.textContent)).toContain(m('roznamcha-status-old'));
    expect(visible(back?.textContent)).toContain(m('roznamcha-status-reversal'));
    expect(visible(back?.textContent)).toContain(m('roznamcha-status-cancelled'));
  });

  it('R9: the number box sends digits after a pause, and refuses other signs under the box', async () => {
    const user = userEvent.setup();
    await open();
    await waitForBlocks(6);
    await user.type(numberBox(), '12');
    await waitFor(() => {
      expect(lastRead()?.filters).toEqual({ number: '12' });
    });
    await user.type(numberBox(), 'a');
    await waitFor(() => {
      expect(numberBox()).toHaveAttribute('aria-invalid', 'true');
    });
    expect(visible(document.querySelector('main')?.textContent)).toContain(m('err-not-a-number'));
    await waitFor(() => {
      expect(lastRead()?.filters).toEqual({});
    });
  });

  it('R10: a block header opens its entry: a sale in the sale book', async () => {
    const user = userEvent.setup();
    const { router } = await open();
    const first = at(await waitForBlocks(6), 0);
    await user.click(header(first));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/bikri/book');
    });
    expect(router.state.location.search).toEqual({ id: 41 });
  });

  it('R11: with the keyboard, ↓ moves to the next block and Enter opens it', async () => {
    const user = userEvent.setup();
    const { router } = await open();
    const all = await waitForBlocks(6);
    act(() => {
      header(at(all, 1)).focus();
    });
    await user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(header(at(all, 2)));
    await user.keyboard('{Enter}');
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/bikri/voucher');
    });
    expect(router.state.location.search).toEqual({ id: 101 });
  });

  it('R12: a failed read says so and a retry reads again', async () => {
    const user = userEvent.setup();
    read().mockRejectedValueOnce(fail({ code: 'ERR_INTERNAL' }));
    await open();
    await screen.findByText((_, el) => visible(el?.textContent) === m('roznamcha-failed'));
    await user.click(button('common-retry'));
    await waitForBlocks(6);
  });

  it('R13: an empty today offers a new sale; another empty day offers today', async () => {
    const user = userEvent.setup();
    read().mockImplementation((input) => Promise.resolve(emptyDay(input.date ?? '2026-10-10')));
    const { router } = await open();
    await screen.findByText(
      (_, el) => visible(el?.textContent) === m('roznamcha-empty', { date: '10-10-2026' }),
    );
    // No entry, no chips.
    expect(screen.queryByRole('group', { name: m('roznamcha-types-label') })).toBeNull();
    expect(button('roznamcha-new-bikri')).toBeEnabled();
    press('PageUp');
    await screen.findByText(
      (_, el) => visible(el?.textContent) === m('roznamcha-empty', { date: '09-10-2026' }),
    );
    const todayButtons = screen.getAllByRole('button', {
      name: (text) => visible(text) === m('period-date-latest-button'),
    });
    await user.click(at(todayButtons, todayButtons.length - 1));
    await waitFor(() => {
      expect(router.state.location.search).toEqual({});
    });
  });

  it('R13b: filters that find nothing offer to take them away', async () => {
    const user = userEvent.setup();
    read().mockImplementation((input) =>
      Promise.resolve(
        input.filters?.number === undefined ? roznamchaDayOf() : emptyDay('2026-10-10'),
      ),
    );
    const { router } = await open('/reports/roznamcha?q=999');
    await screen.findByText((_, el) => visible(el?.textContent) === m('roznamcha-empty-filtered'));
    await user.click(button('roznamcha-clear-filters'));
    await waitForBlocks(6);
    expect(router.state.location.search).toEqual({});
  });

  it('R14: debit and credit that differ are told in words with both figures', async () => {
    read().mockResolvedValue(
      roznamchaDayOf({
        summary: { ...WORKED_SUMMARY, cr_total_paisa: rupees(81_478), balanced: false },
      }),
    );
    await open();
    const warning = await screen.findByRole('alert');
    expect(visible(warning.textContent)).toContain(m('roznamcha-check-warning'));
    expect(visible(warning.textContent)).toContain('81,480');
    expect(visible(warning.textContent)).toContain('81,478');
    expect(visible(document.querySelector('[data-balance-check]')?.textContent)).toContain(
      m('roznamcha-check-different'),
    );
  });

  it('R15: F9 shows the print of the day with every entry, and Esc goes back to the day', async () => {
    await open();
    await waitForBlocks(6);
    press('F9');
    await waitFor(() => {
      expect(document.querySelector('[data-report-preview] .print-roznamcha-day')).not.toBeNull();
    });
    expect(vi.mocked(roznamchaApi.roznamchaPrintData).mock.calls.at(-1)?.[0]).toEqual({
      date: '2026-10-10',
      filters: {},
      show_history: false,
      language,
      paper: 'a4',
    });
    const page = visible(document.querySelector('[data-report-preview]')?.textContent);
    for (const figure of ['50,000', '22,800', '14,316', '58,484', '36,564', '81,480']) {
      expect(page).toContain(figure);
    }
    expect(document.querySelectorAll('.print-roznamcha-entry')).toHaveLength(6);
    // The sheet can be saved from here too, in the print language.
    expect(button('export-excel')).toBeEnabled();
    press('Escape');
    await waitForBlocks(6);
  });

  it('R15b: Excel writes the day with the filters on screen, in the app language', async () => {
    const user = userEvent.setup();
    vi.mocked(dialog.chooseSavePath).mockResolvedValue('C:\\Reports\\day');
    vi.mocked(reportsApi.tablesExportExcel).mockResolvedValue({
      path: 'C:\\Reports\\day.xlsx',
      rows: 40,
      size_bytes: 9000,
    });
    await open('/reports/roznamcha?type=receipt&history=true');
    await waitForBlocks(6);
    await user.click(button('export-excel'));
    await waitFor(() => {
      expect(reportsApi.tablesExportExcel).toHaveBeenCalledTimes(1);
    });
    expect(vi.mocked(reportsApi.tablesExportExcel).mock.calls[0]?.[0].source).toEqual({
      kind: 'roznamcha',
      date: '2026-10-10',
      filters: { entry_type: 'receipt' },
      show_history: true,
      language,
    });
    expect(vi.mocked(dialog.chooseSavePath).mock.calls[0]?.[0].defaultName).toMatch(
      /^roznamcha-\d{8}\.xlsx$/,
    );
  });

  it('R15c: an old link with only the account id shows the name the backend sends', async () => {
    read().mockResolvedValue(roznamchaDayOf({ party: AKRAM }));
    await open('/reports/R11?to=10-10-2026&party=21');
    await waitForBlocks(6);
    expect(lastRead()?.filters).toEqual({ party: { account_id: 21, person_key: null } });
    const box = screen.getByRole('combobox', { name: m('roznamcha-filter-account') });
    await waitFor(() => {
      expect(visible(box.getAttribute('value'))).toContain(
        language === 'ur' ? AKRAM.name_ur : AKRAM.name_en,
      );
    });
  });

  it('R16: the pager asks the backend for the next page', async () => {
    const user = userEvent.setup();
    read().mockResolvedValue(roznamchaDayOf({ total_count: 60 }));
    await open();
    await waitForBlocks(6);
    await user.click(button('common-pager-next'));
    await waitFor(() => {
      expect(lastRead()?.offset).toBe(25);
    });
  });

  it('R17: a language switch keeps the day, the filters and what was typed', async () => {
    const user = userEvent.setup();
    const { router } = await open();
    await waitForBlocks(6);
    await user.type(numberBox(), '1');
    await user.click(historyBox());
    await waitFor(() => {
      expect(lastRead()?.show_history).toBe(true);
    });
    const other: Language = language === 'ur' ? 'en' : 'ur';
    act(() => {
      useLanguageStore.setState({ language: other });
    });
    await screen.findByRole('heading', {
      level: 1,
      name: (text) => visible(text) === message(other, 'roznamcha-title'),
    });
    expect(screen.getByLabelText(message(other, 'roznamcha-filter-number'))).toHaveValue('1');
    expect(
      screen.getByRole('checkbox', { name: message(other, 'roznamcha-show-history') }),
    ).toBeChecked();
    expect(router.state.location.search).toMatchObject({ history: true });
  });
});
