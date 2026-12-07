// The words of the questions of an entry card (plan 113 Section 8, PRD FR-7.98): what each question asks, and the words
// of each button of a choice. The backend sends a question's `key` and the fixed `value` of each choice; a raw value is
// never shown, so every pair has its message here, or its button is not drawn. The buttons use the words the entry's
// own screen uses for the same choice (the rules screen's charges, the masters' groups ...), so the card and the
// screen call it the same (NFR-URD-29). This works nothing out.

/** The words of what a question asks, by the key of the box it is about. */
const ASKS: Readonly<Record<string, string>> = {
  party: 'assistant-draft-ask-party',
  amount: 'assistant-draft-ask-amount',
  kind: 'assistant-draft-ask-kind',
  partner: 'assistant-draft-ask-partner',
  head: 'assistant-draft-ask-head',
  khata: 'assistant-draft-ask-khata',
  person: 'assistant-draft-ask-person',
  agent: 'assistant-draft-ask-agent',
  lot: 'assistant-draft-ask-lot',
  item: 'assistant-draft-ask-item',
  packing: 'assistant-draft-ask-packing',
  name_ur: 'assistant-draft-ask-name',
  name_en: 'assistant-draft-ask-name',
  text_ur: 'assistant-draft-ask-name',
  text_en: 'assistant-draft-ask-name',
  mark_text: 'assistant-draft-ask-name',
  person_type: 'assistant-draft-ask-person-type',
  link: 'assistant-draft-ask-link',
  item_group: 'assistant-draft-ask-item-group',
  group: 'assistant-draft-ask-item-group',
  sold_by: 'assistant-draft-ask-sold-by',
  job: 'assistant-draft-ask-job',
  mode: 'assistant-draft-ask-mode',
  for: 'assistant-draft-ask-for',
  source: 'assistant-draft-ask-source',
  side: 'assistant-draft-ask-side',
  charge: 'assistant-draft-ask-charge',
  method: 'assistant-draft-ask-method',
  value: 'assistant-draft-ask-value',
  from_date: 'assistant-draft-ask-from-date',
  reason: 'assistant-draft-ask-reason',
  opening_side: 'assistant-draft-ask-opening-side',
  qty: 'assistant-draft-ask-qty',
  rate: 'assistant-draft-ask-rate',
  // باغات and مارکیٹ سفر (plan 113 Sections 13.4 and 13.5).
  garden: 'assistant-draft-ventures-ask-garden',
  trip: 'assistant-draft-ventures-ask-trip',
  rent: 'assistant-draft-ventures-ask-rent',
  shares: 'assistant-draft-ventures-ask-shares',
  arrival: 'assistant-draft-ventures-ask-arrival',
  purchase: 'assistant-draft-ventures-ask-purchase',
  weight: 'assistant-draft-ventures-ask-weight',
};

/** The buttons of the choices, as `box:value`. */
const CHOICES: Readonly<Record<string, string>> = {
  'kind:shop': 'assistant-draft-choice-kind-shop',
  'kind:partner': 'assistant-draft-choice-kind-partner',
  'kind:partner_return': 'assistant-draft-choice-kind-partner-return',
  'kind:payable_khata': 'assistant-draft-choice-kind-payable-khata',
  'kind:buyer': 'assistant-draft-choice-kind-buyer',
  'kind:seller': 'assistant-draft-choice-kind-seller',
  'kind:money_lent_person': 'assistant-draft-choice-kind-money-lent-person',
  'kind:khata': 'assistant-draft-choice-kind-khata',
  'opening_side:none': 'assistant-draft-form-opening-none',
  'opening_side:dr': 'assistant-draft-form-opening-debit',
  'opening_side:cr': 'assistant-draft-form-opening-credit',
  'person_type:staff': 'cashbook-person-type-staff',
  'person_type:garden_owner': 'cashbook-person-type-garden-owner',
  'person_type:trip_person': 'cashbook-person-type-trip-person',
  'person_type:other': 'cashbook-person-type-other',
  'link:none': 'cashbook-link-kind-none',
  'link:shop': 'cashbook-link-kind-shop',
  'link:partner': 'cashbook-link-kind-partner',
  'item_group:fruit': 'masters-item-group-fruit',
  'item_group:vegetable': 'masters-item-group-vegetable',
  'group:fruit': 'rules-group-fruit',
  'group:vegetable': 'rules-group-vegetable',
  'sold_by:unit': 'masters-sold-by-unit',
  'sold_by:weight': 'masters-sold-by-weight',
  'job:munshi': 'masters-staff-job-munshi',
  'job:collector': 'masters-staff-job-collector',
  'job:labour': 'masters-staff-job-labour',
  'mode:cash': 'cashbook-mode-cash',
  'mode:salary': 'cashbook-mode-salary',
  'for:partner': 'cashbook-field-partner',
  'for:guests': 'fruit-for-guests',
  'source:shop': 'fruit-source-own',
  'source:other_shop': 'fruit-source-other',
  'side:seller': 'rules-side-seller',
  'side:buyer': 'rules-side-buyer',
  'charge:commission': 'rules-charge-commission',
  'charge:laga': 'rules-charge-laga',
  'charge:labour': 'rules-charge-labour',
  'charge:munshiana': 'rules-charge-munshiana',
  'charge:phone': 'rules-charge-phone',
  'method:percent': 'rules-method-percent',
  'method:per_unit': 'rules-method-per_unit',
  'method:per_lot': 'rules-method-per_lot',
  'line_side:dr': 'assistant-draft-choice-line-side-dr',
  'line_side:cr': 'assistant-draft-choice-line-side-cr',
  'shares:default': 'ventures-share-mode-default',
  'shares:custom': 'ventures-share-mode-custom',
};

/** A line of a جنرل has its own side box (`l3_side`): its choices are the same for every line. */
function boxOf(key: string): string {
  return /^l\d+_side$/.test(key) ? 'line_side' : key;
}

/** The card row of a partner's share (`p2_share` is row 2), or null for any other box. */
export function shareRowOf(key: string): string | null {
  return /^p(\d+)_share$/.exec(key)?.[1] ?? null;
}

/** What the question about a box asks. A box with no words of its own gets the general "one more thing". */
export function askId(key: string): string {
  // A custom share names its partner (DraftQuestion); without him the Owner is sent to the table of shares.
  if (shareRowOf(key) !== null) return 'assistant-draft-ventures-ask-share-table';
  // The boxes of a جنرل line, an arrival or a purchase ask what the same box of any entry asks: the account like a
  // party, then the amount, the side, the item, the packing, the quantity, the weight and the rate.
  const line = /^l\d+_(account|amount|side|item|packing|qty|weight|rate)$/.exec(key)?.[1];
  const box = line === undefined ? key : line === 'account' ? 'party' : line;
  return ASKS[box] ?? 'assistant-draft-ask-other';
}

/** The words of one button of a choice, or null: a value the app has no words for is not drawn (never raw). */
export function choiceId(key: string, value: string): string | null {
  return CHOICES[`${boxOf(key)}:${value}`] ?? null;
}
