// پارٹی کھاتے, the party ledgers screen (plan 66, PRD FR-12.43, D8 Feature 6, E2E-67), in the Urdu and the
// English app, against a fake backend that answers with the backend's own fixtures of the worked day.
// Level 1 lists the buyers or the sellers with their balance under the side it is on and the plain
// total of the debit and the credit; level 2 is one party's statement, a row for each entry; level 3
// is the R35 slip of one party and one date, which prints. Every figure is one the backend sent: the
// screen adds up nothing. The numbers of plan 66 Section 2 are checked here from the real fixtures.

import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { PartyLedgerRow } from '../../src/bindings/PartyLedgerRow';
import * as ledgersApi from '../../src/features/party_ledgers/api';
import * as reportsApi from '../../src/features/reports/api';
import { LANGUAGES, type Language } from '../../src/i18n';
import {
  healthyBackend,
  leaveAppWindow,
  press,
  renderApp,
  resetClientState,
  sessionUser,
  signedIn,
} from '../helpers/app';
import { LEDGER_BUYERS, fakePartyLedgers } from '../helpers/party-ledgers';
import { AKRAM_STATEMENT } from '../helpers/party-statement-rows';
import { PAGE_ROWS } from '../helpers/pager';
import { R35_SLIP_AKRAM_REQUEST, R35_SLIP_RAHIM_REQUEST } from '../helpers/reports-party-real';
import { message, visible } from '../helpers/render';
import { refusal } from '../helpers/ui-error';

vi.mock('../../src/app/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/party_ledgers/api');
vi.mock('../../src/features/reports/api');
vi.mock('../../src/features/gardens/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');

/** A wait that holds when the whole suite is running and the machine is busy. */
const SLOW_MS = { timeout: 8_000 };

beforeEach(() => {
  vi.resetAllMocks();
  healthyBackend();
});

afterEach(() => {
  leaveAppWindow();
});

/** The words of the side of a balance, as the screen shows them. */
const SIDE = {
  en: { dr: 'Debit', cr: 'Credit' },
  ur: { dr: 'بنام', cr: 'جمع' },
} as const;

describe.each(LANGUAGES)('party ledgers (%s)', (language: Language) => {
  const m = (id: string, args: Record<string, string | number> = {}) => message(language, id, args);
  const side = SIDE[language];
  const names = {
    akram: language === 'ur' ? 'اکرم ٹول ٹیکس' : 'Akram Toll Tax',
    arshad: language === 'ur' ? 'ارشد ملتانی' : 'Arshad Multani',
    rahim: language === 'ur' ? 'رحیم' : 'Rahim',
    karim: language === 'ur' ? 'کریم' : 'Karim',
  };

  beforeEach(() => {
    resetClientState(language);
    signedIn(sessionUser({ language }));
  });

  /** A name that is exactly `text`, or `text` followed by the key chip of its button. */
  const named = (text: string) => (name: string) => {
    const seen = visible(name);
    return (
      seen === text ||
      (seen.startsWith(text) && ['F9', 'Esc'].includes(seen.slice(text.length).trim()))
    );
  };

  async function open(path = '/bikri/party-ledgers') {
    const view = await renderApp(path);
    await screen.findByRole(
      'heading',
      { level: 1, name: named(m('party-ledgers-title')) },
      SLOW_MS,
    );
    return { ...view, user: userEvent.setup() };
  }

  const rowOf = (id: string | number) => document.querySelector(`.ag-row[row-id="${String(id)}"]`);
  const cell = (id: string | number, col: string) =>
    visible(rowOf(id)?.querySelector(`[col-id="${col}"]`)?.textContent);
  const pinned = (col: string) =>
    visible(
      document.querySelector('.ag-row-pinned')?.querySelector(`[col-id="${col}"]`)?.textContent,
    );

  /** A matcher for an element whose whole text is `text`, without the isolation marks. */
  const said = (text: string) => (content: string) => visible(content) === text;

  /** Puts the focus on the first cell of a row, the way a click does. */
  async function focusRow(user: ReturnType<typeof userEvent.setup>, id: string | number) {
    const first = rowOf(id)?.querySelector<HTMLElement>('[col-id]');
    if (first === null || first === undefined) throw new Error(`no row ${String(id)}`);
    await user.click(first);
  }

  describe('level 1, the list of parties', () => {
    it('asks for the buyers, a page at a time', async () => {
      fakePartyLedgers();
      await open();
      await waitFor(() => {
        expect(ledgersApi.partyLedgersList).toHaveBeenCalledWith({
          side: 'buyer',
          text: null,
          offset: 0,
          limit: PAGE_ROWS,
        });
      });
    });

    it('shows the code, the name and the balance under its side, with the backend’s total (E2E-67)', async () => {
      fakePartyLedgers();
      await open();
      await waitFor(() => {
        expect(cell(21, 'debit')).toBe('2,880');
      }, SLOW_MS);
      expect(cell(21, 'code')).toBe('0020');
      expect(cell(21, 'name')).toBe(names.akram);
      expect(cell(21, 'credit')).toBe('');
      expect(cell(22, 'code')).toBe('0021');
      expect(cell(22, 'name')).toBe(names.arshad);
      expect(cell(22, 'debit')).toBe('18,684');
      // The footer is the plain total of the debit and of the credit, the backend's, not a sum of the rows.
      expect(pinned('name')).toBe(m('glossary-meezan'));
      expect(pinned('debit')).toBe('21,564');
      expect(pinned('credit')).toBe('0');
      const heads = Array.from(document.querySelectorAll('.ag-header-cell[col-id]')).map((head) =>
        head.getAttribute('col-id'),
      );
      expect(heads).toEqual(['code', 'name', 'debit', 'credit']);
    });

    it('the toggle shows the sellers: a credit balance is under the credit column, zero is 0', async () => {
      fakePartyLedgers();
      const { user, router } = await open();
      await waitFor(() => {
        expect(cell(21, 'debit')).toBe('2,880');
      }, SLOW_MS);
      await user.click(screen.getByRole('button', { name: named(m('party-ledgers-side-seller')) }));
      await waitFor(() => {
        expect(cell(20, 'credit')).toBe('10,160');
      }, SLOW_MS);
      expect(ledgersApi.partyLedgersList).toHaveBeenLastCalledWith({
        side: 'seller',
        text: null,
        offset: 0,
        limit: PAGE_ROWS,
      });
      expect(cell(20, 'name')).toBe(names.karim);
      expect(cell(20, 'debit')).toBe('');
      expect(cell(19, 'name')).toBe(names.rahim);
      expect(cell(19, 'debit')).toBe('0');
      expect(cell(19, 'credit')).toBe('');
      expect(pinned('debit')).toBe('0');
      expect(pinned('credit')).toBe('10,160');
      expect(router.state.location.search).toMatchObject({ side: 'seller' });
    });

    it('the search box is sent as typed, in either script', async () => {
      fakePartyLedgers();
      const { user } = await open();
      await user.type(
        await screen.findByRole('textbox', { name: named(m('common-search-label')) }),
        'akram',
      );
      await waitFor(() => {
        expect(ledgersApi.partyLedgersList).toHaveBeenLastCalledWith(
          expect.objectContaining({ text: 'akram' }),
        );
      });
      await waitFor(() => {
        expect(rowOf(22)).toBeNull();
      }, SLOW_MS);
      expect(cell(21, 'name')).toBe(names.akram);
      // The footer follows the search: it is the backend's total for what was found.
      expect(pinned('debit')).toBe('2,880');
    });

    it('a person in the dead amount shows his balance, marked in words (PRD FR-10.10)', async () => {
      const dead: PartyLedgerRow[] = LEDGER_BUYERS.rows.map((row) =>
        row.account_id === 22 ? { ...row, is_dead: true, is_active: false } : row,
      );
      fakePartyLedgers({ buyers: { ...LEDGER_BUYERS, rows: dead } });
      await open();
      await waitFor(() => {
        expect(cell(22, 'debit')).toBe('18,684');
      }, SLOW_MS);
      expect(cell(22, 'name')).toBe(`${names.arshad} (${m('dead-tag')})`);
      expect(cell(21, 'name')).toBe(names.akram);
    });

    it('nothing yet: says why and offers the Index', async () => {
      fakePartyLedgers({
        buyers: {
          rows: [],
          count: 0,
          total_dr_paisa: LEDGER_BUYERS.total_cr_paisa,
          total_cr_paisa: LEDGER_BUYERS.total_cr_paisa,
        },
      });
      const { router, user } = await open();
      expect(
        await screen.findByText(said(m('party-ledgers-empty-buyer')), {}, SLOW_MS),
      ).toBeInTheDocument();
      await user.click(screen.getByRole('button', { name: m('party-ledgers-empty-action') }));
      await waitFor(() => {
        expect(router.state.location.pathname).toBe('/index/accounts');
      });
    });

    it('nothing found by the search: a way out that clears it', async () => {
      fakePartyLedgers();
      const { user } = await open();
      await user.type(
        await screen.findByRole('textbox', { name: named(m('common-search-label')) }),
        'zzz',
      );
      expect(
        await screen.findByText(said(m('party-ledgers-no-match')), {}, SLOW_MS),
      ).toBeInTheDocument();
      await user.click(screen.getByRole('button', { name: m('party-ledgers-clear') }));
      await waitFor(() => {
        expect(cell(21, 'debit')).toBe('2,880');
      }, SLOW_MS);
    });

    it('a list that cannot be read says so, with a retry', async () => {
      fakePartyLedgers({ failList: refusal([{ code: 'ERR_INTERNAL' }]) });
      const { user } = await open();
      expect(
        await screen.findByText(said(m('party-ledgers-list-failed')), {}, SLOW_MS),
      ).toBeInTheDocument();
      fakePartyLedgers();
      await user.click(screen.getByRole('button', { name: m('common-retry') }));
      await waitFor(() => {
        expect(cell(21, 'debit')).toBe('2,880');
      }, SLOW_MS);
    });
  });

  // Level 2 is a list of entries that open under their rows (plans 74 and 78): a treegrid, not an AG Grid.
  // The entries of the worked day: اکرم's بکری 1 (301) and his وصولی (302); رحیم's بکری 1 (202).
  const treegrid = () => document.querySelector<HTMLElement>('[role="treegrid"]');
  const entryRows = () =>
    Array.from(treegrid()?.querySelectorAll('[role="row"][aria-expanded]') ?? []);
  const entryRow = (id: number) =>
    entryRows().find((row) => row.id.endsWith(`-${String(id)}`)) ?? null;
  const kind = (type: string, number: number) => `${m(type)}${String(number)}`;
  const cellsOf = (row: Element | null | undefined) =>
    Array.from(row?.querySelectorAll('[role="gridcell"]') ?? []).map((item) =>
      visible(item.textContent),
    );
  const footerRow = () => treegrid()?.lastElementChild;
  const headings = () =>
    Array.from(treegrid()?.querySelectorAll('[role="columnheader"]') ?? []).map((head) =>
      visible(head.textContent).replace(/\s+/g, ' ').trim(),
    );

  /** One goods line of کیلا as the screen writes it, "(item qty . rate)" (plan 109). */
  const goodsText = (rate: string, qty = '20') =>
    m('report-detail-sale-short', { item: language === 'ur' ? 'کیلا' : 'Banana', qty, rate });

  describe('level 2, the statement of one party', () => {
    it('Enter on a buyer opens his statement: a row for each entry, the balance after each (E2E-67)', async () => {
      fakePartyLedgers();
      const { user, router } = await open();
      await waitFor(() => {
        expect(cell(21, 'debit')).toBe('2,880');
      }, SLOW_MS);
      await focusRow(user, 21);
      await user.keyboard('{Enter}');
      await waitFor(() => {
        expect(entryRow(301)).not.toBeNull();
      }, SLOW_MS);
      expect(router.state.location.search).toMatchObject({ party: 21 });
      // Today is 10-10-2026 in the tests: the first window is the 30 days that end today, in one read.
      expect(ledgersApi.partyLedgersStatementRows).toHaveBeenLastCalledWith({
        account_id: 21,
        from: '11-09-2026',
        to: '10-10-2026',
        include_history: false,
        newest_first: false,
        offset: 0,
        limit: 100,
      });
      // 10-10-26: بکری 1 charged 12,880 (value 12,000 + commission 720 + laga 160), then his وصولی of 10,000:
      // balance 2,880 (Debit).
      expect(cellsOf(entryRow(301))).toEqual([
        '10-10-2026',
        kind('report-doc-bikri-first', 1),
        goodsText('600'),
        '12,000',
        '720',
        '160',
        '12,880',
        '0',
        '0',
        `12,880${side.dr}`,
      ]);
      expect(cellsOf(entryRow(302))).toEqual([
        '10-10-2026',
        kind('report-doc-receipt', 1),
        '',
        '',
        '',
        '',
        '0',
        '10,000',
        '0',
        `2,880${side.dr}`,
      ]);
      // The buyer's headings, and the party's name and code on the head.
      expect(headings()).toEqual([
        m('party-ledgers-col-date'),
        m('party-ledgers-col-entry'),
        m('party-ledgers-col-detail'),
        m('party-ledgers-col-goods'),
        m('party-ledgers-col-commission'),
        m('party-ledgers-col-laga'),
        m('party-ledgers-col-debit'),
        m('party-ledgers-col-credit'),
        m('party-ledgers-col-cash'),
        m('party-ledgers-col-running'),
      ]);
      expect(screen.getByRole('heading', { level: 2, name: names.akram })).toBeInTheDocument();
      // The footer is the backend's: the totals of the window and the balance at its end.
      expect(cellsOf(footerRow())).toEqual([
        m('glossary-meezan'),
        '',
        '',
        '12,000',
        '720',
        '160',
        '12,880',
        '10,000',
        '0',
        `2,880${side.dr}`,
      ]);
    });

    it('a seller’s statement: the window opens with the advance brought forward, then the بکری and the payment', async () => {
      fakePartyLedgers();
      const { user } = await open();
      await user.click(screen.getByRole('button', { name: named(m('party-ledgers-side-seller')) }));
      await waitFor(() => {
        expect(cell(19, 'name')).toBe(names.rahim);
      }, SLOW_MS);
      await focusRow(user, 19);
      await user.keyboard('{Enter}');
      await waitFor(() => {
        expect(entryRow(202)).not.toBeNull();
      }, SLOW_MS);
      // 10-10-26: his بکری credited 24,316 and gave 5,000 نقد (Debit 5,000): 4,316 Credit; the payment brought it to 0.
      // خام بکری 29,400 − commission 1,764 − deductions 3,320 = credit 24,316; نقد 5,000 is in Debit.
      expect(cellsOf(entryRow(202))).toEqual([
        '10-10-2026',
        kind('report-doc-bikri-first', 1),
        `${goodsText('600', '20')}${goodsText('580', '30')}`,
        '29,400',
        '1,764',
        '3,320',
        '24,316',
        '5,000',
        `4,316${side.cr}`,
      ]);
      expect(cellsOf(entryRow(203))[8]).toBe('0');
      // The advance of 01-09-26 is before this window: it is not drawn, but its balance is brought forward.
      expect(entryRow(201)).toBeNull();
      expect(cellsOf(treegrid()?.querySelectorAll('[role="row"]')[1])).toContain(
        `15,000${side.dr}`,
      );
      // A seller has no column for cash paid on the spot.
      expect(headings()).not.toContain(m('party-ledgers-col-cash'));
    });

    it('the dates are sent as typed and a refused date shows its words under its box, the rows stay', async () => {
      fakePartyLedgers({
        refuseStatement: (input) =>
          input.from === 'x1' ? refusal([{ code: 'ERR_DATE_INVALID', field: 'from' }]) : null,
      });
      const { user } = await open('/bikri/party-ledgers?party=21');
      await waitFor(() => {
        expect(entryRow(301)).not.toBeNull();
      }, SLOW_MS);
      await user.type(screen.getByRole('textbox', { name: named(m('party-ledgers-from')) }), 'x1');
      expect(await screen.findByText(said(m('err-date-invalid')), {}, SLOW_MS)).toBeInTheDocument();
      // The page last shown stays on screen.
      expect(cellsOf(entryRow(301))[6]).toBe('12,880');
      expect(ledgersApi.partyLedgersStatementRows).toHaveBeenLastCalledWith(
        expect.objectContaining({ account_id: 21, from: 'x1' }),
      );
      // A box left empty is not sent at all.
      const last = vi.mocked(ledgersApi.partyLedgersStatementRows).mock.calls.at(-1)?.[0];
      expect(last).not.toHaveProperty('to');
    });

    it('no entry in the window or in the dates: words that say so, and a way out of the dates', async () => {
      fakePartyLedgers({
        statements: {
          21: { ...AKRAM_STATEMENT, rows: [], count: 0 },
        },
      });
      const { user } = await open('/bikri/party-ledgers?party=21');
      expect(
        await screen.findByText(said(m('party-ledgers-window-empty')), {}, SLOW_MS),
      ).toBeInTheDocument();
      // The window's own figures and its buttons are still there: the earlier days are one press away.
      expect(cellsOf(footerRow())[0]).toBe(m('glossary-meezan'));
      expect(
        screen.getByRole('group', { name: named(m('party-ledgers-nav-label')) }),
      ).toBeInTheDocument();
      await user.type(
        screen.getByRole('textbox', { name: named(m('party-ledgers-to')) }),
        '09-10-2026',
      );
      expect(
        await screen.findByText(said(m('party-ledgers-statement-no-match')), {}, SLOW_MS),
      ).toBeInTheDocument();
      await user.click(screen.getByRole('button', { name: m('party-ledgers-clear-dates') }));
      expect(
        await screen.findByText(said(m('party-ledgers-window-empty')), {}, SLOW_MS),
      ).toBeInTheDocument();
    });

    it('a party that has no ledger is an error with a retry, never an empty page', async () => {
      fakePartyLedgers();
      await open('/bikri/party-ledgers?party=99');
      expect(
        await screen.findByText(said(m('party-ledgers-statement-failed')), {}, SLOW_MS),
      ).toBeInTheDocument();
    });
  });

  describe('level 3, the day slip', () => {
    /**
     * Goes down to the statement with the keyboard, the way the Owner does, opens the first entry in place
     * and shows the slip of its day.
     */
    async function downToTheSlip(user: ReturnType<typeof userEvent.setup>) {
      await waitFor(() => {
        expect(cell(21, 'debit')).toBe('2,880');
      }, SLOW_MS);
      await focusRow(user, 21);
      await user.keyboard('{Enter}');
      await waitFor(() => {
        expect(entryRow(301)).not.toBeNull();
      }, SLOW_MS);
      treegrid()?.focus();
      await user.keyboard('{Enter}');
      await waitFor(() => {
        expect(entryRow(301)?.getAttribute('aria-expanded')).toBe('true');
      }, SLOW_MS);
      const detail = entryRow(301)?.nextElementSibling;
      if (!(detail instanceof HTMLElement)) throw new Error('the entry is not open');
      await user.click(
        within(detail).getByRole('button', { name: m('party-ledgers-day-slip-button') }),
      );
      await waitFor(() => {
        expect(document.querySelector('section dl')).not.toBeNull();
      }, SLOW_MS);
    }

    it('an entry opened with Enter shows that day’s R35 slip UNDER its row on a button, the request the report screen makes', async () => {
      fakePartyLedgers();
      const { user, router } = await open();
      await downToTheSlip(user);
      // Still on the statement: the day is under its row, not on another page.
      expect(router.state.location.search).toMatchObject({ side: 'buyer', party: 21 });
      expect(router.state.location.search).not.toHaveProperty('date');
      expect(entryRow(301)?.getAttribute('aria-expanded')).toBe('true');
      expect(entryRow(301)?.nextElementSibling?.querySelector('section dl')).not.toBeNull();
      expect(reportsApi.reportsRun).toHaveBeenCalledWith(
        expect.objectContaining({
          id: 'R35',
          filters: { ...R35_SLIP_AKRAM_REQUEST.filters, order_language: language },
        }),
      );
      // The lines of the slip: the day's total 12,880, paid 10,000, the new balance 2,880 (Debit).
      const card = document.querySelector('section dl');
      const lines = Array.from(card?.children ?? []).map((line) => [
        visible(line.querySelector('dt')?.textContent),
        visible(line.querySelector('dd')?.textContent),
      ]);
      expect(lines).toContainEqual([m('report-r35-today-total'), '12,880']);
      expect(lines).toContainEqual([m('report-r35-paid-today'), '10,000']);
      expect(lines).toContainEqual([m('report-r35-new-balance'), `2,880${side.dr}`]);
      // Back on the table, a second Enter shuts the entry and its slip goes with it.
      treegrid()?.focus();
      await user.keyboard('{Enter}');
      await waitFor(() => {
        expect(entryRow(301)?.getAttribute('aria-expanded')).toBe('false');
      }, SLOW_MS);
      expect(document.querySelector('section dl')).toBeNull();
    });

    it('a seller’s slip is asked for with his account and the same date (the full-page address still works)', async () => {
      fakePartyLedgers();
      await open('/bikri/party-ledgers?side=seller&party=19&date=2026-10-10');
      await waitFor(() => {
        expect(reportsApi.reportsRun).toHaveBeenCalledWith(
          expect.objectContaining({
            id: 'R35',
            filters: { ...R35_SLIP_RAHIM_REQUEST.filters, order_language: language },
          }),
        );
      }, SLOW_MS);
      // The head says whose slip and which day.
      const comma = language === 'ur' ? '، ' : ', ';
      expect(
        await screen.findByRole(
          'heading',
          { level: 2, name: said(`${names.rahim} 0010${comma}10-10-2026`) },
          SLOW_MS,
        ),
      ).toBeInTheDocument();
    });

    it('the day’s own print button shows the print preview of that slip; Esc closes it and the day stays open', async () => {
      fakePartyLedgers();
      const { user } = await open();
      await downToTheSlip(user);
      await user.click(
        screen.getByRole('button', {
          name: named(m('party-ledgers-day-print-name', { date: '10-10-2026' })),
        }),
      );
      await waitFor(() => {
        expect(reportsApi.reportsPrintData).toHaveBeenCalledWith(
          expect.objectContaining({ id: 'R35', filters: R35_SLIP_AKRAM_REQUEST.filters }),
        );
      }, SLOW_MS);
      // Esc closes the preview and stays on the statement, with the entry still open.
      press('Escape');
      await waitFor(() => {
        expect(entryRow(301)?.getAttribute('aria-expanded')).toBe('true');
      }, SLOW_MS);
      expect(document.querySelector('section dl')).not.toBeNull();
    });

    it('Esc goes back one level at a time: statement, list, then the dashboard', async () => {
      fakePartyLedgers();
      const { user, router } = await open();
      await downToTheSlip(user);
      press('Escape');
      await waitFor(() => {
        expect(router.state.location.href).toBe('/bikri/party-ledgers?side=buyer');
      }, SLOW_MS);
      await waitFor(() => {
        expect(cell(21, 'debit')).toBe('2,880');
      }, SLOW_MS);
      press('Escape');
      await waitFor(() => {
        expect(router.state.location.pathname).toBe('/');
      }, SLOW_MS);
    });

    it('the back button of the statement goes to the list of the party’s own kind', async () => {
      fakePartyLedgers();
      // The address leaves the side out: the backend says he is a seller, so the list is the sellers.
      const { user, router } = await open('/bikri/party-ledgers?party=19');
      await waitFor(() => {
        expect(entryRow(202)).not.toBeNull();
      }, SLOW_MS);
      await user.click(screen.getByRole('button', { name: m('party-ledgers-back-list') }));
      await waitFor(() => {
        expect(router.state.location.search).toEqual({ side: 'seller' });
      });
    });
  });

  it('a language switch in the middle of level 2 keeps the level, the open entry and the typed dates', async () => {
    fakePartyLedgers();
    const { user, router } = await open('/bikri/party-ledgers?party=21');
    await waitFor(() => {
      expect(entryRow(301)).not.toBeNull();
    }, SLOW_MS);
    const row = entryRow(301);
    if (row === null) throw new Error('no row for the بکری of 10-10-2026');
    await user.click(row);
    await waitFor(() => {
      expect(entryRow(301)?.getAttribute('aria-expanded')).toBe('true');
    }, SLOW_MS);
    await user.type(
      screen.getByRole('textbox', { name: named(m('party-ledgers-from')) }),
      '01-10-2026',
    );
    press('KeyL', { altKey: true });
    const other: Language = language === 'ur' ? 'en' : 'ur';
    await screen.findByRole(
      'heading',
      { level: 1, name: named(message(other, 'party-ledgers-title')) },
      SLOW_MS,
    );
    await waitFor(() => {
      expect(entryRow(301)).not.toBeNull();
    }, SLOW_MS);
    expect(entryRow(301)?.getAttribute('aria-expanded')).toBe('true');
    expect(router.state.location.search).toMatchObject({ party: 21 });
    expect(
      await screen.findByRole(
        'textbox',
        { name: named(message(other, 'party-ledgers-from')) },
        SLOW_MS,
      ),
    ).toHaveValue('01-10-2026');
    expect(
      await screen.findByRole(
        'heading',
        { level: 2, name: other === 'ur' ? 'اکرم ٹول ٹیکس' : 'Akram Toll Tax' },
        SLOW_MS,
      ),
    ).toBeInTheDocument();
  });
});
