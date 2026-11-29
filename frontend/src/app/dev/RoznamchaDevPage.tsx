// Development page /dev/roznamcha (plan 103): the real day book page inside the app shell, answered by
// a stand-in for the backend with the numbers of the worked day (tests/helpers/dev-bridge-roznamcha.ts),
// so it can be opened in a plain browser tab and photographed in both languages and at every window
// size. The flags in the hash choose the state (see the bridge). Never shipped: the route exists only
// when import.meta.env.DEV is true (app/router.tsx).

import { useState } from 'react';
import { installRoznamchaDevBridge } from '../../../tests/helpers/dev-bridge-roznamcha';
import { RoznamchaPage } from '../../features/roznamcha/pages/RoznamchaPage';
import { useEscapeDispatcher } from '../../shared/keyboard';
import { AppShell } from '../layout/AppShell';
import { MainNav } from '../layout/MainNav';
import { SAMPLE_USER } from './sample';

const SAMPLE_DATE = '10-10-2026';

export function RoznamchaDevPage() {
  // The real app mounts this in AppFrame, which the development routes sit outside of.
  useEscapeDispatcher();
  // The stand-in is installed before the screen asks its first question.
  useState(() => {
    installRoznamchaDevBridge();
    return true;
  });
  return (
    <AppShell
      nav={<MainNav current="reports" onSelect={() => undefined} onSignOut={() => undefined} />}
      sectionTabs={null}
      userName={SAMPLE_USER}
      onLock={() => undefined}
      onGuide={() => undefined}
      onOpenAccount={() => undefined}
      onOpenBikri={() => undefined}
      onOpenVoucher={() => undefined}
      date={SAMPLE_DATE}
      day="open"
    >
      <RoznamchaPage />
    </AppShell>
  );
}
