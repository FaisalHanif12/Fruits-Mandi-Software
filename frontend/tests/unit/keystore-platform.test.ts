// The words for a refused key store name this computer's own tool: Keychain on a Mac, Credential
// Manager on Windows (plan 75 7.8, plan 104).

import { describe, expect, it } from 'vitest';
import { messageVars } from '../../src/shared/api';
import { PLATFORM, platformOfUserAgent } from '../../src/shared/platform';
import { LANGUAGES } from '../../src/i18n';
import { message } from '../helpers/render';

const MAC_WEBKIT =
  'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)';
const WINDOWS_WEBVIEW2 =
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36 Edg/130.0.0.0';

describe('the platform', () => {
  it('is read from the user agent', () => {
    expect(platformOfUserAgent(MAC_WEBKIT)).toBe('mac');
    expect(platformOfUserAgent(WINDOWS_WEBVIEW2)).toBe('windows');
  });

  it('goes with the values of every error', () => {
    expect(messageVars({}, 'international')['platform']).toBe(PLATFORM);
  });
});

describe.each(LANGUAGES)('the refused key store (%s)', (language) => {
  const words = (platform: string) => message(language, 'err-keystore-denied', { platform });

  it('names Keychain on a Mac', () => {
    expect(words('mac')).toContain('Mac Keychain');
    expect(words('mac')).toContain('Always Allow');
    expect(words('mac')).not.toContain('Credential Manager');
  });

  it('names Credential Manager on Windows, with nothing about a Mac', () => {
    expect(words('windows')).toContain('Windows Credential Manager');
    expect(words('windows')).not.toMatch(/Mac|Keychain|Always Allow/);
  });
});
