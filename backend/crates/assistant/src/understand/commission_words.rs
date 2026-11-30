//! The Owner's words for a seller's commission: one fixed table, data and not guesswork (plan 107
//! section 2c, Umar 30-11-2026).
//!
//! A seller has two commission figures: the one taken from him (`seller_comm`) and all of it on his
//! goods (`total_comm`: both sides and Laga). Each row says which one the words mean, or that they
//! could mean either, so the app asks back and never guesses (section 2b). A wording no row holds is
//! [`CommissionWords::Either`] too.
//!
//! The words for a role, a ranking, a period and for "commission" itself (with its spellings) are
//! the cue table of [`super::lexicon`] and `when`; this table adds only what those do not decide.
//!
//! Example: "ehsan ke maal par kitna commission" is on his goods, "ehsan se commission liya" is
//! taken from him, "ehsan se kitna commission bana" could be either.

use super::lexicon::{Cue, Hit, key};
use super::scan::Scan;
use super::{FigureKind, Intent, LagaView, Measure, Outcome, PartyHit, PartyRole, Understanding};

/// What the words of a seller's commission question mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommissionWords {
    /// All the commission on his goods: both sides and Laga.
    OnGoods,
    /// The commission taken from him.
    Taken,
    /// The words do not decide it.
    Either,
}

/// Where the words of a row stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Anywhere in the question.
    Anywhere,
    /// Right before the word "commission", or before "kitna commission".
    BeforeCommission,
}

/// One row: where its words stand, what they mean, and the words with their spellings.
#[derive(Debug)]
pub struct Row {
    pub place: Place,
    pub means: CommissionWords,
    pub words: &'static [&'static str],
}

/// The table, in the order the rows decide: the first row the question matches.
#[rustfmt::skip]
pub const ROWS: &[Row] = &[
    // "us ke maal par / maal se kul commission", "commission on his goods".
    Row { place: Place::Anywhere, means: CommissionWords::OnGoods, words: &[
        "maal par", "maal pe", "maal per", "maal se", "mal par", "mal pe", "mal per", "mal se",
        "on his goods", "on their goods", "on goods", "on his stock",
        "مال پر", "مال پہ", "مال سے",
        // "rahim ke maal mein": in his goods.
        "maal me", "maal mei", "maal mein", "mal me", "mal mei", "mal mein", "مال میں",
    ] },
    // "total commission", "kul commission".
    Row { place: Place::BeforeCommission, means: CommissionWords::OnGoods, words: &[
        "total", "totl", "tottal", "kul", "kull", "overall", "کل", "ٹوٹل",
    ] },
    // "beopari ka commission": his own.
    Row { place: Place::BeforeCommission, means: CommissionWords::Taken, words: &[
        "ka", "ki", "k", "kaa", "kee", "کا", "کی",
    ] },
    // "commission bana": made from him, or made on his goods.
    Row { place: Place::Anywhere, means: CommissionWords::Either, words: &[
        "bana", "bani", "bane", "banay", "bna", "bni", "bne", "banta", "banti", "bante", "bnta",
        "bnti", "banaya", "banai", "banaye", "bnaya", "banwa", "banwai", "banwaya", "bnwa", "bnwaya",
        "nikla", "nikli", "nikalta", "aaya", "aya", "aayi", "aai", "ayi", "made", "make", "makes",
        "generated", "generate", "came",
        "بنا", "بنی", "بنے", "بنتا", "بنتی", "بنایا", "بنائی", "بنوا", "بنوایا", "بنوائی", "نکلا",
        "نکلی", "آیا", "آئی",
    ] },
    // "commission liya / hasil kiya / wasool kiya / diya / kata": taken from him.
    Row { place: Place::Anywhere, means: CommissionWords::Taken, words: &[
        "liya", "li", "lia", "liye", "lee", "le", "hasil", "hasl", "hassil", "hasal", "wasool",
        "wasul", "vasool", "mila", "mili", "mile", "kamaya", "kamai", "kamaye", "kata", "kati",
        "kate", "katta", "katti", "diya", "di", "dia", "diye", "dee", "charged", "charge", "deducted",
        "taken", "took", "take", "got", "get", "received", "receive", "earned", "earn", "paid", "pay",
        "gave", "give",
        "لیا", "لی", "لیے", "حاصل", "وصول", "ملا", "ملی", "ملے", "کمایا", "کمائی", "کاٹا", "کٹا",
        "کٹی", "دیا", "دی", "دیے",
    ] },
    // "beopari se commission": taken from him.
    Row { place: Place::BeforeCommission, means: CommissionWords::Taken, words: &[
        "se", "sy", "sey", "say", "from", "سے",
    ] },
];

/// The words that may stand between a row's word and "commission": "ka kitna commission".
const HOW_MUCH: [&str; 6] = ["kitna", "kitni", "kitne", "kitnaa", "کتنا", "کتنی"];

/// The word right before a commission hit, skipping one "how much".
fn before<'a>(scan: &'a Scan, hit: &Hit) -> Option<&'a str> {
    let at = hit.start.checked_sub(1)?;
    let word = scan.word(at)?;
    if HOW_MUCH.iter().any(|w| key(w) == word) {
        return scan.word(at.checked_sub(1)?);
    }
    Some(word)
}

fn holds(scan: &Scan, text: &str, row: &Row) -> bool {
    match row.place {
        Place::Anywhere => row
            .words
            .iter()
            .any(|w| text.contains(&format!(" {} ", key_phrase(w)))),
        Place::BeforeCommission => scan
            .hits
            .iter()
            .filter(|h| h.cue == Cue::Commission)
            .filter_map(|h| before(scan, h))
            .any(|word| row.words.iter().any(|w| key(w) == word)),
    }
}

/// A phrase as the scan keys its words, one space between them.
fn key_phrase(phrase: &str) -> String {
    phrase
        .split_whitespace()
        .map(key)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The one seller whose commission, and nothing else, a question the app is sure of asks, with
/// the words that named him.
fn one_seller_commission(u: &Understanding) -> Option<(&str, &PartyHit)> {
    let [party] = u.parties.as_slice() else {
        return None;
    };
    let Outcome::Found(hit) = &party.outcome else {
        return None;
    };
    // A word the app does not know, or one that changes the figure, leaves it to the model.
    let only = u.sure
        && !u.instant_stop
        && u.intent.value == Intent::Figure
        && u.figures.value == [FigureKind::Commission]
        && hit.role == PartyRole::Seller
        && u.items.is_empty()
        && u.records.is_empty()
        && u.list.is_none_or(|l| l.rank.is_none())
        && u.sale_day.is_none()
        && u.ranked.is_none()
        && !u.last_bikri
        && u.bikri_number.is_none()
        && !u.compare
        && !u.open_ask
        && !u.lower_ask
        && !u.sum_asked
        && u.laga_view == LagaView::Whole
        && u.other_measure == Measure::Same;
    only.then_some((party.text.as_str(), hit))
}

/// The seller to ask back about ("ehsan se kitna commission bana"): his commission with words that
/// do not say which, and no period named, so the app would not write it by itself (plan 107
/// section 2b; with a period the two named lines of plan 82 stay, lead decision of 30-11-2026).
pub fn confirm_seller(u: &Understanding) -> Option<(&str, &PartyHit)> {
    one_seller_commission(u).filter(|_| {
        u.commission_words == Some(CommissionWords::Either)
            && u.commission_side.is_none()
            && u.periods.is_empty()
    })
}

/// The seller whose commission a question asks in words that decide it, and what they mean: the
/// model's answer is held to that column.
pub fn held_seller(u: &Understanding) -> Option<(&PartyHit, CommissionWords)> {
    let words = u
        .commission_words
        .filter(|w| *w != CommissionWords::Either)?;
    one_seller_commission(u).map(|(_, hit)| (hit, words))
}

/// What the words of the question mean for a seller's commission.
pub fn read(scan: &Scan) -> CommissionWords {
    let text = format!(" {} ", scan.words.join(" "));
    ROWS.iter()
        .find(|row| holds(scan, &text, row))
        .map_or(CommissionWords::Either, |row| row.means)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn scan(question: &str) -> Scan {
        let today = NaiveDate::from_ymd_opt(2026, 11, 30).expect("a date");
        Scan::new(question, today)
    }

    /// A question that holds only the words of a row, in their place.
    fn question_of(row: &Row, word: &str) -> String {
        let urdu = !word.is_ascii();
        let (who, how_much, commission) = if urdu {
            ("احسان", "کتنا", "کمیشن")
        } else {
            ("ehsan", "kitna", "commission")
        };
        match row.place {
            Place::Anywhere => format!("{who} {how_much} {commission} {word}"),
            Place::BeforeCommission => format!("{who} {word} {how_much} {commission}"),
        }
    }

    #[test]
    fn every_word_of_every_row_means_what_its_row_says() {
        for row in ROWS {
            for word in row.words {
                let question = question_of(row, word);
                assert_eq!(read(&scan(&question)), row.means, "{question}");
            }
        }
    }

    #[test]
    fn the_questions_of_plan_107() {
        use CommissionWords::{Either, OnGoods, Taken};
        for (question, means) in [
            ("ehsan se kitna commission bana", Either),
            ("احسان سے کتنا کمیشن بنا", Either),
            ("ehsan ne kitni commission banwa kr di", Either),
            // A wording no row holds is never guessed.
            ("ehsan kitna commission", Either),
            ("ehsan se kitna commission", Taken),
            ("ehsan se kitna commission liya", Taken),
            ("ehsan se humne kitna commission hasil kiya", Taken),
            ("ehsan ka commission kitna hua", Taken),
            ("ehsan ka kitna commission bana", Taken),
            ("ehsan ne kitna commission diya", Taken),
            ("ehsan ke maal par kitna commission bana", OnGoods),
            ("rahim ke maal mei kitna commission bana", OnGoods),
            ("ehsan ka total commission", OnGoods),
            ("ehsan se kul kitna commission bana", OnGoods),
        ] {
            assert_eq!(read(&scan(question)), means, "{question}");
        }
    }
}
