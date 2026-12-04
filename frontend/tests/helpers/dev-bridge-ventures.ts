// A stand-in for the Tauri bridge for the development page /dev/ventures (plan 111 I2) only. In a plain browser
// tab there is no backend, so the gardens and market trips page cannot be looked at. This answers `ventures_list`
// with the worked rows of the tests (the garden of E2E-40 and the trip of E2E-34b) and, with `?full`, a first
// page of 30 of 45 rows over two months. Any other command is refused with ERR_NOT_IMPLEMENTED. Never part of a
// build: only the development route imports it.
//
// Flags in the hash, for example `#/dev/ventures?empty`:
//   empty   nothing yet   down   the call fails   full   thirty rows of forty-five

import type { VentureListRow } from '../../src/bindings/VentureListRow';
import type { VenturesList } from '../../src/bindings/VenturesList';
import { dashboardHandlers, inputOf, refusal } from './dev-bridge-dashboard';
import { devFlag } from './dev-bridge';
import { SARGODHA, SHAHPUR, noVentures, venturesPage } from './ventures-list';

type Input = Record<string, unknown>;

function many(): VentureListRow[] {
  return Array.from({ length: 30 }, (_, place) => {
    const base = place % 2 === 0 ? SHAHPUR : SARGODHA;
    return {
      ...base,
      id: place + 1,
      code: `${base.kind === 'garden' ? '008' : '007'}${String(30 - place)}`,
      entry_date: place < 18 ? '2026-10-10' : '2026-09-12',
      status: place % 3 === 0 ? 'open' : 'closed',
    };
  });
}

function list(input: Input): VenturesList {
  if (devFlag('down')) throw refusal('ERR_INTERNAL');
  if (devFlag('empty')) return noVentures();
  const page = typeof input['page'] === 'number' ? input['page'] : 1;
  if (!devFlag('full')) return venturesPage({ page });
  return venturesPage({ rows: many(), total_rows: 45, page_count: 2, page });
}

const handlers: Record<string, (input: Input) => unknown> = {
  ...dashboardHandlers,
  ventures_list: list,
};

/** Puts the stand-in where Tauri's `invoke` looks for the bridge. */
export function installVenturesDevBridge(): void {
  Object.defineProperty(window, '__TAURI_INTERNALS__', {
    configurable: true,
    value: {
      transformCallback: () => 0,
      invoke: (command: string, args: unknown): Promise<unknown> =>
        new Promise((resolve, reject) => {
          window.setTimeout(() => {
            const handler = handlers[command];
            if (handler === undefined) {
              reject(refusal('ERR_NOT_IMPLEMENTED'));
              return;
            }
            try {
              resolve(handler(inputOf(args)));
            } catch (error) {
              reject(error instanceof Error ? error : refusal('ERR_INTERNAL'));
            }
          }, 20);
        }),
    },
  });
}
