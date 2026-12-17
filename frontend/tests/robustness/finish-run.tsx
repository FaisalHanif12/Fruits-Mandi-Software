// Runs the cases of finish-cases.ts on the real card (plan 114 Section 20, Q2). Not a test file: each test file says
// which modules are faked (`vi.mock` is hoisted per file) and calls `runFinishSuite` with its cases.
//
// For every case, in Urdu and in English: the card asks, the Owner answers with the mouse only (he never presses Enter),
// then clicks محفوظ کریں once. Plain digits must save with that one press (rule 2). Anything else may need a second
// press after the reading is shown (rule 3). In every case: saved exactly once, with what he gave, and no answer sent
// twice.

import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterAll, afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as appApi from '../../src/app/api';
import * as cashbookApi from '../../src/features/cashbook/api';
import { useCardStore } from '../../src/features/assistant/draft/card-store';
import { useAssistantStore } from '../../src/features/assistant/store';
import * as assistantApi from '../../src/features/assistant/api';
import * as fruitApi from '../../src/features/fruit/api';
import * as gardensApi from '../../src/features/gardens/api';
import * as mastersApi from '../../src/features/masters/api';
import * as partnersApi from '../../src/features/partners/api';
import * as purchasesApi from '../../src/features/purchases/api';
import * as rulesApi from '../../src/features/rules/api';
import * as tripsApi from '../../src/features/trips/api';
import * as vouchersApi from '../../src/features/vouchers/api';
import { LANGUAGES, type Language } from '../../src/i18n';
import * as accountsApi from '../../src/shared/accounts/api';
import * as searchApi from '../../src/shared/search/api';
import * as urduApi from '../../src/shared/urdu/api';
import closed from '../fixtures/assistant_draft_close.json';
import { account, fakeAccountSearch, fakeAccounts } from '../helpers/accounts';
import { healthyBackend, resetClientState } from '../helpers/app';
import { fakeWords } from '../helpers/draft-forms';
import { fakeFruit, fakeFruitPickers, lotRow } from '../helpers/fruit';
import { fakeGardens } from '../helpers/gardens';
import { fakeMasters } from '../helpers/masters';
import { EMPTY_PAIRS } from '../helpers/paged';
import { preparePartnerMoney } from '../helpers/partner-money';
import { fakePartners, THREE_PARTNERS } from '../helpers/partners';
import { message, visible } from '../helpers/render';
import { fakeRules } from '../helpers/rules';
import { suggestionsFor } from '../helpers/translit';
import { e34Purchase, fakeItemPickers, fakeTrips } from '../helpers/trips';
import { AKRAM, RAHIM, fakeVouchers } from '../helpers/vouchers';
import { must } from '../helpers/must';
import {
  askingCard,
  clickChoice,
  FakeDraft,
  openCard,
  plainReading,
  saveButton,
  settle,
  theCard,
  typeAnswer,
  typeNames,
  type Reads,
} from './finish-backend';
import type { FinishCase, SaveName, Step } from './finish-cases';

/** Every save command a card's form can use. */
function saveMock(name: SaveName) {
  const all = {
    vouchersSave: vouchersApi.vouchersSave,
    saveShopExpense: cashbookApi.saveShopExpense,
    savePersonalExpense: cashbookApi.savePersonalExpense,
    savePersonalReturn: cashbookApi.savePersonalReturn,
    accountsSave: accountsApi.accountsSave,
    saveMoneyLent: cashbookApi.saveMoneyLent,
    saveMoneyLentReturn: cashbookApi.saveMoneyLentReturn,
    saveKhataOut: cashbookApi.saveKhataOut,
    saveKhataIn: cashbookApi.saveKhataIn,
    generalSave: cashbookApi.generalSave,
    rulesSave: rulesApi.rulesSave,
    fruitSave: fruitApi.fruitSave,
    mastersSave: mastersApi.mastersSave,
    lentPersonCreate: cashbookApi.lentPersonCreate,
    khataCreate: cashbookApi.khataCreate,
    agentShopAdd: accountsApi.agentShopAdd,
    saveCapitalIn: partnersApi.saveCapitalIn,
    saveCapitalOut: partnersApi.saveCapitalOut,
    gardensCreate: gardensApi.gardensCreate,
    gardensEntrySave: gardensApi.gardensEntrySave,
    gardensArrivalEntrySave: gardensApi.gardensArrivalEntrySave,
    gardensClose: gardensApi.gardensClose,
    tripsCreate: tripsApi.tripsCreate,
    purchasesEntrySave: purchasesApi.purchasesEntrySave,
    tripsCostSave: tripsApi.tripsCostSave,
    tripsOtherSaleSave: tripsApi.tripsOtherSaleSave,
    purchasesWriteOff: purchasesApi.purchasesWriteOff,
  };
  return vi.mocked(all[name] as (...args: unknown[]) => unknown);
}

/** Puts in place the fake backend the card of this case needs. */
export async function setupWorld(testCase: FinishCase, language: Language): Promise<void> {
  switch (testCase.world) {
    case 'voucher':
      healthyBackend();
      resetClientState(language);
      fakeAccounts([AKRAM, RAHIM]);
      fakeAccountSearch([AKRAM, RAHIM]);
      fakeVouchers();
      fakeWords();
      vi.mocked(urduApi.translitSuggest).mockImplementation(({ text, direction }) =>
        Promise.resolve(suggestionsFor({}, text, direction)),
      );
      vi.mocked(urduApi.translitPairsList).mockResolvedValue(EMPTY_PAIRS);
      return;
    case 'money':
    case 'record':
    case 'rule':
    case 'fruit': {
      preparePartnerMoney(language);
      fakeWords();
      if (testCase.world === 'record') {
        fakeMasters();
        vi.mocked(urduApi.translitLearn).mockResolvedValue(null);
        vi.mocked(searchApi.searchMasters).mockResolvedValue([]);
        vi.mocked(searchApi.searchRecent).mockResolvedValue([]);
        vi.mocked(searchApi.searchTouch).mockResolvedValue(null);
        vi.mocked(accountsApi.accountsNextCode).mockResolvedValue('0022');
        vi.mocked(accountsApi.accountsSimilar).mockResolvedValue([]);
        vi.mocked(accountsApi.accountsSave).mockImplementation((draft) =>
          Promise.resolve(
            account(30, draft.account_type, draft.code, draft.names.urdu, draft.names.english),
          ),
        );
        vi.mocked(accountsApi.agentShopAdd).mockResolvedValue(
          account(40, 'seller', '0014', 'ٹیسٹ نام', 'Test Name', { is_agent_shop: true }),
        );
      }
      if (testCase.world === 'rule') fakeRules();
      if (testCase.world === 'fruit') {
        fakeFruit({ lots: [lotRow({ lot_id: 40, balance: 5 })] });
        fakeFruitPickers();
      }
      await seedBooks(testCase);
      return;
    }
    case 'garden':
    case 'trip':
      healthyBackend();
      resetClientState(language);
      fakeWords();
      fakePartners(THREE_PARTNERS);
      fakeItemPickers();
      vi.mocked(searchApi.findMaster).mockResolvedValue(null);
      vi.mocked(urduApi.translitSuggest).mockResolvedValue({ items: [] });
      vi.mocked(urduApi.translitPairsList).mockResolvedValue(EMPTY_PAIRS);
      vi.mocked(appApi.appDataStatus).mockResolvedValue({ state: 'ok', reference: null });
      if (testCase.world === 'garden') {
        fakeGardens();
        vi.mocked(gardensApi.gardensArrivalEntryPreview).mockResolvedValue({
          lines: [{ key: 'l1', qty: 40, qty_our: 30 }],
          errors: [],
          warnings: [],
        });
        vi.mocked(gardensApi.gardensArrivalEntrySave).mockResolvedValue({ rows: [], warnings: [] });
      } else {
        fakeTrips({ purchases: [e34Purchase({ qty_other_left: 15, shop_name: 'Noor' })] });
      }
      return;
  }
}

/** What must be in the books before some cards can be saved. */
async function seedBooks(testCase: FinishCase): Promise<void> {
  const date = '10-10-2026';
  if (testCase.action === 'personal_return') {
    await cashbookApi.savePersonalExpense({
      date,
      partner_id: 1,
      amount: '3000',
      reason: 'home',
      return_by: null,
      taken_by: null,
      narration: null,
      confirm_cash_below_zero: false,
    });
    vi.mocked(cashbookApi.savePersonalExpense).mockClear();
  }
  if (testCase.action === 'money_lent_return') {
    await cashbookApi.saveMoneyLent({
      link: null,
      date,
      person_account_id: 61,
      amount: '5000',
      reason: 'home',
      return_by: null,
      narration: null,
      confirm_cash_below_zero: false,
    });
    vi.mocked(cashbookApi.saveMoneyLent).mockClear();
  }
  if (testCase.action === 'capital_out') {
    await partnersApi.saveCapitalIn(
      { date, partner_id: 2, amount: '50000', narration: null, confirm_cash_below_zero: false },
      { kind: 'screen' },
    );
    vi.mocked(partnersApi.saveCapitalIn).mockClear();
  }
  if (testCase.action === 'payable_khata_payment') {
    // The voucher books of the fake do not preview or save a payment to a payable khata: a saved entry stands in.
    const preview = await vouchersApi.vouchersPreview(
      {
        type: 'khata_out',
        date,
        khata_account_id: 71,
        amount: '10000',
        reason: 'x',
        narration: null,
        confirm_cash_below_zero: false,
      },
      null,
    );
    vi.mocked(vouchersApi.vouchersPreview).mockResolvedValue({ ...preview, errors: [] });
    const done = await cashbookApi.saveKhataOut({
      date,
      khata_account_id: 71,
      amount: '1000',
      reason: 'x',
      narration: null,
      confirm_cash_below_zero: false,
    });
    vi.mocked(cashbookApi.saveKhataOut).mockClear();
    vi.mocked(vouchersApi.vouchersSave).mockResolvedValue(done);
    vi.mocked(cashbookApi.vouchersPayableKhatas).mockResolvedValue({
      rows: [
        {
          account_id: AKRAM.id,
          code: '02010002',
          name_ur: 'کرایہ کھاتہ',
          name_en: 'Freight Payable',
          owes: { amount_paisa: 3100000 as never, side: 'cr' },
        },
      ],
    });
  }
}

const PLAIN = /^\d+$/;

/** Rule 2: with every typed amount in plain digits, the same press saves. */
function onePressExpected(steps: readonly Step[]): boolean {
  return steps.every((step) =>
    'click' in step ? true : 'typed' in step && PLAIN.test(step.typed),
  );
}

export async function doStep(
  user: ReturnType<typeof userEvent.setup>,
  language: Language,
  step: Step,
): Promise<void> {
  if ('typed' in step) await typeAnswer(user, language, step.key, step.typed);
  else if ('click' in step) await clickChoice(user, language, step.key, step.click);
  else if ('names' in step) await typeNames(user, language, step.names[0], step.names[1]);
  else {
    // A box of the card itself (the جنرل reason and sign): the card must draw it, or it can never be saved.
    const box = await waitFor(
      () => {
        const found = theCard(language).querySelector<HTMLInputElement>(
          `[data-box="${step.cardBox}"] input`,
        );
        expect(
          found,
          `the card draws no "${step.cardBox}" box: it can never be saved`,
        ).not.toBeNull();
        return must(found);
      },
      { timeout: 4000 },
    );
    await user.click(box);
    await user.type(box, step.text);
  }
}

/** A short wait that says whether it came. */
async function came(check: () => void, timeout: number): Promise<boolean> {
  try {
    await waitFor(check, { timeout });
    return true;
  } catch {
    return false;
  }
}

/** Clicks محفوظ کریں, and once more when the rules allow it. Returns how many presses the save took. */
async function pressSaveUntilSaved(
  user: ReturnType<typeof userEvent.setup>,
  language: Language,
  testCase: FinishCase,
): Promise<number> {
  const save = saveMock(testCase.save);
  const button = () => saveButton(language);
  // Rule 1: while a box holds what he typed, the button is pressable.
  await waitFor(
    () => {
      expect(button(), 'Save is locked after he filled the card (rule 1)').toBeEnabled();
    },
    { timeout: 4000 },
  );
  const sent = async () => {
    // Closing a garden asks first: he answers the box with the mouse (PRD FR-12.20).
    if (testCase.save === 'gardensClose') {
      // A first press that only shows what was read asks nothing yet (rule 3).
      const asked = await came(() => {
        expect(screen.queryByRole('alertdialog')).not.toBeNull();
      }, 4000);
      if (!asked) return false;
      const dialog = screen.getByRole('alertdialog');
      const confirm = message(language, 'gardens-close-confirm');
      const found = [...dialog.querySelectorAll('button')].find(
        (node) => visible(node.textContent) === confirm,
      );
      if (found === undefined) throw new Error('The close dialog has no confirm button.');
      await user.click(found);
    }
    return came(() => {
      expect(save).toHaveBeenCalled();
    }, 4000);
  };
  await user.click(button());
  if (await sent()) return 1;
  expect(
    onePressExpected(testCase.steps),
    'plain digits typed and nothing else to ask: one press must save (rule 2)',
  ).toBe(false);
  await waitFor(
    () => {
      expect(button(), 'Save is locked after the reading was shown (rule 3)').toBeEnabled();
    },
    { timeout: 4000 },
  );
  await user.click(button());
  expect(await sent(), 'a second press saved nothing').toBe(true);
  return 2;
}

/** The text of every argument of the save, to look for what he gave. */
function sentText(testCase: FinishCase): string {
  return JSON.stringify(saveMock(testCase.save).mock.calls[0] ?? []);
}

export function runFinishSuite(title: string, cases: readonly FinishCase[]): void {
  const taken: string[] = [];
  describe.each(LANGUAGES)(`${title} (%s)`, (language) => {
    beforeEach(() => {
      vi.resetAllMocks();
      useCardStore.getState().close();
      useAssistantStore.getState().reset();
      vi.mocked(assistantApi.assistantDraftClose).mockResolvedValue(closed as never);
    });
    afterEach(() => {
      useCardStore.getState().close();
    });
    it.each(cases.map((one) => [`${one.action}: ${one.variant}`, one] as const))(
      '%s',
      async (name, testCase) => {
        await setupWorld(testCase, language);
        const reads: Reads = (input) => {
          const read = testCase.reads?.[input.key];
          return read !== undefined && input.text !== null
            ? { [input.key]: read }
            : plainReading(input);
        };
        const draft = new FakeDraft(
          askingCard(testCase.action, testCase.fields, testCase.questions),
          reads,
        );
        draft.install();
        openCard(language, draft.card);
        const user = userEvent.setup();
        await waitFor(() => {
          expect(theCard(language)).toBeInTheDocument();
        });
        for (const step of testCase.steps) await doStep(user, language, step);
        const presses = await pressSaveUntilSaved(user, language, testCase);
        await settle();
        expect(saveMock(testCase.save), 'saved more than once').toHaveBeenCalledTimes(1);
        const keys = draft.answers.map((answer) => answer.key);
        expect(new Set(keys).size, `an answer was sent twice: ${keys.join()}`).toBe(keys.length);
        const sent = sentText(testCase);
        for (const value of testCase.sends) expect(sent).toContain(value);
        await waitFor(() => {
          expect(useCardStore.getState().open?.stage).toBe('saved');
        });
        taken.push(`${language} ${name}: ${String(presses)} press(es)`);
      },
    );
  });
  afterAll(() => {
    process.stdout.write(`\n[finish] ${title}\n${taken.join('\n')}\n`);
  });
}
