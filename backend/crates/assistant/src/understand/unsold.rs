//! True when a part of the question asks about the unsold stock (باقی مال) apart from any garden
//! or market trip. "baqi maal mein kya para hai aur trip ka maal kitna bacha hai" asks both: the
//! trip part alone made the app read only the trip reports, and their count of rows was then shown
//! as the unsold stock (live gate, 30-11-2026). Nothing is read or worked out here.

use chrono::NaiveDate;

use super::lexicon::{Cue, key};
use super::sale_day::{JOINS, with_breaks};
use super::scan::Scan;

/// Words of a garden or a market trip, beside the cues of the lexicon.
const VENTURE_WORDS: &[&str] = &[
    "safar",
    "trip",
    "trips",
    "bagh",
    "bag",
    "baag",
    "baagh",
    "garden",
    "gardens",
    "سفر",
    "ٹرپ",
    "باغ",
    "باغات",
];

pub(super) fn asked(raw: &str, today: NaiveDate) -> bool {
    let scan = Scan::new(&with_breaks(raw), today);
    let is = |list: &[&str], word: &str| list.iter().any(|x| key(x) == word);
    let part_of = |at: usize| scan.words.iter().take(at).filter(|w| is(JOINS, w)).count();
    let of_a_venture: Vec<usize> = scan
        .words
        .iter()
        .enumerate()
        .filter(|(_, w)| is(VENTURE_WORDS, w))
        .map(|(at, _)| at)
        .chain(
            scan.hits
                .iter()
                .filter(|h| matches!(h.cue, Cue::RoleTrip | Cue::RoleGarden))
                .map(|h| h.start),
        )
        .map(part_of)
        .collect();
    scan.hits
        .iter()
        .any(|h| h.cue == Cue::Stock && !of_a_venture.contains(&part_of(h.start)))
}
