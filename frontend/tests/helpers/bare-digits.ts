// The guard of "a number in running text is in Inter" (Code Standards F25, NFR-URD-13, Umar 26-10-2026):
// it walks the text of a drawn screen or print and lists every digit that is not inside a `<Num>`,
// a `<Code>` or a grid number cell. A digit left outside one is drawn in the font of the words around
// it, and an Urdu font may draw it in an Eastern shape. The words of a message are not changed: only
// where its numbers sit.

/** What a digit may sit in: the number components, the number cells of a grid, a code, a field, a chart. */
const NUMBER_CONTEXT =
  '.type-number, .number-run, .cell-num, .header-num, code, input, textarea, select, svg, [data-number]';

/**
 * A title or a tab names a view ("Top 10"): it is a name, not a line of words with a number in it.
 * It is the one place a number may stay in the text of its message.
 */
const NAME_CONTEXT = 'h1, h2, [role="tab"]';

/** A key chip such as F9 or Ctrl+K names a key, not a number. */
const KEY_CHIP = /^(?:F\d{1,2}|Ctrl\+?\S*|Alt\+?\S*|Esc|Enter)$/;

/**
 * A time of day as the app writes it (`common-shop-time`, the edit stamp and the cloud backup in the status bar,
 * PRD FR-20.3, plan 104): "رات 1:08" in Urdu, "1:08 am" in English, in its own isolate. It is a time, not a number in
 * running text: its digits are 0 to 9 and it is isolated, so it cannot flip. The hour and the minutes are two digits
 * with a colon between them; an optional part-of-day word comes first (Urdu) or am and pm after (English).
 */
const TIME_OF_DAY = /^(?:[^\d:\s]+\s)?\d{1,2}:\d{2}(?:\s?(?:am|pm))?$/i;

/** One digit that is outside a number context: the text around it and the element it is in. */
export interface BareDigit {
  text: string;
  tag: string;
  className: string;
}

/** The digits (0-9 and the Eastern shapes) of a text node that sit outside a number context. */
export function bareDigits(root: ParentNode): BareDigit[] {
  const found: BareDigit[] = [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
    const text = node.textContent ?? '';
    if (!/[0-9۰-۹٠-٩]/.test(text)) continue;
    const parent = node.parentElement;
    if (parent === null) continue;
    if (parent.closest(NUMBER_CONTEXT) !== null) continue;
    if (parent.closest(NAME_CONTEXT) !== null) continue;
    if (parent.closest('[aria-hidden="true"]') !== null) continue;
    if (KEY_CHIP.test(text.trim())) continue;
    // A time of day in its own `<bdi>` (the cloud backup of the status bar, an edit stamp) is a time, not a stray digit.
    if (parent.tagName === 'BDI' && TIME_OF_DAY.test(text.replace(/[\u2066-\u2069]/g, '').trim()))
      continue;
    found.push({
      text: text.replace(/[⁦-⁩]/g, '').trim().slice(0, 80),
      tag: parent.tagName.toLowerCase(),
      className: parent.className,
    });
  }
  return found;
}
