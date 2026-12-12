// The record keys of the two test worlds the write bank uses (plan 113 T7). A card holds a record
// as its key: a = account, s = partner, h = expense head, i = item, p = packing, c = city,
// t = staff, g = garden, r = trip, u = trip purchase.
//
// How they were checked (08-12-2026): `year` from the plain copy of the books
// (`export_the_year_snapshot` of robustness_live.rs, read with sqlite3); `day` from offline cards
// of the app itself (no model). If a world's seed changes, check these again: a wrong key shows as
// "wrong card" on many rows at once.

/** The PRD worked day: today 10-10-2026, days closed up to 09-10-2026. */
const day = {
  rahim: 'a19',
  karim: 'a20',
  akram: 'a21', // owes 2,880 after Events 1 to 5
  arshad: 'a22', // owes 18,684
  pA: 's1',
  pB: 's2',
  pC: 's3',
  electricity: 'h1',
  banana: 'i1',
  apple: 'i2',
  radish: 'i3',
  grapes: 'i4',
  box: 'p1',
};

/** The rich year: today 05-11-2026, days closed up to 31-10-2026. */
const year = {
  rahim: 'a19',
  karim: 'a20',
  naseer: 'a21',
  jameel: 'a22',
  akram: 'a29', // Akram Toll Tax, code 0020
  akramBaloch: 'a30',
  arshad: 'a31',
  faisal: 'a32',
  nadeem: 'a34', // Nadeem Traders
  waqas: 'a36', // Waqas Brothers
  zahid: 'a37', // Zahid Mehmood
  kashif: 'a38',
  tariq: 'a39', // Tariq Mehmood
  bilal: 'a40', // marked dead amount, inactive
  usmanGhani: 'a41',
  rizwan: 'a42',
  aslam: 'a61', // ادھار رقم, 10,000 open
  naveed: 'a63', // Naveed Traders
  rafiqueBr: 'a64', // Rafique Brothers
  nadir: 'a65',
  family: 'a66', // الگ کھاتہ "Family Khata"
  pA: 's1',
  pB: 's2',
  usman: 's3', // partner عثمان, 16,000 drawings open
  electricity: 'h2',
  tea: 'h4',
  guests: 'h5',
  banana: 'i1',
  apple: 'i2',
  mosambi: 'i3',
  mango: 'i4',
  potato: 'i6',
  box: 'p1',
  bag: 'p2',
  kasur: 'c1',
  rasheed: 't2',
  shahpur: 'g1', // the one open garden
  lahore: 'r2', // closed trip
  faisalabad: 'r3', // the one open trip
  mosambiLot: 'u3', // 50 bought on the Faisalabad trip, 30 left
};

/**
 * The client's demo books of D8 (plan 70): today 08-11-2026. Haroon, Anas and Mani are buyers.
 * Rahim a19, Karim a20, Akram a21, Arshad a22 as in the worked day; Mani a36, Anas a37 and Haroon
 * a38 as the app itself found them in the first offline run of the plan 114 rows (10-12-2026).
 * A wrong key shows as a wrong card on many rows at once.
 */
const d8 = {
  rahim: 'a19',
  karim: 'a20',
  akram: 'a21',
  arshad: 'a22',
  ehsan: 'a35', // seller
  mani: 'a36',
  anas: 'a37',
  haroon: 'a38', // owes 141,560
};

export const KEYS = { day, year, d8 };
