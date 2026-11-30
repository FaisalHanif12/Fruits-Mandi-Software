//! Plan 106 (Umar, 30-11-2026; PRD FR-7.77, FR-7.87): the day of "the last بکری" stays for the rest
//! of the question.
//!
//! "last bikri kab thi or kitni thi or kis beopari ne sab se ziyada bikri krwaye?" asks the latest
//! بکری first, then who sold the most. The second part names no period, so it is about the day of
//! that بکری, never the year or all the books. The app reads that day's ranking itself (view B for
//! sellers, C for buyers, A for items), so no extra model call is needed, and the scope guard keeps
//! the answer on that day (`scope_guard::sale_day_failures`).
//!
//! A period named for the later part wins: "last bikri kab thi aur is saal sab se zyada kis beopari
//! ne" is this year, and the latest بکری is read with no period.
//!
//! Nothing is read or worked out here: this only reads the words of the question.

use chrono::NaiveDate;
use serde_json::json;

use super::lexicon::{Cue, key};
use super::reads::{self, PlannedRead};
use super::scan::Scan;
use super::{FigureKind, Intent, Measure, Understanding};

/// The word the punctuation of the question becomes, so that a part of it ends there too.
const BREAK_MARK: &str = "zzbreak";

/// The rows of a day's ranking: a day has few parties, and the totals are over all of them.
const RANK_ROWS: u32 = 10;

/// The words that start another part of a question.
#[rustfmt::skip]
const JOINS: &[&str] = &[
    BREAK_MARK, "aur", "aor", "or", "and", "phir", "then", "اور", "او", "و", "پھر",
];

/// A ranking over the days, the months or the weeks ("kis din sab se zyada") is not about one day.
#[rustfmt::skip]
const TIME_UNITS: &[&str] = &[
    "din", "dino", "dinon", "day", "days", "date", "tareekh", "tarikh", "mahina", "mahine",
    "mahinay", "month", "months", "hafta", "hafte", "week", "weeks", "saal", "year", "دن", "تاریخ",
    "مہینہ", "مہینے", "ہفتہ", "ہفتے", "سال",
];

/// The words that ask which one, straight before a time unit ("kis din", "kaun sa din", "which day").
#[rustfmt::skip]
const WHICH: &[&str] = &[
    "kis", "which", "what", "kaun", "kon", "kaunsa", "konsa", "kaunse", "konse", "kaunsi", "konsi",
    "کس", "کون",
];

/// Words of money owed: a ranking of them is of the balances now, never of one day.
#[rustfmt::skip]
const OWED_WORDS: &[&str] = &[
    "baqi", "baki", "bakaya", "baqaya", "udhar", "udhaar", "zimme", "zimmay", "dene", "dena",
    "lena", "lene", "dues", "owe", "owes", "owed", "balance", "balances", "payable", "باقی",
    "بقایا", "ادھار", "ذمے", "دینے", "دینا", "لینا", "لینے",
];

/// What a buyer did: the buyers are ranked.
#[rustfmt::skip]
const BOUGHT_WORDS: &[&str] = &[
    "khareeda", "khareede", "khareedi", "kharida", "kharide", "kharidi", "khreeda", "khrida",
    "khareed", "kharid", "bought", "buy", "buys", "purchased", "خریدا", "خریدے", "خریدی", "خرید",
];

/// What a seller did: he sent the goods or had them sold.
#[rustfmt::skip]
const SOLD_BY_WORDS: &[&str] = &[
    "karwai", "karwaya", "karwaye", "karwayi", "karvai", "karvaya", "karvaye", "krwai", "krwaya",
    "krwaye", "krwayi", "karai", "karaya", "karaye", "bheja", "bheji", "bheje", "laya", "laye",
    "layi", "کروائی", "کروایا", "کروائے", "کرائی", "کرایا", "کرائے", "بھیجا", "بھیجی", "بھیجے",
    "لایا", "لائے",
];

/// Goods: the items are ranked, when no buyer or seller is asked for.
#[rustfmt::skip]
const GOODS_WORDS: &[&str] = &[
    "maal", "mal", "item", "items", "cheez", "cheezen", "phal", "sabzi", "qism", "qisam", "kism",
    "fruit", "fruits", "vegetable", "vegetables", "bika", "biki", "مال", "چیز", "چیزیں", "پھل",
    "سبزی", "قسم", "آئٹم", "بکا", "بکی",
];

/// "Which goods": the items are asked beside any buyer or seller ("kaun sa maal").
#[rustfmt::skip]
const GOODS_ASKED: &[&str] = &[
    "kaun sa maal", "kon sa maal", "kaunsa maal", "konsa maal", "kaun si cheez", "kon si cheez",
    "which item", "which goods", "کون سا مال", "کون سی چیز",
];

/// Quantity in نگ: the ranking is by نگ.
#[rustfmt::skip]
const QUANTITY_WORDS: &[&str] = &[
    "nag", "nags", "nug", "nagg", "qty", "quantity", "units", "tadad", "tadaad", "peti", "petiyan",
    "petian", "نگ", "تعداد", "پیٹی", "پیٹیاں",
];

/// صافی (net).
#[rustfmt::skip]
const NET_WORDS: &[&str] = &[
    "safi", "saafi", "net", "صافی",
];

/// Which بکری the first part of the question asks about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaleOfDay {
    /// "pichli bikri", "aakhri bikri", "last sale".
    Latest,
    /// "bikri number 5".
    Number(i64),
}

/// Whom or what the later part ranks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RankedSide {
    /// The sellers (view B).
    Sellers,
    /// The buyers (view C).
    Buyers,
    /// The items (view A).
    Items,
}

/// What the ranking is by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RankBy {
    /// The sale: خام بکری for sellers and items, the value bought for buyers.
    Sale,
    /// نگ.
    Quantity,
    /// Commission.
    Commission,
    /// لاگا.
    Laga,
    /// صافی بکری (sellers).
    Net,
}

/// A later part that asks who or what sold or bought the most with no period of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaleDayAsk {
    /// The بکری whose day it is about.
    pub of: SaleOfDay,
    /// Whom or what it ranks, in the order they are read.
    pub sides: Vec<RankedSide>,
    /// What it ranks by.
    pub by: RankBy,
    /// "sab se kam": the smallest first.
    pub lowest: bool,
}

impl SaleDayAsk {
    /// The view of each side for the one day `day` (`YYYY-MM-DD`), best first.
    ///
    /// Example: the sellers of 10-10-2026 are view B from and to 2026-10-10, sorted by `gross`.
    pub fn reads(&self, day: &str) -> Vec<PlannedRead> {
        self.sides
            .iter()
            .map(|side| {
                let (view, column) = match (side, self.by) {
                    (RankedSide::Sellers, RankBy::Sale) => ("B", "gross"),
                    (RankedSide::Sellers, RankBy::Net) => ("B", "net"),
                    (RankedSide::Sellers, RankBy::Commission | RankBy::Laga) => ("B", "total_comm"),
                    (RankedSide::Buyers, RankBy::Commission) => ("C", "buyer_comm"),
                    (RankedSide::Buyers, RankBy::Laga) => ("C", "laga"),
                    (RankedSide::Buyers, RankBy::Sale | RankBy::Net) => ("C", "purchase_value"),
                    (RankedSide::Items, RankBy::Sale | RankBy::Net) => ("A", "gross"),
                    (RankedSide::Items, RankBy::Commission) => ("A", "total_comm"),
                    (RankedSide::Items, RankBy::Laga) => ("A", "laga"),
                    (RankedSide::Sellers, RankBy::Quantity) => ("B", "nag"),
                    (RankedSide::Buyers, RankBy::Quantity) => ("C", "nag"),
                    (RankedSide::Items, RankBy::Quantity) => ("A", "nag"),
                };
                let order = if self.lowest { "asc" } else { "desc" };
                reads::day_ranking(
                    view,
                    day,
                    json!([{"column": column, "order": order}]),
                    RANK_ROWS,
                )
            })
            .collect()
    }
}

/// What the words of the question say about the day of a بکری.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct SaleDay {
    /// The later ranking that is about the بکری's day, when there is one.
    pub ask: Option<SaleDayAsk>,
    /// True when the period the question names stands in a later part than the بکری asked about, so
    /// it is not the period of that بکری.
    pub period_after_bikri: bool,
}

/// The question with each punctuation mark that ends a part written as a word of its own. A comma
/// or a point between two digits ("10,000", "12.10") stays.
fn with_breaks(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    for (at, c) in chars.iter().enumerate() {
        let before = at.checked_sub(1).and_then(|b| chars.get(b));
        let after = chars.get(at.saturating_add(1));
        let between_digits =
            before.is_some_and(|b| b.is_numeric()) && after.is_some_and(|a| a.is_numeric());
        let ends = match c {
            '?' | '!' | ';' | '\n' | '؟' | '۔' | '؛' => true,
            ',' | '،' => !between_digits,
            '.' => after.is_none_or(|a| a.is_whitespace()),
            _ => false,
        };
        if ends {
            out.push(' ');
            out.push_str(BREAK_MARK);
            out.push(' ');
        } else {
            out.push(*c);
        }
    }
    out
}

fn is_any(word: &str, list: &[&str]) -> bool {
    list.iter().any(|x| key(x) == word)
}

/// Where "bikri number N" ends, with N: the word for "number" is asked for, so "bikri 3 beopariyon
/// ki" (a count) is never a number of a بکری.
fn numbered(scan: &Scan) -> Option<(usize, usize, i64)> {
    const NUMBER: &[&str] = &["number", "no", "nmbr", "num", "نمبر"];
    scan.hits
        .iter()
        .filter(|h| h.cue == Cue::Sale)
        .find_map(|h| {
            let word = scan.word(h.end)?;
            if !is_any(word, NUMBER) {
                return None;
            }
            let at = h.end.saturating_add(1);
            let number = scan.digits_at(at).filter(|n| *n > 0)?;
            Some((h.start, at.saturating_add(1), number))
        })
}

/// True when a word that starts another part stands in `from..to`.
fn broken(words: &[String], from: usize, to: usize) -> bool {
    words
        .get(from..to)
        .is_some_and(|part| part.iter().any(|w| is_any(w, JOINS)))
}

/// Where the part that holds word `at` starts.
fn part_start(words: &[String], at: usize) -> usize {
    words
        .get(..at)
        .and_then(|before| before.iter().rposition(|w| is_any(w, JOINS)))
        .map_or(0, |i| i.saturating_add(1))
}

/// True when the ranking is over time ("kis din", "kaun sa mahina", "sab se zyada bikri kab hui"):
/// that is no ranking of one day. "kab" is looked for from the word before the ranking on, so the
/// "kab thi" of the first part is not taken when no "aur" parts the two.
fn ranks_over_time(words: &[String], from: usize, rank: usize) -> bool {
    const FILLER: &[&str] = &["sa", "se", "si", "سا", "سے", "سی"];
    let near = rank.saturating_sub(1).max(from);
    let when = words
        .get(near..)
        .unwrap_or_default()
        .iter()
        .any(|w| is_any(w, &["kab", "when", "کب"]));
    let part = words.get(from..).unwrap_or_default();
    let which = part.iter().enumerate().any(|(at, w)| {
        if !is_any(w, WHICH) {
            return false;
        }
        let next = part.get(at.saturating_add(1));
        let after = part.get(at.saturating_add(2));
        next.is_some_and(|n| is_any(n, TIME_UNITS))
            || (next.is_some_and(|n| is_any(n, FILLER))
                && after.is_some_and(|a| is_any(a, TIME_UNITS)))
    });
    when || which
}

/// Reads the words of `raw` for the rule above. `u` is the understanding of the same question,
/// before any period is assumed for a ranking.
pub(super) fn read(u: &Understanding, raw: &str, today: NaiveDate) -> SaleDay {
    // Only a question that asks the latest or a numbered بکری can carry its day: no other question
    // pays for reading its words again.
    if !u.last_bikri && u.bikri_number.is_none() {
        return SaleDay::default();
    }
    let scan = Scan::new(&with_breaks(raw), today);
    // The بکری the first part asks about: where its words start and end.
    let anchor = if u.last_bikri {
        reads::last_bikri_at(&scan).map(|at| (at, at.saturating_add(2), SaleOfDay::Latest))
    } else {
        numbered(&scan).map(|(from, to, n)| (from, to, SaleOfDay::Number(n)))
    };
    let Some((anchor_from, anchor_to, of)) = anchor else {
        return SaleDay::default();
    };
    // A period after the بکری with another part between them belongs to that later part.
    let periods = super::when::periods(&scan, today);
    let later_period = periods.iter().any(|p| {
        let tokens: Vec<String> = p.words.split_whitespace().map(key).collect();
        super::what::find_run(&scan.words, &tokens)
            // A period whose words cannot be placed is taken as a later part's: nothing is carried.
            .is_none_or(|at| at >= anchor_to && broken(&scan.words, anchor_to, at))
    });
    let mut out = SaleDay {
        ask: None,
        period_after_bikri: later_period,
    };
    if later_period || !askable(u) {
        return out;
    }
    let Some(rank) = scan
        .hits
        .iter()
        .filter(|h| matches!(h.cue, Cue::Most | Cue::Least))
        .min_by_key(|h| h.start)
    else {
        return out;
    };
    // A ranking in a part before the بکری is asked about is not a later part.
    if rank.start < anchor_from && broken(&scan.words, rank.end, anchor_from) {
        return out;
    }
    let from = part_start(&scan.words, rank.start);
    let part = scan.words.get(from..).unwrap_or_default();
    let over_time = ranks_over_time(&scan.words, from, rank.start);
    if over_time || part.iter().any(|w| is_any(w, OWED_WORDS)) {
        return out;
    }
    let hit_in_part = |cues: &[Cue]| {
        scan.hits
            .iter()
            .any(|h| h.start >= from && cues.contains(&h.cue))
    };
    let word_in_part = |list: &[&str]| part.iter().any(|w| is_any(w, list));
    let mut sides = Vec::new();
    if hit_in_part(&[Cue::RoleSeller, Cue::ManySellers]) {
        sides.push(RankedSide::Sellers);
    }
    if hit_in_part(&[Cue::RoleBuyer, Cue::ManyBuyers]) {
        sides.push(RankedSide::Buyers);
    }
    if sides.is_empty() {
        if word_in_part(BOUGHT_WORDS) {
            sides.push(RankedSide::Buyers);
        } else if word_in_part(SOLD_BY_WORDS) {
            sides.push(RankedSide::Sellers);
        } else if hit_in_part(&[Cue::RoleItem, Cue::ManyItems]) || word_in_part(GOODS_WORDS) {
            sides.push(RankedSide::Items);
        } else {
            sides = vec![RankedSide::Sellers, RankedSide::Buyers, RankedSide::Items];
        }
    }
    let joined = format!(" {} ", part.join(" "));
    let goods_asked = GOODS_ASKED.iter().any(|phrase| {
        let phrase: Vec<String> = phrase.split(' ').map(key).collect();
        joined.contains(&format!(" {} ", phrase.join(" ")))
    });
    if goods_asked && !sides.contains(&RankedSide::Items) {
        sides.push(RankedSide::Items);
    }
    let by = if u.qty_asked || word_in_part(QUANTITY_WORDS) {
        RankBy::Quantity
    } else if hit_in_part(&[Cue::Laga]) {
        RankBy::Laga
    } else if hit_in_part(&[Cue::Commission]) || u.figures.value.is_empty() {
        // A ranking with no measure is by total commission (PRD 18.2), as for any period.
        RankBy::Commission
    } else if word_in_part(NET_WORDS) {
        RankBy::Net
    } else {
        RankBy::Sale
    };
    out.ask = Some(SaleDayAsk {
        of,
        sides,
        by,
        lowest: rank.cue == Cue::Least,
    });
    out
}

/// True for a question the rule can serve: a figure or a list of the shop's sales or commission,
/// with no party, item or record named (those are read by the model).
fn askable(u: &Understanding) -> bool {
    matches!(
        u.intent.value,
        Intent::Figure | Intent::List | Intent::Unclear
    ) && u.parties.is_empty()
        && u.items.is_empty()
        && u.records.is_empty()
        && !u.compare
        && !u.paid_ask
        && !u.garden_asked
        && !u.trip_asked
        && u.other_measure != Measure::Other
        && u.figures.value.iter().all(|k| {
            matches!(
                k,
                FigureKind::Sale
                    | FigureKind::SaleCount
                    | FigureKind::Commission
                    | FigureKind::Laga
                    | FigureKind::Purchases
            )
        })
}
