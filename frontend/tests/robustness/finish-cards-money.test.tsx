// Plan 114 Section 20, Q2: وصولی, ادائیگی, پیشگی, the خرچہ cards, سرمایہ, ادھار رقم, الگ کھاتہ, جنرل, a new account, a rule and پھل. Each card asks for what is missing; the Owner answers with
// the mouse only, never presses Enter, and clicks محفوظ کریں. It must save once, in Urdu and in English.
// The cases are in finish-cases.ts; the steps and checks in finish-run.tsx.

import { vi } from 'vitest';
import { MONEY_CASES } from './finish-cases';
import { runFinishSuite } from './finish-run';

vi.mock('../../src/app/api');
vi.mock('../../src/features/assistant/api');
vi.mock('../../src/features/assistant/draft/forms/api');
vi.mock('../../src/features/auth/api');
vi.mock('../../src/features/cashbook/api');
vi.mock('../../src/features/day/api');
vi.mock('../../src/features/fruit/api');
vi.mock('../../src/features/gardens/api');
vi.mock('../../src/features/masters/api');
vi.mock('../../src/features/partners/api');
vi.mock('../../src/features/purchases/api');
vi.mock('../../src/features/reports/api');
vi.mock('../../src/features/rules/api');
vi.mock('../../src/features/settings/api');
vi.mock('../../src/features/trips/api');
vi.mock('../../src/features/vouchers/api');
vi.mock('../../src/shared/accounts/api');
vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');

runFinishSuite('money cards: filled by mouse, saved once', MONEY_CASES);
