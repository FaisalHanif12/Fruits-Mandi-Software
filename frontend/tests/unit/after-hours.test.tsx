// Saving outside the shop hours (PRD FR-21.5, plan 102 T3 and T4). The backend is played at 22:00: it
// refuses a save with ERR_OUTSIDE_HOURS until the command comes with the reason and the sign
// (`afterHours`). The command client is the real one; only Tauri's invoke is faked. So these tests cover
// what every entry screen gets: the one box, a wrong sign, the pass for one save only, and the same pass
// going with a "cash goes below zero" yes of that same save.

import { invoke } from '@tauri-apps/api/core';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ShopExpenseInput } from '../../src/bindings/ShopExpenseInput';
import type { VoucherSaved } from '../../src/bindings/VoucherSaved';
import * as cashbookApi from '../../src/features/cashbook/api';
import { LANGUAGES } from '../../src/i18n';
import {
  CommandError,
  callCommand,
  forgetHeldPass,
  setAfterHoursPrompt,
  type AfterHoursRequest,
} from '../../src/shared/api';
import { HEADS } from '../helpers/cashbook-books';
import { dropdown, prepareCashbook, startsWith, typeAmount } from '../helpers/cashbook-screen';
import { leaveAppWindow, press, renderApp } from '../helpers/app';
import { message, visible } from '../helpers/render';
import { settlePreview } from '../helpers/preview-settled';
import { refusal } from '../helpers/ui-error';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('../../src/app/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/reports/api');
vi.mock('../../src/features/masters/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');

/** A refusal as invoke rejects with it: an object in the backend's shape (here, on an Error). */
const refused = (...items: Parameters<typeof refusal>[0]): Error =>
  Object.assign(new Error('refused'), refusal(items));

const OUTSIDE = refused({
  code: 'ERR_OUTSIDE_HOURS',
  field: 'after_hours',
  values: { opening: '05:00', closing: '21:00' },
});
const WRONG_SIGN = refused({ code: 'ERR_SIGN_WRONG', field: 'after_hours.sign' });
const CASH = refused({ code: 'ERR_CASH_BELOW_ZERO_NOT_CONFIRMED', field: 'amount' });

type Args = Record<string, unknown> & { afterHours?: { reason: string; sign: string } };

/** The commands these tests save with. The app's other commands (the bell, the backup state) have no backend here. */
const SAVES = new Set([
  'vouchers_save_shop_expense',
  'vouchers_save_payment',
  'vouchers_save_money_lent',
  'bikri_edit_save',
]);

/** The saves the fake backend got, with the pass each came with. */
function calls(): { command: string; pass: Args['afterHours'] }[] {
  return vi
    .mocked(invoke)
    .mock.calls.filter(([command]) => SAVES.has(command))
    .map(([command, args]) => ({ command, pass: (args as Args).afterHours }));
}

/**
 * The backend at 22:00: refused without the pass, a wrong sign refused, else `answer` makes the result
 * (or throws the refusal).
 */
function lateBackend(answer: (args: Args) => unknown) {
  vi.mocked(invoke).mockImplementation((command, args) => {
    if (!SAVES.has(command)) return Promise.reject(new Error('no backend for this command'));
    const given = args as Args;
    // A refused command rejects with the refusal itself, as invoke does.
    return new Promise((resolve) => {
      if (given.afterHours === undefined) throw OUTSIDE;
      if (given.afterHours.sign !== 'adnan') throw WRONG_SIGN;
      resolve(answer(given));
    });
  });
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  forgetHeldPass();
  leaveAppWindow();
});

describe.each(LANGUAGES)('a save at 22:00 on an entry screen (%s)', (language) => {
  const m = (id: string, vars: Record<string, string> = {}) => message(language, id, vars);
  const head = HEADS[0];
  if (head === undefined) throw new Error('no head');
  const headName = language === 'ur' ? head.name_ur : head.name_en;
  const time = (clock: string, part: string, meridian: string) =>
    m('common-shop-time', { clock, part, meridian });
  const title = () =>
    m('common-after-hours-title', {
      opening: time('5', 'morning', 'am'),
      closing: time('9', 'night', 'pm'),
    });

  beforeEach(() => {
    const books = prepareCashbook(language);
    lateBackend((args) =>
      books.saveExpense({ type: 'shop_expense', ...(args['input'] as ShopExpenseInput) }),
    );
    // The save goes through the real command client, so the after-hours box is the app's own.
    vi.mocked(cashbookApi.saveShopExpense).mockImplementation((input) =>
      callCommand<VoucherSaved>('vouchers_save_shop_expense', { input }),
    );
  });

  async function fillAndSave(user: ReturnType<typeof userEvent.setup>) {
    await user.click(await dropdown(language, 'cashbook-field-head'));
    await user.click(await screen.findByRole('option', { name: startsWith(headName) }));
    await typeAmount(user, language, '3000');
    await settlePreview();
    press('F10');
  }

  const box = () => screen.findByRole('alertdialog');
  // The reason is a free text field (Roman to Urdu in the Urdu app), the sign a plain one.
  const field = (dialog: HTMLElement, id: string) =>
    within(dialog).getByLabelText<HTMLInputElement>(startsWith(m(id)));
  const confirmButton = (dialog: HTMLElement) =>
    within(dialog).getByRole('button', { name: startsWith(m('common-after-hours-confirm')) });

  it('asks for the reason and the sign, refuses a wrong sign, saves with the right one, and asks again for the next save', async () => {
    await renderApp('/rokar/expense?type=shop_expense');
    await screen.findByRole('heading', { level: 1, name: m('cashbook-expense-title') });
    const user = userEvent.setup();
    await fillAndSave(user);

    const dialog = await box();
    expect(visible(dialog.textContent)).toContain(title());
    // PRD FR-21.5 in its own words.
    expect(title()).toBe(
      language === 'ur'
        ? 'دکان کا وقت ختم ہے (صبح 5 سے رات 9 بجے تک)'
        : 'Shop hours are over (5 am to 9 pm)',
    );
    await user.type(field(dialog, 'common-after-hours-reason'), 'دیر سے خرچہ');
    await user.type(field(dialog, 'edit-fix-sign-label'), 'munshi');
    await user.click(confirmButton(dialog));
    await waitFor(() => {
      expect(field(dialog, 'edit-fix-sign-label')).toHaveAttribute('aria-invalid', 'true');
    });
    expect(visible(dialog.textContent)).toContain(m('err-sign-wrong'));

    await user.clear(field(dialog, 'edit-fix-sign-label'));
    await user.type(field(dialog, 'edit-fix-sign-label'), 'adnan');
    await user.click(confirmButton(dialog));
    await waitFor(() => {
      expect(screen.queryByRole('alertdialog')).toBeNull();
    });
    expect(calls().map((call) => call.pass?.sign)).toEqual([undefined, 'munshi', 'adnan']);
    expect(calls()[2]?.pass).toEqual({ reason: 'دیر سے خرچہ', sign: 'adnan' });
    expect(calls().every((call) => call.command === 'vouchers_save_shop_expense')).toBe(true);

    // The pass was for that one save: the next one goes without it and asks again, with empty boxes.
    await fillAndSave(user);
    const again = await box();
    expect(calls()).toHaveLength(4);
    expect(calls()[3]?.pass).toBeUndefined();
    expect(field(again, 'common-after-hours-reason').value).toBe('');
    expect(field(again, 'edit-fix-sign-label').value).toBe('');
  });

  it('left with Esc, nothing is saved and the screen says why', async () => {
    await renderApp('/rokar/expense?type=shop_expense');
    await screen.findByRole('heading', { level: 1, name: m('cashbook-expense-title') });
    const user = userEvent.setup();
    await fillAndSave(user);
    await box();
    await user.keyboard('{Escape}');
    await waitFor(() => {
      expect(screen.queryByRole('alertdialog')).toBeNull();
    });
    await waitFor(() => {
      expect(visible(document.body.textContent)).toContain(m('err-outside-hours'));
    });
    expect(calls()).toHaveLength(1);
  });
});

describe('the pass and the same save sent again', () => {
  let asked: AfterHoursRequest[] = [];
  let remove: () => void = () => undefined;

  beforeEach(() => {
    asked = [];
    remove = setAfterHoursPrompt((request) => {
      asked.push(request);
      void request.submit({ reason: 'دیر', sign: 'adnan' });
    });
    // Cash goes below zero: refused until the entry says the user confirmed it.
    lateBackend((args) => {
      const input = args['input'] as { confirm_cash_below_zero: boolean };
      if (!input.confirm_cash_below_zero) throw CASH;
      return { ok: true };
    });
  });

  afterEach(() => {
    remove();
  });

  const save = (amount: string, confirmed: boolean) =>
    callCommand('vouchers_save_payment', {
      input: { amount, confirm_cash_below_zero: confirmed },
    });

  it('goes with the yes to "cash goes below zero" of that same save, so the Owner signs once', async () => {
    await expect(save('25000', false)).rejects.toBeInstanceOf(CommandError);
    await expect(save('25000', true)).resolves.toEqual({ ok: true });
    expect(asked).toHaveLength(1);
    expect(calls().map((call) => call.pass?.sign)).toEqual([undefined, 'adnan', 'adnan']);
  });

  it('is dropped when the entry changed, and the new save asks again', async () => {
    await expect(save('25000', false)).rejects.toBeInstanceOf(CommandError);
    await expect(save('2500', true)).resolves.toEqual({ ok: true });
    expect(asked).toHaveLength(2);
    expect(calls()[2]?.pass).toBeUndefined();
  });

  it('is dropped when the same entry is sent again with no new yes', async () => {
    await expect(save('25000', false)).rejects.toBeInstanceOf(CommandError);
    await expect(save('25000', false)).rejects.toBeInstanceOf(CommandError);
    expect(asked).toHaveLength(2);
    expect(calls()[2]?.pass).toBeUndefined();
  });

  it('starts the box with the reason an edit already took, and only for an edit', async () => {
    await callCommand('bikri_edit_save', {
      input: { reason: ' ریٹ غلط ', confirm_cash_below_zero: true },
    });
    await callCommand('vouchers_save_money_lent', {
      input: { reason: 'گھریلو ضرورت', confirm_cash_below_zero: true },
    });
    expect(asked.map((request) => request.reason)).toEqual(['ریٹ غلط', '']);
  });

  it('gives the screen the refusal when the box is left, or when there is no box', async () => {
    remove();
    remove = setAfterHoursPrompt((request) => {
      request.cancel();
    });
    const refused = await save('100', true).catch((error: unknown) => error);
    expect(refused).toBeInstanceOf(CommandError);
    expect((refused as CommandError).uiError.errors[0]?.code).toBe('ERR_OUTSIDE_HOURS');
    remove();
    await expect(save('100', true)).rejects.toThrow('ERR_OUTSIDE_HOURS');
    expect(calls().every((call) => call.pass === undefined)).toBe(true);
  });
});

describe('a lock or a logout', () => {
  it('forgets a pass that was waiting for the yes to cash below zero', async () => {
    let asked = 0;
    const remove = setAfterHoursPrompt((request) => {
      asked += 1;
      void request.submit({ reason: 'دیر', sign: 'adnan' });
    });
    lateBackend((args) => {
      const input = args['input'] as { confirm_cash_below_zero: boolean };
      if (!input.confirm_cash_below_zero) throw CASH;
      return { ok: true };
    });
    const save = (confirmed: boolean) =>
      callCommand('vouchers_save_payment', {
        input: { amount: '25000', confirm_cash_below_zero: confirmed },
      });
    await expect(save(false)).rejects.toBeInstanceOf(CommandError);
    // The idle lock: the fake backend has no auth commands, the client still forgets.
    await expect(callCommand('auth_lock')).rejects.toBeInstanceOf(CommandError);
    await expect(save(true)).resolves.toEqual({ ok: true });
    expect(asked).toBe(2);
    remove();
  });
});
