// Where the buttons of an answer lead (PRD FR-7.74, FR-7.79): a report or a view with the filters the
// model read it with, the dashboard, and the entry screen of a refused change request. The panel
// stays open when one is used, so the Owner can come back to the answer. A screen with unsaved work
// asks first, like any other way out of it (FR-7.9). Where no router exists (a component test, a
// gallery page) the functions are null and no button shows.

import { useQueryClient } from '@tanstack/react-query';
import { useRouter } from '@tanstack/react-router';
import { useMemo } from 'react';
import type { AnswerSource } from '../../bindings/AnswerSource';
import type { DayStatus } from '../../bindings/DayStatus';
import type { DraftCard } from '../../bindings/DraftCard';
import type { EntryRoute } from '../../bindings/EntryRoute';
import type { EntryScreen } from '../../bindings/EntryScreen';
import type { ScreenRoute } from '../../bindings/ScreenRoute';
import type { GardenOpenType } from '../gardens';
import { EXPENSE_TYPES, KHATA_TYPES, LENT_TYPES } from '../cashbook';
import { commissionSearchOfSource } from '../dashboard';
import { CAPITAL_TYPES } from '../partners';
import { useOpenReport } from '../reports';
import type { TripOpenType } from '../trips';
import { analyticsSearchFromFilters, entryPartyOf, reportSearchFromFilters } from './addresses';
import { noFill } from '../../shared/navigation';
import { fullFormOf, type FullFill } from './draft/full-form';

/**
 * The main screens a help answer points to (PRD FR-7.89) and the route each one opens. The screen opens
 * as it is, with no search and no party: a main screen never carries a party (plan 52). The
 * routes are the ones the backend names in `EntryScreen`.
 */
export const MAIN_SCREEN_PATHS = {
  dashboard: '/',
  settings: '/settings',
  masters: '/index',
  accounts: '/index/accounts',
  commission_rules: '/index/rules',
  today_sales: '/bikri/today',
  unsold_stock: '/bikri/stock',
  collection_list: '/bikri/collection',
  cash_book: '/rokar',
  gardens: '/gardens',
  market_trips: '/trips',
  partners: '/partners',
  month_close: '/month',
  day_close: '/day',
  reports: '/reports',
  dead_amount: '/reports/dead-amount',
  analytics: '/analytics',
  backup: '/backup',
} as const;

/** A main screen: a screen of the app that is not an entry screen (no amount to write). */
export type MainScreen = keyof typeof MAIN_SCREEN_PATHS;

export function isMainScreen(screen: EntryScreen): screen is MainScreen {
  return screen in MAIN_SCREEN_PATHS;
}

/**
 * The screens of the entries on a garden or a trip (plan 55 Section 11.1): the screen of the one record
 * the route names, opened on the type of entry the question asked for, or on the closing of the garden.
 * With no record the list of gardens or of trips opens, and the Owner picks one.
 */
const GARDEN_ENTRY_TYPES: Readonly<Record<string, GardenOpenType>> = {
  garden_installment: 'installment',
  garden_cost: 'cost',
  garden_sale: 'other_sale',
  garden_close: 'close',
};
const TRIP_ENTRY_TYPES: Readonly<Record<string, TripOpenType>> = {
  trip_purchase: 'purchase',
  trip_cost: 'cost',
  trip_sale: 'other_sale',
};

/**
 * The screens an answer's own source can send the Owner to (plan 55 Section 13): the dashboard, the rules, the
 * day close, the audit log, which is a tab of Settings, and the partner overview (plan 59 D331). The words are
 * the backend's `ScreenRoute`. The partner overview is behind the partner code (PRD FR-17.11): the route is
 * opened like any other way in, and the screen's own door asks for the code. Nothing of a partner's figures
 * is passed along, so a locked section shows only the code box.
 */
function openScreenRoute(router: ReturnType<typeof useRouter>, route: ScreenRoute): void {
  switch (route) {
    case 'dashboard':
      void router.navigate({ to: '/' });
      return;
    case 'commission_rules':
      void router.navigate({ to: '/index/rules' });
      return;
    case 'day_close':
      void router.navigate({ to: '/day' });
      return;
    case 'audit':
      void router.navigate({ to: '/settings', search: { tab: 'audit' } });
      return;
    case 'partner_overview':
      void router.navigate({ to: MAIN_SCREEN_PATHS.partners });
      return;
  }
}

export interface AssistantNavigation {
  /** Opens the report or view a source was read from, with its filters. */
  openSource: (source: AnswerSource) => void;
  /** Opens the entry screen of a refused change request: the party chosen, every amount empty. */
  openEntry: (route: EntryRoute, fill?: FullFill) => void;
  /** "مکمل فارم": the screen of a card's entry, filled with what the card knows (plan 114 U2). False: no screen. */
  openCard: (card: DraftCard) => Promise<boolean>;
  /** Opens Settings on the questions tab. */
  openSettings: () => void;
}

export function useAssistantNavigation(): AssistantNavigation | null {
  const router = useRouter({ warn: false }) as ReturnType<typeof useRouter> | undefined;
  const openReport = useOpenReport();
  const queryClient = useQueryClient();
  return useMemo<AssistantNavigation | null>(() => {
    if (router === undefined) return null;
    const navigation: AssistantNavigation = {
      openSource: (source) => {
        switch (source.kind) {
          case 'report':
            openReport?.(source.id, reportSearchFromFilters(source.filters));
            return;
          case 'analytics':
            void router.navigate({
              to: '/analytics/$view',
              params: { view: source.view },
              search: analyticsSearchFromFilters(source.filters),
            });
            return;
          case 'tiles':
            void router.navigate({ to: '/' });
            return;
          case 'commission':
            // The commission page of that party and those days (PRD FR-7.90, plan 77). With no dates it opens from
            // the first day with entries, which the shell has read (the status bar); until it is there, the month.
            void router.navigate({
              to: '/commission',
              search: commissionSearchOfSource(
                source,
                queryClient.getQueryData<DayStatus>(['day_status'])?.first_entry_date ?? null,
              ),
            });
            return;
          case 'screen':
            openScreenRoute(router, source.route);
            return;
          case 'party_card':
            // A party card has no screen of its own; his ledger is the next source of the answer.
            return;
        }
      },
      openEntry: (route, given = {}) => {
        // The type, the head and the texts of the line (plan 114 U2): a screen takes what it has a box for.
        const { type, head, ...fill } = given;
        const typed = <T extends string>(types: readonly T[]) => {
          const found = types.find((candidate) => candidate === type);
          return found === undefined ? {} : { type: found };
        };
        // The party goes into the screen's own address as a whole record; with none the screen
        // opens as it always did. Every amount stays empty and nothing is saved (FR-7.79).
        const screen = route.screen;
        if (isMainScreen(screen)) {
          // A help answer's screen opens as it is (FR-7.89); it never carries a party.
          void router.navigate({ to: MAIN_SCREEN_PATHS[screen] });
          return;
        }
        const gardenType = GARDEN_ENTRY_TYPES[screen];
        if (gardenType !== undefined) {
          if (route.party === null) void router.navigate({ to: '/gardens' });
          else
            void router.navigate({
              to: '/gardens/$id',
              params: { id: String(route.party.id) },
              search: { type: gardenType, ...fill },
            });
          return;
        }
        const tripType = TRIP_ENTRY_TYPES[screen];
        if (tripType !== undefined) {
          if (route.party === null) void router.navigate({ to: '/trips' });
          else
            void router.navigate({
              to: '/trips/$id',
              params: { id: String(route.party.id) },
              search: { type: tripType, ...fill },
            });
          return;
        }
        const party = route.party === null ? {} : { party: entryPartyOf(route.party) };
        switch (screen) {
          case 'bikri_later_sale':
            // The unsold stock list: "فروخت کریں" on a row opens the later sale (FR-12.17).
            void router.navigate({ to: '/bikri/stock' });
            return;
          case 'bikri_edit':
          case 'bikri_cancel':
            // The بکری book with its find box open: the Owner finds the بکری, then edits or cancels it.
            void router.navigate({ to: '/bikri/book', search: { find: true } });
            return;
          case 'bikri':
            void router.navigate({ to: '/bikri/book' });
            return;
          case 'wasooli':
            void router.navigate({
              to: '/bikri/voucher',
              search: { type: 'receipt', ...party, ...fill },
            });
            return;
          case 'adaigi':
            void router.navigate({
              to: '/bikri/voucher',
              search: { type: 'payment', ...party, ...fill },
            });
            return;
          case 'peshgi':
            void router.navigate({
              to: '/bikri/voucher',
              search: { type: 'advance', ...party, ...fill },
            });
            return;
          case 'kharcha':
            void router.navigate({
              to: '/rokar/expense',
              search: {
                ...typed(EXPENSE_TYPES),
                ...party,
                ...(head === undefined ? {} : { head: entryPartyOf(head) }),
                ...fill,
              },
            });
            return;
          case 'udhar_raqam':
            void router.navigate({
              to: '/rokar/lent',
              search: { ...typed(LENT_TYPES), ...party, ...fill },
            });
            return;
          case 'alag_khata':
            void router.navigate({
              to: '/rokar/khata',
              search: { ...typed(KHATA_TYPES), ...party, ...fill },
            });
            return;
          case 'sarmaya':
            // The capital screen knows a partner by his id; it reads a whole `party` the same way.
            void router.navigate({
              to: '/partners/capital',
              search: {
                ...typed(CAPITAL_TYPES),
                ...(route.party === null ? {} : { partner: route.party.id }),
                ...fill,
              },
            });
            return;
          case 'phal':
            void router.navigate({ to: '/rokar/fruit', search: { ...party, ...fill } });
            return;
          case 'general':
            void router.navigate({ to: '/rokar/general', search: { ...party, ...fill } });
            return;
          case 'account':
            if (route.party === null) {
              // A new account the line names opens its form with the line's values; a bare route opens the list.
              const side = typed(['buyer', 'seller'] as const);
              if (noFill(fill) && !('type' in side))
                void router.navigate({ to: '/index/accounts' });
              else
                void router.navigate({ to: '/index/accounts/new', search: { ...side, ...fill } });
            } else
              void router.navigate({
                to: '/index/accounts/$id',
                params: { id: String(route.party.id) },
              });
            return;
        }
      },
      openCard: async (card) => {
        const target = await fullFormOf(card);
        if (target === null) return false;
        navigation.openEntry(target.route, target.fill);
        return true;
      },
      openSettings: () => {
        void router.navigate({ to: '/settings', search: { tab: 'assistant' } });
      },
    };
    return navigation;
  }, [router, openReport, queryClient]);
}
