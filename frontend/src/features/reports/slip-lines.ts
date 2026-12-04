// Which labelled lines of a party's day slip (R35, PRD FR-19.12) are drawn and in which words, shared by
// the card on the screen and the printed slip, so the two read the same. Nothing here reads or works out
// a figure: the backend sends the lines, their order and every amount (CLAUDE.md rule 1).

/** The line that holds every other entry of the day; its entries are drawn in its place (plan 112). */
export const OTHER_LINE_ID = 'report-r35-other';

/**
 * The lines whose words differ for a seller (plan 78 A6): what the shop paid him in cash and what it still has to
 * pay him. The backend uses ONE label for the buyer's slip and the seller's (the golden tests name it).
 */
const SELLER_LABEL_ID: Readonly<Record<string, string>> = {
  'report-r35-paid-today': 'report-r35-paid-today-seller',
  'report-r35-today-left': 'report-r35-today-left-seller',
};

/**
 * True for a seller's slip: it has a net sale line. Ask it with ALL the lines, before the quiet ones are
 * left out, because the net sale line of a day with no sale is quiet.
 */
export function isSellerSlip(lines: readonly { label_id: string }[]): boolean {
  return lines.some((line) => line.label_id === 'report-r35-net-sale');
}

/** The words of a line on a buyer's or a seller's slip. */
export function slipLabelId(labelId: string, seller: boolean): string {
  return (seller ? SELLER_LABEL_ID[labelId] : undefined) ?? labelId;
}

/** The lines to draw: a line of the sale on a day with no sale is not drawn (plan 112). */
export function shownLines<L extends { quiet?: boolean }>(lines: readonly L[]): L[] {
  return lines.filter((line) => line.quiet !== true);
}

/** The words of one entry of the day: its kind, then its number when it has one ("پیشگی 4"). */
export function entryText(
  entry: { type_id: string; number?: number | string | null },
  getString: (id: string, vars?: Record<string, string>) => string,
): string {
  const kind = getString(entry.type_id);
  return entry.number === null || entry.number === undefined
    ? kind
    : getString('report-doc-number', { kind, number: String(entry.number) });
}
