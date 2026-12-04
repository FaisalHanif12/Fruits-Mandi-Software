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
//! Plan 107: the words also decide the MEASURE a ranking is by. "kis beopari se commission" is the
//! commission taken from the seller (`seller_comm`), "us ke maal par kul commission" all the
//! commission on his goods (`total_comm`), "kis gahak se commission" the buyer's commission and
//! Laga, "kis gahak ka bill" his bill. A ranking by commission or bill with no بکری asked is read
//! ahead too, for the days the question names (this year when it names none, PRD 18.2).
//!
//! Nothing is read or worked out here: this only reads the words of the question.

use chrono::NaiveDate;
use mandi_services::core::dates::BusinessDate;
use serde_json::json;

use super::lexicon::{Cue, Hit, key};
use super::reads::{self, PlannedRead};
use super::scan::Scan;
use super::{Doubt, FigureKind, Intent, Measure, Understanding};

/// The word the punctuation of the question becomes, so that a part of it ends there too.
const BREAK_MARK: &str = "zzbreak";

/// The words that start another part of a question.
#[rustfmt::skip]
pub(super) const JOINS: &[&str] = &[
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

/// "On his goods": all the commission on a seller's goods, both sides and Laga.
#[rustfmt::skip]
const ON_GOODS: &[&str] = &[
    "maal par", "maal pe", "maal per", "maal se", "mal par", "mal pe", "mal per", "mal se",
    "on his goods", "on their goods", "on goods", "مال پر", "مال پہ", "مال سے",
];

/// A buyer's bill (رقم گاہک: goods, his commission and his Laga).
#[rustfmt::skip]
const BILL_WORDS: &[&str] = &[
    "bill", "bills", "bil", "بل", "بلز",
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

/// The days a ranking is of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RankDays {
    /// The day of the latest بکری ("pichli bikri", "aakhri bikri", "last sale").
    Latest,
    /// The day of بکری N ("bikri number 5").
    Number(i64),
    /// The days the question itself names, or this year when it names none: a ranking by
    /// commission or bill with no بکری asked first (plan 107).
    Asked {
        /// The first day, `YYYY-MM-DD`; `None` from the start of the books.
        from: Option<String>,
        /// The last day.
        to: Option<String>,
    },
}

/// Whom or what a ranking ranks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RankedSide {
    /// The sellers.
    Sellers,
    /// The buyers.
    Buyers,
    /// The items.
    Items,
}

/// What the ranking is by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RankBy {
    /// The sale: خام بکری for sellers and items, the value bought for buyers.
    Sale,
    /// نگ.
    Quantity,
    /// The commission taken from the side ranked: a seller's own commission, a buyer's commission
    /// and Laga (an item has no side: all its commission).
    Commission,
    /// All the commission on their goods, both sides and Laga ("maal par kul commission").
    GoodsCommission,
    /// A buyer's bill.
    Bill,
    /// لاگا.
    Laga,
    /// صافی بکری (sellers).
    Net,
}

impl RankBy {
    /// True for the measures whose columns look alike (commission of one side, commission on the
    /// goods, bill and goods value): the answer is then held to the column asked (plan 107).
    pub fn held(self) -> bool {
        matches!(
            self,
            RankBy::Commission | RankBy::GoodsCommission | RankBy::Bill
        )
    }
}

/// A ranking the app reads ahead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankAsk {
    /// The days it is of.
    pub of: RankDays,
    /// Whom or what it ranks, in the order they are read.
    pub sides: Vec<RankedSide>,
    /// What it ranks by.
    pub by: RankBy,
    /// "sab se kam": the smallest first.
    pub lowest: bool,
    /// The question ranks twice: the app reads the day, and holds the answer to no one column.
    pub twice: bool,
}

/// One read of a ranking: the view, the column it is ranked by, the other column of the same row
/// that may be shown beside it, and what the model is told about them.
#[derive(Debug, Clone, PartialEq)]
pub struct RankRead {
    /// The read.
    pub read: PlannedRead,
    /// Whom or what it ranks.
    pub side: RankedSide,
    /// The column of the measure asked.
    pub column: &'static str,
    /// The column that may stand beside it, as a second line.
    pub second: Option<&'static str>,
    /// The sentence for the model, when the measure is one that looks like another.
    pub note: Option<&'static str>,
}

const SELLER_COMMISSION_NOTE: &str = "ranked by the commission taken from each seller: answer with \
    seller_comm of these rows, then as a second line total_comm, all the commission on his goods \
    (both sides and Laga). The app writes each figure's name";
const GOODS_COMMISSION_NOTE: &str = "ranked by all the commission on their goods: answer with \
    total_comm of these rows. The app writes each figure's name";
const BUYER_COMMISSION_NOTE: &str = "the buyers ranked by the commission charged to each, his \
    commission and Laga: answer with total_comm of these rows. The app writes each figure's name";
const BUYER_BILL_NOTE: &str = "the buyers ranked by their bill (goods, commission and Laga): \
    answer with buyer_total of these rows. The app writes each figure's name";

impl RankAsk {
    /// True when the answer is held to the column asked: a ranking by commission or bill, asked
    /// once.
    pub fn held(&self) -> bool {
        self.by.held() && !self.twice
    }

    /// The read of each side for the days `from` to `to` (`YYYY-MM-DD`), best first. A side with no
    /// view for the measure (a seller has no bill; view H, which ranks buyers by commission or
    /// bill, ranks the biggest only) has none: the model reads it.
    ///
    /// Example: the sellers of 10-10-2026 by commission are view B from and to 2026-10-10, sorted
    /// by `seller_comm`.
    pub fn reads(&self, from: Option<&str>, to: Option<&str>) -> Vec<RankRead> {
        use RankBy as By;
        use RankedSide::{Buyers, Items, Sellers};
        let order = if self.lowest { "asc" } else { "desc" };
        let held = self.held();
        self.sides
            .iter()
            .filter_map(|&side| {
                let view = |view: &str, column: &'static str| {
                    let sort = json!([{"column": column, "order": order}]);
                    (reads::ranking(view, from, to, Some(sort)), column)
                };
                let top = |measure: Option<&str>, side_filter: Option<&str>, section: &str| {
                    reads::top_list(from, to, measure, side_filter, section)
                };
                let (read, column, second, note) = match (side, self.by) {
                    (Sellers, By::Bill) => return None,
                    (Sellers, By::Commission) => {
                        let (r, c) = view("B", "seller_comm");
                        (r, c, Some("total_comm"), Some(SELLER_COMMISSION_NOTE))
                    }
                    (Sellers, By::GoodsCommission) => {
                        let (r, c) = view("B", "total_comm");
                        (r, c, Some("seller_comm"), Some(GOODS_COMMISSION_NOTE))
                    }
                    (Sellers, By::Laga) if self.lowest => return None,
                    (Sellers, By::Laga) => (top(Some("laga"), None, "sellers"), "laga", None, None),
                    (Sellers, By::Sale) => {
                        let (r, c) = view("B", "gross");
                        (r, c, None, None)
                    }
                    (Sellers, By::Net) => {
                        let (r, c) = view("B", "net");
                        (r, c, None, None)
                    }
                    (Buyers, By::Commission | By::GoodsCommission | By::Bill) if self.lowest => {
                        return None;
                    }
                    (Buyers, By::Commission | By::GoodsCommission) => (
                        top(None, Some("buyer"), "buyers"),
                        "total_comm",
                        None,
                        Some(BUYER_COMMISSION_NOTE),
                    ),
                    (Buyers, By::Bill) => (
                        top(Some("buyer_total"), None, "buyers"),
                        "buyer_total",
                        None,
                        Some(BUYER_BILL_NOTE),
                    ),
                    (Buyers, By::Sale | By::Net) => {
                        let (r, c) = view("C", "purchase_value");
                        (r, c, None, None)
                    }
                    (Buyers, By::Laga) => {
                        let (r, c) = view("C", "laga");
                        (r, c, None, None)
                    }
                    (Items, By::Commission | By::GoodsCommission) => {
                        let (r, c) = view("A", "total_comm");
                        (r, c, None, Some(GOODS_COMMISSION_NOTE))
                    }
                    (Items, By::Laga) => {
                        let (r, c) = view("A", "laga");
                        (r, c, None, None)
                    }
                    (Items, By::Sale | By::Net | By::Bill) => {
                        let (r, c) = view("A", "gross");
                        (r, c, None, None)
                    }
                    (_, By::Quantity) => {
                        let letter = match side {
                            Sellers => "B",
                            Buyers => "C",
                            Items => "A",
                        };
                        let (r, c) = view(letter, "nag");
                        (r, c, None, None)
                    }
                };
                Some(RankRead {
                    read,
                    side,
                    column,
                    second,
                    note: note.filter(|_| held),
                })
            })
            .collect()
    }
}

/// What the words of the question say about the day of a بکری.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct SaleDay {
    /// The later ranking that is about the بکری's day, when there is one.
    pub ask: Option<RankAsk>,
    /// True when the period the question names stands in a later part than the بکری asked about, so
    /// it is not the period of that بکری.
    pub period_after_bikri: bool,
}

/// The question with each punctuation mark that ends a part written as a word of its own. A comma
/// or a point between two digits ("10,000", "12.10") stays.
pub(super) fn with_breaks(raw: &str) -> String {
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
        reads::last_bikri_at(&scan).map(|at| (at, at.saturating_add(2), RankDays::Latest))
    } else {
        numbered(&scan).map(|(from, to, n)| (from, to, RankDays::Number(n)))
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
    if later_period || !askable(u, &scan) {
        return out;
    }
    let Some(rank) = rank_cue(&scan) else {
        return out;
    };
    // A ranking in a part before the بکری is asked about is not a later part.
    if rank.start < anchor_from && broken(&scan.words, rank.end, anchor_from) {
        return out;
    }
    let from = part_start(&scan.words, rank.start);
    let Some(part) = read_part(u, &scan, from, rank.start) else {
        return out;
    };
    let sides = if part.sides.is_empty() {
        vec![RankedSide::Sellers, RankedSide::Buyers, RankedSide::Items]
    } else {
        part.sides.clone()
    };
    out.ask = Some(RankAsk {
        of,
        by: part.measure(u, &sides),
        sides,
        lowest: rank.cue == Cue::Least,
        twice: ranks_twice(&scan),
    });
    out
}

/// A ranking by commission or bill of sellers or buyers named by their side, with no بکری whose day
/// it takes (plan 107): its words say the measure, so the app reads it ahead, for the days the
/// question names (`u` after a period is assumed for a ranking). `None` for anything the app
/// cannot read whole: a party, item or other filter named, two periods, or a bare "top buyers",
/// which keeps its usual reading.
pub(super) fn standalone(u: &Understanding, raw: &str, today: NaiveDate) -> Option<RankAsk> {
    let scan = Scan::new(&with_breaks(raw), today);
    if u.periods.len() != 1
        || u.periods.iter().any(|p| p.future)
        || (!u.last_bikri && u.doubts.contains(&Doubt::TimeWord))
        || THAT_DAY.iter().any(|p| holds_phrase(&scan.words, p))
    {
        return None;
    }
    let period = u.periods.first();
    let from = period
        .and_then(|p| p.from)
        .map(|d| d.format("%Y-%m-%d").to_string());
    held_ranking(u, &scan, from, period.map(super::PeriodRef::to_iso))
}

/// True when the words ask about the latest or a numbered بکری and name no quantity: "pichli
/// bikri kitni thi" asks its value, خام بکری (live gate, 30-11-2026: answered with 70 نگ).
pub fn asks_a_bikris_value(raw: &str, today: BusinessDate) -> bool {
    let Ok(today) = NaiveDate::parse_from_str(&today.to_iso(), "%Y-%m-%d") else {
        return false;
    };
    let scan = Scan::new(&with_breaks(raw), today);
    let a_bikri = reads::last_bikri_at(&scan).is_some() || numbered(&scan).is_some();
    a_bikri && !scan.words.iter().any(|w| is_any(w, QUANTITY_WORDS))
}

/// A follow-up about "that day" ("aur us din sab se zyada commission kis beopari se mili"): the
/// ranking of the day the question before was about, `YYYY-MM-DD` (plan 106's carried day, across a
/// follow-up; live gate of 30-11-2026: the whole year was read and the dates asked).
pub fn that_day(u: &Understanding, raw: &str, today: BusinessDate, day: &str) -> Option<RankAsk> {
    let today = NaiveDate::parse_from_str(&today.to_iso(), "%Y-%m-%d").ok()?;
    let scan = Scan::new(&with_breaks(raw), today);
    if !THAT_DAY.iter().any(|p| holds_phrase(&scan.words, p)) {
        return None;
    }
    held_ranking(u, &scan, Some(day.to_owned()), Some(day.to_owned()))
}

/// A ranking of sellers or buyers by commission or bill over the days `from` to `to`, in the column
/// the words ask.
fn held_ranking(
    u: &Understanding,
    scan: &Scan,
    from: Option<String>,
    to: Option<String>,
) -> Option<RankAsk> {
    if u.sale_day.is_some()
        || !askable(u, scan)
        || u.item_group.is_some()
        || u.quality
        || u.packing_filter
        || u.pay_asked
        || u.guests
        || u.chukta_group
        || u.garden_goods
        || u.months_asked
        || u.document_number
        || !u.cash_dirs.is_empty()
        || ranks_twice(scan)
    {
        return None;
    }
    let rank = rank_cue(scan)?;
    let start = part_start(&scan.words, rank.start);
    // The whole question when nothing parts it: "kis beopari ke maal par sab se zyada ...".
    let part = read_part(u, scan, start, rank.start)?;
    if part.sides.is_empty() || part.sides.contains(&RankedSide::Items) {
        return None;
    }
    if !part.commission && !part.bill {
        return None;
    }
    let by = part.measure(u, &part.sides);
    if !by.held() {
        return None;
    }
    let ask = RankAsk {
        of: RankDays::Asked { from, to },
        sides: part.sides,
        by,
        lowest: rank.cue == Cue::Least,
        twice: false,
    };
    (!ask.reads(None, None).is_empty()).then_some(ask)
}

/// The words that, after "aur", point back at whom or what the ranking found ("aur us ke maal par
/// kitni"): what follows asks about it and does not change the ranking's measure.
const BACK_WORDS: &[&str] = &[
    "us",
    "uss",
    "uske",
    "uski",
    "uska",
    "usne",
    "un",
    "unke",
    "unki",
    "unka",
    "unhon",
    "on",
    "اس",
    "ان",
    "اسی",
    "انہی",
    "انہوں",
];

/// "That day": a day another question or part named, never this year.
const THAT_DAY: &[&str] = &[
    "us din",
    "usi din",
    "uss din",
    "us roz",
    "usi roz",
    "us tareekh",
    "اس دن",
    "اسی دن",
    "اس روز",
    "that day",
    "the same day",
    "same day",
];

/// Where a part that points back starts, after the ranking at word `rank`.
fn points_back(words: &[String], rank: usize) -> Option<usize> {
    let and = ["aur", "or", "and", "aor", "اور"];
    (rank.saturating_add(1)..words.len()).find(|at| {
        words.get(*at).is_some_and(|w| is_any(w, &and))
            && words
                .get(at.saturating_add(1))
                .is_some_and(|w| is_any(w, BACK_WORDS))
    })
}

/// True when the question ranks twice ("sab se bara bill ... aur sab se kam kharidari"). No one
/// column answers it, so the app reads no ranking ahead for it and holds the answer to none (live
/// gate of 30-11-2026: the guard forced the second ranking into the first one's column, and the
/// rewrite named the wrong buyer).
fn ranks_twice(scan: &Scan) -> bool {
    let mut spans: Vec<(usize, usize)> = scan
        .hits
        .iter()
        .filter(|h| matches!(h.cue, Cue::Most | Cue::Least))
        .map(|h| (h.start, h.end))
        .collect();
    spans.sort_unstable();
    let mut count = 0_usize;
    let mut reached = 0_usize;
    for (start, end) in spans {
        if count == 0 || start >= reached {
            count = count.saturating_add(1);
        }
        reached = reached.max(end);
    }
    count > 1
}

/// The first "sab se zyada" or "sab se kam" of the question.
fn rank_cue(scan: &Scan) -> Option<&Hit> {
    scan.hits
        .iter()
        .filter(|h| matches!(h.cue, Cue::Most | Cue::Least))
        .min_by_key(|h| h.start)
}

/// What the part of a question that holds its ranking says.
struct Part {
    /// The sides its words name.
    sides: Vec<RankedSide>,
    /// It names a commission.
    commission: bool,
    /// It asks all the commission on the goods ("maal par", "kul commission").
    on_goods: bool,
    /// It names a bill.
    bill: bool,
    /// It names the Laga.
    laga: bool,
    /// It asks a quantity.
    quantity: bool,
    /// It asks the net sale.
    net: bool,
}

impl Part {
    /// The measure of the ranking of `sides`.
    fn measure(&self, u: &Understanding, sides: &[RankedSide]) -> RankBy {
        if self.bill && !self.commission && sides == [RankedSide::Buyers] {
            RankBy::Bill
        } else if self.commission {
            if self.on_goods {
                RankBy::GoodsCommission
            } else {
                RankBy::Commission
            }
        } else if self.quantity || u.qty_asked {
            RankBy::Quantity
        } else if self.laga {
            RankBy::Laga
        } else if u.figures.value.is_empty() {
            // A ranking with no measure is by total commission (PRD 18.2), as for any period.
            RankBy::GoodsCommission
        } else if self.net {
            RankBy::Net
        } else {
            RankBy::Sale
        }
    }
}

/// True when the words of `phrase` stand in a row in `words`.
fn holds_phrase(words: &[String], phrase: &str) -> bool {
    let tokens: Vec<String> = phrase.split(' ').map(key).collect();
    super::what::find_run(words, &tokens).is_some()
}

/// Reads the part of the question from word `from` that holds the ranking at word `rank`; `None`
/// for a ranking over time or of money owed.
fn read_part(u: &Understanding, scan: &Scan, from: usize, rank: usize) -> Option<Part> {
    let end = points_back(&scan.words, rank).unwrap_or(scan.words.len());
    let part = scan.words.get(from..end).unwrap_or_default();
    if ranks_over_time(&scan.words, from, rank) || part.iter().any(|w| is_any(w, OWED_WORDS)) {
        return None;
    }
    let hit_in_part = |cues: &[Cue]| {
        scan.hits
            .iter()
            .any(|h| h.start >= from && h.start < end && cues.contains(&h.cue))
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
        }
    }
    if GOODS_ASKED.iter().any(|p| holds_phrase(part, p)) && !sides.contains(&RankedSide::Items) {
        sides.push(RankedSide::Items);
    }
    // "kul commission", "total commission", "commission total": the word for the whole beside it.
    let whole_commission = scan.hits.iter().any(|c| {
        c.cue == Cue::Commission
            && c.start >= from
            && c.start < end
            && scan
                .hits
                .iter()
                .any(|t| t.cue == Cue::Total && (t.end == c.start || t.start == c.end))
    });
    let commission = hit_in_part(&[Cue::Commission]);
    // "sab se bara gahak kon tha aur us ka bill": the bill asked of the one found is what makes
    // him the biggest, unless the ranking's own words say what he bought or count nag.
    let bill_of_the_buyer_found = sides == [RankedSide::Buyers]
        && !commission
        && !word_in_part(BOUGHT_WORDS)
        && !word_in_part(QUANTITY_WORDS)
        && scan.words.get(end..).is_some_and(|rest| {
            rest.iter().any(|w| is_any(w, BILL_WORDS))
                && !rest.iter().any(|w| is_any(w, BOUGHT_WORDS))
        });
    Some(Part {
        sides,
        commission,
        on_goods: whole_commission || ON_GOODS.iter().any(|p| holds_phrase(part, p)),
        bill: word_in_part(BILL_WORDS) || bill_of_the_buyer_found,
        laga: hit_in_part(&[Cue::Laga]),
        quantity: word_in_part(QUANTITY_WORDS),
        net: word_in_part(NET_WORDS) && u.figures.value.contains(&FigureKind::Sale),
    })
}

/// True for a question the rule can serve: a figure or a list of the shop's sales or commission,
/// with no party, item or record named (those are read by the model). "commission kamaya" (earned)
/// and "commission kata" (taken off) are commission.
fn askable(u: &Understanding, scan: &Scan) -> bool {
    let commission = u.figures.value.contains(&FigureKind::Commission);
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
        && (u.other_measure != Measure::Other || (commission && scan.has_exact(Cue::Deducted)))
        && u.figures.value.iter().all(|k| {
            matches!(
                k,
                FigureKind::Sale
                    | FigureKind::SaleCount
                    | FigureKind::Commission
                    | FigureKind::Laga
                    | FigureKind::Purchases
            ) || (commission && *k == FigureKind::Profit)
        })
}
