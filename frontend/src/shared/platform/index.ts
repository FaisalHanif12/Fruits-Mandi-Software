// Which computer the app runs on, for the few words that differ between them. The shop's computer is
// Windows; in the Mac phase the app also runs on a Mac. It is only about words on the screen.

export type Platform = 'mac' | 'windows';

/** `mac` for the user agent of a Mac web view ("Macintosh"), else `windows`. */
export function platformOfUserAgent(userAgent: string): Platform {
  return /Macintosh|Mac OS X/.test(userAgent) ? 'mac' : 'windows';
}

/** The platform of this computer, read once from the web view's user agent. */
export const PLATFORM: Platform = platformOfUserAgent(
  typeof navigator === 'undefined' ? '' : navigator.userAgent,
);
