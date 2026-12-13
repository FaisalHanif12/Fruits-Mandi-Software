//! Edits of garden and market trip records through the panel (PRD FR-7.95, FR-12.31, FR-12.41,
//! FR-12.51; plan 113 T6, D3): the headers (with the rent relief), the قسط, cost and other-shop sale
//! entries, مال آیا and a خریداری.
//!
//! The app finds the saved record, loads it into the boxes of its own card with the saved text beside
//! each, and puts in what the Owner said. It saves nothing: the panel loads the record again and sends
//! the screen's own edit command (gardens_header_edit, gardens_entry_edit, gardens_arrival_edit,
//! trips_header_edit, trips_cost_edit, trips_other_sale_edit, purchases_edit), or, when only the day
//! to sell or the our shop / other shop split changed, the screen's own command for that.
//!
//! What can change is what the screen's flags say. A خریداری or a مال آیا whose goods moved on can
//! still get a new day to sell or split, so its card holds only those boxes.
//!
//! Money: no maths. A saved amount is the digits of the saved record, and a new one is the Owner's own
//! number, read by the word reader of the new cards (rule W7).
//!
//! Example: "shahpur bagh ki qist 5000 ki jagah 6000 kar do" opens that قسط with the amount `6000`,
//! old `5000`.

use std::collections::HashSet;
use std::sync::OnceLock;

use mandi_services::core::arrivals::{
    ArrivalGetInput, ArrivalRow, ArrivalStatus, ArrivalsListInput,
};
use mandi_services::core::dates::BusinessDate;
use mandi_services::core::error::{ErrorCode, FieldError};
use mandi_services::core::gardens::{
    GardenGetInput, GardenHistoryKind, GardenHistoryRow, GardenRow,
};
use mandi_services::core::masters::format_kg;
use mandi_services::core::money::Paisa;
use mandi_services::core::purchases::{
    PurchaseGetInput, PurchaseRow, PurchaseStatus, PurchasesListInput,
};
use mandi_services::core::text;
use mandi_services::core::translit::Direction;
use mandi_services::core::trips::{TripEntryKind, TripEntryRow, TripGetInput, TripRow};
use mandi_services::core::ventures::{EntryPart, MoneySource, VentureStatus};
use mandi_services::domain::figures::{self, NumberUnit};
use mandi_services::{ServiceError, gardens, purchases, translit, trips};

use super::edit::{self, Loaded, Loading};
use super::find::{DraftEntryRef, MAX_MATCHES};
use super::hear::{self, Day, Said};
use super::phase_c::{self, Venture};
use super::{DraftAction, DraftMode, engine, keys};
use crate::run::{Finished, Run};

/// The most rows of one read of a list.
const PAGE: u32 = 100;

// ---- the words ---------------------------------------------------------------------------------

macro_rules! words {
    ($name:ident, [$($w:expr),* $(,)?]) => {
        fn $name() -> &'static HashSet<String> {
            static CELL: OnceLock<HashSet<String>> = OnceLock::new();
            CELL.get_or_init(|| hear::set(&[$($w),*]))
        }
    };
}

words!(
    edit_words,
    [
        "edit",
        "badal",
        "badlo",
        "badlein",
        "tabdeel",
        "change",
        "theek",
        "thik",
        "durust",
        "sahi",
        "correct",
        "update",
        "tarmeem",
        "تبدیل",
        "بدلو",
        "بدل",
        "بدلیں",
        "درست",
        "ٹھیک",
        "ترمیم",
        "صحیح"
    ]
);
words!(
    cancel_words,
    [
        "cancel",
        "delete",
        "mita",
        "mitao",
        "hatao",
        "hata",
        "undo",
        "khatam",
        "منسوخ",
        "ختم",
        "حذف",
        "مٹاؤ",
        "ہٹاؤ"
    ]
);
words!(
    ask_words,
    [
        "kitna",
        "kitni",
        "kitne",
        "kab",
        "kya",
        "kon",
        "kaun",
        "kis",
        "kyun",
        "kese",
        "kaise",
        "how",
        "what",
        "when",
        "which",
        "who",
        "why",
        "total",
        "report",
        "list",
        "dikhao",
        "dikha",
        "batao",
        "show",
        "tell",
        "کتنا",
        "کتنی",
        "کتنے",
        "کب",
        "کیا",
        "کون",
        "کس",
        "بتاؤ",
        "دکھاؤ"
    ]
);
words!(
    new_words,
    [
        "naya",
        "nayi",
        "naye",
        "new",
        "add",
        "banao",
        "نیا",
        "نئی",
        "نئے",
        "بناؤ",
        "بنائیں"
    ]
);
// A word of another kind of entry: it is that entry's edit, not a garden's or a trip's.
words!(
    other_entry_words,
    [
        "wasooli",
        "wasuli",
        "vasooli",
        "recovery",
        "receipt",
        "adaigi",
        "adayegi",
        "payment",
        "peshgi",
        "advance",
        "sarmaya",
        "capital",
        "khata",
        "khaata",
        "account",
        "ledger",
        "udhar",
        "udhaar",
        "qarz",
        "phal",
        "journal",
        "وصولی",
        "ادائیگی",
        "پیشگی",
        "سرمایہ",
        "کھاتہ",
        "ادھار",
        "پھل"
    ]
);
words!(
    garden_words,
    ["bagh", "baagh", "baghat", "garden", "باغ", "باغات"]
);
words!(trip_words, ["safar", "trip", "سفر"]);
words!(qist_words, ["qist", "kist", "qisat", "installment", "قسط"]);
// "qist 110000 kar do", "spray kharche ko 13000 karo": the closing that sets the value of one that exists.
words!(
    set_words,
    [
        "kar",
        "karo",
        "kardo",
        "kardein",
        "kardain",
        "krdo",
        "کر",
        "کرو",
        "کریں",
        "کردو",
        "کردیں"
    ]
);
words!(ko_words, ["ko", "کو"]);
// "aakhri qist": the newest of the entries the other words fit.
words!(last_words, ["aakhri", "akhri", "aakhir", "last", "آخری"]);
words!(
    rent_words,
    [
        "theka",
        "thaika",
        "thekka",
        "rent",
        "ٹھیکہ",
        "ٹھیکا",
        "ٹھیکے"
    ]
);
words!(
    purchase_words,
    [
        "khareed",
        "khareeda",
        "kharida",
        "khareedi",
        "kharidi",
        "khareedari",
        "kharidari",
        "purchase",
        "خرید",
        "خریدا",
        "خریدی",
        "خریداری"
    ]
);
words!(
    expense_words,
    ["kharcha", "kharch", "kharche", "expense", "خرچہ", "خرچ"]
);
words!(
    sale_words,
    [
        "becha",
        "beche",
        "bechi",
        "bika",
        "biki",
        "farokht",
        "sale",
        "sold",
        "بیچا",
        "بکا",
        "فروخت"
    ]
);
words!(
    other_words,
    [
        "dosri",
        "doosri",
        "dusri",
        "dosre",
        "doosre",
        "dusre",
        "other",
        "دوسری",
        "دوسرے"
    ]
);
words!(shop_words, ["dukan", "dukaan", "shop", "دکان"]);
words!(
    arrival_words,
    [
        "aaya", "aya", "aayi", "ayi", "aaye", "aye", "aamad", "amad", "arrival", "maal", "mal",
        "آیا", "آئی", "آئے", "آمد", "مال"
    ]
);
words!(entry_words, ["entry", "andraj", "اندراج"]);
words!(
    pack_words,
    [
        "peti",
        "petiyan",
        "petian",
        "nag",
        "crate",
        "crates",
        "box",
        "boxes",
        "bori",
        "boriyan",
        "bag",
        "bags",
        "tokri",
        "dana",
        "پیٹی",
        "پیٹیاں",
        "نگ",
        "کریٹ",
        "بوری",
        "ٹوکری"
    ]
);
words!(
    wali_words,
    ["wali", "waali", "wala", "wale", "والی", "والا", "والے"]
);
words!(
    instead_words,
    [
        "jagah",
        "jaga",
        "bajaye",
        "nahi",
        "nahin",
        "بجائے",
        "جگہ",
        "نہیں"
    ]
);
words!(number_words, ["number", "nambar", "numbar", "num", "نمبر"]);
words!(possessive_words, ["ki", "ka", "ke", "کی", "کا", "کے"]);
words!(
    link_words,
    [
        "ki", "ka", "ke", "ko", "mein", "کی", "کا", "کے", "کو", "میں"
    ]
);
words!(
    write_words,
    ["likho", "likh", "darj", "dalo", "لکھو", "درج"]
);
// The closing words of a sentence: they are no value of a box.
words!(
    command_words,
    [
        "kar", "karo", "kardo", "kr", "do", "dein", "den", "likho", "likh", "rakho", "rakh",
        "karein", "kijiye", "hai", "hain", "tak", "کرو", "کر", "دو", "کریں", "دیں", "لکھو", "رکھو",
        "ہے", "تک"
    ]
);
words!(amount_words, ["raqam", "rakam", "amount", "رقم"]);
words!(rate_words, ["rate", "bhao", "ریٹ", "بھاؤ"]);
words!(qty_words, ["tadad", "qty", "quantity", "تعداد"]);
words!(weight_words, ["wazan", "weight", "وزن"]);
words!(date_words, ["tarikh", "tareekh", "date", "تاریخ"]);
words!(name_words, ["naam", "name", "نام"]);
words!(market_words, ["market", "mandi", "مارکیٹ", "منڈی"]);
words!(season_words, ["season", "mausam", "سیزن", "موسم"]);
words!(note_words, ["note", "نوٹ"]);
words!(reason_words, ["wajah", "wajh", "reason", "وجہ"]);
words!(
    cost_words,
    ["kiraya", "kiraye", "mazdoori", "mazduri", "کرایہ", "مزدوری"]
);
words!(sell_words, ["bechne", "beechne", "bechny", "sell", "بیچنے"]);
words!(today_words, ["aaj", "today", "آج"]);
words!(yesterday_words, ["kal", "yesterday", "کل"]);
words!(
    unit_words,
    [
        "lakh", "lac", "hazar", "hazaar", "crore", "karor", "rupay", "rupaye", "rs", "لاکھ", "ہزار",
        "کروڑ", "روپے"
    ]
);
// Words of the sentence that name no garden, trip or item.
words!(
    sentence_words,
    [
        "wo", "woh", "jo", "usko", "isko", "uski", "iski", "uska", "iska", "karni", "karna", "thi",
        "tha", "hui", "hua", "gayi", "gaya", "sirf", "bas", "ho", "hoga", "chahiye", "ghalat",
        "galat", "khatam", "se", "ko", "غلط", "وہ", "جو", "تھی", "تھا", "ختم"
    ]
);

// ---- what the words ask ------------------------------------------------------------------------

/// Which record the words mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Header,
    Installment,
    Cost,
    Sale,
    Arrival,
    Purchase,
    /// A day to sell with no garden or trip said: a مال آیا or a خریداری.
    Goods,
}

/// A clear edit of a garden or trip record.
#[derive(Debug, Clone)]
struct Ask {
    kind: Kind,
    /// `Some(true)` a garden, `Some(false)` a market trip, `None` either.
    garden: Option<bool>,
    /// Words that may name the garden, the trip, the item or the reason.
    names: Vec<String>,
    /// The entry's number (of a header: the garden's or the trip's).
    number: Option<i64>,
    /// The garden's or the trip's number ("safar 2").
    venture_number: Option<i64>,
    day: Option<Day>,
    /// A number the entry has now ("5000 wali").
    old: Option<i64>,
    said: Said,
    /// A new day to sell or end of the season, with its box.
    new_date: Option<(&'static str, Day)>,
    /// Only "ki jagah" or "nahi" points at a saved entry: an open new card takes such words first.
    weak: bool,
    /// "aakhri qist": only the newest of the entries the other words fit.
    last: bool,
    /// Plain reasons said in the words ("spray", "truck"): they pick among the costs of a garden or
    /// a trip, when they fit any.
    reasons: Vec<String>,
}

type Token = (String, String);

/// Urdu and Arabic digits as 0-9.
fn western(text: &str) -> String {
    text.chars()
        .map(|c| {
            let value = match c {
                '\u{06F0}'..='\u{06F9}' => u32::from(c).checked_sub(0x06F0),
                '\u{0660}'..='\u{0669}' => u32::from(c).checked_sub(0x0660),
                _ => None,
            };
            value.and_then(|v| char::from_digit(v, 10)).unwrap_or(c)
        })
        .collect()
}

fn has(toks: &[Token], set: &HashSet<String>) -> bool {
    toks.iter().any(|(_, k)| set.contains(k))
}

fn is(toks: &[Token], at: usize, set: &HashSet<String>) -> bool {
    toks.get(at).is_some_and(|(_, k)| set.contains(k))
}

/// "12-12" or "12-12-2026".
fn date_in(raw: &str) -> Option<Day> {
    let parts: Vec<&str> = raw.split(['-', '/']).collect();
    if !(2..=3).contains(&parts.len())
        || !parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 4 && p.bytes().all(|b| b.is_ascii_digit()))
        || parts.first().is_some_and(|p| p.len() > 2)
    {
        return None;
    }
    let day = parts.first()?.parse().ok()?;
    let month = parts.get(1)?.parse().ok()?;
    let year = match parts.get(2) {
        Some(year) => {
            let year: i32 = year.parse().ok()?;
            Some(if year < 100 {
                year.checked_add(2000)?
            } else {
                year
            })
        }
        None => None,
    };
    Some(Day::On { day, month, year })
}

fn is_number_word(toks: &[Token], at: usize) -> bool {
    toks.get(at).is_some_and(|(raw, _)| {
        raw.chars().any(|c| c.is_ascii_digit())
            && !hear::is_phone(raw)
            && !hear::is_code(raw)
            && date_in(raw).is_none()
    })
}

/// The number that starts at `at` with its unit words, and where it ends.
fn number_at(toks: &[Token], at: usize) -> Option<(i64, usize)> {
    if !is_number_word(toks, at) {
        return None;
    }
    let mut end = at.saturating_add(1);
    while is(toks, end, unit_words())
        || (is_number_word(toks, end) && is(toks, end.saturating_add(1), unit_words()))
    {
        end = end.saturating_add(1);
    }
    let text = toks
        .iter()
        .take(end)
        .skip(at)
        .map(|(raw, _)| raw.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let mut found = figures::question_numbers(&text)
        .into_iter()
        .filter(|n| matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount));
    let first = found.next()?;
    found.next().is_none().then_some((first.number, end))
}

/// Marks the words from `from` up to `to` as read.
fn mark(used: &mut [bool], from: usize, to: usize) {
    for slot in used.iter_mut().take(to).skip(from) {
        *slot = true;
    }
}

/// The words after a label ("naam X kar do"), without the closing command. They are marked used.
fn value_after(toks: &[Token], used: &mut [bool], set: &HashSet<String>) -> Option<String> {
    let label = toks.iter().position(|(_, k)| set.contains(k))?;
    let mut from = label.saturating_add(1);
    while is(toks, from, link_words()) {
        from = from.saturating_add(1);
    }
    let mut to = toks.len();
    while to > from
        && (is(toks, to.saturating_sub(1), command_words())
            || is(toks, to.saturating_sub(1), edit_words()))
    {
        to = to.saturating_sub(1);
    }
    if to <= from {
        return None;
    }
    mark(used, label, to);
    Some(
        toks.iter()
            .take(to)
            .skip(from)
            .map(|(raw, _)| raw.as_str())
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// True when the words point at something already saved.
fn points_at_saved(toks: &[Token]) -> (bool, bool) {
    let entry_noun = |i: usize| {
        [
            qist_words(),
            expense_words(),
            purchase_words(),
            sale_words(),
            arrival_words(),
            entry_words(),
        ]
        .into_iter()
        .any(|set| is(toks, i, set))
    };
    let venture_noun = |i: usize| is(toks, i, garden_words()) || is(toks, i, trip_words());
    let any_label = |i: usize| {
        [
            amount_words(),
            rate_words(),
            qty_words(),
            weight_words(),
            date_words(),
            reason_words(),
            cost_words(),
        ]
        .into_iter()
        .any(|set| is(toks, i, set))
    };
    let header_label = |i: usize| {
        [
            rent_words(),
            name_words(),
            market_words(),
            season_words(),
            note_words(),
            date_words(),
        ]
        .into_iter()
        .any(|set| is(toks, i, set))
    };
    let labelled = (1..toks.len()).any(|i| {
        if !is(toks, i.saturating_sub(1), possessive_words()) {
            return false;
        }
        let noun = i.saturating_sub(2);
        // "shahpur ka theka": the rent of the one named before it.
        is(toks, i, rent_words())
            || (i >= 2 && entry_noun(noun) && any_label(i))
            || (i >= 2 && venture_noun(noun) && header_label(i))
    });
    // "5000 wali qist": the wali stands before the entry it picks. "shahpur wale bagh ki qist" and
    // "bagh wala maal" say which garden, and "lahore wali dukan" which shop: none picks an entry.
    let wali = toks.iter().enumerate().any(|(i, (_, k))| {
        wali_words().contains(k)
            && !venture_noun(i.saturating_add(1))
            && !is(toks, i.saturating_add(1), shop_words())
            && !i.checked_sub(1).is_some_and(venture_noun)
            // "lahore wale ko becha": the buyer is named, no saved entry is. A number before the
            // wali ("5000 wale ko ...") still picks one.
            && !(is(toks, i.saturating_add(1), ko_words())
                && !i
                    .checked_sub(1)
                    .and_then(|b| toks.get(b))
                    .is_some_and(|(raw, _)| raw.chars().any(|c| c.is_ascii_digit())))
            && (i.saturating_add(1)..toks.len()).any(entry_noun)
    }) && !has(toks, write_words());
    let numbers = toks
        .iter()
        .any(|(raw, _)| raw.chars().any(|c| c.is_ascii_digit()));
    let sell = has(toks, sell_words()) && has(toks, date_words()) && numbers;
    let rent = has(toks, rent_words()) && numbers && has(toks, command_words());
    // "spray kharche ko 13000 karo", "aakhri qist 110000 kar do": the entry is named by its noun
    // and "ko", or by "last", and the number is the new value.
    let set_to = has(toks, set_words())
        && numbers
        && (has(toks, last_words())
            || (0..toks.len()).any(|i| entry_noun(i) && is(toks, i.saturating_add(1), ko_words())));
    let strong = has(toks, edit_words())
        || has(toks, number_words())
        || labelled
        || wali
        || sell
        || rent
        || set_to;
    let weak = !strong && numbers && has(toks, instead_words());
    (strong, weak)
}

/// The edit the words ask of a garden or trip record, or `None` when they ask for none. A question, a
/// cancel, a new entry and the words of another kind of entry are never one.
fn read(text: &str) -> Option<Ask> {
    if text.contains('?') || text.contains('؟') {
        return None;
    }
    let toks: Vec<Token> = hear::tokens(&western(text))
        .into_iter()
        .map(|t| (t.raw, t.key))
        .collect();
    // "season khatam" is the end of a season, not a cancel.
    let cancels = toks.iter().enumerate().any(|(i, (_, k))| {
        cancel_words().contains(k)
            && !i
                .checked_sub(1)
                .is_some_and(|b| is(&toks, b, season_words()))
    });
    if cancels
        || has(&toks, ask_words())
        || has(&toks, new_words())
        || has(&toks, other_entry_words())
    {
        return None;
    }
    let (garden_noun, trip_noun) = (has(&toks, garden_words()), has(&toks, trip_words()));
    let (qist, rent, purchase) = (
        has(&toks, qist_words()),
        has(&toks, rent_words()),
        has(&toks, purchase_words()),
    );
    let sell = has(&toks, sell_words()) && has(&toks, date_words());
    if !(garden_noun || trip_noun || qist || rent || purchase || sell) {
        return None;
    }
    let (strong, weak) = points_at_saved(&toks);
    if !(strong || weak) {
        return None;
    }
    let garden = match (garden_noun || qist || rent, trip_noun || purchase) {
        (true, true) => return None,
        (true, false) => Some(true),
        (false, true) => Some(false),
        (false, false) => None,
    };
    let arrival = has(&toks, arrival_words());
    let sale = has(&toks, sale_words());
    let split = has(&toks, other_words()) && has(&toks, shop_words());
    let cost = has(&toks, expense_words());
    let kind = if purchase {
        Kind::Purchase
    } else if qist {
        Kind::Installment
    } else if sell {
        match garden {
            Some(true) => Kind::Arrival,
            Some(false) => Kind::Purchase,
            None => Kind::Goods,
        }
    } else if garden == Some(true) && arrival && !sale && !cost {
        Kind::Arrival
    } else if sale || split {
        Kind::Sale
    } else if cost {
        Kind::Cost
    } else {
        Kind::Header
    };
    Some(values(&toks, kind, garden, weak))
}

/// The numbers, the days and the new values of the words.
fn values(toks: &[Token], kind: Kind, garden: Option<bool>, weak: bool) -> Ask {
    let mut used = vec![false; toks.len()];
    let mut said = Said::default();
    let mut day = None;
    let goods = matches!(kind, Kind::Arrival | Kind::Purchase | Kind::Goods);
    let sell = goods && has(toks, sell_words());
    let season = kind == Kind::Header && has(toks, season_words());
    let all = toks
        .iter()
        .map(|(raw, _)| raw.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let changes_date = !sell && !season && hear::says_date_change(&all);
    let mut new_date: Option<Day> = None;
    for (i, (raw, k)) in toks.iter().enumerate() {
        if today_words().contains(k) {
            if sell {
                new_date = Some(Day::Today);
            } else {
                day = Some(Day::Today);
            }
        } else if yesterday_words().contains(k) && !sell {
            day = Some(Day::Yesterday);
        } else if let Some(found) = date_in(raw) {
            if sell || season {
                new_date = Some(found);
            } else if !changes_date {
                day = Some(found);
            }
            mark(&mut used, i, i.saturating_add(1));
        }
    }
    // The entry's number: "number 3", "3 number", "qist 3 ki raqam". A number after باغ or سفر is
    // that garden's or trip's: entry numbers run across all of them, so it is never an entry's.
    let mut number = None;
    let mut venture_number = None;
    let venture_noun = |at: usize| is(toks, at, garden_words()) || is(toks, at, trip_words());
    for i in 0..toks.len() {
        let Some((value, end)) = number_at(toks, i) else {
            continue;
        };
        if end != i.saturating_add(1) {
            continue;
        }
        // "qist 5000 ki jagah 6000": 5000 is the amount it has now, never its number.
        let replaced = is(toks, end, instead_words())
            || (is(toks, end, link_words()) && is(toks, end.saturating_add(1), instead_words()));
        let before = i.checked_sub(1);
        let by_word =
            before.is_some_and(|b| is(toks, b, number_words())) || is(toks, end, number_words());
        let of_venture = !replaced
            && before.is_some_and(|b| {
                (venture_noun(b) && (is(toks, end, link_words()) || end == toks.len()))
                    || (is(toks, b, number_words()) && b.checked_sub(1).is_some_and(venture_noun))
            });
        if of_venture && venture_number.is_none() {
            venture_number = Some(value);
            mark(&mut used, i, end);
            continue;
        }
        let after_noun = !replaced
            && before.is_some_and(|b| is(toks, b, qist_words()) || is(toks, b, purchase_words()))
            && is(toks, end, link_words())
            && (end..toks.len()).any(|j| is_number_word(toks, j) || is(toks, j, amount_words()));
        if number.is_none() && (by_word || after_noun) {
            number = Some(value);
            mark(&mut used, i, end);
        }
    }
    // The amount it has now: "5000 wali", "5000 ki jagah", "5000 nahi".
    let mut old = None;
    let mut i = 0_usize;
    while i < toks.len() {
        let Some((value, end)) = number_at(toks, i) else {
            i = i.saturating_add(1);
            continue;
        };
        // "80 peti wali": the pack word stands between.
        let end = if is(toks, end, pack_words()) {
            end.saturating_add(1)
        } else {
            end
        };
        let replaced = is(toks, end, wali_words())
            || is(toks, end, instead_words())
            || (is(toks, end, link_words()) && is(toks, end.saturating_add(1), instead_words()));
        if replaced && old.is_none() && !used.get(i).copied().unwrap_or(false) {
            old = Some(value);
            mark(&mut used, i, end);
        }
        i = end;
    }
    // The words after a label.
    if kind == Kind::Header {
        if let Some(name) = value_after(toks, &mut used, name_words()) {
            let key = if engine::has_urdu(&name) {
                "name_ur"
            } else {
                "name_en"
            };
            said.boxes.push((key, name));
        }
        if garden != Some(true)
            && let Some(market) = value_after(toks, &mut used, market_words())
        {
            said.boxes.push(("market", market));
        }
        if let Some(note) = value_after(toks, &mut used, note_words()) {
            said.boxes.push(("note", note));
        }
    }
    if let Some(reason) = value_after(toks, &mut used, reason_words()) {
        said.boxes.push(("reason", reason));
    }
    let rest = toks
        .iter()
        .enumerate()
        .filter(|(i, _)| !used.get(*i).copied().unwrap_or(false))
        .map(|(_, (raw, _))| raw.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let action = match (kind, garden) {
        (Kind::Header, Some(false)) => DraftAction::TripNew,
        (Kind::Header, _) => DraftAction::GardenNew,
        (Kind::Installment, _) => DraftAction::GardenInstallment,
        (Kind::Cost, Some(false)) => DraftAction::TripCost,
        (Kind::Cost, _) => DraftAction::GardenCost,
        (Kind::Sale, Some(false)) => DraftAction::TripOtherSale,
        (Kind::Sale, _) => DraftAction::GardenOtherSale,
        (Kind::Arrival, _) => DraftAction::GardenArrival,
        (Kind::Purchase | Kind::Goods, _) => DraftAction::TripPurchase,
    };
    let parsed = hear::parse_ventures(&rest, action, &|_| None);
    let one_money = match parsed.money.as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    };
    match kind {
        Kind::Installment | Kind::Cost => said.value = one_money,
        Kind::Sale => {
            said.value = one_money;
            if let Some(qty) = parsed.qty {
                said.boxes.push(("qty", qty));
            }
        }
        Kind::Header => {
            if has(toks, rent_words())
                && let Some(rent) = parsed.rent.or(one_money)
            {
                said.boxes.push(("rent", rent));
            }
        }
        Kind::Arrival | Kind::Purchase | Kind::Goods => {
            goods_values(toks, &used, kind, &parsed, &mut said);
        }
    }
    said.date_change = changes_date;
    let names = parsed
        .names
        .into_iter()
        .filter(|word| {
            let k = hear::key(word);
            ![
                edit_words(),
                wali_words(),
                instead_words(),
                number_words(),
                amount_words(),
                rate_words(),
                qty_words(),
                weight_words(),
                date_words(),
                name_words(),
                market_words(),
                season_words(),
                note_words(),
                reason_words(),
                cost_words(),
                sell_words(),
                today_words(),
                yesterday_words(),
                command_words(),
                sentence_words(),
                entry_words(),
                expense_words(),
                unit_words(),
                set_words(),
                ko_words(),
                last_words(),
            ]
            .into_iter()
            .any(|set| set.contains(&k))
        })
        .collect();
    Ask {
        kind,
        garden,
        names,
        number,
        venture_number,
        day,
        old,
        said,
        new_date: new_date.map(|day| (if sell { "sell_date" } else { "season_end" }, day)),
        weak,
        last: has(toks, last_words()),
        reasons: toks
            .iter()
            .filter(|(raw, _)| hear::is_reason_noun(raw))
            .map(|(raw, _)| raw.clone())
            .collect(),
    }
}

/// The number right before or right after "دوسری دکان" (a pack word may stand between). Two
/// different ones are no number.
fn beside_other_shop(toks: &[Token], used: &[bool], skip: Option<usize>) -> Option<String> {
    let at = (0..toks.len()).find(|i| is(toks, *i, other_words()))?;
    let free = |i: usize| !used.get(i).copied().unwrap_or(false) && Some(i) != skip;
    let between = |i: usize| is(toks, i, pack_words()) || is(toks, i, link_words());
    let mut back = at;
    while back > 0 && between(back.saturating_sub(1)) {
        back = back.saturating_sub(1);
    }
    let before = back
        .checked_sub(1)
        .filter(|i| free(*i))
        .and_then(|i| number_at(toks, i))
        .map(|(n, _)| n);
    let mut forward = at.saturating_add(1);
    while is(toks, forward, shop_words()) || between(forward) {
        forward = forward.saturating_add(1);
    }
    let after = Some(forward)
        .filter(|i| free(*i))
        .and_then(|i| number_at(toks, i))
        .map(|(n, _)| n);
    match (before, after) {
        (Some(a), Some(b)) => (a == b).then(|| a.to_string()),
        (one, other) => one.or(other).map(|n| n.to_string()),
    }
}

/// The numbers of a مال آیا or a خریداری edit, each by its word. With "دوسری دکان" the quantity is
/// the other shop's part. Words that give two lines give no number.
fn goods_values(
    toks: &[Token],
    used: &[bool],
    kind: Kind,
    parsed: &hear::VentureWords,
    said: &mut Said,
) {
    if parsed.lines.len() > 1 {
        return;
    }
    let line = parsed.lines.first();
    let split = has(toks, other_words()) && has(toks, shop_words());
    // The place and the digits of the number after "tadad".
    let total = (0..toks.len()).find_map(|i| {
        if !is(toks, i, qty_words()) {
            return None;
        }
        let mut at = i.saturating_add(1);
        while is(toks, at, link_words()) {
            at = at.saturating_add(1);
        }
        number_at(toks, at).map(|(n, _)| (at, n.to_string()))
    });
    if split {
        // The other shop's part is only the number beside "دوسری دکان"; "tadad" is the whole.
        let skip = total.as_ref().map(|(at, _)| *at);
        if let Some(other) = beside_other_shop(toks, used, skip) {
            said.boxes.push(("l1_other_qty", other));
        }
        if let Some((_, total)) = total {
            said.boxes.push(("l1_qty", total));
        }
    } else {
        let counted = line.and_then(|l| l.qty.clone());
        // Two different counts are asked, never picked.
        let qty = match (total, counted) {
            (Some((_, total)), Some(counted)) => (total == counted).then_some(total),
            (Some((_, total)), None) => Some(total),
            (None, counted) => counted,
        };
        if let Some(qty) = qty {
            said.boxes.push(("l1_qty", qty));
        }
    }
    let Some(line) = line else {
        return;
    };
    if let Some(weight) = &line.weight {
        said.boxes.push(("l1_weight", weight.clone()));
    }
    if kind == Kind::Arrival {
        return;
    }
    for (key, value) in [
        ("l1_rate", &line.rate),
        ("l1_freight", &line.freight),
        ("l1_labour", &line.labour),
    ] {
        if let Some(value) = value {
            said.boxes.push((key, value.clone()));
        }
    }
}

// ---- the saved records -------------------------------------------------------------------------

/// A saved record the words may mean.
#[derive(Debug, Clone)]
struct Candidate {
    entry: DraftEntryRef,
    /// The words that may pick it: its item, its reason, the other shop.
    words: Vec<String>,
    /// The numbers "5000 wali" may mean.
    numbers: Vec<i64>,
    /// Why the screen would refuse its edit.
    lock: Option<FieldError>,
    /// Its day to sell can still change.
    sell_date: bool,
    /// Its our shop / other shop split can still change.
    split: bool,
}

/// True when the words change more than the day to sell and the split, which have their own
/// commands.
fn needs_full_edit(said: &Said) -> bool {
    said.value.is_some()
        || said
            .boxes
            .iter()
            .any(|(k, _)| !matches!(*k, "sell_date" | "l1_other_qty" | "l1_shop_name"))
}

impl Candidate {
    /// True when the screen would take what the words ask to change.
    fn can_take(&self, said: &Said) -> bool {
        let date = said.boxes.iter().any(|(k, _)| *k == "sell_date");
        let split = said
            .boxes
            .iter()
            .any(|(k, _)| matches!(*k, "l1_other_qty" | "l1_shop_name"));
        if needs_full_edit(said) {
            self.lock.is_none()
        } else if date || split {
            (!date || self.sell_date) && (!split || self.split)
        } else {
            self.lock.is_none() || self.sell_date || self.split
        }
    }
}

fn rupees(amount: Paisa) -> String {
    amount.rupees().to_string()
}

/// A money box that may be empty: 0 stays empty, never "0".
fn rupees_or_empty(amount: Paisa) -> String {
    if amount == Paisa::ZERO {
        String::new()
    } else {
        rupees(amount)
    }
}

fn words_of(texts: &[&str]) -> Vec<String> {
    texts.iter().flat_map(|t| engine::name_words(t)).collect()
}

fn reference(
    key: String,
    action: DraftAction,
    id: i64,
    number: i64,
    date: &str,
    name: (&str, &str, Option<&str>),
    amount: Option<Paisa>,
) -> DraftEntryRef {
    DraftEntryRef {
        key,
        action,
        id,
        number: Some(number),
        date: Some(date.to_owned()),
        name: Some(engine::answer_name(name.0, name.1, name.2)),
        amount: amount.map(rupees),
    }
}

/// Every history row of a garden.
fn garden_history(run: &Run<'_>, garden: i64) -> Result<Vec<GardenHistoryRow>, ServiceError> {
    let mut rows = Vec::new();
    let mut offset = 0_u32;
    loop {
        let detail = gardens::get(
            &run.snap,
            &GardenGetInput {
                id: garden,
                history_offset: offset,
                history_limit: PAGE,
            },
        )?;
        let got = detail.history.len();
        rows.extend(detail.history);
        offset = offset.saturating_add(PAGE);
        if got == 0 || i64::from(offset) >= detail.history_count {
            return Ok(rows);
        }
    }
}

/// Every cost and sale entry of a trip.
fn trip_entries(run: &Run<'_>, trip: i64) -> Result<Vec<TripEntryRow>, ServiceError> {
    let mut rows = Vec::new();
    let mut offset = 0_u32;
    loop {
        let detail = trips::get(
            &run.snap,
            &TripGetInput {
                id: trip,
                entries_offset: offset,
                entries_limit: PAGE,
            },
        )?;
        let got = detail.entries.len();
        rows.extend(detail.entries);
        offset = offset.saturating_add(PAGE);
        if got == 0 || i64::from(offset) >= detail.entries_count {
            return Ok(rows);
        }
    }
}

fn garden_row(run: &Run<'_>, id: i64) -> Result<GardenRow, ServiceError> {
    Ok(gardens::get(
        &run.snap,
        &GardenGetInput {
            id,
            history_offset: 0,
            history_limit: 1,
        },
    )?
    .row)
}

fn trip_row(run: &Run<'_>, id: i64) -> Result<TripRow, ServiceError> {
    Ok(trips::get(
        &run.snap,
        &TripGetInput {
            id,
            entries_offset: 0,
            entries_limit: 1,
        },
    )?
    .row)
}

fn history_kind(kind: Kind) -> Option<(GardenHistoryKind, DraftAction)> {
    Some(match kind {
        Kind::Installment => (
            GardenHistoryKind::Installment,
            DraftAction::GardenInstallment,
        ),
        Kind::Cost => (GardenHistoryKind::Cost, DraftAction::GardenCost),
        Kind::Sale => (GardenHistoryKind::OtherSale, DraftAction::GardenOtherSale),
        _ => return None,
    })
}

fn header_candidate(
    run: &Run<'_>,
    garden: bool,
    venture: &Venture,
    said: &Said,
) -> Result<Candidate, ServiceError> {
    let name = (
        venture.name_ur.as_str(),
        venture.name_en.as_str(),
        Some(venture.code.as_str()),
    );
    let (entry, numbers) = if garden {
        let row = garden_row(run, venture.id)?;
        let entry = reference(
            format!("gh{}", venture.id),
            DraftAction::GardenNew,
            venture.id,
            venture.number,
            &venture.date,
            name,
            Some(row.rent_paisa),
        );
        (entry, vec![row.rent_paisa.rupees()])
    } else {
        let entry = reference(
            format!("th{}", venture.id),
            DraftAction::TripNew,
            venture.id,
            venture.number,
            &venture.date,
            name,
            None,
        );
        (entry, Vec::new())
    };
    // A closed garden is reopened before its rent changes (PRD FR-12.51).
    let rent = said.boxes.iter().any(|(k, _)| *k == "rent");
    let lock = (garden && rent && !venture.open)
        .then(|| FieldError::new(ErrorCode::ErrGardenClosed, "rent"));
    Ok(Candidate {
        entry,
        words: Vec::new(),
        numbers,
        lock,
        sell_date: false,
        split: false,
    })
}

fn arrival_candidates(
    run: &Run<'_>,
    garden: i64,
    out: &mut Vec<Candidate>,
) -> Result<(), ServiceError> {
    let mut offset = 0_u32;
    loop {
        let list = gardens::arrivals::list(
            &run.snap,
            &ArrivalsListInput {
                garden_id: Some(garden),
                offset,
                limit: PAGE,
                show_finished: true,
                ..ArrivalsListInput::default()
            },
        )?;
        let got = list.rows.len();
        for row in list.rows {
            if row.status != ArrivalStatus::Saved {
                continue;
            }
            let item = (row.item.name_ur.as_str(), row.item.name_en.as_str());
            out.push(Candidate {
                entry: reference(
                    format!("ga{}", row.id),
                    DraftAction::GardenArrival,
                    row.id,
                    row.number,
                    &row.entry_date,
                    (item.0, item.1, None),
                    None,
                ),
                words: words_of(&[item.0, item.1, row.shop_name.as_deref().unwrap_or_default()]),
                numbers: vec![row.qty],
                lock: edit::lock_of(&row.flags, ErrorCode::ErrArrivalCancelled),
                sell_date: row.can_change_sell_date,
                split: row.can_change_split,
            });
        }
        offset = offset.saturating_add(PAGE);
        if got == 0 || i64::from(offset) >= list.total_count {
            return Ok(());
        }
    }
}

fn purchase_candidates(
    run: &Run<'_>,
    trip: i64,
    out: &mut Vec<Candidate>,
) -> Result<(), ServiceError> {
    let mut offset = 0_u32;
    loop {
        let list = purchases::list(
            &run.snap,
            &PurchasesListInput {
                trip_id: Some(trip),
                offset,
                limit: PAGE,
                show_finished: true,
                ..PurchasesListInput::default()
            },
        )?;
        let got = list.rows.len();
        for row in list.rows {
            if row.status != PurchaseStatus::Saved {
                continue;
            }
            let item = (row.item.name_ur.as_str(), row.item.name_en.as_str());
            out.push(Candidate {
                entry: reference(
                    format!("tp{}", row.id),
                    DraftAction::TripPurchase,
                    row.id,
                    row.number,
                    &row.entry_date,
                    (item.0, item.1, None),
                    Some(row.value_paisa),
                ),
                words: words_of(&[item.0, item.1, row.shop_name.as_deref().unwrap_or_default()]),
                numbers: vec![row.value_paisa.rupees(), row.rate_paisa.rupees(), row.qty],
                lock: edit::lock_of(&row.flags, ErrorCode::ErrPurchaseCancelled),
                sell_date: row.can_change_sell_date,
                split: row.can_change_split,
            });
        }
        offset = offset.saturating_add(PAGE);
        if got == 0 || offset >= list.total_count {
            return Ok(());
        }
    }
}

/// The records of one garden or trip that are of the kind asked.
fn records_of(
    run: &Run<'_>,
    garden: bool,
    venture: &Venture,
    ask: &Ask,
    out: &mut Vec<Candidate>,
) -> Result<(), ServiceError> {
    let name = (
        venture.name_ur.as_str(),
        venture.name_en.as_str(),
        Some(venture.code.as_str()),
    );
    match ask.kind {
        Kind::Header => out.push(header_candidate(run, garden, venture, &ask.said)?),
        Kind::Arrival if garden => arrival_candidates(run, venture.id, out)?,
        Kind::Purchase if !garden => purchase_candidates(run, venture.id, out)?,
        Kind::Goods if garden => arrival_candidates(run, venture.id, out)?,
        Kind::Goods => purchase_candidates(run, venture.id, out)?,
        Kind::Installment | Kind::Cost | Kind::Sale if garden => {
            let Some((wanted, action)) = history_kind(ask.kind) else {
                return Ok(());
            };
            for row in garden_history(run, venture.id)? {
                let (Some(id), Some(number)) = (row.entry_id, row.number) else {
                    continue;
                };
                if row.kind != wanted || row.cancelled {
                    continue;
                }
                out.push(Candidate {
                    entry: reference(
                        format!("ge{}-{id}", venture.id),
                        action,
                        id,
                        number,
                        &row.entry_date,
                        name,
                        Some(row.amount_paisa),
                    ),
                    words: words_of(&[
                        row.reason.as_deref().unwrap_or_default(),
                        row.shop_name.as_deref().unwrap_or_default(),
                    ]),
                    numbers: vec![row.amount_paisa.rupees()],
                    lock: edit::lock_of(&row.flags, ErrorCode::ErrGardenEntryCancelled),
                    sell_date: false,
                    split: false,
                });
            }
        }
        Kind::Cost | Kind::Sale => {
            let (wanted, action) = if ask.kind == Kind::Cost {
                (TripEntryKind::Cost, DraftAction::TripCost)
            } else {
                (TripEntryKind::OtherSale, DraftAction::TripOtherSale)
            };
            for row in trip_entries(run, venture.id)? {
                if row.kind != wanted || row.cancelled {
                    continue;
                }
                out.push(Candidate {
                    entry: reference(
                        format!("te{}-{}", venture.id, row.id),
                        action,
                        row.id,
                        row.number,
                        &row.entry_date,
                        name,
                        Some(row.amount_paisa),
                    ),
                    words: words_of(&[
                        row.reason.as_deref().unwrap_or_default(),
                        row.shop_name.as_deref().unwrap_or_default(),
                    ]),
                    numbers: vec![row.amount_paisa.rupees()],
                    lock: edit::lock_of(&row.flags, ErrorCode::ErrTripEntryCancelled),
                    sell_date: false,
                    split: false,
                });
            }
        }
        _ => {}
    }
    Ok(())
}

/// `YYYY-MM-DD` of a day the words gave.
fn iso_of(run: &Run<'_>, day: Day) -> Option<String> {
    match day {
        Day::Today => Some(run.today_iso.clone()),
        Day::Yesterday => run.today.previous_day().map(|d| d.to_iso()),
        Day::On { day, month, year } => {
            let year = match year {
                Some(year) => year,
                None => run.today_iso.get(..4)?.parse().ok()?,
            };
            BusinessDate::parse_iso(&format!("{year:04}-{month:02}-{day:02}")).map(|d| d.to_iso())
        }
    }
}

/// The saved records the words mean. A name that fits no garden, trip, item or reason finds nothing:
/// never someone else's (rule W8). With no name only the open gardens and trips are looked at.
fn candidates(run: &Run<'_>, ask: &Ask) -> Result<Vec<Candidate>, ServiceError> {
    let sides: &[bool] = match ask.garden {
        Some(true) => &[true],
        Some(false) => &[false],
        None => &[true, false],
    };
    let mut lists: Vec<(bool, Vec<Venture>)> = Vec::new();
    for &garden in sides {
        lists.push((garden, phase_c::ventures(run, garden, None)?));
    }
    let named: HashSet<String> = lists
        .iter()
        .flat_map(|(_, all)| phase_c::split_names(all, &ask.names).0)
        .collect();
    let rest: Vec<String> = ask
        .names
        .iter()
        .flat_map(|n| engine::name_words(n))
        .filter(|w| !named.contains(w))
        .collect();
    let mut found: Vec<Candidate> = Vec::new();
    for (garden, all) in &lists {
        for venture in all {
            let called = named.iter().all(|w| phase_c::names_it(venture, w));
            let wanted = match ask.venture_number {
                // "safar 2" is that trip and no other.
                Some(number) => venture.number == number && called,
                None if named.is_empty() => {
                    venture.open || (ask.kind == Kind::Header && ask.number == Some(venture.number))
                }
                None => called,
            };
            if wanted {
                records_of(run, *garden, venture, ask, &mut found)?;
            }
        }
    }
    let day = match ask.day {
        Some(day) => match iso_of(run, day) {
            Some(iso) => Some(iso),
            None => return Ok(Vec::new()),
        },
        None => None,
    };
    found.retain(|c| {
        rest.iter()
            .all(|w| c.words.iter().any(|own| own.starts_with(w.as_str())))
            && ask.number.is_none_or(|n| c.entry.number == Some(n))
            && day
                .as_ref()
                .is_none_or(|d| c.entry.date.as_ref() == Some(d))
            && ask.old.is_none_or(|old| c.numbers.contains(&old))
    });
    found.sort_by(|a, b| {
        b.entry
            .date
            .cmp(&a.entry.date)
            .then(b.entry.id.cmp(&a.entry.id))
    });
    let mut kept_all = false;
    // "spray kharche": a reason said in Roman letters picks the costs kept in Urdu. When none fits,
    // all stay and the Owner is asked which.
    if !ask.reasons.is_empty() {
        let narrowed: Vec<Candidate> = found
            .iter()
            .filter(|c| {
                ask.reasons
                    .iter()
                    .all(|word| fits_reason(run, &c.words, word))
            })
            .cloned()
            .collect();
        if narrowed.is_empty() {
            // No cost has the reason: "the newest" is no pick among all of them, the Owner chooses.
            kept_all = true;
        } else {
            found = narrowed;
        }
    }
    if ask.last && !kept_all {
        found.truncate(1);
    }
    Ok(found)
}

/// True when one of the words starts with the typed word, or with its Urdu spelling.
fn fits_reason(run: &Run<'_>, own: &[String], typed: &str) -> bool {
    let typed = engine::name_words(typed);
    typed.iter().all(|word| {
        own.iter().any(|o| o.starts_with(word.as_str()))
            || translit::suggest(&run.snap, word, Direction::ToUrdu)
                .unwrap_or_default()
                .iter()
                .any(|s| {
                    let urdu = text::search_ur(&s.text);
                    !urdu.is_empty() && own.iter().any(|o| o.starts_with(urdu.as_str()))
                })
    })
}

// ---- loading a saved record --------------------------------------------------------------------

/// The keys of an action that a rule picks, worked out once.
fn keys_where(
    cell: &'static OnceLock<Vec<&'static str>>,
    action: DraftAction,
    drop: impl Fn(&str) -> bool,
) -> &'static [&'static str] {
    cell.get_or_init(|| {
        keys::fields_of(action)
            .iter()
            .map(|spec| spec.key)
            .filter(|key| drop(key))
            .collect()
    })
}

/// The number in a key like `p3_source` or `l2_item`.
fn row_number(key: &str, prefix: char) -> Option<usize> {
    key.strip_prefix(prefix)?.split_once('_')?.0.parse().ok()
}

/// The partner rows after the `used` ones.
const PARTNER_ROWS: [&str; 20] = [
    "p1_partner",
    "p1_source",
    "p2_partner",
    "p2_source",
    "p3_partner",
    "p3_source",
    "p4_partner",
    "p4_source",
    "p5_partner",
    "p5_source",
    "p6_partner",
    "p6_source",
    "p7_partner",
    "p7_source",
    "p8_partner",
    "p8_source",
    "p9_partner",
    "p9_source",
    "p10_partner",
    "p10_source",
];

fn unused_rows(used: usize) -> &'static [&'static str] {
    PARTNER_ROWS
        .get(used.saturating_mul(2)..)
        .unwrap_or_default()
}

fn purchase_dropped(used: usize) -> &'static [&'static str] {
    static CELLS: [OnceLock<Vec<&'static str>>; 11] = [const { OnceLock::new() }; 11];
    let used = used.min(10);
    let Some(cell) = CELLS.get(used) else {
        return &[];
    };
    keys_where(cell, DraftAction::TripPurchase, |key| {
        row_number(key, 'l').is_some_and(|n| n > 1)
            || row_number(key, 'p').is_some_and(|n| n > used)
    })
}

/// What stays on the card of a خریداری or مال آیا whose goods moved on: where they are from, the day
/// to sell and the split.
fn partial_dropped(action: DraftAction) -> &'static [&'static str] {
    static ARRIVAL: OnceLock<Vec<&'static str>> = OnceLock::new();
    static PURCHASE: OnceLock<Vec<&'static str>> = OnceLock::new();
    let cell = if action == DraftAction::GardenArrival {
        &ARRIVAL
    } else {
        &PURCHASE
    };
    keys_where(cell, action, |key| {
        !matches!(
            key,
            "garden" | "trip" | "sell_date" | "l1_other_qty" | "l1_shop_name"
        )
    })
}

fn arrival_dropped() -> &'static [&'static str] {
    static CELL: OnceLock<Vec<&'static str>> = OnceLock::new();
    keys_where(&CELL, DraftAction::GardenArrival, |key| {
        row_number(key, 'l').is_some_and(|n| n > 1)
    })
}

/// A header edit never changes the shares or pays money.
fn header_dropped(action: DraftAction) -> &'static [&'static str] {
    static GARDEN: OnceLock<Vec<&'static str>> = OnceLock::new();
    static TRIP: OnceLock<Vec<&'static str>> = OnceLock::new();
    let cell = if action == DraftAction::GardenNew {
        &GARDEN
    } else {
        &TRIP
    };
    keys_where(cell, action, |key| {
        matches!(key, "shares" | "paid_now") || row_number(key, 'p').is_some()
    })
}

fn push(saved: &mut Vec<(String, String)>, key: &str, text: impl Into<String>) {
    saved.push((key.to_owned(), text.into()));
}

fn push_parts(saved: &mut Vec<(String, String)>, parts: &[EntryPart]) {
    for (n, part) in (1_usize..).zip(parts) {
        push(
            saved,
            &format!("p{n}_partner"),
            format!("s{}", part.partner.id),
        );
        let source = match part.source {
            MoneySource::Shop => "shop",
            MoneySource::Pocket => "pocket",
        };
        push(saved, &format!("p{n}_source"), source);
    }
}

fn ready(
    entry: &DraftEntryRef,
    entity: &'static str,
    version: i64,
    needs_reopen: bool,
    saved: Vec<(String, String)>,
    dropped: &'static [&'static str],
) -> Loading {
    Loading::Ready(Box::new(Loaded {
        entry: entry.clone(),
        entity,
        version,
        needs_reopen,
        boxes: saved,
        dropped,
    }))
}

fn not_found() -> Loading {
    Loading::Refused(FieldError::new(ErrorCode::ErrNotFound, "id"))
}

/// The two ids of a key like `ge3-14`: the garden or trip, and the entry.
fn pair(key: &str, prefix: &str) -> Option<(i64, i64)> {
    let (venture, entry) = key.strip_prefix(prefix)?.split_once('-')?;
    Some((venture.parse().ok()?, entry.parse().ok()?))
}

fn load_garden_header(
    run: &Run<'_>,
    entry: &DraftEntryRef,
    said: &Said,
) -> Result<Loading, ServiceError> {
    let row = garden_row(run, entry.id)?;
    // A closed garden is reopened before its rent changes (PRD FR-12.51).
    if row.status != VentureStatus::Open && said.boxes.iter().any(|(k, _)| *k == "rent") {
        return Ok(Loading::Refused(FieldError::new(
            ErrorCode::ErrGardenClosed,
            "rent",
        )));
    }
    if row.items.len() > 5 {
        return Ok(Loading::Refused(edit::not_allowed("open_on_screen")));
    }
    let mut saved = Vec::new();
    push(&mut saved, "name_ur", row.name_ur.clone());
    push(&mut saved, "name_en", row.name_en.clone());
    push(&mut saved, "rent", rupees(row.rent_paisa));
    push(&mut saved, "date", row.entry_date.clone());
    push(
        &mut saved,
        "season_end",
        row.season_end_date.clone().unwrap_or_default(),
    );
    push(&mut saved, "note", row.note.clone().unwrap_or_default());
    for (n, item) in (1_usize..).zip(&row.items) {
        push(&mut saved, &format!("item{n}"), format!("i{}", item.id));
    }
    Ok(ready(
        entry,
        "garden",
        row.version,
        false,
        saved,
        header_dropped(DraftAction::GardenNew),
    ))
}

fn load_trip_header(run: &Run<'_>, entry: &DraftEntryRef) -> Result<Loading, ServiceError> {
    let row = trip_row(run, entry.id)?;
    let mut saved = Vec::new();
    push(&mut saved, "market", row.market.clone().unwrap_or_default());
    push(&mut saved, "date", row.entry_date.clone());
    push(&mut saved, "note", row.note.clone().unwrap_or_default());
    Ok(ready(
        entry,
        "trip",
        row.version,
        false,
        saved,
        header_dropped(DraftAction::TripNew),
    ))
}

fn load_garden_entry(
    run: &Run<'_>,
    entry: &DraftEntryRef,
    garden: i64,
) -> Result<Loading, ServiceError> {
    let Some(row) = garden_history(run, garden)?
        .into_iter()
        .find(|r| r.entry_id == Some(entry.id))
    else {
        return Ok(not_found());
    };
    if let Some(error) = edit::lock_of(&row.flags, ErrorCode::ErrGardenEntryCancelled) {
        return Ok(Loading::Refused(error));
    }
    let Some(version) = row.version else {
        return Ok(not_found());
    };
    let mut saved = Vec::new();
    push(&mut saved, "garden", format!("g{garden}"));
    push(&mut saved, "amount", rupees(row.amount_paisa));
    push(&mut saved, "date", row.entry_date.clone());
    let dropped: &'static [&'static str] = if entry.action == DraftAction::GardenOtherSale {
        if let Some(arrival) = row.arrival_id {
            push(&mut saved, "arrival", format!("v{arrival}"));
        }
        push(
            &mut saved,
            "qty",
            row.qty.map(|q| q.to_string()).unwrap_or_default(),
        );
        push(
            &mut saved,
            "shop",
            row.shop_name.clone().unwrap_or_default(),
        );
        push(&mut saved, "note", row.note.clone().unwrap_or_default());
        &[]
    } else {
        push(&mut saved, "reason", row.reason.clone().unwrap_or_default());
        push_parts(&mut saved, &row.parts);
        unused_rows(row.parts.len())
    };
    Ok(ready(
        entry,
        "garden_entry",
        version,
        row.flags.needs_reopen,
        saved,
        dropped,
    ))
}

fn load_trip_entry(
    run: &Run<'_>,
    entry: &DraftEntryRef,
    trip: i64,
) -> Result<Loading, ServiceError> {
    let Some(row) = trip_entries(run, trip)?
        .into_iter()
        .find(|r| r.id == entry.id)
    else {
        return Ok(not_found());
    };
    if let Some(error) = edit::lock_of(&row.flags, ErrorCode::ErrTripEntryCancelled) {
        return Ok(Loading::Refused(error));
    }
    let mut saved = Vec::new();
    push(&mut saved, "trip", format!("r{trip}"));
    push(&mut saved, "amount", rupees(row.amount_paisa));
    push(&mut saved, "date", row.entry_date.clone());
    let (entity, dropped): (&'static str, &'static [&'static str]) =
        if entry.action == DraftAction::TripOtherSale {
            if let Some(purchase) = row.purchase_id {
                push(&mut saved, "purchase", format!("u{purchase}"));
            }
            push(
                &mut saved,
                "qty",
                row.qty.map(|q| q.to_string()).unwrap_or_default(),
            );
            push(
                &mut saved,
                "shop",
                row.shop_name.clone().unwrap_or_default(),
            );
            // The trip's rows carry no note: the screen keeps the saved one.
            ("trip_other_sale", &["note"])
        } else {
            push(&mut saved, "reason", row.reason.clone().unwrap_or_default());
            push_parts(&mut saved, &row.parts);
            ("trip_cost", unused_rows(row.parts.len()))
        };
    Ok(ready(
        entry,
        entity,
        row.version,
        row.flags.needs_reopen,
        saved,
        dropped,
    ))
}

/// The boxes a مال آیا and a خریداری share.
#[allow(clippy::too_many_arguments)]
fn goods_boxes(
    saved: &mut Vec<(String, String)>,
    item: i64,
    packing: i64,
    qty: i64,
    weight_grams: Option<i64>,
    date: &str,
    sell_date: &str,
    other_qty: i64,
    shop: Option<&str>,
) {
    push(saved, "l1_item", format!("i{item}"));
    push(saved, "l1_packing", format!("p{packing}"));
    push(saved, "l1_qty", qty.to_string());
    push(
        saved,
        "l1_weight",
        weight_grams.and_then(format_kg).unwrap_or_default(),
    );
    push(saved, "date", date);
    push(saved, "sell_date", sell_date);
    if other_qty > 0 {
        push(saved, "l1_other_qty", other_qty.to_string());
    }
    push(saved, "l1_shop_name", shop.unwrap_or_default());
}

fn load_arrival(
    run: &Run<'_>,
    entry: &DraftEntryRef,
    said: &Said,
) -> Result<Loading, ServiceError> {
    let row: ArrivalRow = gardens::arrivals::get(&run.snap, &ArrivalGetInput { id: entry.id })?;
    let lock = edit::lock_of(&row.flags, ErrorCode::ErrArrivalCancelled);
    let partly = (row.can_change_sell_date || row.can_change_split) && !needs_full_edit(said);
    let dropped = match lock {
        None => arrival_dropped(),
        Some(_) if partly => partial_dropped(DraftAction::GardenArrival),
        Some(error) => return Ok(Loading::Refused(error)),
    };
    let mut saved = Vec::new();
    push(&mut saved, "garden", format!("g{}", row.garden.id));
    goods_boxes(
        &mut saved,
        row.item.id,
        row.packing.id,
        row.qty,
        row.weight_grams,
        &row.entry_date,
        &row.sell_date,
        row.qty_other,
        row.shop_name.as_deref(),
    );
    Ok(ready(
        entry,
        "garden_arrival",
        row.version,
        row.flags.needs_reopen,
        saved,
        dropped,
    ))
}

fn load_purchase(
    run: &Run<'_>,
    entry: &DraftEntryRef,
    said: &Said,
) -> Result<Loading, ServiceError> {
    let row: PurchaseRow = purchases::get(&run.snap, &PurchaseGetInput { id: entry.id })?;
    let lock = edit::lock_of(&row.flags, ErrorCode::ErrPurchaseCancelled);
    let partly = (row.can_change_sell_date || row.can_change_split) && !needs_full_edit(said);
    let dropped = match lock {
        None => purchase_dropped(row.parts.len()),
        Some(_) if partly => partial_dropped(DraftAction::TripPurchase),
        Some(error) => return Ok(Loading::Refused(error)),
    };
    let mut saved = Vec::new();
    push(&mut saved, "trip", format!("r{}", row.trip.id));
    goods_boxes(
        &mut saved,
        row.item.id,
        row.packing.id,
        row.qty,
        row.weight_grams,
        &row.entry_date,
        &row.sell_date,
        row.qty_other,
        row.shop_name.as_deref(),
    );
    push(&mut saved, "l1_rate", rupees(row.rate_paisa));
    push(&mut saved, "l1_freight", rupees_or_empty(row.freight_paisa));
    push(&mut saved, "l1_labour", rupees_or_empty(row.labour_paisa));
    push(
        &mut saved,
        "l1_other_cost",
        rupees_or_empty(row.other_cost_paisa),
    );
    push_parts(&mut saved, &row.parts);
    Ok(ready(
        entry,
        "purchase",
        row.version,
        row.flags.needs_reopen,
        saved,
        dropped,
    ))
}

// ---- the hooks of the edit engine --------------------------------------------------------------

/// The garden and trip actions that can be edited here.
pub(super) fn handles(action: DraftAction) -> bool {
    matches!(
        action,
        DraftAction::GardenNew
            | DraftAction::GardenInstallment
            | DraftAction::GardenCost
            | DraftAction::GardenOtherSale
            | DraftAction::GardenArrival
            | DraftAction::TripNew
            | DraftAction::TripPurchase
            | DraftAction::TripCost
            | DraftAction::TripOtherSale
    )
}

/// A saved garden or trip record read into its boxes. `said` is what the Owner asked to change,
/// because a record may open for its day to sell and be refused for its rate.
///
/// # Errors
/// A database error of a read.
pub(super) fn load(
    run: &Run<'_>,
    entry: &DraftEntryRef,
    said: &Said,
) -> Result<Loading, ServiceError> {
    match entry.action {
        DraftAction::GardenNew => load_garden_header(run, entry, said),
        DraftAction::TripNew => load_trip_header(run, entry),
        DraftAction::GardenArrival => load_arrival(run, entry, said),
        DraftAction::TripPurchase => load_purchase(run, entry, said),
        _ => {
            if let Some((garden, _)) = pair(&entry.key, "ge") {
                load_garden_entry(run, entry, garden)
            } else if let Some((trip, _)) = pair(&entry.key, "te") {
                load_trip_entry(run, entry, trip)
            } else {
                Ok(not_found())
            }
        }
    }
}

/// The edit the words ask for, when they mean a garden or trip record. `None` leaves the words to the
/// other paths.
///
/// # Errors
/// A database error of a read, or the draft row cannot be written.
pub(super) fn try_open(
    run: &Run<'_>,
    conversation_id: &str,
    text: &str,
) -> Result<Option<Finished>, ServiceError> {
    let Some(mut ask) = read(text) else {
        return Ok(None);
    };
    if ask.weak
        && run
            .d
            .runtime
            .card_of_conversation(conversation_id)
            .is_some_and(|card| card.mode == DraftMode::New)
    {
        return Ok(None);
    }
    if let Some((key, day)) = ask.new_date
        && let Some(iso) = iso_of(run, day)
    {
        ask.said.boxes.push((key, iso));
    }
    let found = candidates(run, &ask)?;
    let Some(first) = found.first() else {
        return Ok(Some(edit::no_such_entry()));
    };
    let able: Vec<&Candidate> = found.iter().filter(|c| c.can_take(&ask.said)).collect();
    let finished = match able.as_slice() {
        [] => {
            let error = first
                .lock
                .clone()
                .unwrap_or_else(|| edit::not_allowed("goods_moved"));
            edit::refused(error, Some(first.entry.clone()))
        }
        [one] => edit::open_entry(run, conversation_id, &one.entry, &ask.said)?,
        many => {
            let entries = many
                .iter()
                .take(MAX_MATCHES)
                .map(|c| c.entry.clone())
                .collect();
            edit::which_one(run, conversation_id, entries, &ask.said)?
        }
    };
    Ok(Some(finished))
}

/// True when the words change a day that may change: the day to sell, or the end of a season.
pub(super) fn changes_another_date(text: &str) -> bool {
    read(text).is_some_and(|ask| ask.new_date.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Live gate BK-T03: "lahore wale ko becha" names the buyer, it points at no saved entry.
    #[test]
    fn a_buyer_named_with_wale_ko_is_a_new_sale_not_an_edit() {
        assert!(read("safar ka 20 peti malta 30000 mein lahore wale ko becha").is_none());
        // A number before the wali still picks a saved entry.
        assert!(read("safar ki 80 peti wali khareedari ki tadad 70 kar do").is_some());
    }

    fn asked(text: &str) -> Ask {
        read(text).unwrap_or_else(|| panic!("{text} is an edit"))
    }

    fn boxed(ask: &Ask, key: &str) -> Option<String> {
        ask.said
            .boxes
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
    }

    #[test]
    fn a_new_entry_a_question_and_a_cancel_are_no_edit() {
        for text in [
            "shahpur bagh ki qist 5000",
            "bagh ka kharcha 3000 spray",
            "safar ka kharcha 4000 truck",
            "safar ka kiraya 4000",
            "safar mein khareedari 80 peti malta 1200 rate",
            "safar mein malta ka rate 1200, 80 peti",
            "naya bagh shahpur theka 50000 banao",
            "bagh ka theka kitna hai",
            "qist cancel karo",
            "bagh ali ki wasooli 14 ki raqam 9000",
            "bagh wala kharcha 3500 likho",
            "bijli wala kharcha 3500",
        ] {
            assert!(read(text).is_none(), "{text}");
        }
    }

    #[test]
    fn the_old_number_the_entry_number_and_the_new_value_are_told_apart() {
        let ask = asked("shahpur bagh ki qist 5000 ki jagah 6000 kar do");
        assert_eq!(ask.kind, Kind::Installment);
        assert_eq!(
            (ask.old, ask.said.value.as_deref()),
            (Some(5000), Some("6000"))
        );
        assert_eq!(ask.names, ["shahpur"]);

        let ask = asked("qist number 3 ki raqam 6000 kar do");
        assert_eq!(
            (ask.number, ask.said.value.as_deref()),
            (Some(3), Some("6000"))
        );

        let ask = asked("bagh ka theka 45 lakh kar do");
        assert_eq!(ask.kind, Kind::Header);
        assert_eq!(boxed(&ask, "rent").as_deref(), Some("4500000"));

        let ask = asked("khareedari ka rate 1250 kar do");
        assert_eq!(ask.kind, Kind::Purchase);
        assert_eq!(boxed(&ask, "l1_rate").as_deref(), Some("1250"));

        let ask = asked("khareedari mein dosri dukan 20 peti kar do edit");
        assert_eq!(boxed(&ask, "l1_other_qty").as_deref(), Some("20"));
        assert_eq!(boxed(&ask, "l1_qty"), None);

        let ask = asked("safar ki khareedari ki bechne ki tarikh 15-10 kar do");
        assert_eq!(ask.new_date.map(|(k, _)| k), Some("sell_date"));
        assert!(!ask.said.date_change);

        let ask = asked("qist ki tarikh 9-10 kar do");
        assert!(ask.said.date_change);

        let ask = asked("safar ki khareedari ki tadad 70 kar do, 20 dosri dukan mein");
        assert_eq!(boxed(&ask, "l1_qty").as_deref(), Some("70"));
        assert_eq!(boxed(&ask, "l1_other_qty").as_deref(), Some("20"));

        let ask = asked("safar ki 80 peti wali khareedari ki tadad 70 kar do");
        assert_eq!(ask.old, Some(80));
        assert_eq!(boxed(&ask, "l1_qty").as_deref(), Some("70"));

        for text in [
            "safar 2 ka kharcha 500 ki jagah 600 kar do",
            "safar 2 ki khareedari ka rate 1100 kar do",
            "safar number 2 ka kharcha 500 ki jagah 600 kar do",
        ] {
            let ask = asked(text);
            assert_eq!((ask.venture_number, ask.number), (Some(2), None), "{text}");
        }

        // Two new numbers are no value (rule W7).
        let ask = asked("qist edit karo 6000 7000");
        assert_eq!(ask.said.value, None);
    }
}
