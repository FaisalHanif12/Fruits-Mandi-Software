//! The words of the requests of باغات and مارکیٹ سفر (PRD FR-7.94, plan 113 T5, Sections 13.4 and
//! 13.5): which card they ask for, and what they say. No model call.
//!
//! A number is only one the Owner typed (rule W7), and it goes to the box the word beside it names:
//! "80 peti" is a quantity, "1200 rate" a rate, "kiraya 4000" a freight, "pehli qist 30000" the
//! first installment of a new garden. A rate is never taken from an unlabelled number.
//!
//! Example: `hear("shahpur bagh ki qist 5000")` asks for a garden installment; `parse` of the same
//! words gives the name word `shahpur` and the money `5000`.

use std::collections::HashSet;

use mandi_services::domain::figures::{self, NumberUnit};

use super::super::state::CardState;
use super::super::{DraftMode, FieldSource};
use super::{
    DraftAction, Intent, Request, Token, account_nouns, advance_words, any, capital_words,
    command_words, expense_words, filler_words, has_digit, is_date_like, is_ordinal, is_phone,
    joins_hundreds, key, number_end, parts_of, payment_words, receipt_words, set, tokens,
    unit_words,
};

macro_rules! venture_words {
    ($name:ident, [$($w:expr),* $(,)?]) => {
        fn $name() -> &'static HashSet<String> {
            static CELL: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
            CELL.get_or_init(|| set(&[$($w),*]))
        }
    };
}

venture_words!(
    garden_nouns,
    ["bagh", "baagh", "baghat", "garden", "باغ", "باغات"]
);
venture_words!(trip_nouns, ["safar", "trip", "سفر"]);
// "aadha aadha": half and half, the shares of two partners (PRD FR-12.29).
venture_words!(
    half_words,
    ["aadha", "adha", "aadhe", "adhe", "half", "آدھا", "آدھے"]
);
venture_words!(qist_words, ["qist", "kist", "qisat", "installment", "قسط"]);
venture_words!(new_words, ["naya", "nayi", "new", "نیا", "نئی"]);
venture_words!(make_words, ["banao", "bana", "banain", "بنائیں", "بناؤ"]);
venture_words!(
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
venture_words!(dukan_words, ["dukan", "dukaan", "shop", "دکان"]);
venture_words!(
    sale_words,
    [
        "becha",
        "beche",
        "bechi",
        "bech",
        "bika",
        "biki",
        "bike",
        "farokht",
        "sale",
        "sold",
        "بیچا",
        "بیچی",
        "بیچے",
        "بکا",
        "بکی",
        "فروخت"
    ]
);
venture_words!(
    arrival_words,
    [
        "aaya", "aya", "aayi", "ayi", "aaye", "aye", "aamad", "amad", "arrival", "arrived", "آیا",
        "آئی", "آئے", "آمد"
    ]
);
venture_words!(
    goods_words,
    ["maal", "mal", "saman", "goods", "مال", "سامان"]
);
venture_words!(close_words, ["band", "close", "بند"]);
venture_words!(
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
        "bought",
        "خرید",
        "خریدا",
        "خریدی",
        "خریداری"
    ]
);
venture_words!(
    spoil_words,
    [
        "kharab", "zaya", "zaaya", "writeoff", "off", "write", "spoiled", "ضائع", "خراب"
    ]
);
venture_words!(
    rent_words,
    ["theka", "thaika", "thekka", "rent", "ٹھیکہ", "ٹھیکا"]
);
venture_words!(
    rate_words,
    ["rate", "ret", "bhao", "ریٹ", "بھاؤ", "@", "at"]
);
// "usi rate", "pichle rate": the rate said before.
venture_words!(
    same_words,
    [
        "usi",
        "usee",
        "wahi",
        "wohi",
        "vohi",
        "pichle",
        "pichla",
        "pichli",
        "purane",
        "purana",
        "same",
        "اسی",
        "وہی",
        "پچھلے",
        "پچھلا",
        "پرانے",
        "پرانا"
    ]
);
venture_words!(wala_words, ["wala", "wale", "wali", "والا", "والے", "والی"]);
// "kiraya alag", "mazdoori samet": the cost is apart or in the price, not a number beside it.
venture_words!(
    apart_words,
    [
        "alag", "alg", "samet", "shamil", "sath", "saath", "extra", "included", "الگ", "سمیت",
        "شامل", "ساتھ"
    ]
);
// Money that came to the firm.
venture_words!(
    came_words,
    [
        "mili", "mila", "milay", "aayi", "aai", "ayi", "aaya", "aya", "aaye", "wasool", "ملی",
        "ملا", "ملے", "آئی", "آیا", "آئے", "وصول"
    ]
);
// Words that stand between a man's name and his "ne" or "se".
venture_words!(
    title_words,
    [
        "ji",
        "jee",
        "sahab",
        "sahib",
        "saab",
        "saheb",
        "bhai",
        "chaudhry",
        "chaudhary",
        "chacha",
        "haji",
        "malik",
        "wala",
        "wale",
        "صاحب",
        "بھائی",
        "جی",
        "چوہدری",
        "حاجی",
        "ملک",
        "والا",
        "والے"
    ]
);
venture_words!(
    freight_words,
    ["kiraya", "kiraye", "freight", "کرایہ", "کرائے"]
);
venture_words!(
    labour_words,
    [
        "mazdoori",
        "mazduri",
        "mazdori",
        "labour",
        "labor",
        "مزدوری"
    ]
);
venture_words!(
    weight_words,
    ["kg", "kilo", "kilogram", "wazan", "weight", "وزن", "کلو"]
);
// Words that stand between a freight word and its number, or after it, and say only how it is
// counted ("kiraya fi peti 150", "freight of 150 for each box", "kiraya aadha 1500 ka").
venture_words!(
    link_words,
    ["of", "for", "a", "an", "the", "per", "each", "box", "boxes"]
);
// An expense said beside a sale ("5 peti kharcha 1200", "5 peti 1200 laga"): its number is no total.
venture_words!(
    spent_words,
    [
        "kharcha", "kharche", "kharch", "laga", "lagay", "lagaya", "lagi", "lagya", "خرچ", "خرچہ",
        "لگا", "لگے", "لگی"
    ]
);
// "5 peti 1200 hua": a number right beside it is not a sale total ("6000 mein farokht hua" is).
venture_words!(
    happened_words,
    ["hua", "hoa", "hue", "hui", "ہوا", "ہوئی", "ہوئے"]
);
// A vehicle the freight is counted in ("kiraya 2 trolley 1500"). Not "truck": that is a cost reason.
venture_words!(
    vehicle_words,
    [
        "trolley",
        "trolly",
        "trali",
        "tempo",
        "gari",
        "gaari",
        "gadi",
        "gaadi",
        "rehra",
        "loader",
        "ٹرالی",
        "ٹیمپو",
        "گاڑی",
        "ریڑھا",
        "لوڈر"
    ]
);
venture_words!(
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
        "tokri",
        "tokra",
        "theli",
        "thela",
        "dabba",
        "bag",
        "bags",
        "پیٹی",
        "پیٹیاں",
        "نگ",
        "کریٹ",
        "بوری",
        "ٹوکری",
        "تھیلا",
        "تھیلی",
        "ڈبہ"
    ]
);
venture_words!(percent_words, ["percent", "fisad", "feesad", "فیصد", "%"]);
// "1200 per peti", "750 ki peti": the price of one pack.
venture_words!(
    per_words,
    [
        "per", "ki", "ka", "ke", "fi", "each", "فی", "کی", "کا", "کے"
    ]
);
venture_words!(
    currency_words,
    [
        "rupay",
        "rupee",
        "rupees",
        "rupaye",
        "rs",
        "pkr",
        "روپے",
        "روپیہ"
    ]
);
// A number beside one of these counts days, months, workers or land: it is never money.
venture_words!(
    not_money_words,
    [
        "saal",
        "sal",
        "year",
        "years",
        "mahina",
        "mahine",
        "maheene",
        "month",
        "months",
        "din",
        "days",
        "tarikh",
        "tareekh",
        "tarik",
        "baje",
        "killa",
        "killay",
        "kille",
        "acre",
        "ekar",
        "kanal",
        "marla",
        "mazdoor",
        "mazdur",
        "admi",
        "aadmi",
        "bande",
        "سال",
        "مہینہ",
        "مہینے",
        "ماہ",
        "دن",
        "تاریخ",
        "بجے",
        "کلہ",
        "کلے",
        "قلعہ",
        "ایکڑ",
        "کنال",
        "مرلہ",
        "مزدور",
        "مزدوروں",
        "آدمی",
        "بندے"
    ]
);
venture_words!(date_words, ["tarikh", "tareekh", "tarik", "تاریخ"]);
venture_words!(
    given_words,
    [
        "de", "diye", "diya", "dia", "ada", "دے", "دیے", "دیا", "ادا"
    ]
);
venture_words!(genitive_words, ["ka", "ki", "ke", "کا", "کی", "کے"]);
venture_words!(
    ordinal_words,
    [
        "pehli",
        "pehla",
        "pahli",
        "dusri",
        "doosri",
        "teesri",
        "tisri",
        "agli",
        "akhri",
        "aakhri",
        "پہلی",
        "دوسری",
        "تیسری",
        "اگلی",
        "آخری"
    ]
);
venture_words!(pocket_words, ["jeb", "jaib", "jaeb", "pocket", "جیب"]);
venture_words!(default_words, ["aam", "default", "normal", "firm", "عام"]);
venture_words!(custom_words, ["apne", "custom", "اپنے"]);
venture_words!(label_words, ["wajah", "wajh", "reason", "وجہ"]);
venture_words!(
    reason_words,
    [
        "spray",
        "sapray",
        "transport",
        "truck",
        "khana",
        "khaana",
        "khaad",
        "khad",
        "pani",
        "paani",
        "dawai",
        "dawa",
        "diesel",
        "petrol",
        "loading",
        "mazdoori",
        "mazduri",
        "labour",
        "kiraya",
        "سپرے",
        "ٹرک",
        "کھانا",
        "کھاد",
        "پانی",
        "دوا",
        "ڈیزل",
        "پیٹرول",
        "لوڈنگ",
        "مزدوری",
        "کرایہ"
    ]
);
venture_words!(
    extra_fillers,
    [
        "pehli",
        "pehla",
        "pahli",
        "dusri",
        "teesri",
        "tisri",
        "chothi",
        "agli",
        "akhri",
        "aakhri",
        "mahina",
        "mahine",
        "ho",
        "hogaya",
        "gaye",
        "gai",
        "de",
        "diye",
        "diya",
        "dia",
        "di",
        "kiya",
        "kia",
        "mandi",
        "market",
        "dena",
        "phir",
        "wapis",
        "پہلی",
        "تیسری",
        "اگلی",
        "آخری",
        "مہینے",
        "ہو",
        "گئے",
        "دے",
        "دیا",
        "دیے",
        "منڈی",
        "مارکیٹ",
        "کیا"
    ]
);
venture_words!(
    share_words,
    ["hisse", "hissay", "hissa", "share", "shares", "حصے", "حصہ"]
);

/// One line of a خریداری or of مال آیا, as the words give it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::draft) struct LineWords {
    /// The words that may name the item (and nothing else).
    pub names: Vec<String>,
    /// The pack word typed ("peti").
    pub packing: Option<String>,
    /// The quantity.
    pub qty: Option<String>,
    /// The rate, only a number labelled as one.
    pub rate: Option<String>,
    /// The weight.
    pub weight: Option<String>,
    /// The freight of the line.
    pub freight: Option<String>,
    /// The labour of the line.
    pub labour: Option<String>,
    /// True when the quantity is only a number before a name: one with a pack word takes its place.
    guessed_qty: bool,
    /// The boxes the words gave two different numbers for: they stay empty (rule W7).
    unclear: Vec<Label>,
}

impl LineWords {
    /// A line that so far has only the words of its item.
    #[must_use]
    pub(in crate::draft) fn named(names: Vec<String>) -> Self {
        Self {
            names,
            ..Self::default()
        }
    }

    fn has_numbers(&self) -> bool {
        self.qty.is_some()
            || self.rate.is_some()
            || self.weight.is_some()
            || !self.unclear.is_empty()
    }

    fn slot(&mut self, label: Label) -> Option<&mut Option<String>> {
        Some(match label {
            Label::Qty => &mut self.qty,
            Label::Rate => &mut self.rate,
            Label::Weight => &mut self.weight,
            Label::Freight => &mut self.freight,
            Label::Labour => &mut self.labour,
            _ => return None,
        })
    }

    /// A number with its word. A second, different one for the same box leaves the box empty.
    fn put(&mut self, label: Label, text: String) {
        if self.unclear.contains(&label) {
            return;
        }
        let replaces_guess = label == Label::Qty && std::mem::take(&mut self.guessed_qty);
        let Some(slot) = self.slot(label) else {
            return;
        };
        if replaces_guess || slot.is_none() {
            *slot = Some(text);
        } else if slot.as_ref() != Some(&text) {
            *slot = None;
            self.unclear.push(label);
        }
    }

    /// Takes the numbers of a part that names no item: they belong to this line.
    fn absorb(&mut self, part: LineWords) {
        let mut part = part;
        for label in [
            Label::Qty,
            Label::Rate,
            Label::Weight,
            Label::Freight,
            Label::Labour,
        ] {
            if let Some(text) = part.slot(label).and_then(Option::take) {
                self.put(label, text);
            }
        }
        if self.packing.is_none() {
            self.packing = part.packing.take();
        }
    }
}

/// What the words of a request say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::draft) struct VentureWords {
    /// The words that are no keyword, in order: the name of a garden or trip, an item, a market.
    pub names: Vec<String>,
    /// The money numbers that no word labels.
    pub money: Vec<String>,
    /// The rent of a new garden.
    pub rent: Option<String>,
    /// The first installment of a new garden.
    pub paid_now: Option<String>,
    /// The quantity of a sale or a write-off.
    pub qty: Option<String>,
    /// True when the words gave two different quantities: the card asks.
    qty_unclear: bool,
    /// The words of a reason.
    pub reason: Vec<String>,
    /// The lines of a خریداری or of مال آیا.
    pub lines: Vec<LineWords>,
    /// `default` or `custom` when the words say which shares.
    pub shares: Option<&'static str>,
    /// The names that stand right beside "باغ" or "سفر": "ملتان باغ" is the name of a garden.
    pub beside_noun: Vec<String>,
    /// The partners named with a share or a source: the record key, the share, the source.
    pub partners: Vec<PartnerWords>,
    /// True when the words say "aadha aadha" and name no two partners: half and half between the
    /// two partners of the firm, when it has only two.
    pub halves: bool,
}

impl VentureWords {
    fn say_qty(&mut self, text: String) {
        if self.qty_unclear {
            return;
        }
        if self.qty.as_ref().is_some_and(|old| *old != text) {
            self.qty = None;
            self.qty_unclear = true;
        } else {
            self.qty = Some(text);
        }
    }
}

/// One partner of the shares as the words give him.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::draft) struct PartnerWords {
    pub key: String,
    pub share: Option<String>,
    pub source: Option<&'static str>,
}

/// True when the text is only the words of a new garden or trip ("naya safar", "bagh banao"): it
/// is no name. The model sometimes puts such a phrase in the box of the name.
#[must_use]
pub(in crate::draft) fn is_only_venture_words(text: &str) -> bool {
    let words = words_of(text);
    !words.is_empty()
        && words.iter().all(|w| {
            garden_nouns().contains(&w.key)
                || trip_nouns().contains(&w.key)
                || new_words().contains(&w.key)
                || make_words().contains(&w.key)
                // "naya market safar": the market is no name of the trip, only the place.
                || matches!(w.key.as_str(), "market" | "mandi" | "مارکیٹ" | "منڈی")
        })
}

/// True when the words name a freight ("kiraya 1500").
#[must_use]
pub(in crate::draft) fn says_freight(text: &str) -> bool {
    words_of(text)
        .iter()
        .any(|w| freight_words().contains(&w.key))
}

venture_words!(
    price_words,
    [
        "per", "fi", "fee", "each", "har", "bhav", "bhaav", "bhaao", "bhau", "rait", "فی", "ہر",
        "نرخ", "بھاو"
    ]
);
venture_words!(hisab_words, ["hisab", "hisaab", "حساب"]);
venture_words!(se_words, ["se", "سے"]);
venture_words!(of_one_words, ["ki", "کی"]);
venture_words!(one_words, ["ek", "aik", "ایک"]);
venture_words!(
    unit_of_price_words,
    ["kilo", "kg", "darjan", "dozen", "کلو", "درجن"]
);

/// True when his words call the number at `at` the price of one: "rate 1800", "1800 rate pe",
/// "1800 fi peti", "1800 wala", "peti 1800 ki", "1800 ki ek peti", "120 rupay kilo".
fn is_priced(words: &[Word], at: usize, end: usize) -> bool {
    let next = next_word(words, end);
    // A rate word after the number is its own, unless a number follows it ("18000 rate 1800").
    let labelled_after = next.is_some_and(|i| {
        (is_label(rate_words(), words, Some(i)) || is_label(wala_words(), words, Some(i)))
            && next_word(words, i.saturating_add(1)).is_none_or(|n| number_at(words, n).is_none())
    });
    let pack_at = |i: Option<usize>| is_label(pack_words(), words, i);
    let of_one = next.is_some_and(|i| {
        is_label(of_one_words(), words, Some(i))
            && (pack_at(at.checked_sub(1))
                || next_word(words, i.saturating_add(1)).is_some_and(|one| {
                    is_label(one_words(), words, Some(one))
                        && pack_at(next_word(words, one.saturating_add(1)))
                }))
    });
    let by_unit = next.is_some_and(|i| {
        is_label(currency_words(), words, Some(i))
            && is_label(
                unit_of_price_words(),
                words,
                next_word(words, i.saturating_add(1)),
            )
    });
    rate_claims(words, at) || per_pack(words, at, end) || labelled_after || of_one || by_unit
}

/// True when his words call a number the price of one (see [`is_priced`]), or hold a rate word at
/// all: "rate", "bhao", "@", "per", "fi", "har", "ke hisab se".
fn says_a_price(words: &[Word]) -> bool {
    words.iter().enumerate().any(|(at, w)| {
        rate_words().contains(&w.key)
            || price_words().contains(&w.key)
            || price_words().contains(&w.raw)
            || w.raw.starts_with('@')
            || (hisab_words().contains(&w.key) && is_label(se_words(), words, at.checked_add(1)))
            || number_at(words, at).is_some_and(|(_, _, _, end)| is_priced(words, at, end))
    })
}

// "کل" is left out: it is also "yesterday" and "tomorrow".
venture_words!(total_words, ["total", "totel", "kul", "ٹوٹل"]);
venture_words!(raqam_words, ["raqam", "rakam", "رقم"]);

/// True when a total word stands right beside the number ("total 18000", "18000 total", "total
/// raqam 18000").
fn is_called_total(words: &[Word], at: usize, end: usize) -> bool {
    let total = |i: Option<usize>| is_label(total_words(), words, i);
    let before_at = before(words, at);
    total(before_at)
        || total(next_word(words, end))
        || (is_label(raqam_words(), words, before_at)
            && total(before_at.and_then(|i| before(words, i))))
}

// Freight and the total of a sale are filled only from a closed set of sure forms (PRD FR-7.81,
// plan 114 Section 19.1): every word beside the number is one the app knows there. Any other word
// ("fi", "per", "har", "peti ka", "trolley", "hisab") and the box is asked. A list of bad words
// would always miss one.

// Words that may stand beside a freight or a total and change nothing.
venture_words!(
    said_words,
    [
        "diay", "dya", "laga", "lagay", "lagaya", "lagi", "lagya", "hua", "hoa", "hue", "tha",
        "thi", "hai", "hain", "bhi", "hi", "aaj", "kal", "paid", "of", "is", "kharcha", "kharche",
        "kharch", "لگا", "لگے", "ہوا", "ہے", "تھا", "بھی", "آج", "کل", "خرچ", "خرچہ"
    ]
);
venture_words!(
    bought_words,
    [
        "kharide",
        "kharede",
        "liye",
        "liya",
        "li",
        "lia",
        "خریدے",
        "لیے",
        "لیا"
    ]
);
venture_words!(got_words, ["mile", "milee", "ملے"]);
venture_words!(
    on_words,
    [
        "pe", "par", "ko", "mein", "me", "main", "mai", "پہ", "پر", "کو", "میں"
    ]
);
venture_words!(for_words, ["mein", "me", "main", "mai", "ko", "میں", "کو"]);

// The last word of the rule (PRD FR-7.81, plan 114 Section 19.1): the app reads a freight or a total
// from his words alone only when it knows EVERY word of the message. A name, a price word, "150/peti",
// "@150", "yaar": the freight or the total is asked, and the model's value for it is not used. A
// list of bad words would always miss one; this list of good words can only cost one question.
venture_words!(
    sure_extra_words,
    [
        "mandi",
        "market",
        "do",
        "dena",
        "dein",
        "kar",
        "karo",
        "kiya",
        "diya",
        "diye",
        "di",
        "gaya",
        "gayi",
        "ho",
        "hui",
        "hue",
        "dijiye",
        "kijiye",
        "ka",
        "ki",
        "ke",
        "منڈی",
        "مارکیٹ",
        "دو",
        "دیا",
        "دی",
        "دیے",
        "کیا",
        "گیا",
        "کر",
        "کرو",
        "بیچ"
    ]
);
// "2 hazar", "15 sau": the word that finishes the number before it.
venture_words!(
    number_tail_words,
    ["sau", "hazar", "hazaar", "lakh", "lac", "سو", "ہزار", "لاکھ"]
);

/// True when the word is one a message read alone may hold.
fn sure_word(word: &str) -> bool {
    [
        freight_words(),
        currency_words(),
        sale_words(),
        purchase_words(),
        bought_words(),
        arrival_words(),
        garden_nouns(),
        trip_nouns(),
        goods_words(),
        wala_words(),
        genitive_words(),
        on_words(),
        said_words(),
        total_words(),
        new_words(),
        sure_extra_words(),
        // "dosri dukan mein": the place word of the other sale. A name of a shop is not known.
        other_words(),
        dukan_words(),
    ]
    .iter()
    .any(|set| set.contains(word))
}

/// The words of a message as he typed them, lower case. A comma, a dot or a bracket between words
/// is a break; one inside a number ("1,500") is not.
fn raw_tokens(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let digit = |at: Option<usize>| {
        at.and_then(|i| chars.get(i))
            .is_some_and(char::is_ascii_digit)
    };
    let mut spaced = String::new();
    for (at, c) in chars.iter().enumerate() {
        let inside =
            matches!(c, ',' | '.') && digit(at.checked_sub(1)) && digit(Some(at.saturating_add(1)));
        let breaks = matches!(
            c,
            ',' | '.' | ';' | ':' | '!' | '?' | '(' | ')' | '"' | '\'' | '،' | '؛' | '۔'
        );
        spaced.push(if c.is_whitespace() || (breaks && !inside) {
            ' '
        } else {
            *c
        });
    }
    spaced.split_whitespace().map(str::to_lowercase).collect()
}

/// A plain number: digits, with commas between groups and "/-" after it ("1500", "1,500", "1500/-").
fn is_plain_number(token: &str) -> bool {
    let body = token
        .strip_suffix("/-")
        .or_else(|| token.strip_suffix("-/"))
        .unwrap_or(token);
    body.chars().all(|c| c.is_ascii_digit() || c == ',')
        && body.starts_with(|c: char| c.is_ascii_digit())
        && body.ends_with(|c: char| c.is_ascii_digit())
        && !body.contains(",,")
}

/// True when the words are every one of a message the app reads alone. A pack word stands right
/// after its count ("30 peti"). "rate" stands right after its number, and that number comes right
/// after the item or the verb ("30 peti saib 900 rate", "seb liye 1500 rate"). The item is the one
/// name allowed: the word right after a count and a pack, with its rate after it. Any other name,
/// word or sign in the message and the app does not read it alone.
fn whole_known(text: &str, goods_named: bool) -> bool {
    let tokens = raw_tokens(text);
    let named = name_places(&tokens, goods_named);
    let token = |at: Option<usize>| at.and_then(|i| tokens.get(i)).map(String::as_str);
    let number = |at: Option<usize>| token(at).is_some_and(is_plain_number);
    let is_pack = |at: Option<usize>| token(at).is_some_and(|t| pack_words().contains(t));
    let mut item: Option<usize> = None;
    for (at, word) in tokens.iter().enumerate() {
        // A name the three templates of `name_places` allow.
        if named.contains(&at) {
            continue;
        }
        let (word, back, next) = (word.as_str(), at.checked_sub(1), at.checked_add(1));
        // "ka", "ki", "ke" join two known things: "safar ka maal", "1500 ka kiraya", "kiraye ke 1500".
        // At the end ("kiraya 150 ka") or before any other word they say something else.
        if genitive_words().contains(word) {
            let joins = token(next).is_some_and(|t| {
                is_plain_number(t)
                    || [
                        freight_words(),
                        sale_words(),
                        total_words(),
                        goods_words(),
                        currency_words(),
                        trip_nouns(),
                        garden_nouns(),
                        dukan_words(),
                        said_words(),
                    ]
                    .iter()
                    .any(|set| set.contains(t))
            });
            if joins {
                continue;
            }
            return false;
        }
        if is_plain_number(word) || sure_word(word) {
            continue;
        }
        if number_tail_words().contains(word) && number(back) {
            continue;
        }
        if pack_words().contains(word) {
            if number(back) {
                continue;
            }
            return false;
        }
        if matches!(word, "rate" | "ret" | "ریٹ") {
            let owner = back.and_then(|i| i.checked_sub(1));
            if number(back)
                && (token(owner)
                    .is_some_and(|t| bought_words().contains(t) || pack_words().contains(t))
                    || item == owner)
                && owner.is_some()
            {
                continue;
            }
            return false;
        }
        // The item: the one word after a count and a pack, with its rate after it.
        let mut rate = next;
        while token(rate).is_some_and(|t| bought_words().contains(t)) {
            rate = rate.and_then(|i| i.checked_add(1));
        }
        let rated = number(rate)
            && matches!(
                token(rate.and_then(|i| i.checked_add(1))),
                Some("rate" | "ret" | "ریٹ")
            );
        if item.is_none() && is_pack(back) && rated {
            item = Some(at);
            continue;
        }
        return false;
    }
    true
}

// The names a message may hold and still be read alone (the lead's rule, 17-12-2026). Each is one
// switch: if the review finds one wrong card through a template, that template goes out.
// OFF (the lead, 17-12-2026, after the review of the copy mr7): a name from "any letters-only word"
// let "dono safar ka kiraya 1500" and "harek dukan ka kiraya 1500" through. The next step takes the
// names from his books.
const NAME_BEFORE_SHOP: bool = false;
const NAME_BEFORE_VENTURE: bool = false;
// OFF for this round (the lead, 17-12-2026): a free word beside the number relies on a list of bad
// words. The next step puts the item names from his books here instead.
const NAME_OF_GOODS: bool = false;

// The words of a number ("do", "teen", "sau") and of "one" or a price that a name is never made of.
venture_words!(
    never_names,
    [
        "price",
        "daam",
        "dam",
        "qeemat",
        "keemat",
        "kimat",
        "single",
        "apiece",
        "unit",
        "sava",
        "sawa",
        "adha",
        "aadha",
        "dedh",
        "dhai",
        "paune",
        "only",
        "sirf",
        "do",
        "teen",
        "char",
        "chaar",
        "panch",
        "paanch",
        "chhe",
        "che",
        "saat",
        "aath",
        "nau",
        "das",
        "bees",
        "tees",
        "chalis",
        "pachas",
        "sau",
        "hazar",
        "hazaar",
        "lakh",
        "lac",
        "crore",
        "karor",
        "jora",
        "pair",
        "peti",
        "kilo",
        "kg",
        "قیمت",
        "دام",
        "کمیت",
        "آدھا",
        "ڈیڑھ",
        "ڈھائی",
        "پونے",
        "سوا",
        "دو",
        "تین",
        "چار",
        "پانچ",
        "چھ",
        "سات",
        "آٹھ",
        "نو",
        "دس",
        "بیس",
        "تیس",
        "چالیس",
        "پچاس",
        "سو",
        "ہزار",
        "لاکھ",
        "کروڑ"
    ]
);

/// A word that can be a name: letters only (Roman or Urdu), no digit, no sign, and none of the words
/// of a number, a price, a unit, "one", a link or a word of the money.
fn is_name_word(word: &str) -> bool {
    let letter = |c: char| {
        c.is_ascii_alphabetic()
            || c == '\''
            || (('\u{0600}'..='\u{06FF}').contains(&c)
                && !('\u{0660}'..='\u{066D}').contains(&c)
                && !('\u{06F0}'..='\u{06F9}').contains(&c)
                && !"\u{060C}\u{061B}\u{061F}\u{06D4}".contains(c))
    };
    word.chars().count() >= 2
        && word.chars().all(letter)
        && !sure_word(word)
        && ![
            price_words(),
            hisab_words(),
            se_words(),
            of_one_words(),
            one_words(),
            unit_of_price_words(),
            weight_words(),
            pack_words(),
            rate_words(),
            labour_words(),
            never_names(),
        ]
        .iter()
        .any(|set| set.contains(word))
}

/// The places of the words that are names the templates allow:
/// 1. one or two words before a shop ("lahore wali dukan", "lahore ki dukan pe", "lahore dukan");
/// 2. one or two words before a garden or a trip ("pump bagh", "pump wala bagh", "multan wale safar");
/// 3. (a sale only) one word of goods right after a count and a pack, with a number or a known word
///    after it ("10 peti malta 18000 mein becha").
///
/// A name never holds a digit, a number word or a price word, so no number hides in it.
fn name_places(tokens: &[String], goods_named: bool) -> HashSet<usize> {
    let mut places = HashSet::new();
    let token = |at: Option<usize>| at.and_then(|i| tokens.get(i)).map(String::as_str);
    for (at, word) in tokens.iter().enumerate() {
        let anchor = (NAME_BEFORE_SHOP && dukan_words().contains(word.as_str()))
            || (NAME_BEFORE_VENTURE
                && (garden_nouns().contains(word.as_str())
                    || trip_nouns().contains(word.as_str())));
        if anchor {
            let mut from = at;
            if token(from.checked_sub(1))
                .is_some_and(|t| wala_words().contains(t) || genitive_words().contains(t))
            {
                from = from.saturating_sub(1);
            }
            for back in 1..=2_usize {
                let Some(place) = from.checked_sub(back) else {
                    break;
                };
                if token(Some(place)).is_some_and(is_name_word) {
                    places.insert(place);
                } else {
                    break;
                }
            }
        }
        if goods_named
            && NAME_OF_GOODS
            && is_name_word(word)
            && at >= 2
            && token(at.checked_sub(1)).is_some_and(|t| pack_words().contains(t))
            && token(at.checked_sub(2)).is_some_and(is_plain_number)
            && token(at.checked_add(1)).is_some_and(|t| is_plain_number(t) || sure_word(t))
        {
            places.insert(at);
        }
    }
    places
}

/// A number of his words: where its words start and end, and what it is.
struct Span {
    at: usize,
    end: usize,
    value: String,
    unit: NumberUnit,
}

fn spans_of(words: &[Word]) -> Vec<Span> {
    let mut out = Vec::new();
    let mut at = 0_usize;
    while at < words.len() {
        match number_at(words, at) {
            Some((value, unit, _, end)) => {
                out.push(Span {
                    at,
                    end,
                    value,
                    unit,
                });
                at = end.max(at.saturating_add(1));
            }
            None => at = at.saturating_add(1),
        }
    }
    out
}

/// The word before `at` in the same part of the message, fillers and all.
fn left_of(words: &[Word], at: usize) -> Option<usize> {
    at.checked_sub(1)
        .filter(|i| words.get(*i).is_some_and(|w| !w.ends))
}

fn one_of(sets: &[&HashSet<String>], words: &[Word], at: Option<usize>) -> bool {
    sets.iter().any(|set| is_label(set, words, at))
}

/// A garden, a trip, the goods or a shop.
fn is_place(words: &[Word], at: Option<usize>) -> bool {
    one_of(
        &[garden_nouns(), trip_nouns(), goods_words(), dukan_words()],
        words,
        at,
    )
}

/// Bought, sold or came.
fn is_deed(words: &[Word], at: Option<usize>) -> bool {
    one_of(
        &[
            sale_words(),
            arrival_words(),
            purchase_words(),
            bought_words(),
        ],
        words,
        at,
    )
}

/// A word that is part of the talk of the money and changes nothing about it.
fn is_talk(words: &[Word], at: usize) -> bool {
    one_of(
        &[
            said_words(),
            given_words(),
            command_words(),
            currency_words(),
            genitive_words(),
            total_words(),
            freight_words(),
        ],
        words,
        Some(at),
    )
}

/// "30 peti": the word at `at` is a pack word with its own count before it. One pack ("1 peti") is
/// a count only when no other count is said.
fn is_counted(words: &[Word], spans: &[Span], at: usize) -> bool {
    let counts = spans
        .iter()
        .filter(|s| is_label(pack_words(), words, next_word(words, s.end)))
        .count();
    is_label(pack_words(), words, Some(at))
        && left_of(words, at).is_some()
        && spans
            .iter()
            .any(|s| s.end == at && s.value.parse::<i64>().is_ok_and(|n| n >= 2 || counts == 1))
}

/// A name of goods ("malta"): no word of a price, a pack, a unit or a link.
fn is_item(words: &[Word], at: usize) -> bool {
    words.get(at).is_some_and(|w| !is_digit_word(w))
        && !one_of(
            &[
                pack_words(),
                weight_words(),
                unit_of_price_words(),
                price_words(),
                rate_words(),
                wala_words(),
                hisab_words(),
                one_words(),
                genitive_words(),
                currency_words(),
                se_words(),
                on_words(),
            ],
            words,
            Some(at),
        )
}

/// True when "rate" at `at` closes the number before it ("900 rate", "900 ke rate").
fn closes_a_rate(words: &[Word], spans: &[Span], at: usize) -> bool {
    let mut from = at;
    while let Some(before) = left_of(words, from)
        && is_label(genitive_words(), words, Some(before))
    {
        from = before;
    }
    is_label(rate_words(), words, Some(at))
        && left_of(words, from).is_some()
        && spans.iter().any(|s| s.end == from)
}

/// True when a part beside the one holding `at` has no number and speaks of a pack or of the price
/// of one ("kiraya 150, har peti").
fn a_part_beside_prices(words: &[Word], spans: &[Span], at: usize) -> bool {
    let start = |at: usize| {
        (0..at)
            .rev()
            .find(|i| words.get(*i).is_some_and(|w| w.ends))
            .map_or(0, |i| i.saturating_add(1))
    };
    let end = |at: usize| {
        (at..words.len())
            .find(|i| words.get(*i).is_some_and(|w| w.ends))
            .map_or(words.len(), |i| i.saturating_add(1))
    };
    let (from, to) = (start(at), end(at));
    let before = (start(from.saturating_sub(1)), from);
    let after = (to, end(to));
    [before, after].into_iter().any(|(from, to)| {
        !spans.iter().any(|s| s.at >= from && s.at < to)
            && (from..to).any(|i| {
                one_of(
                    &[pack_words(), price_words(), hisab_words(), one_words()],
                    words,
                    Some(i),
                )
            })
    })
}

/// The one number his words name as the freight, in a sure form: a freight word and one number,
/// and beside them only words the app knows there ("kiraya 1500", "1500 kiraya diya", "kiraye ke
/// 1500 rupay"). `None` when it is said any other way, or is under 100.
fn sure_freight(words: &[Word]) -> Option<String> {
    let spans = spans_of(words);
    let mut found: Option<usize> = None;
    for (f, word) in words.iter().enumerate() {
        if !freight_words().contains(&word.key) {
            continue;
        }
        let mut number: Option<usize> = None;
        // To the right: the talk of it and one number.
        let mut right = f.saturating_add(1);
        while right < words.len() && left_of(words, right).is_some() {
            if let Some(n) = spans.iter().position(|s| s.at == right) {
                if number.replace(n).is_some() {
                    return None;
                }
                right = spans.get(n)?.end;
            } else if is_talk(words, right) {
                right = right.saturating_add(1);
            } else {
                break;
            }
        }
        // To the left.
        let mut left = f;
        let mut after_a_rate = false;
        let mut number_on_the_left = false;
        while let Some(before) = left_of(words, left) {
            if let Some(n) = spans.iter().position(|s| s.end == left) {
                let span = spans.get(n)?;
                // "rate 900 kiraya": the rate's own number ends the walk.
                if rate_claims(words, span.at) {
                    after_a_rate = true;
                    break;
                }
                if number.replace(n).is_some() {
                    return None;
                }
                number_on_the_left = true;
                left = span.at;
            } else if is_talk(words, before) {
                left = before;
            } else {
                break;
            }
        }
        let right_known = left_of(words, right).is_none()
            || right >= words.len()
            || is_place(words, Some(right))
            || is_deed(words, Some(right));
        let left_known = after_a_rate
            || left_of(words, left).is_none_or(|at| {
                let before = left_of(words, at);
                is_place(words, Some(at))
                    || is_deed(words, Some(at))
                    || (is_label(on_words(), words, Some(at))
                        && (is_place(words, before) || is_deed(words, before)))
                    || closes_a_rate(words, &spans, at)
                    // "30 peti kiraya 1500", not "30 peti 150 ka kiraya": a number between a pack and
                    // the freight is a price of the pack or of the whole, never known.
                    || (!number_on_the_left
                        && (is_counted(words, &spans, at)
                            || (is_item(words, at)
                                && before
                                    .is_some_and(|pack| is_counted(words, &spans, pack)))))
            });
        let number = number?;
        // "kiraya 150 peti", "kiraya 150 nag dukan tak", "kiraya 150 kilo": a unit right after the
        // number says it is for that unit, never the whole.
        let unit_after = spans.get(number).and_then(|s| next_word(words, s.end));
        if one_of(
            &[pack_words(), weight_words(), unit_of_price_words()],
            words,
            unit_after,
        ) {
            return None;
        }
        // "peti ka kiraya 150", "1 peti ka kiraya 150": the freight of a pack may be for one pack.
        let of_a_pack = is_label(genitive_words(), words, Some(left))
            && is_label(pack_words(), words, left_of(words, left));
        if !right_known
            || !left_known
            || of_a_pack
            || a_part_beside_prices(words, &spans, f)
            || found.replace(number).is_some_and(|other| other != number)
        {
            return None;
        }
    }
    let span = spans.get(found?)?;
    (matches!(span.unit, NumberUnit::Plain | NumberUnit::Amount)
        && span.value.parse::<i64>().is_ok_and(|rupees| rupees >= 100))
    .then(|| span.value.clone())
}

/// The numbers he said beside one of these cost words: each has that one use.
fn cost_spans(words: &[Word], spans: &[Span], set: &HashSet<String>) -> Vec<usize> {
    let mut out = Vec::new();
    for (f, word) in words.iter().enumerate() {
        if !set.contains(&word.key) {
            continue;
        }
        let joined =
            |from: usize, to: usize| (from..to).all(|i| words.get(i).is_some_and(|w| !w.ends));
        let right = spans
            .iter()
            .position(|s| s.at > f && s.at <= f.saturating_add(4) && joined(f, s.at));
        let left = spans.iter().rposition(|s| {
            s.end <= f && s.end.saturating_add(2) >= f && joined(s.end.saturating_sub(1), f)
        });
        for n in [left, right].into_iter().flatten() {
            let Some(span) = spans.get(n) else {
                continue;
            };
            let next = next_word(words, span.end);
            let rate = rate_claims(words, span.at)
                || (is_label(rate_words(), words, next)
                    && next
                        .and_then(|i| next_word(words, i.saturating_add(1)))
                        .is_none_or(|i| number_at(words, i).is_none()));
            let other = is_label(pack_words(), words, next)
                || (is_label(labour_words(), words, next) && set != labour_words());
            if !rate && !other && !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// True when `said` (`q.n3`, or the number typed out) is the one number his words name as the
/// freight, sure or not: a second entry that holds it is that same freight.
#[must_use]
pub(in crate::draft) fn is_only_freight(text: &str, said: &str) -> bool {
    let words = words_of(text);
    let spans = spans_of(&words);
    let [freight] = cost_spans(&words, &spans, freight_words())[..] else {
        return false;
    };
    let (value, nth) = match said.strip_prefix("q.n") {
        Some(place) => {
            let numbers = figures::question_numbers(text);
            let Some(at) = place.parse::<usize>().ok().and_then(|k| k.checked_sub(1)) else {
                return false;
            };
            let Some(number) = numbers.get(at) else {
                return false;
            };
            let value = number.number.to_string();
            let same = numbers
                .iter()
                .take(at)
                .filter(|n| n.number == number.number)
                .count();
            (value, same)
        }
        None => (said.replace(',', ""), 0),
    };
    spans
        .iter()
        .enumerate()
        .filter(|(_, s)| s.value == value)
        .nth(nth)
        .is_some_and(|(n, _)| n == freight)
}

/// True when the words after a total are ones the app knows there.
fn known_after_a_total(words: &[Word], spans: &[Span], end: usize) -> bool {
    let mut at = end;
    while at < words.len()
        && left_of(words, at).is_some()
        && one_of(&[currency_words(), total_words()], words, Some(at))
    {
        at = at.saturating_add(1);
    }
    if at >= words.len() || left_of(words, at).is_none() {
        return true;
    }
    let next = next_word(words, at.saturating_add(1));
    if is_label(for_words(), words, Some(at)) {
        // "6000 mein lahore wale ko", "6000 mein 5 peti"; never "1200 mein ek peti".
        return next.is_none_or(|i| match spans.iter().find(|s| s.at == i) {
            Some(count) => {
                is_label(pack_words(), words, next_word(words, count.end))
                    && count.value.parse::<i64>().is_ok_and(|n| n >= 2)
            }
            None => !one_of(
                &[
                    one_words(),
                    pack_words(),
                    weight_words(),
                    unit_of_price_words(),
                    price_words(),
                    rate_words(),
                    hisab_words(),
                ],
                words,
                Some(i),
            ),
        });
    }
    if is_label(genitive_words(), words, Some(at)) {
        return is_label(sale_words(), words, next);
    }
    is_place(words, Some(at))
        || is_deed(words, Some(at))
        || one_of(
            &[
                said_words(),
                given_words(),
                got_words(),
                came_words(),
                command_words(),
                freight_words(),
                labour_words(),
            ],
            words,
            Some(at),
        )
}

/// True when the words before a total are ones the app knows there.
fn known_before_a_total(words: &[Word], spans: &[Span], start: usize) -> bool {
    let mut at = start;
    while let Some(before) = left_of(words, at)
        && one_of(
            &[currency_words(), total_words(), raqam_words()],
            words,
            Some(before),
        )
    {
        at = before;
    }
    let Some(word) = left_of(words, at) else {
        return true;
    };
    let before = left_of(words, word);
    if is_deed(words, Some(word))
        || is_place(words, Some(word))
        || one_of(&[said_words(), given_words()], words, Some(word))
    {
        return true;
    }
    if is_label(on_words(), words, Some(word)) {
        // "dukan pe 6000", "wale ko 6000"; never "peti pe 1200".
        return !one_of(
            &[
                pack_words(),
                weight_words(),
                unit_of_price_words(),
                one_words(),
                price_words(),
            ],
            words,
            before,
        );
    }
    if is_label(genitive_words(), words, Some(word)) {
        return is_place(words, before);
    }
    if closes_a_rate(words, spans, word) || is_counted(words, spans, word) {
        return true;
    }
    // "5 peti malta 6000", "5 peti sindhri aam 6000".
    is_item(words, word)
        && before.is_some_and(|one| {
            is_counted(words, spans, one)
                || (is_item(words, one)
                    && left_of(words, one).is_some_and(|two| is_counted(words, spans, two)))
        })
}

/// The total of a sale, in a sure form: "5 peti 6000", "18000 mein becha", "total 6000", "kul
/// 6000". Any price word, unit or unknown word beside the number asks the total, and nothing is
/// ever multiplied.
#[must_use]
pub(in crate::draft) fn sale_total(text: &str, _action: DraftAction) -> Option<String> {
    if !whole_known(text, true) {
        return None;
    }
    let words = words_of(text);
    let spans = spans_of(&words);
    // "5 peti 1200 mein 2 peti": a total for a part of the boxes. One count only.
    let counts = spans
        .iter()
        .filter(|s| is_label(pack_words(), &words, next_word(&words, s.end)))
        .count();
    if counts > 1 {
        return None;
    }
    let mut costs = cost_spans(&words, &spans, freight_words());
    costs.extend(cost_spans(&words, &spans, labour_words()));
    // "5 peti kharcha 1200", "5 peti 1200 laga", "5 peti 1200 hua": an expense, never the total.
    costs.extend(cost_spans(&words, &spans, spent_words()));
    for (n, span) in spans.iter().enumerate() {
        let before = span.at.checked_sub(1);
        if is_label(happened_words(), &words, next_word(&words, span.end))
            || before.is_some_and(|at| {
                is_label(happened_words(), &words, Some(at))
                    && words.get(at).is_some_and(|w| !w.ends)
            })
        {
            costs.push(n);
        }
    }
    let money: Vec<usize> = (0..spans.len())
        .filter(|n| {
            !costs.contains(n)
                && spans.get(*n).is_some_and(|s| {
                    matches!(s.unit, NumberUnit::Plain | NumberUnit::Amount)
                        && !is_label(pack_words(), &words, next_word(&words, s.end))
                        && !is_not_money(&words, s.at, s.end)
                })
        })
        .collect();
    let called: Vec<usize> = money
        .iter()
        .copied()
        .filter(|n| {
            spans.get(*n).is_some_and(|s| {
                is_called_total(&words, s.at, s.end) && !is_priced(&words, s.at, s.end)
            })
        })
        .collect();
    let chosen = match (called.as_slice(), money.as_slice()) {
        ([one], _) => *one,
        ([], [one]) if !says_a_price(&words) => *one,
        _ => return None,
    };
    let span = spans.get(chosen)?;
    (known_after_a_total(&words, &spans, span.end)
        && known_before_a_total(&words, &spans, span.at)
        && !a_part_beside_prices(&words, &spans, span.at))
    .then(|| span.value.clone())
}

/// The numbers of his words that no other word gives a use: not the count of a pack, a rate, a
/// labour, a weight, a date or a phone. In a message with a freight word or a sale they are the
/// freight's or the total's.
fn loose_numbers(words: &[Word], spans: &[Span]) -> Vec<usize> {
    let labour = owned_labour_spans(words, spans);
    (0..spans.len())
        .filter(|n| {
            spans.get(*n).is_some_and(|s| {
                let next = next_word(words, s.end);
                // "150 rupay peti" is a price of one pack: the pack word is no count of it.
                let priced = is_label(currency_words(), words, s.end.checked_sub(1));
                matches!(s.unit, NumberUnit::Plain | NumberUnit::Amount)
                    && (priced
                        || !(is_label(pack_words(), words, next)
                            || is_label(weight_words(), words, next)
                            || is_label(rate_words(), words, next)))
                    && !rate_claims(words, s.at)
                    && !labour.contains(n)
                    && !is_not_money(words, s.at, s.end)
            })
        })
        .collect()
}

/// True for a word that says only how a freight is counted ("fi", "peti", "aadha", "ka", "of").
fn is_link(words: &[Word], at: usize) -> bool {
    one_of(
        &[
            link_words(),
            genitive_words(),
            currency_words(),
            price_words(),
            per_words(),
            pack_words(),
            half_words(),
            one_words(),
            of_one_words(),
        ],
        words,
        Some(at),
    )
}

/// True when nothing but freight talk ("diya", "rupay", "hai") or a counting word ("ka", "for each
/// box") follows up to the end of the part.
fn ends_quietly(words: &[Word], end: usize) -> bool {
    let mut at = end;
    while at < words.len() {
        if words.get(at.saturating_sub(1)).is_some_and(|w| w.ends) {
            return true;
        }
        if !is_talk(words, at) && !is_link(words, at) {
            return false;
        }
        at = at.saturating_add(1);
    }
    true
}

/// The first number after the freight word at `word`, when only counting words stand between them
/// and no comma ends the part ("kiraya fi peti 150", "freight of 150"). A number with another number
/// before it ("kiraya 50 fi peti 2000") is never the one.
fn first_after_link(words: &[Word], spans: &[Span], word: usize) -> Option<usize> {
    let mut at = word.saturating_add(1);
    while at < words.len() && words.get(at.saturating_sub(1)).is_some_and(|w| !w.ends) {
        if let Some(n) = spans.iter().position(|s| s.at == at) {
            return Some(n);
        }
        if !is_link(words, at) {
            return None;
        }
        at = at.saturating_add(1);
    }
    None
}

/// True when the number is said as a rate ("900 rate", "rate 900", "@900").
fn is_rate_role(words: &[Word], s: &Span) -> bool {
    rate_claims(words, s.at) || is_label(rate_words(), words, next_word(words, s.end))
}

/// Which cost word each number of his words is said for: the freight, the labour or the rate. A
/// word has the number right before it ("1500 kiraya", "600 ka mazdoori") unless that number is
/// already the one a word before it has. A word with no number before it has the number right after
/// it ("kiraya 1500", "mazdoori ke 600"). So in "900 rate 1500 kiraya 600 mazdoori" every word has
/// the number before it, and in "mazdoori 600 kiraya 1500" every word has the one after it. For
/// each number the index of its word, or `None`. (Money review of step 1, R2, R5, R7.)
fn owners(words: &[Word], spans: &[Span]) -> Vec<Option<usize>> {
    let label = |i: usize| {
        one_of(
            &[freight_words(), labour_words(), rate_words()],
            words,
            Some(i),
        )
    };
    let joined = |from: usize, to: usize| (from..to).all(|k| words.get(k).is_some_and(|w| !w.ends));
    let link = |at: usize| one_of(&[genitive_words(), currency_words()], words, Some(at));
    let mut owner: Vec<Option<usize>> = vec![None; spans.len()];
    let mut numbered: Vec<usize> = Vec::new();
    for i in 0..words.len() {
        // A number is its word's, the word right before it (or one link word before it), when that
        // word has no number before it.
        if let Some(n) = spans.iter().position(|s| s.at == i) {
            let direct = i.checked_sub(1).filter(|k| label(*k) && joined(*k, i));
            let linked = i
                .checked_sub(2)
                .filter(|k| label(*k) && joined(*k, i) && link(k.saturating_add(1)));
            if let Some(word) = direct.or(linked)
                && !numbered.contains(&word)
                && let Some(slot) = owner.get_mut(n)
            {
                *slot = Some(word);
            }
        }
        // A word has the number right before it, unless a word before that number has it.
        if label(i) {
            let found = spans.iter().position(|s| {
                (s.end == i && joined(s.at, i))
                    || (s.end.saturating_add(1) == i && joined(s.at, i) && link(s.end))
            });
            if let Some(n) = found
                && owner.get(n).copied().flatten().is_none()
                && let Some(slot) = owner.get_mut(n)
            {
                *slot = Some(i);
                numbered.push(i);
            }
        }
    }
    owner
}

/// True when the word at `word` has a number before it ("1500 kiraya").
fn has_number_before(owner: &[Option<usize>], spans: &[Span], word: usize) -> bool {
    owner
        .iter()
        .zip(spans)
        .any(|(o, span)| *o == Some(word) && span.at < word)
}

/// The numbers (as indexes of `spans`) said for a labour word, by place. A number that a freight
/// or a rate word has ("kiraya 1500 mazdoori 600": the 1500 is the freight's) is no labour's.
fn owned_labour_spans(words: &[Word], spans: &[Span]) -> Vec<usize> {
    let owner = owners(words, spans);
    cost_spans(words, spans, labour_words())
        .into_iter()
        .filter(|n| {
            owner
                .get(*n)
                .copied()
                .flatten()
                .is_none_or(|word| is_label(labour_words(), words, Some(word)))
        })
        .collect()
}

/// The numbers (as indexes of `spans`) that the freight word of his words claims: the loose ones of
/// its part (up to a comma or a stop), a number said as a rate right beside the word ("kiraya
/// @150"), and the money after a counted unit ("kiraya 2 trolley 1500").
fn freight_claimed_spans(words: &[Word], spans: &[Span], own_only: bool) -> Vec<usize> {
    let part_of = |at: usize| {
        let start = (0..at)
            .rev()
            .find(|i| words.get(*i).is_some_and(|w| w.ends))
            .map_or(0, |i| i.saturating_add(1));
        let end = (at..words.len())
            .find(|i| words.get(*i).is_some_and(|w| w.ends))
            .map_or(words.len(), |i| i.saturating_add(1));
        (start, end)
    };
    let loose = loose_numbers(words, spans);
    let owner = owners(words, spans);
    let freight: Vec<usize> = (0..words.len())
        .filter(|i| {
            words
                .get(*i)
                .is_some_and(|w| freight_words().contains(&w.key))
        })
        .collect();
    let mut out: Vec<usize> = Vec::new();
    for (n, span) in spans.iter().enumerate() {
        let claimed = freight.iter().any(|&i| {
            let (from, to) = part_of(i);
            let in_part = span.at >= from && span.at < to;
            // A comma or a stop after the word ends its part: a number after it is another entry's.
            let open = !words.get(i).is_some_and(|w| w.ends);
            // One word of freight talk may stand between the word and its number: "kiraya ke 1500",
            // "kiraya rupay 1500", "kiraya do 150", "kiraya total 4500".
            let linked = is_talk(words, i.saturating_add(1));
            let rate_linked = one_of(
                &[genitive_words(), currency_words(), rate_words()],
                words,
                Some(i.saturating_add(1)),
            );
            // "kiraya 2 trolley 1500", "kiraya 30 peti ka 1500", "kiraya 2 trolley ka 1500": the number
            // after "N <vehicle>" (or "N <pack> ka") that ends the part, or goes on only with freight
            // talk, is the freight's own, and the N is only a count. Another kind of word after it
            // ("kiraya 150 qist 2000", "... 1500 qist di") makes it an entry of its own, and so does
            // "kiraya 50 fi peti 2000".
            let money_after = |first: &Span, later: &Span| {
                next_word(words, first.end).is_some_and(|unit| {
                    let counted = is_label(vehicle_words(), words, Some(unit));
                    let counted_of = counted
                        || is_label(pack_words(), words, Some(unit))
                        || is_label(weight_words(), words, Some(unit));
                    let next = next_word(words, unit.saturating_add(1));
                    (counted && next == Some(later.at))
                        || (counted_of
                            && next.is_some_and(|g| {
                                is_label(genitive_words(), words, Some(g))
                                    && next_word(words, g.saturating_add(1)) == Some(later.at)
                            }))
                }) && ends_quietly(words, later.end)
            };
            // A word that has its number before it ('1500 kiraya') has not the one after it: that
            // one is the next word's ('1500 kiraya 600 mazdoori').
            let numbered_before = has_number_before(&owner, spans, i);
            let first_after_word = |first: &Span| {
                first.at == i.saturating_add(1) || (first.at == i.saturating_add(2) && linked)
            };
            let after_unit = open
                && !numbered_before
                && spans
                    .iter()
                    .any(|first| first_after_word(first) && money_after(first, span));
            // The number right after the word, or after one word of freight talk: whatever stands after
            // it ("kiraya 150 peti", "kiraya 150 nag"), it is said as the freight. Not when it is only
            // the count of a unit whose money follows ("kiraya 2 trolley 1500").
            let after = open
                && !numbered_before
                && first_after_word(span)
                && !spans.iter().any(|later| money_after(span, later));
            // The number said as a rate right after it ("kiraya @150"); "1500 rate kiraya 2000" is the
            // rate of the goods, said before the freight.
            let as_rate = open
                && is_rate_role(words, span)
                && (span.at == i.saturating_add(1)
                    || (span.at == i.saturating_add(2) && rate_linked));
            // "kiraya fi peti 150", "freight of 150 for each box", "kiraya aadha 1500 ka": the first
            // number after the word, with only counting words before it and only counting or
            // freight talk after it, is the freight's own.
            let after_link = open
                && !numbered_before
                && first_after_link(words, spans, i) == Some(n)
                && ends_quietly(words, span.end);
            // The number right before it ("1500 kiraya", "1500 ka kiraya"), when no word before it has
            // it: "900 rate 1500 kiraya" is 1500's, "mazdoori 600 kiraya 1500" is not 600's. A comma
            // between them ends the part: "at 900, freight of 150" is two things.
            let before = span.at < i && owner.get(n).copied().flatten() == Some(i);
            if own_only {
                // Only the freight's own number: a number of another entry in the same part
                // ("kiraya 50 fi peti 2000 qist di") is never taken as it.
                return after || before || as_rate || after_unit || after_link;
            }
            (loose.contains(&n) && in_part) || after || as_rate || after_unit || after_link
        });
        if claimed {
            out.push(n);
        }
    }
    out
}

/// The values of the numbers that the freight word of his words claims, and what the model reads for
/// them ("15 sau" is 1500).
fn freight_claims(text: &str, words: &[Word], spans: &[Span], own_only: bool) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    for n in freight_claimed_spans(words, spans, own_only) {
        let Some(span) = spans.get(n) else {
            continue;
        };
        if let Ok(value) = span.value.parse::<i64>() {
            out.push(value);
        }
        // "15 sau": the model's number is 1500, the words' number is 15.
        for q in figures::question_numbers(text) {
            if q.text.split_whitespace().next() == Some(span.value.as_str()) {
                out.push(q.number);
            }
        }
    }
    out
}

/// The place (from 0, as `q.nN` is from 1) in the message of each number span of his words. A number
/// has one place, however many numbers share its value: "kiraya 1500, mazdoori 1500" has two.
fn question_places(text: &str, spans: &[Span]) -> Vec<Option<usize>> {
    let numbers = figures::question_numbers(text);
    let mut next = 0usize;
    spans
        .iter()
        .map(|span| {
            let value = span.value.parse::<i64>().ok();
            let found = (next..numbers.len()).find(|k| {
                numbers.get(*k).is_some_and(|q| {
                    q.text.split_whitespace().next() == Some(span.value.as_str())
                        || Some(q.number) == value
                })
            });
            if let Some(k) = found {
                next = k.saturating_add(1);
            }
            found
        })
        .collect()
}

/// The places of the numbers his words give to a labour ("mazdoori 1500"), by place.
pub(in crate::draft) fn labour_places(text: &str) -> Vec<usize> {
    let words = words_of(text);
    let spans = spans_of(&words);
    let places = question_places(text, &spans);
    // A number the freight took is the freight's, even when it stands beside a labour word.
    let taken = freight_claimed_spans(&words, &spans, true);
    owned_labour_spans(&words, &spans)
        .into_iter()
        .filter(|n| !taken.contains(n))
        .filter_map(|n| places.get(n).copied().flatten())
        .collect()
}

/// Freight and the total of a sale stay on a card just filled from a message only when the message
/// says them in a sure form and every word of it is known (`whole_known`). Anything else is cleared
/// and asked, whoever filled it: the model or the app's own reader. A freight he said is never
/// saved as nothing, and the number said as freight has no other use: it is cleared from a quantity,
/// a rate, a labour, another cost and a weight.
pub(in crate::draft) fn hold_to_words(card: &mut CardState, text: &str) {
    let venture = matches!(
        card.action,
        DraftAction::GardenArrival
            | DraftAction::GardenOtherSale
            | DraftAction::GardenCost
            | DraftAction::TripPurchase
            | DraftAction::TripOtherSale
            | DraftAction::TripCost
    );
    if card.mode != DraftMode::New || !venture {
        return;
    }
    let rupees = |held: &str| held.replace(',', "").trim().parse::<i64>().ok();
    let words = words_of(text);
    let spans = spans_of(&words);
    let sale = matches!(
        card.action,
        DraftAction::GardenOtherSale | DraftAction::TripOtherSale
    );
    if sale {
        let sure = sale_total(text, card.action).and_then(|total| rupees(&total));
        if !card.text("amount").trim().is_empty() && rupees(card.text("amount")) != sure {
            card.set("amount", "", FieldSource::Card);
        }
    }
    // The quantity of a sale is a count: a number that stands before a pack word ("5 peti"). The
    // price, the total or any other number of the message is not, and it is cleared and asked.
    if sale
        && let Some(qty) = card.fields.iter().find(|f| f.key == "qty")
        && qty.source == FieldSource::Question
        && let Some(held) = rupees(&qty.text)
    {
        let counts: Vec<i64> = spans
            .iter()
            .filter(|s| is_label(pack_words(), &words, next_word(&words, s.end)))
            .filter_map(|s| rupees(&s.value))
            .collect();
        // With two counts the first is the quantity ("5 peti 1200 peti": 1200 is a price), unless he
        // says "20 peti mein se 5 peti", where the part sold is the later one.
        let tokens = raw_tokens(text);
        let part_of_a_whole = tokens.windows(2).any(|w| {
            matches!(w, [a, b] if se_words().contains(b.as_str()) && for_words().contains(a.as_str()))
        });
        let counted = match counts.as_slice() {
            [] => false,
            [only] => *only == held,
            [first, rest @ ..] => *first == held || (part_of_a_whole && rest.contains(&held)),
        };
        if !counted {
            card.set("qty", "", FieldSource::Card);
        }
    }
    let sure = if whole_known(text, false) {
        sure_freight(&words).and_then(|freight| rupees(&freight))
    } else {
        None
    };
    let ask = |card: &mut CardState, key: &str| {
        if !card.needs.iter().any(|k| k == key) {
            card.needs.push(key.to_owned());
        }
    };
    // A cost box (freight, labour, other cost) of a line he never gave stays empty: a filled box
    // makes that line compulsory (state.rs), and he would have to invent a line 2 to save
    // ("utarwai ki mazdoori 600, charhwai ki mazdoori 400", "kiraya 1500, kiraya 500" on a one-line
    // purchase). The number is then in no box, and the card tells it in the note (G1).
    let unused: Vec<String> = card
        .fields
        .iter()
        .filter(|f| !f.text.trim().is_empty() && is_cost_of_an_unused_line(card, &f.key))
        .map(|f| f.key.clone())
        .collect();
    for key in unused {
        card.set(&key, "", FieldSource::Card);
    }
    let boxes: Vec<String> = card
        .fields
        .iter()
        .map(|f| f.key.clone())
        .filter(|key| key == "freight" || key.ends_with("_freight"))
        .filter(|key| !is_cost_of_an_unused_line(card, key))
        .collect();
    let mut placed = false;
    for key in &boxes {
        if card.text(key).trim().is_empty() {
            continue;
        }
        if !placed && sure.is_some() && rupees(card.text(key)) == sure {
            placed = true;
        } else {
            card.set(key, "", FieldSource::Card);
            ask(card, key);
        }
    }
    if !placed
        && says_freight(text)
        && let Some(first) = boxes.first()
    {
        ask(card, first);
    }
    // One number, one use: what is said as freight (or, in a sale, as the total) is in no other box.
    let claimed: Vec<i64> = if sale {
        loose_numbers(&words, &spans)
            .into_iter()
            .filter_map(|n| spans.get(n))
            .filter_map(|span| rupees(&span.value))
            .collect()
    } else {
        freight_claims(text, &words, &spans, false)
    };
    let cost = matches!(card.action, DraftAction::TripCost | DraftAction::GardenCost);
    let other: Vec<String> = card
        .fields
        .iter()
        .map(|f| f.key.clone())
        .filter(|key| {
            ["qty", "rate", "labour", "other_cost", "weight", "other_qty"]
                .iter()
                .any(|end| key == end || key.ends_with(&format!("_{end}")))
                || (cost && key == "amount")
        })
        .collect();
    // One number, one place: the freight takes the places of its own numbers. A second number of the
    // same value that it did not take, and that stands beside a labour or a rate word, is that
    // labour's or that rate's ("kiraya 1500, mazdoori 1500", "1500 rate ... kiraya 1500").
    let taken_spans = if sale {
        Vec::new()
    } else {
        freight_claimed_spans(&words, &spans, true)
    };
    let labour_spans = owned_labour_spans(&words, &spans);
    let named_by_its_word = |key: &str, value: i64| {
        spans.iter().enumerate().any(|(n, span)| {
            rupees(&span.value) == Some(value)
                && !taken_spans.contains(&n)
                && if key == "labour" || key.ends_with("_labour") {
                    labour_spans.contains(&n)
                } else if key == "rate" || key.ends_with("_rate") {
                    is_rate_role(&words, span)
                } else {
                    false
                }
        })
    };
    for key in other {
        let held = rupees(card.text(&key));
        let taken = held.is_some_and(|n| claimed.contains(&n));
        // A trip's or a garden's own cost of freight is that freight: it stays when it is sure.
        if taken
            && !(key == "amount" && held == sure)
            && !held.is_some_and(|n| named_by_its_word(&key, n))
        {
            card.set(&key, "", FieldSource::Card);
        }
    }
    // A labour he said that no box of the card holds is asked, never dropped. Only a box of a line
    // that is in use is asked (line 1 always): the box of a line 2 he did not give would make him
    // invent that line. One box asks one labour; a second labour has no box and is left to the note
    // of the card (G1), never claimed by the same box.
    if matches!(
        card.action,
        DraftAction::TripPurchase | DraftAction::GardenArrival
    ) {
        let in_use = |card: &CardState, key: &str| !is_cost_of_an_unused_line(card, key);
        let labour_boxes: Vec<String> = card
            .fields
            .iter()
            .map(|f| f.key.clone())
            .filter(|key| key == "labour" || key.ends_with("_labour"))
            .collect();
        let said: Vec<i64> = labour_spans
            .iter()
            .filter(|n| !taken_spans.contains(n))
            .filter_map(|n| spans.get(*n))
            .filter_map(|span| rupees(&span.value))
            .filter(|value| *value >= 100)
            .collect();
        for value in said {
            let held_somewhere = labour_boxes
                .iter()
                .any(|key| rupees(card.text(key)) == Some(value));
            // A card the model gave no labour box for still has its first line's labour box.
            let empty = if labour_boxes.is_empty() {
                Some("l1_labour".to_owned())
            } else {
                labour_boxes
                    .iter()
                    .find(|key| {
                        card.text(key).trim().is_empty()
                            && in_use(card, key)
                            && !card.needs.iter().any(|k| k == *key)
                    })
                    .cloned()
            };
            if !held_somewhere && let Some(key) = empty {
                ask(card, &key);
            }
        }
    }
}

/// True for a cost box (freight, labour, other cost) of a line 2 to 10 (`l2_freight`, `l2_labour`,
/// `l2_other_cost`) when no box of that line other than a cost box is filled: he gave no such line.
/// Such a box must hold no number and is never asked. A filled box makes its line compulsory
/// (state.rs): he would have to invent an item, a pack, a quantity and a rate to save.
fn is_cost_of_an_unused_line(card: &CardState, key: &str) -> bool {
    let Some((line, what)) = key.strip_prefix('l').and_then(|rest| rest.split_once('_')) else {
        return false;
    };
    if !matches!(what, "freight" | "labour" | "other_cost")
        || line == "1"
        || line.is_empty()
        || !line.bytes().all(|b| b.is_ascii_digit())
    {
        return false;
    }
    let prefix = format!("l{line}_");
    !card.fields.iter().any(|f| {
        !f.text.trim().is_empty()
            && f.key.starts_with(&prefix)
            && !matches!(
                f.key.get(prefix.len()..),
                Some("freight" | "labour" | "other_cost")
            )
    })
}

/// A labour he said that waits as an entry of its own (a cost row "mazdoori 600" behind the
/// purchase) is that entry's: the purchase does not ask its labour box for it too, or the 600 is paid
/// twice. `waiting` are the numbers of the entries that wait behind the card.
///
/// The ask is dropped for a value only when every time his message says it, a place other than this
/// labour has it: a box of the card that is not a labour box, the freight's own number, or an entry
/// that waits. "mazdoori 600, arshad ko 600 diye" says 600 twice and the payment that waits holds
/// one: the labour keeps its ask, or it is lost. So, by count: the times his message says the value
/// is at most the times it has such a place.
pub(in crate::draft) fn release_waiting_labour(
    card: &mut CardState,
    text: &str,
    waiting: &[String],
) {
    if !matches!(
        card.action,
        DraftAction::TripPurchase | DraftAction::GardenArrival
    ) {
        return;
    }
    let rupees = |held: &str| held.replace(',', "").trim().parse::<i64>().ok();
    let words = words_of(text);
    let spans = spans_of(&words);
    let taken = freight_claimed_spans(&words, &spans, true);
    let is_labour = |key: &str| key == "labour" || key.ends_with("_labour");
    let is_freight = |key: &str| key == "freight" || key.ends_with("_freight");
    let unheld: Vec<i64> = owned_labour_spans(&words, &spans)
        .iter()
        .filter(|n| !taken.contains(n))
        .filter_map(|n| spans.get(*n))
        .filter_map(|span| rupees(&span.value))
        .filter(|value| *value >= 100)
        .filter(|value| {
            !card
                .fields
                .iter()
                .any(|f| is_labour(&f.key) && rupees(&f.text) == Some(*value))
        })
        .collect();
    let covered = |value: i64| {
        let said = spans
            .iter()
            .filter(|span| rupees(&span.value) == Some(value))
            .count();
        let in_boxes = card
            .fields
            .iter()
            .filter(|f| !is_labour(&f.key) && !is_freight(&f.key) && rupees(&f.text) == Some(value))
            .count();
        let freight = taken
            .iter()
            .filter_map(|n| spans.get(*n))
            .filter(|span| rupees(&span.value) == Some(value))
            .count();
        let waits = waiting
            .iter()
            .filter(|held| rupees(held) == Some(value))
            .count();
        said <= in_boxes.saturating_add(freight).saturating_add(waits)
    };
    if !unheld.is_empty() && unheld.iter().all(|value| covered(*value)) {
        card.needs.retain(|key| !is_labour(key));
    }
}

/// The places (from 0) in his numbers of those said as freight, for a card that asks the freight: they
/// are no amount lost, whatever box the model put them in.
#[must_use]
pub(in crate::draft) fn freight_places(text: &str) -> Vec<usize> {
    let words = words_of(text);
    let spans = spans_of(&words);
    let places = question_places(text, &spans);
    let mut out: Vec<usize> = freight_claimed_spans(&words, &spans, true)
        .into_iter()
        .filter_map(|n| places.get(n).copied().flatten())
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The name of a garden or a trip inside a whole sentence the model sent as `who` ("bagh wala maal
/// mandi mein bech diya"): the words the app's own reader takes as a name, `""` when there is none.
/// `None` when the text says no sale, arrival or purchase: it is a name and stays as it is.
#[must_use]
pub(in crate::draft) fn name_in_a_sentence(who: &str) -> Option<String> {
    words_of(who)
        .iter()
        .any(|w| {
            sale_words().contains(&w.key)
                || arrival_words().contains(&w.key)
                || purchase_words().contains(&w.key)
        })
        .then(|| {
            parse(who, DraftAction::GardenOtherSale, &|_| None)
                .names
                .join(" ")
        })
}

/// True when his words ask to close a garden ("pump wala bagh band kar do").
#[must_use]
pub(in crate::draft) fn says_garden_close(text: &str) -> bool {
    hear_ventures(text, &tokens(text))
        .is_some_and(|r| r.intent == Intent::Direct(DraftAction::GardenClose))
}

/// The one freight his words name in a sure form (see [`sure_freight`]), whatever box the model put
/// it in. With several lines of goods it is `None`: no line is known to take it, so it is asked.
#[must_use]
pub(in crate::draft) fn freight_of(text: &str, action: DraftAction) -> Option<String> {
    if !whole_known(text, false) || parse(text, action, &|_| None).lines.len() > 1 {
        return None;
    }
    sure_freight(&words_of(text))
}

/// True when the words say the goods were bought or came in ("kharide", "khareedari", "liye",
/// "aaye"). Goods of a trip with none of these words have no type yet: the card asks it (RU-T21).
#[must_use]
pub(in crate::draft) fn says_goods_in(text: &str) -> bool {
    let words = words_of(text);
    words.iter().enumerate().any(|(at, w)| {
        // "20 peti seb liye" is bought; "mehmanon ke liye" is "for".
        let for_him = at > 0
            && words.get(at.saturating_sub(1)).is_some_and(|before| {
                ["ke", "ki", "ka", "کے", "کی", "کا"].contains(&before.raw.as_str())
            });
        arrival_words().contains(&w.key)
            || purchase_words().contains(&w.key)
            || (!for_him && ["liye", "لیے"].contains(&w.raw.as_str()))
            || [
                "kharid", "khareed", "خرید", "bought", "buy", "liya", "lia", "لیا",
            ]
            .iter()
            .any(|stem| w.key.starts_with(stem))
    })
}

/// True when a word is one of the nouns of a garden or a trip.
#[must_use]
pub(in crate::draft) fn is_venture_noun(word: &str) -> bool {
    let k = key(word);
    garden_nouns().contains(&k) || trip_nouns().contains(&k)
}

/// True when the word is a plain reason of a running cost ("spray", "truck", "khana").
#[must_use]
pub(in crate::draft) fn is_reason_noun(word: &str) -> bool {
    reason_words().contains(&key(word))
}

/// True when the message holds the word باغ or سفر.
#[must_use]
pub(in crate::draft) fn names_a_venture(input: &str) -> bool {
    tokens(input).iter().any(|t| is_venture_noun(&t.raw))
}

/// True when "ne" or "se" follows the word ("shah ne qist di"): it names who paid, not a garden.
#[must_use]
pub(in crate::draft) fn says_paid_by(input: &str, name: &str) -> bool {
    let words = words_of(input);
    let by = |w: &Word| matches!(w.key.as_str(), "ne" | "se" | "نے" | "سے");
    words.iter().enumerate().any(|(at, word)| {
        word.raw == name
            && words
                .iter()
                .skip(at.saturating_add(1))
                .find(|next| {
                    by(next)
                        || !(title_words().contains(&next.key)
                            || filler_words().contains(&next.key))
                })
                .is_some_and(by)
    })
}

/// True when the words say money came in ("qist mili").
#[must_use]
pub(in crate::draft) fn says_money_came(input: &str) -> bool {
    tokens(input).iter().any(|t| came_words().contains(&t.key))
}

/// `default`, `custom` or nothing, for the question "عام حصے یا اپنے حصے؟".
#[must_use]
pub(in crate::draft) fn shares_choice(input: &str) -> Option<&'static str> {
    let toks = tokens(input);
    if any(default_words(), &toks) {
        Some("default")
    } else if any(custom_words(), &toks) {
        Some("custom")
    } else {
        None
    }
}

/// `shop` or `pocket`, for a partner's source.
#[must_use]
pub(in crate::draft) fn source_choice(input: &str) -> Option<&'static str> {
    let toks = tokens(input);
    if any(pocket_words(), &toks) {
        Some("pocket")
    } else if any(dukan_words(), &toks) {
        Some("shop")
    } else {
        None
    }
}

/// A share typed as an answer: one number, a percent ("60", "12.5%"). No float.
#[must_use]
pub(in crate::draft) fn share_of(input: &str) -> Option<String> {
    let mut found = figures::question_numbers(input).into_iter();
    let first = found.next()?;
    if found.next().is_some() {
        return None;
    }
    match (first.unit, first.bps) {
        (NumberUnit::Percent, Some(bps)) => Some(super::percent_text(bps)),
        (NumberUnit::Plain, _) => Some(first.number.to_string()),
        _ => None,
    }
}

// ---- which card ----------------------------------------------------------------------------

/// The words next to each other: a "new" word just before a venture noun ("naya bagh"), with
/// "market" allowed between ("naya market safar").
fn new_before(nouns: &HashSet<String>, toks: &[Token]) -> bool {
    toks.iter().enumerate().any(|(at, t)| {
        new_words().contains(&t.key)
            && toks
                .iter()
                .skip(at.saturating_add(1))
                .take(2)
                .any(|n| nouns.contains(&n.key))
    })
}

/// A request for a garden or a trip card, or `None` for anything else. A word of another entry (a
/// وصولی, a پیشگی, a new account) is never taken: "bagh ali se wasooli" is a receipt.
pub(super) fn hear_ventures(typed: &str, toks: &[Token]) -> Option<Request> {
    let garden = any(garden_nouns(), toks);
    let trip = any(trip_nouns(), toks);
    let qist = any(qist_words(), toks);
    if !(garden || trip || qist) {
        return None;
    }
    if any(receipt_words(), toks)
        || any(payment_words(), toks)
        || any(advance_words(), toks)
        || any(capital_words(), toks)
        || any(account_nouns(), toks)
    {
        return None;
    }
    let has_number = toks.iter().any(|t| has_digit(&t.raw));
    if !(has_number || any(command_words(), toks) || any(make_words(), toks)) {
        return None;
    }
    let makes = any(make_words(), toks);
    let action = if (trip && (new_before(trip_nouns(), toks) || makes))
        && !any(expense_words(), toks)
    {
        DraftAction::TripNew
    } else if garden && !trip && (new_before(garden_nouns(), toks) || makes) {
        DraftAction::GardenNew
    } else if qist && !trip {
        DraftAction::GardenInstallment
    } else if trip && any(spoil_words(), toks) {
        DraftAction::TripWriteOff
    } else if (any(other_words(), toks) && any(dukan_words(), toks)) || any(sale_words(), toks) {
        if trip {
            DraftAction::TripOtherSale
        } else {
            DraftAction::GardenOtherSale
        }
    } else if garden && any(arrival_words(), toks) {
        DraftAction::GardenArrival
    } else if trip && any(purchase_words(), toks) {
        DraftAction::TripPurchase
    } else if garden && any(close_words(), toks) {
        DraftAction::GardenClose
    } else if any(expense_words(), toks) {
        if trip {
            DraftAction::TripCost
        } else {
            DraftAction::GardenCost
        }
    } else {
        return None;
    };
    Some(Request {
        intent: Intent::Direct(action),
        words: Vec::new(),
        // Empty on purpose: the numbers of these cards are read by their labels (`parse`), never
        // by the one-number rule of the other cards.
        numbers_text: String::new(),
        phone: None,
        opening_side: None,
        extras: vec![("typed", typed.to_owned())],
        lines: Vec::new(),
        day: None,
    })
}

// ---- what the words say ----------------------------------------------------------------------

/// One word of the request.
#[derive(Debug, Clone)]
struct Word {
    raw: String,
    key: String,
    /// True when a comma, a "aur" or the like ends the line after it.
    ends: bool,
}

fn words_of(typed: &str) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    let western = super::western_digits(typed);
    for (index, section) in parts_of(&western).into_iter().enumerate() {
        if index > 0
            && let Some(last) = out.last_mut()
        {
            last.ends = true;
        }
        for part in section.split_whitespace() {
            let raw = part
                .trim_matches(|c: char| {
                    matches!(
                        c,
                        ',' | ';' | ':' | '،' | '؛' | '.' | '!' | '"' | '\'' | '(' | ')'
                    )
                })
                .to_owned();
            let k = key(&raw);
            if raw.is_empty() || matches!(k.as_str(), "aur" | "and") || raw == "اور" {
                if let Some(last) = out.last_mut() {
                    last.ends = true;
                }
                continue;
            }
            out.push(Word {
                raw,
                key: k,
                ends: false,
            });
        }
    }
    drop_old_rate(&mut out);
    out
}

/// "usi rate 80 peti", "same rate": the rate is the one said before, so no rate follows. The two
/// words are taken out, and 80 is read as what it is.
fn drop_old_rate(words: &mut Vec<Word>) {
    let mut at = 0_usize;
    while at < words.len() {
        // "usi rate", and "... wale rate" unless it is the new one ("naye wale rate 1200").
        let same = words.get(at).is_some_and(|w| {
            !w.ends
                && (same_words().contains(&w.key)
                    || (wala_words().contains(&w.key)
                        && !at
                            .checked_sub(1)
                            .and_then(|i| words.get(i))
                            .is_some_and(|b| new_words().contains(&b.key))))
        });
        let rate = words
            .get(at.saturating_add(1))
            .filter(|w| rate_words().contains(&w.key))
            .map(|w| w.ends);
        if same && let Some(ends) = rate {
            words.drain(at..at.saturating_add(2));
            // A comma after "rate" still ends the part.
            if ends && let Some(before) = at.checked_sub(1).and_then(|i| words.get_mut(i)) {
                before.ends = true;
            }
        } else {
            at = at.saturating_add(1);
        }
    }
}

fn is_label(set: &HashSet<String>, words: &[Word], at: Option<usize>) -> bool {
    at.and_then(|i| words.get(i))
        .is_some_and(|w| set.contains(&w.key) || set.contains(&w.raw))
}

fn skippable(w: &Word) -> bool {
    filler_words().contains(&w.key) || extra_fillers().contains(&w.key) && !is_digit_word(w)
}

fn is_digit_word(w: &Word) -> bool {
    has_digit(&w.raw) && !is_phone(&w.raw)
}

/// The nearest word before `at`, in the same part of the message, that is not a filler.
fn before(words: &[Word], at: usize) -> Option<usize> {
    for i in (0..at).rev() {
        let word = words.get(i)?;
        if word.ends {
            return None;
        }
        if !skippable(word) {
            return Some(i);
        }
    }
    None
}

/// The nearest word from `from` on, in the same part of the message, that is not a filler.
fn after(words: &[Word], from: usize) -> Option<usize> {
    if from
        .checked_sub(1)
        .and_then(|i| words.get(i))
        .is_some_and(|w| w.ends)
    {
        return None;
    }
    for i in from..words.len() {
        let word = words.get(i)?;
        if !skippable(word) {
            return Some(i);
        }
        if word.ends {
            return None;
        }
    }
    None
}

/// A number with its unit words ("3 lakh 50 hazar"), from `at`: its text and where it ends. Words
/// that are not one number ("1200,80") are none.
fn number_at(words: &[Word], at: usize) -> Option<(String, NumberUnit, Option<i32>, usize)> {
    words.get(at).filter(|w| is_digit_word(w))?;
    let end = number_end(
        |i| words.get(i).is_some_and(|w| unit_words().contains(&w.key)),
        |i| words.get(i).is_some_and(is_digit_word),
        |i| {
            let word = |j: Option<usize>| j.and_then(|j| words.get(j));
            joins_hundreds(
                word(i.checked_sub(2)).map(|w| w.raw.as_str()),
                word(i.checked_sub(1)).map(|w| w.key.as_str()),
                words.get(i).map_or("", |w| w.raw.as_str()),
                words.get(i.saturating_add(1)).map(|w| w.key.as_str()),
            )
        },
        at,
    );
    let group = words
        .iter()
        .take(end)
        .skip(at)
        .map(|w| w.raw.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let mut found = figures::question_numbers(&group).into_iter();
    let first = found.next()?;
    found
        .next()
        .is_none()
        .then(|| (first.number.to_string(), first.unit, first.bps, end))
}

/// What a number is, by the word beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Label {
    Qty,
    Rate,
    Weight,
    Freight,
    Labour,
    Rent,
    Qist,
    /// A share, a place, a day, or a number the words do not settle: it fills no box.
    Ignore,
    Money,
}

/// True when the label word stands right after the number and is its own: not in front of another
/// number that has no word of its own ("80 rate 1200": the rate is 1200; "1200 rate 80 peti": it
/// is 1200, because 80 is the pieces).
fn label_after(set: &HashSet<String>, words: &[Word], end: usize) -> bool {
    let Some(next) = after(words, end) else {
        return false;
    };
    if !is_label(set, words, Some(next)) {
        return false;
    }
    if (is_label(freight_words(), words, Some(next)) || is_label(labour_words(), words, Some(next)))
        && is_label(
            apart_words(),
            words,
            next_word(words, next.saturating_add(1)),
        )
    {
        return false;
    }
    let Some(other) = after(words, next.saturating_add(1)) else {
        return true;
    };
    match number_at(words, other) {
        // The other number has a word of its own after it, so this word is ours. A rate word in
        // front of a number stays that number's unless it is a count ("80 rate 1200 kiraya").
        Some((_, _, _, other_end)) => {
            let own = next_word(words, other_end);
            is_label(pack_words(), words, own)
                || (!is_label(rate_words(), words, Some(next))
                    && [freight_words(), labour_words(), weight_words()]
                        .into_iter()
                        .any(|set| is_label(set, words, own)))
        }
        None => true,
    }
}

/// The word right after `end`, unless a comma ends the part before it.
fn next_word(words: &[Word], end: usize) -> Option<usize> {
    let last = end.checked_sub(1).and_then(|i| words.get(i))?;
    (!last.ends && end < words.len()).then_some(end)
}

/// True when the number is no amount: days, months, workers, land, a date or a place in a row.
fn is_not_money(words: &[Word], at: usize, end: usize) -> bool {
    let raw = words.get(at).map_or("", |w| w.raw.as_str());
    let date_before = at
        .checked_sub(1)
        .filter(|i| words.get(*i).is_some_and(|w| !w.ends));
    is_ordinal(raw)
        || is_date_like(raw)
        || is_label(not_money_words(), words, next_word(words, end))
        || is_label(date_words(), words, date_before)
}

/// True when a number that can be money starts at `at`.
fn money_number_at(words: &[Word], at: usize) -> bool {
    number_at(words, at).is_some_and(|(_, _, _, end)| !is_not_money(words, at, end))
}

fn rent_label(words: &[Word], at: usize) -> Option<Label> {
    if is_label(qist_words(), words, Some(at)) {
        Some(Label::Qist)
    } else if is_label(rent_words(), words, Some(at)) {
        Some(Label::Rent)
    } else {
        None
    }
}

/// Which box a number of a new garden is. A rent or قسط word between two numbers is given only
/// when the words are clear: "50000 کا ٹھیکہ 30000" is the first number's, "پہلی قسط 30000" the
/// second's, "50000 theka 30000" nobody's (the card asks).
fn rent_or_qist(words: &[Word], at: usize, end: usize) -> Label {
    let right_before =
        |label_at: usize, set: &HashSet<String>| is_label(set, words, label_at.checked_sub(1));
    if let Some(next) = after(words, end)
        && let Some(label) = rent_label(words, next)
    {
        let other = after(words, next.saturating_add(1)).filter(|i| money_number_at(words, *i));
        // "N کا ٹھیکہ": the word is this number's even when another number follows.
        let joined = next.checked_sub(1) == Some(end) && right_before(next, genitive_words());
        // "N theka 30000 qist": the other number has a word of its own.
        let other_has_own = other
            .and_then(|i| number_at(words, i))
            .and_then(|(_, _, _, e)| after(words, e))
            .is_some_and(|i| rent_label(words, i).is_some());
        if other.is_none() || joined || other_has_own {
            return label;
        }
    }
    if let Some(prev) = before(words, at)
        && let Some(label) = rent_label(words, prev)
    {
        // A number on the other side of the word, with no word of its own, may be its owner.
        let rival = before(words, prev).filter(|i| {
            let mut start = *i;
            while start > 0
                && words
                    .get(start)
                    .is_some_and(|w| unit_words().contains(&w.key))
            {
                start = start.saturating_sub(1);
            }
            words.get(start).is_some_and(is_digit_word)
                && before(words, start).is_none_or(|b| rent_label(words, b).is_none())
        });
        if rival.is_none() || right_before(prev, ordinal_words()) {
            return label;
        }
    }
    Label::Money
}

/// True when a rate word stands right before the number and has no number of its own before it
/// ("rate 1200 peti"). In "1400 ke rate 2 peti" the rate word is 1400's, and in "usi rate pe 80
/// peti" it does not stand beside the number.
fn rate_claims(words: &[Word], at: usize) -> bool {
    if words.get(at).is_some_and(|w| w.raw.starts_with('@')) {
        return true;
    }
    let Some(rate) = at.checked_sub(1).filter(|i| {
        is_label(rate_words(), words, Some(*i)) && words.get(*i).is_some_and(|w| !w.ends)
    }) else {
        return false;
    };
    !before(words, rate)
        .and_then(|i| words.get(i))
        .is_some_and(|w| is_digit_word(w) || unit_words().contains(&w.key))
}

/// "1200 per peti", "750 ki peti", "1200/peti": the price of one pack, never a count of packs.
fn per_pack(words: &[Word], at: usize, end: usize) -> bool {
    let in_word = words
        .get(at)
        .and_then(|w| w.raw.split_once('/'))
        .is_some_and(|(_, rest)| pack_words().contains(&key(rest)));
    in_word
        || next_word(words, end)
            .filter(|i| is_label(per_words(), words, Some(*i)))
            .and_then(|i| next_word(words, i.saturating_add(1)))
            .is_some_and(|i| is_label(pack_words(), words, Some(i)))
}

fn label_of(action: DraftAction, words: &[Word], at: usize, end: usize, unit: NumberUnit) -> Label {
    let raw = words.get(at).map_or("", |w| w.raw.as_str());
    if unit == NumberUnit::Percent
        || raw.contains('%')
        || is_label(percent_words(), words, after(words, end))
    {
        return Label::Ignore;
    }
    let lines = matches!(
        action,
        DraftAction::TripPurchase | DraftAction::GardenArrival
    );
    if per_pack(words, at, end) {
        // Freight or labour per pack is no box of the card: the box is the line's whole cost.
        let cost = [freight_words(), labour_words()].into_iter().any(|set| {
            is_label(set, words, before(words, at))
                || is_label(set, words, after(words, end.saturating_add(2)))
        });
        return if lines && !cost {
            Label::Rate
        } else {
            Label::Ignore
        };
    }
    let claimed = rate_claims(words, at);
    if is_label(pack_words(), words, next_word(words, end)) {
        return if claimed && lines {
            Label::Rate
        } else {
            Label::Qty
        };
    }
    if raw.starts_with('@') {
        return Label::Rate;
    }
    if !lines {
        // These cards have no rate box. A number beside a rate word is never their amount.
        if is_label(rate_words(), words, after(words, end))
            || is_label(rate_words(), words, before(words, at))
        {
            return Label::Rate;
        }
        return if action == DraftAction::GardenNew {
            rent_or_qist(words, at, end)
        } else {
            Label::Money
        };
    }
    // "rate 50 kilo", "50 rupay kilo": a price by weight or a weight? The card asks.
    let rupees = words
        .iter()
        .take(end)
        .skip(at)
        .any(|w| currency_words().contains(&w.key));
    if (claimed || rupees) && label_after(weight_words(), words, end) {
        return Label::Ignore;
    }
    // "rate 1200 kiraya 300 mazdoori": the rate word in front is this number's.
    if claimed {
        return Label::Rate;
    }
    // "80 rate 1200 kiraya": a rate word in front and a cost word behind. The card asks.
    if is_label(rate_words(), words, at.checked_sub(1))
        && (label_after(freight_words(), words, end) || label_after(labour_words(), words, end))
    {
        return Label::Ignore;
    }
    let labels: [(&HashSet<String>, Label); 4] = [
        (rate_words(), Label::Rate),
        (freight_words(), Label::Freight),
        (labour_words(), Label::Labour),
        (weight_words(), Label::Weight),
    ];
    // A word right after the number is its own before the word in front of it is.
    if let Some((_, label)) = labels.iter().find(|(set, _)| label_after(set, words, end)) {
        return *label;
    }
    labels
        .iter()
        .find(|(set, _)| is_label(set, words, before(words, at)))
        .map_or(Label::Money, |(_, label)| *label)
}

/// True when the words say the number was paid ("30000 nakad diye"): a "given" word of the same
/// part with no other number between, or one before it when no number stands before that.
fn is_given(words: &[Word], at: usize, end: usize) -> bool {
    let mut next = next_word(words, end);
    while let Some(word) = next.and_then(|i| words.get(i)) {
        if is_digit_word(word) {
            break;
        }
        if given_words().contains(&word.key) {
            return true;
        }
        next = next.and_then(|i| next_word(words, i.saturating_add(1)));
    }
    let mut given = false;
    for word in words.iter().take(at).rev() {
        if word.ends {
            break;
        }
        if is_digit_word(word) {
            return false;
        }
        given |= given_words().contains(&word.key);
    }
    given
}

/// True when a word says nothing about a name, an item or a market.
fn is_keyword(w: &Word) -> bool {
    let k = &w.key;
    let sets: [&HashSet<String>; 20] = [
        garden_nouns(),
        trip_nouns(),
        share_words(),
        qist_words(),
        new_words(),
        make_words(),
        other_words(),
        dukan_words(),
        sale_words(),
        arrival_words(),
        goods_words(),
        close_words(),
        purchase_words(),
        spoil_words(),
        rent_words(),
        rate_words(),
        weight_words(),
        pack_words(),
        percent_words(),
        extra_fillers(),
    ];
    sets.iter().any(|s| s.contains(k))
        || command_words().contains(k)
        || filler_words().contains(k)
        || unit_words().contains(k)
        || expense_words().contains(k)
        || pocket_words().contains(k)
        || label_words().contains(k)
}

/// `default` or `custom` when the words say it of the shares ("عام حصے", "apne hisse"), with the
/// places of those words. A lone "aam" is the fruit.
fn shares_phrase(words: &[Word]) -> (Option<&'static str>, HashSet<usize>) {
    let beside_share = |at: usize| {
        at.checked_sub(1)
            .into_iter()
            .chain([at.saturating_add(1)])
            .any(|i| words.get(i).is_some_and(|w| share_words().contains(&w.key)))
    };
    for (at, w) in words.iter().enumerate() {
        let said = if default_words().contains(&w.key) {
            Some("default")
        } else if custom_words().contains(&w.key) {
            Some("custom")
        } else {
            None
        };
        if let Some(said) = said
            && (beside_share(at) || matches!(w.key.as_str(), "default" | "custom"))
        {
            return (Some(said), HashSet::from([at]));
        }
    }
    (None, HashSet::new())
}

/// The shares the words give: a partner with the share and the source beside him. `partner_of`
/// says whether a word names one partner. Gives the places of the words it used.
fn shares_of(
    words: &[Word],
    partner_of: &dyn Fn(&str) -> Option<String>,
) -> (Vec<PartnerWords>, HashSet<usize>) {
    let mut partners: Vec<PartnerWords> = Vec::new();
    let mut used = HashSet::new();
    let mut current: Option<usize> = None;
    // Partners named since the last share, a share said before any partner, and any doubt.
    let mut early_places: Vec<usize> = Vec::new();
    let mut waiting = 0_usize;
    let mut early = false;
    let mut doubtful = false;
    let mut at = 0;
    while let Some(w) = words.get(at) {
        if !is_digit_word(w) && (!is_keyword(w) || w.raw.chars().count() == 1) {
            // A word is a partner only when a share or a source stands beside it.
            let near = words
                .iter()
                .skip(at.saturating_add(1))
                .take(3)
                .chain(at.checked_sub(1).and_then(|i| words.get(i)))
                .any(|n| {
                    is_digit_word(n)
                        || pocket_words().contains(&n.key)
                        || dukan_words().contains(&n.key)
                });
            if near && let Some(found) = partner_of(&w.raw) {
                let index = partners
                    .iter()
                    .position(|p| p.key == found)
                    .unwrap_or_else(|| {
                        partners.push(PartnerWords {
                            key: found,
                            share: None,
                            source: None,
                        });
                        partners.len().saturating_sub(1)
                    });
                current = Some(index);
                waiting = waiting.saturating_add(1);
                used.insert(at);
            }
        } else if let Some((text, unit, bps, end)) = number_at(words, at) {
            if is_not_money(words, at, end) {
                at = end;
                continue;
            }
            // A share is a percent, or a number not above 100.
            let share = match (unit, bps) {
                (NumberUnit::Percent, Some(bps)) => Some(super::percent_text(bps)),
                (NumberUnit::Plain, _) => text
                    .parse::<i64>()
                    .ok()
                    .filter(|n| (0..=100).contains(n))
                    .map(|n| n.to_string()),
                _ => None,
            };
            if let Some(share) = share {
                match current.and_then(|i| partners.get_mut(i)) {
                    Some(partner) if waiting == 1 && partner.share.is_none() => {
                        partner.share = Some(share);
                        used.extend(at..end);
                    }
                    // "الف ب 60 40": two names before a number, or a number to spare.
                    Some(_) => {
                        doubtful = true;
                        used.extend(at..end);
                    }
                    None => {
                        early = true;
                        early_places.extend(at..end);
                    }
                }
                waiting = 0;
            }
            at = end;
            continue;
        } else if let Some(partner) = current.and_then(|i| partners.get_mut(i)) {
            if pocket_words().contains(&w.key) {
                partner.source = Some("pocket");
            } else if dukan_words().contains(&w.key) && partner.source.is_none() {
                partner.source = Some("shop");
            }
        }
        at = at.saturating_add(1);
    }
    // Beside a partner, a number said too early is a share too: never the rent.
    if !partners.is_empty() {
        used.extend(early_places);
    }
    if doubtful || early {
        for partner in &mut partners {
            partner.share = None;
        }
    }
    partners.retain(|p| p.share.is_some() || p.source.is_some());
    (partners, used)
}

/// The partners an entry's words give a source ("ali jeb se"). The name and the source word are
/// used, so they are no garden, item or reason.
fn sources_of(
    words: &[Word],
    partner_of: &dyn Fn(&str) -> Option<String>,
) -> (Vec<PartnerWords>, HashSet<usize>) {
    let mut partners = Vec::new();
    let mut used = HashSet::new();
    for (at, w) in words.iter().enumerate() {
        if is_digit_word(w) || (is_keyword(w) && w.raw.chars().count() > 1) {
            continue;
        }
        // The source word stands within the three words after the name ("ali apni jeb se").
        let mut place = at;
        let mut said = None;
        for _ in 0..3 {
            let Some(next) = next_word(words, place.saturating_add(1)) else {
                break;
            };
            place = next;
            if is_label(pocket_words(), words, Some(place)) {
                said = Some("pocket");
                break;
            }
            if is_label(dukan_words(), words, Some(place)) {
                said = Some("shop");
                break;
            }
        }
        if let Some(source) = said
            && let Some(key) = partner_of(&w.raw)
        {
            partners.push(PartnerWords {
                key,
                share: None,
                source: Some(source),
            });
            used.extend([at, place]);
        }
    }
    (partners, used)
}

/// True for the cards of an entry that has a source for each partner.
#[must_use]
pub(in crate::draft) fn takes_sources(action: DraftAction) -> bool {
    matches!(
        action,
        DraftAction::GardenInstallment
            | DraftAction::GardenCost
            | DraftAction::TripCost
            | DraftAction::TripPurchase
    )
}

/// A bare number up to 100: a percent of a share, never the rent of a garden.
fn is_a_share_size(text: &str, unit: NumberUnit) -> bool {
    unit == NumberUnit::Plain && text.parse::<i64>().is_ok_and(|n| n <= 100)
}

/// What the words of a request say, for its card.
///
/// Example: `parse("safar mein 80 peti malta 1200 rate", TripPurchase, ..)` is one line of 80,
/// packing `peti`, item words `malta`, rate 1200.
pub(in crate::draft) fn parse(
    typed: &str,
    action: DraftAction,
    partner_of: &dyn Fn(&str) -> Option<String>,
) -> VentureWords {
    let words = words_of(typed);
    let mut out = VentureWords::default();
    let mut used = HashSet::new();
    if matches!(action, DraftAction::GardenNew | DraftAction::TripNew) {
        let (partners, taken) = shares_of(&words, partner_of);
        out.partners = partners;
        used = taken;
        let (shares, phrase) = shares_phrase(&words);
        out.shares = shares;
        used.extend(phrase);
        // "adnan aur usman aadha aadha": two partners named and half and half is 50 and 50.
        let half_at: Vec<usize> = words
            .iter()
            .enumerate()
            .filter(|(_, w)| half_words().contains(&w.key))
            .map(|(at, _)| at)
            .collect();
        // Not about shares when a number or an installment stands beside the pair: "4 lakh theka,
        // aadha aadha 2 qiston mein" is the rent paid in two halves.
        let about_shares = |first: usize| {
            let before = first.checked_sub(1).and_then(|i| words.get(i));
            let after = words.get(first.saturating_add(2));
            !before.is_some_and(is_digit_word)
                && !after.is_some_and(|n| {
                    is_digit_word(n)
                        || n.key.starts_with("qist")
                        || n.key.starts_with("kist")
                        || n.key.starts_with("hiss")
                        || qist_words().contains(&n.key)
                })
        };
        if out.partners.is_empty()
            && half_at.len() == 2
            && half_at.get(1) == half_at.first().map(|a| a.saturating_add(1)).as_ref()
            && half_at.first().is_some_and(|first| about_shares(*first))
        {
            used.extend(half_at.iter().copied());
            let mut named: Vec<(usize, String)> = Vec::new();
            for (at, w) in words.iter().enumerate() {
                if is_digit_word(w)
                    || (is_keyword(w) && w.raw.chars().count() > 1)
                    || half_words().contains(&w.key)
                {
                    continue;
                }
                if let Some(key) = partner_of(&w.raw)
                    && !named.iter().any(|(_, k)| *k == key)
                {
                    named.push((at, key));
                }
            }
            // The list of names right before the pair: "adnan, usman aur bilal aadha aadha". Each
            // name before the last ends with a comma or an "aur".
            let mut list: Vec<usize> = Vec::new();
            if let Some(mut at) = half_at.first().and_then(|first| first.checked_sub(1)) {
                list.push(at);
                while let Some(before) = at.checked_sub(1)
                    && words.get(before).is_some_and(|w| w.ends)
                {
                    list.push(before);
                    at = before;
                }
            }
            list.reverse();
            let partners_of_list: Vec<(usize, String)> = list
                .iter()
                .filter_map(|at| {
                    let key = partner_of(&words.get(*at)?.raw)?;
                    Some((*at, key))
                })
                .collect();
            // Only the names that are partners count: a name that is no partner is left out, and
            // asks nothing (Umar, PRD FR-12.29).
            used.extend(named.iter().map(|(at, _)| *at));
            if let [(_, first), (_, second)] = partners_of_list.as_slice()
                && first != second
            {
                out.partners = [first, second]
                    .into_iter()
                    .map(|key| PartnerWords {
                        key: key.clone(),
                        share: Some("50".to_owned()),
                        source: None,
                    })
                    .collect();
            } else if list.len() == 1 && named.is_empty() {
                // No partner named at all: half and half is the firm's two, said by the card.
                out.halves = true;
            }
            // One or three partners in the list: no share is made up, and the card asks.
        }
    } else if takes_sources(action) {
        (out.partners, used) = sources_of(&words, partner_of);
    }
    let mut line = LineWords::default();
    let mut in_reason = false;
    let mut at = 0;
    while let Some(w) = words.get(at) {
        let mut end = at.saturating_add(1);
        if used.contains(&at) {
            // A word of the shares: it is no name and no money.
        } else if let Some((text, unit, _, after_number)) = number_at(&words, at) {
            end = after_number;
            let label = if is_not_money(&words, at, end) {
                // "2 mahine", "12 killa": not an amount, and its word is no name either.
                if is_label(not_money_words(), &words, next_word(&words, end)) {
                    end = end.saturating_add(1);
                }
                Label::Ignore
            } else {
                label_of(action, &words, at, end, unit)
            };
            match label {
                Label::Qty => {
                    line.packing = next_word(&words, after_number)
                        .and_then(|i| words.get(i))
                        .map(|p| p.raw.clone());
                    line.put(label, text.clone());
                    out.say_qty(text);
                }
                Label::Rate | Label::Weight | Label::Freight | Label::Labour => {
                    line.put(label, text);
                }
                Label::Rent => out.rent = Some(text),
                Label::Qist => out.paid_now = Some(text),
                Label::Ignore => {}
                Label::Money => {
                    let next = next_word(&words, end);
                    if matches!(
                        action,
                        DraftAction::TripPurchase | DraftAction::GardenArrival
                    ) {
                        // "80 malta": a number right before a name of a line is its quantity.
                        // "1200 ke malta" is a price, so no word may stand between them.
                        // Only a bare number is a count: "1200 rupay", "rs 1200", "Rs.1200" and
                        // "1200/-" are money. A cost word is no item.
                        let bare = end == at.saturating_add(1)
                            && w.raw.chars().all(|c| c.is_ascii_digit() || c == ',')
                            && !is_label(currency_words(), &words, at.checked_sub(1));
                        let names_next = bare
                            && next.and_then(|i| words.get(i)).is_some_and(|n| {
                                !is_keyword(n)
                                    && !is_digit_word(n)
                                    && ![freight_words(), labour_words(), currency_words()]
                                        .into_iter()
                                        .any(|set| set.contains(&n.key))
                            });
                        if names_next && line.qty.is_none() {
                            line.qty = Some(text);
                            line.guessed_qty = true;
                        }
                    } else if action == DraftAction::TripWriteOff {
                        // "5 kharab" counts pieces; "5 hazar ka maal" is money, never a count.
                        if unit == NumberUnit::Plain
                            && end == at.saturating_add(1)
                            && !is_label(genitive_words(), &words, next)
                        {
                            out.say_qty(text);
                        }
                    } else if action != DraftAction::GardenNew {
                        out.money.push(text);
                    } else if !is_given(&words, at, end) && !is_a_share_size(&text, unit) {
                        // Money paid ("30000 de diye") is not the rent, and neither is a number
                        // small enough to be a share ("ali 60").
                        out.money.push(text);
                    }
                }
            }
        } else if label_words().contains(&w.key) {
            in_reason = true;
        } else if in_reason {
            if !command_words().contains(&w.key) {
                out.reason.push(w.raw.clone());
            }
        } else if reason_words().contains(&w.key)
            && matches!(action, DraftAction::GardenCost | DraftAction::TripCost)
        {
            out.reason.push(w.raw.clone());
        } else if !is_keyword(w)
            && !freight_words().contains(&w.key)
            && !labour_words().contains(&w.key)
        {
            out.names.push(w.raw.clone());
            line.names.push(w.raw.clone());
            let noun_at = |i: Option<usize>| {
                i.and_then(|i| words.get(i))
                    .is_some_and(|n| is_venture_noun(&n.raw))
            };
            if noun_at(at.checked_sub(1)) || noun_at(at.checked_add(1)) {
                out.beside_noun.push(w.raw.clone());
            }
        }
        let last = end.checked_sub(1).and_then(|i| words.get(i));
        if last.is_some_and(|l| l.ends) {
            in_reason = false;
            close_line(&mut out, &mut line);
        }
        at = end;
    }
    close_line(&mut out, &mut line);
    out
}

/// Ends the part being read. A part with no item belongs to the line before ("80 peti malta, rate
/// 1200"), unless it has a count of its own where that line has one. A part with no number is kept
/// for the next one (its item words come first).
fn close_line(out: &mut VentureWords, line: &mut LineWords) {
    let has_cost = line.freight.is_some() || line.labour.is_some();
    if !(line.has_numbers() || has_cost) {
        return;
    }
    if let Some(before) = out.lines.last_mut() {
        let own_count = line.qty.is_some() && before.qty.is_some() && !before.guessed_qty;
        let cost_only = !line.has_numbers();
        if cost_only || (line.names.is_empty() && !own_count) {
            before.absorb(std::mem::take(line));
            return;
        }
    }
    if line.has_numbers() {
        out.lines.push(std::mem::take(line));
    }
}

#[cfg(test)]
mod tests {
    use super::super::hear;
    use super::*;

    fn action(text: &str) -> Option<DraftAction> {
        match hear(text)?.intent {
            Intent::Direct(action) => Some(action),
            _ => None,
        }
    }

    fn no_partner(_: &str) -> Option<String> {
        None
    }

    /// Plan 114 19.1, RU-T12 and RU-G20, and the lead's ruling on "rate": a number is the whole
    /// sale only when his words call it the price of nothing.
    #[test]
    fn a_number_with_no_rate_word_is_the_whole_sale() {
        for (text, wanted) in [
            ("10 peti 18000 mein becha", Some("18000")),
            // The name of the goods stands right after the count: still the whole sale.
            // The name of the goods is a word the app does not know in this round (the next step
            // takes the item names from his books): the total is asked, not read.
            ("10 peti malta 18000 mein becha", None),
            (
                "safar ka 20 peti malta 30000 mein lahore wale ko becha",
                None,
            ),
            (
                "safar ka 20 peti malta 30000 mein lahore wali dukan pe becha",
                None,
            ),
            (
                "bagh wala maal mandi mein bech diya 5 peti 6000",
                Some("6000"),
            ),
            ("10 peti malta 1800 rate pe becha", None),
            ("10 peti malta 1800 ke hisab se becha", None),
            ("10 peti malta 1800 fi peti becha", None),
            ("10 peti malta 1800 per peti becha", None),
            ("10 peti malta 1800 wala becha", None),
            ("دس پیٹی مالٹا 1800 کے ریٹ پر بیچا", None),
        ] {
            assert_eq!(
                sale_total(text, DraftAction::TripOtherSale).as_deref(),
                wanted,
                "{text}"
            );
        }
    }

    /// True when the number is not taken as the total of the sale: the card asks it.
    fn not_the_total(text: &str, number: &str) -> bool {
        sale_total(text, DraftAction::TripOtherSale).as_deref() != Some(number)
    }

    /// The money reviews of 17-12-2026: only a sure form fills the total; every other way of
    /// saying the number asks it.
    #[test]
    fn the_total_of_a_sale_is_its_own_number_not_an_expense() {
        // With a second number said as an expense, the total is the other one ...
        for (text, wanted) in [
            ("5 peti 6000 mein becha, kharcha 1200", "6000"),
            ("5 peti 6000 mein becha, 1200 kharcha laga", "6000"),
            ("5 peti 6000 mein becha, خرچہ 1200", "6000"),
            ("kharcha 1200, 5 peti 6000 mein becha", "6000"),
        ] {
            assert_eq!(
                sale_total(text, DraftAction::TripOtherSale).as_deref(),
                Some(wanted),
                "{text}"
            );
        }
        // ... and when it cannot be told which is which, it is asked.
        for text in [
            "5 peti 6000 kharcha 1200",
            "5 peti 6000 laga 1200",
            "5 peti kharcha 1200 6000",
            "5 peti 1200 hua",
        ] {
            assert_eq!(sale_total(text, DraftAction::TripOtherSale), None, "{text}");
        }
    }

    #[test]
    fn a_total_is_filled_only_from_a_sure_form() {
        for text in [
            "5 peti 6000",
            "bagh wala maal mandi mein bech diya 5 peti 6000",
            "6000 mein becha",
            "safar ka maal 6000 mein becha",
            "5 peti bech diye total 6000",
            "5 peti kul 6000",
            "6000 total",
            "5 peti 6000 rupay",
            "rs 6000 mein becha",
            "maal 6000 ka becha",
            "1 peti 6000 mein becha",
            "5 peti 6,000 mein becha",
            "safar ka maal dosri dukan mein 5 peti 6000 mein becha",
            "سفر کا 4 پیٹی دوسری دکان میں 6000 میں بیچا",
            "5 peti 6000/- mein becha",
        ] {
            assert_eq!(
                sale_total(text, DraftAction::TripOtherSale).as_deref(),
                Some("6000"),
                "{text}"
            );
        }
        // A name before a shop, a garden or a trip is a word the app does not know: asked. (The
        // names templates are off after the review of 17-12-2026; the next step takes the names
        // from his books.)
        for text in [
            "lahore wali dukan pe 5 peti 6000 mein becha",
            "5 peti 6000 mein lahore wali dukan pe becha",
            "5 peti 6000 mein lahore ki dukan par becha",
            "5 peti 6000 mein lahore dukan pe becha",
            "pump bagh ka maal mandi mein bech diya 5 peti 6000",
            "pump wala bagh ka maal mandi mein bech diya 5 peti 6000",
            "multan wale safar ka maal 5 peti 6000 mein becha",
            "پمپ باغ کا مال منڈی میں بیچا 5 پیٹی 6000",
            // A word that is no name ("each", "half", "both"): never read as one.
            "5 peti 1200 mein harek dukan pe becha",
            "5 peti 6000 mein dono dukan pe becha",
            // An expense beside the sale: its number is never the total.
            "safar ka maal dusri dukan pe becha 5 peti kharcha 1200",
            "5 peti kharcha 1200 mein",
            "5 peti 1200 kharcha",
            "5 peti, 1200 kharcha laga",
            "5 peti, 1200 laga",
            "5 peti kharcha 1200 laga",
            "5 peti, kharch 1200 hua",
            "5 peti, خرچہ 1200",
            "5 peti 1200 hua",
            "5 peti 1200 hui",
            "5 peti, 1200 لگا",
            "5 peti 6000 kharcha 1200",
            // One total for two counts: asked.
            "5 peti 1200 mein 2 peti",
            "5 peti total 1200 mein 2 peti",
            "5 peti 6000 mein 3 peti",
            "bagh ka maal mandi mein bech diya 5 peti 1200 mein 2 peti",
        ] {
            assert_eq!(sale_total(text, DraftAction::TripOtherSale), None, "{text}");
        }
        // A name that is not at one of those places, and the words of a price or "one": asked. The
        // name of the goods after the count is asked in this round (NAME_OF_GOODS is off).
        for text in [
            "5 peti malta 6000",
            "5 peti malta 6000 mein becha",
            "5 peti sindhri aam 6000",
            "lahore wale ko 6000 mein becha",
            "پانچ کا نہیں، 5 پیٹی مالٹا 6000 میں بیچا",
            "5 peti malta price 6000",
            "5 peti malta daam 6000",
            "5 peti malta qeemat 6000",
            "5 peti malta unit 6000",
            "5 peti malta single 6000",
            "5 peti malta apiece 6000",
            "5 peti malta sava 6000",
            "5 peti malta har 6000",
            "5 peti malta ek 6000",
            "5 peti malta 6000 yaar",
            "5 peti malta 6000/peti",
            "5 peti 1200 wala rate",
            "5 peti 6000 yaar",
            "5 peti 6000/peti",
            "5 peti @6000",
            "5 peti 6000 price",
            "5 peti qeemat 6000",
        ] {
            assert_eq!(sale_total(text, DraftAction::TripOtherSale), None, "{text}");
        }
        for text in [
            "5 peti, peti ka 1200",
            "5 peti, ek peti 1200",
            "5 peti 1200 rupay kilo",
            "5 peti 1200 ke hisaab",
            "5 peti 1200 ke hisab se",
            "5 peti 1200 me ek peti",
            "5 peti 1200 mein ek",
            "5 peti 1200 rs peti",
            "5 peti 1200 rupe peti",
            "5 پیٹی 1200 روپے پیٹی",
            "5 peti 1200 bhaw",
            "5 peti 1200 ka hisab",
            "5 peti 1200 ka ek",
            "5 peti 1200 ki ek",
            "5 peti 1200 ki ek ek peti",
            "5 peti 1200 ke daam",
            "5 peti 1200 rupay man",
            "5 peti 1200 rupay mann",
            "5 peti 1200 rupay darjan",
            "5 peti 1200 ka kilo",
            "5 peti kilo 1200",
            "5 پیٹی 1200 روپے کلو",
            "5 peti, 12 so ki peti",
            "5 peti 1200, har peti",
            "5 peti 1200, peti ka",
            "5 peti 1200 wala",
            "peti 1200 mein becha",
            "peti pe 1200",
            "5 peti 1200 1 peti",
            "safar ka maal 5 peti bech diya kiraya 1500",
            "5 peti 1200 jora",
            "5 peti 1200 wazan pe",
        ] {
            let got = sale_total(text, DraftAction::TripOtherSale);
            assert_eq!(got, None, "{text}");
        }
    }

    /// The simple, everyday messages the lead asked for (17-12-2026): they must fill, so the closed
    /// rule costs no question where the Owner said everything plainly.
    #[test]
    fn everyday_messages_are_read_alone() {
        for (text, total) in [
            ("5 peti 6000", "6000"),
            ("6000 mein becha", "6000"),
            ("safar ka maal 6000 mein becha", "6000"),
            ("bagh ka maal mandi mein bech diya 5 peti 6000", "6000"),
            (
                "bagh ka maal mandi mein bech diya 5 peti 6000 rupay",
                "6000",
            ),
            (
                "safar ka maal 10 peti 15000 mein dusri dukan pe bech diya",
                "15000",
            ),
            ("5 peti bech diye total 6000", "6000"),
            ("kul 6000 mein 5 peti becha", "6000"),
            ("aaj 5 peti 6000 mein becha", "6000"),
            ("kal bagh ka maal 5 peti 6000 mein farokht kiya", "6000"),
            ("safar ka maal 8 peti 9000 mein becha", "9000"),
            ("5 peti 6000 mein dusri dukan par becha", "6000"),
        ] {
            assert_eq!(
                sale_total(text, DraftAction::TripOtherSale).as_deref(),
                Some(total),
                "{text}"
            );
        }
        for (text, freight) in [
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya 1500",
                "1500",
            ),
            ("safar pe 20 peti seb liye 1500 rate kiraya 2000", "2000"),
            ("kiraya 1500", "1500"),
            ("1500 kiraya diya", "1500"),
            ("kiraye ke 1500 rupay", "1500"),
            ("safar ka kiraya 800", "800"),
            ("bagh ka kiraya 1200", "1200"),
            ("aaj kiraya 700 diya", "700"),
            ("kiraya 2 hazar", "2000"),
            ("bagh ka kiraya 1200 diya", "1200"),
            ("safar ka kiraya 2500", "2500"),
        ] {
            assert_eq!(
                freight_of(text, DraftAction::TripPurchase).as_deref(),
                Some(freight),
                "{text}"
            );
        }
        // The names stay out of the freight where they would hide a number: asked.
        for text in [
            "safar pe 30 peti saib 900 kiraya",
            "lahore ka kiraya 150/peti",
            "pump bagh ka kiraya 150 per peti",
            "30 peti malta 1500 kiraya",
        ] {
            assert_eq!(freight_of(text, DraftAction::TripPurchase), None, "{text}");
        }
        // A name before a shop, a garden or a trip is never a price or a number.
        for text in [
            "5 peti 6000 mein daam dukan pe becha",
            "5 peti 6000 mein har dukan pe becha",
            "5 peti 6000 mein ek dukan pe becha",
            "5 peti 6000 mein 2 dukan pe becha",
            "5 peti 6000 mein price dukan pe becha",
            "har bagh ka maal 5 peti 6000 mein becha",
            "fi bagh ka maal 5 peti 6000 mein becha",
            "5 peti 6000 mein lahore@ dukan pe becha",
        ] {
            assert_eq!(sale_total(text, DraftAction::TripOtherSale), None, "{text}");
        }
    }

    #[test]
    fn a_number_has_one_place_and_the_freight_takes_only_its_own() {
        // The numbers of "safar pe 30 peti saib 900 rate kharide, kiraya 1500, mazdoori 1500" are
        // 30, 900, 1500 and 1500: the places 0 to 3. The freight takes place 2 and the labour is
        // place 3, although both have one value.
        for (text, freight, labour) in [
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya 1500, mazdoori 1500",
                vec![2],
                vec![3],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, mazdoori 1500, kiraya 1500",
                vec![3],
                vec![2],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide kiraya 1500 mazdoori 1500",
                vec![2],
                vec![3],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, mazdoori 600 kiraya 1500",
                vec![3],
                vec![2],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya 1500 aur mazdoori 600",
                vec![2],
                vec![3],
            ),
            (
                "سفر پہ 30 پیٹی سیب 900 ریٹ خریدے، کرایہ 1500، مزدوری 1500",
                vec![2],
                vec![3],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide kiraya 1500 mazdoori 600",
                vec![2],
                vec![3],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide mazdoori 600 kiraya 1500",
                vec![3],
                vec![2],
            ),
            // The numbers stand before their words: each word has its own (R2, R5).
            (
                "safar pe 30 peti saib 900 rate 1500 kiraya 600 mazdoori",
                vec![2],
                vec![3],
            ),
            (
                "safar pe 30 peti saib 900 rate, 600 mazdoori 1500 kiraya",
                vec![3],
                vec![2],
            ),
            (
                "سفر پہ 30 پیٹی سیب 900 ریٹ 1500 کرایہ 600 مزدوری",
                vec![2],
                vec![3],
            ),
            // No labour word: no labour place.
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya 1500",
                vec![2],
                vec![],
            ),
        ] {
            assert_eq!(freight_places(text), freight, "freight places of {text}");
            assert_eq!(labour_places(text), labour, "labour places of {text}");
        }
    }

    #[test]
    fn a_rate_with_the_value_of_the_freight_keeps_its_own_place() {
        // "safar pe 30 peti saib 1500 rate kharide, kiraya 1500": 30, 1500, 1500. The freight is
        // place 2, not place 1: the rate stands on its own number.
        assert_eq!(
            freight_places("safar pe 30 peti saib 1500 rate kharide, kiraya 1500"),
            vec![2]
        );
        assert_eq!(
            freight_places("safar pe 30 peti saib kharide, kiraya 1500 aur 1500 rate"),
            vec![1]
        );
        // R7: "900 rate 1500 kiraya": the 1500 is the freight's, said before its word.
        assert_eq!(
            freight_places("safar pe 30 peti saib 900 rate 1500 kiraya"),
            vec![2]
        );
        assert_eq!(
            freight_places("safar pe 30 peti saib 900 rate 1500 kiraya diya"),
            vec![2]
        );
    }

    #[test]
    fn only_the_freights_own_number_is_excused_as_a_place() {
        // The numbers of "safar pe 30 peti saib 900 rate kharide kiraya 50 fi peti 2000 qist di" are
        // 30, 900, 50 and 2000: the places 0 to 3. Only 50 is the freight's own.
        for (text, own) in [
            (
                "safar pe 30 peti saib 900 rate kharide kiraya 50 fi peti 2000 qist di",
                vec![2],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide kiraya 50 fi peti 2000 cash diye",
                vec![2],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya 150 per peti",
                vec![2],
            ),
            ("kiraya 150 per peti", vec![0]),
            ("safar pe 20 peti seb liye 1500 rate kiraya 2000", vec![2]),
            ("1500 kiraya, aur 800 qist", vec![0]),
            // "N <vehicle> number": the number after the vehicle is the freight's own too.
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya 2 trolley 1500",
                vec![3],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya 2 trolley 1500 diya",
                vec![3],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya 2 trolley 1500 rupay",
                vec![3],
            ),
            ("kiraya 2 tempo 1500", vec![1]),
            ("کرایہ 2 ٹرالی 1500", vec![1]),
            // Any other kind of word after it: an entry of its own, never taken.
            ("kiraya 2 trolley 1500 qist di", vec![0]),
            ("kiraya 150 qist 2000", vec![0]),
            ("kiraya 2 truck 1500", vec![0]),
            ("kiraya 2 trolley, 1500 qist di", vec![0]),
            ("kiraya 2 trolley 1500 aur 800 diye", vec![1]),
            // The sixth review (W9): a counting word between the freight word and its number, or
            // after it, never hides the number ...
            (
                "on trip bought 30 boxes saib at 900, freight of 150 for each box",
                vec![2],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya fi peti 150",
                vec![2],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya aadha 1500 ka",
                vec![2],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya 30 peti ka 1500",
                vec![3],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya 2 trolley ka 1500",
                vec![3],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya do 150",
                vec![2],
            ),
            // ... and a second amount after it is never taken for the freight: one number, one use.
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya 50 fi peti 2000 cash diye",
                vec![2],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya 50 fi peti 2000 diye",
                vec![2],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya fi peti 150, 2000 qist di",
                vec![2],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya aadha 1500 ka, mazdoori 300",
                vec![2],
            ),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya aadha 1500 ka mazdoori 300",
                vec![],
            ),
        ] {
            assert_eq!(freight_places(text), own, "{text}");
        }
    }

    #[test]
    fn freight_is_filled_only_from_a_sure_form() {
        for (text, wanted) in [
            ("kiraya 1500", "1500"),
            ("1500 kiraya diya", "1500"),
            ("kiraye ke 1500 rupay", "1500"),
            ("1500 ka kiraya laga", "1500"),
            ("kiraya bhi 1500 laga", "1500"),
            ("kul kiraya 1500", "1500"),
            ("freight 3000", "3000"),
            ("kiraya 2 hazar", "2000"),
            ("kiraya Rs.1500", "1500"),
            ("kiraya 1,500", "1500"),
            ("kiraya 1500/-", "1500"),
            ("safar ka kiraya 800 diya", "800"),
            ("safar pe kiraya 1500", "1500"),
            ("کرایہ 1500", "1500"),
            ("1500 روپے کرایہ دیا", "1500"),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya 1500",
                "1500",
            ),
            ("safar pe 30 peti saib 900 rate kharide kiraya 1500", "1500"),
            ("safar pe 20 peti seb liye 1500 rate kiraya 2000", "2000"),
        ] {
            let got = freight_of(text, DraftAction::TripPurchase);
            assert_eq!(got.as_deref(), Some(wanted), "{text}");
        }
        for text in [
            "kiraya 50 fi peti",
            "kiraya 150 per peti",
            "har peti ka kiraya 50",
            "har peti pe 150 kiraya",
            "peti ka kiraya 150",
            "1 peti ka kiraya 150",
            "kiraya 150 ek peti ka",
            "kiraya 150 ke hisab se",
            "safar pe 30 peti saib kiraya 1500",
            "rate 900 kiraya 1500",
            "kiraya 150/peti",
            "kiraya @150",
            "kiraya 1500/trolley",
            "freight 150/box",
            "kiraya 150 wala rate",
            "kiraya 150 rate",
            "safar pe 30 peti saib 900 rate kharide, kiraya 150, yaar, har peti ka",
            "safar pe 30 peti single kiraya 150",
            "safar pe 30 peti saib 900 kiraya",
            "kiraya 15.5",
            "کرایہ 150/پیٹی",
            // A unit right after the number: the freight of that unit, never the whole.
            "safar ka kiraya 150 peti",
            "safar ka kiraya 150 peti pe",
            "safar ka kiraya 150 nag dukan tak",
            "safar ka kiraya 150 nag wale safar ka",
            "kiraya ke 150 peti",
            "kiraya 150 kilo",
            "safar pe 30 peti saib 900 rate kharide, kiraya 150 peti ka",
            "kiraya 150, har peti",
            "kiraya 150, fi nag",
            "fi peti kiraya 150",
            "kiraya 2 trolley ka",
            "kiraya 500 trolley",
            "kiraya 2",
            "kiraya ka bhao 150",
            "kiraya rate 150",
            "har gari ka kiraya 5000",
            "gari wale ko kiraya 5000",
            "kiraya baad mein dunga",
            "kiraya samet",
            "kiraya alag 1500",
            "1200 kiraya 300",
            "1200 kiraya 300 mazdoori",
            "kiraya 1500 mazdoori 300",
            "kiraya 1500, kiraya baad mein",
            "kiraya 1500 aur wapsi ka kiraya 500",
            "rate 1200 kiraya",
            "150 kiraya man",
        ] {
            let got = freight_of(text, DraftAction::TripPurchase);
            assert_eq!(got, None, "{text}");
        }
    }

    #[test]
    fn a_second_entry_of_the_only_freight_is_that_freight() {
        let text = "safar pe 30 peti saib 900 rate kharide, kiraya 50 fi peti";
        assert!(is_only_freight(text, "q.n3"));
        assert!(!is_only_freight(text, "q.n2"));
        assert!(!is_only_freight(text, "q.n1"));
        // Equal values are told apart by their place.
        let twice = "safar pe 30 peti saib 900 rate, kiraya 900";
        assert!(is_only_freight(twice, "q.n3"));
        assert!(!is_only_freight(twice, "q.n2"));
        // Two freights: neither is "the" freight, so neither entry is dropped.
        assert!(!is_only_freight("kiraya 1500 aur kiraya 500", "q.n2"));
    }

    #[test]
    fn a_price_of_one_is_no_total_unless_it_is_called_the_total() {
        for (text, number, wanted) in [
            ("10 peti malta 1800 rate pe becha", "1800", true),
            ("10 peti 1800 rate pe total 18000 becha", "1800", true),
            ("10 peti 1800 rate pe total 18000 becha", "18000", false),
            ("10 peti 1800 rate pe kul 18000 mein becha", "18000", false),
            ("10 peti 18000 mein becha", "18000", false),
            ("10 peti malta 18000 mein becha", "18000", true),
        ] {
            assert_eq!(not_the_total(text, number), wanted, "{text} {number}");
        }
    }

    /// The money review of 17-12-2026: more ways to say a price of one, a total word beside a
    /// rate, and a freight that is not one freight of one line.
    #[test]
    fn a_price_said_another_way_is_no_total_and_an_unsure_freight_is_asked() {
        for text in [
            "10 peti malta becha, har peti 1800",
            "10 peti malta 1800 bhav pe becha",
            "10 peti malta 1800 fee peti becha",
            "10 peti malta becha, peti 1800 ki",
            "10 peti malta 1800 ki ek peti bechi",
            "100 kilo aam 120 rupay kilo becha",
            "دس پیٹی مالٹا ہر پیٹی 1800 میں بیچا",
        ] {
            let got = sale_total(text, DraftAction::TripOtherSale);
            assert_eq!(got, None, "{text}");
        }
        for (text, number) in [
            ("10 پیٹی مالٹا کل 1800 کے ریٹ پر بیچا", "1800"),
            ("malta 10 peti kul, 1800 rate pe becha", "1800"),
            ("10 peti malta har peti 1800 becha", "1800"),
        ] {
            assert!(not_the_total(text, number), "{text}");
        }
        assert!(!not_the_total(
            "10 peti 1800 rate total 18000 becha",
            "18000"
        ));
        assert!(not_the_total("10 peti total 1800 rate pe becha", "1800"));
        for text in [
            "safar pe 20 peti seb 1500 rate, 10 peti malta 1200 rate, kiraya 2000",
            "safar pe 20 peti seb liye 1500 rate, har peti ka kiraya 100",
            "safar pe 20 peti seb liye 1500 rate, kiraya 2 trolley ka",
            "safar pe 20 peti seb liye 30000 ke, kiraya baad mein dunga",
        ] {
            let got = freight_of(text, DraftAction::TripPurchase);
            assert_eq!(got, None, "{text}");
        }
    }

    #[test]
    fn freight_the_name_and_the_close_are_read_from_his_words() {
        for (text, wanted) in [
            ("safar pe 20 peti seb liye 1500 rate kiraya 2000", "2000"),
            (
                "safar pe 30 peti saib 900 rate kharide, kiraya 1500",
                "1500",
            ),
        ] {
            let got = freight_of(text, DraftAction::TripPurchase);
            assert_eq!(got.as_deref(), Some(wanted), "{text}");
        }
        let sentence = "bagh wala maal mandi mein bech diya";
        assert_eq!(name_in_a_sentence(sentence).as_deref(), Some(""));
        assert_eq!(name_in_a_sentence("pump wala bagh"), None);
        assert!(says_garden_close("pump wala bagh band kar do"));
        assert!(!says_garden_close("pump wala bagh ki qist 5000"));
    }

    #[test]
    fn every_card_of_the_gardens_and_the_trips_is_heard() {
        for (text, wanted) in [
            ("naya bagh shahpur 50000 ka", DraftAction::GardenNew),
            ("نیا باغ شاہ پور 50000 کا", DraftAction::GardenNew),
            ("shahpur bagh ki qist 5000", DraftAction::GardenInstallment),
            ("قسط 5000 لکھو", DraftAction::GardenInstallment),
            ("bagh ka kharcha 3000 spray", DraftAction::GardenCost),
            (
                "bagh ka maal dosri dukan mein 20 peti 15000",
                DraftAction::GardenOtherSale,
            ),
            ("bagh se maal aaya 50 peti aam", DraftAction::GardenArrival),
            ("bagh band karo", DraftAction::GardenClose),
            ("naya safar lahore", DraftAction::TripNew),
            (
                "safar mein khareedari 80 peti malta 1200 rate",
                DraftAction::TripPurchase,
            ),
            ("safar ka kharcha 4000 truck", DraftAction::TripCost),
            ("safar ka 30 peti becha 25000", DraftAction::TripOtherSale),
            ("safar ke 5 nag kharab likh do", DraftAction::TripWriteOff),
        ] {
            assert_eq!(action(text), Some(wanted), "{text}");
        }
    }

    #[test]
    fn other_words_are_not_taken_for_a_venture() {
        assert!(!matches!(
            hear("bagh ali se 5000 wasooli").map(|r| r.intent),
            Some(Intent::Direct(DraftAction::GardenInstallment))
        ));
        assert_eq!(action("bagh ka kharcha kitna hai"), None);
        assert_eq!(action("shahpur bagh"), None);
    }

    #[test]
    fn hazar_and_hundreds_are_one_rate_and_aadha_aadha_is_about_shares_only() {
        // "1 hazar 200" is 1,200: the rate takes all of it, not 1,000 and a loose 200.
        let said = parse(
            "safar mein khareedari 80 peti malta rate 1 hazar 200",
            DraftAction::TripPurchase,
            &no_partner,
        );
        assert_eq!(
            said.lines.first().and_then(|l| l.rate.as_deref()),
            Some("1200")
        );
        // The rent paid in two halves is no share of two partners.
        let said = parse(
            "naya bagh shahpur 4 lakh theka aadha aadha 2 qiston mein",
            DraftAction::GardenNew,
            &|_: &str| Some("s1".to_owned()),
        );
        assert!(said.partners.is_empty() && !said.halves, "{said:?}");
        // A name in the list that is no partner is left out: 50 and 50 to the two real partners.
        let said = parse(
            "naya safar multan adnan, usman aur bilal aadha aadha",
            DraftAction::TripNew,
            &|w: &str| matches!(w, "adnan" | "usman").then(|| format!("s-{w}")),
        );
        assert_eq!(
            said.partners
                .iter()
                .map(|p| (p.key.as_str(), p.share.as_deref()))
                .collect::<Vec<_>>(),
            [("s-adnan", Some("50")), ("s-usman", Some("50"))],
            "{said:?}"
        );
        // The two partners of the list, each 50.
        let said = parse(
            "naya safar okara mandi adnan aur usman aadha aadha",
            DraftAction::TripNew,
            &|w: &str| matches!(w, "adnan" | "usman").then(|| format!("s-{w}")),
        );
        assert_eq!(said.partners.len(), 2, "{said:?}");
        // Half and half with no name is the firm's two, said by the card.
        let said = parse(
            "naya safar multan aadha aadha",
            DraftAction::TripNew,
            &no_partner,
        );
        assert!(said.partners.is_empty() && said.halves, "{said:?}");
    }

    #[test]
    fn a_number_goes_to_the_box_its_word_names() {
        let new = parse(
            "naya bagh shahpur 50000 ka, pehli qist 30000",
            DraftAction::GardenNew,
            &no_partner,
        );
        assert_eq!(new.money, vec!["50000"]);
        assert_eq!(new.paid_now.as_deref(), Some("30000"));
        assert_eq!(new.names, vec!["shahpur"]);

        let buy = parse(
            "safar mein khareedari 80 peti malta 1200 rate, kiraya 4000, kela 40 peti rate 900",
            DraftAction::TripPurchase,
            &no_partner,
        );
        assert_eq!(buy.lines.len(), 2, "{buy:#?}");
        assert_eq!(buy.lines[0].qty.as_deref(), Some("80"));
        assert_eq!(buy.lines[0].rate.as_deref(), Some("1200"));
        assert_eq!(buy.lines[0].freight.as_deref(), Some("4000"));
        assert_eq!(buy.lines[0].names, vec!["malta"]);
        assert_eq!(buy.lines[1].qty.as_deref(), Some("40"));
        assert_eq!(buy.lines[1].rate.as_deref(), Some("900"));
        assert_eq!(buy.lines[1].names, vec!["kela"]);
        // "at 1500" is a rate (WT04), and the freight beside it stays the freight.
        let at = parse(
            "Faisalabad trip: bought 20 bags of potato at 1500, freight 3000",
            DraftAction::TripPurchase,
            &no_partner,
        );
        assert_eq!(at.lines.len(), 1, "{at:#?}");
        assert_eq!(at.lines[0].rate.as_deref(), Some("1500"), "{at:#?}");
        assert_eq!(at.lines[0].freight.as_deref(), Some("3000"), "{at:#?}");
        // A number with no word is never a rate.
        let bare = parse(
            "safar 80 malta 1200",
            DraftAction::TripPurchase,
            &no_partner,
        );
        assert_eq!(bare.lines[0].qty.as_deref(), Some("80"));
        assert_eq!(bare.lines[0].rate, None);

        let sale = parse(
            "bagh ka maal dosri dukan mein 20 peti 15 hazar mein becha",
            DraftAction::GardenOtherSale,
            &no_partner,
        );
        assert_eq!(sale.qty.as_deref(), Some("20"));
        assert_eq!(sale.money, vec!["15000"]);

        // A word between two numbers goes to the right one.
        for text in ["safar 80 rate 1200", "safar 1200 rate 80 peti"] {
            let line = parse(text, DraftAction::TripPurchase, &no_partner).lines;
            assert_eq!(line[0].rate.as_deref(), Some("1200"), "{text}");
        }
        let new = parse(
            "naya bagh 50000 ka pehli qist 30000",
            DraftAction::GardenNew,
            &no_partner,
        );
        assert_eq!(new.money, vec!["50000"]);
        assert_eq!(new.paid_now.as_deref(), Some("30000"));
    }

    #[test]
    fn a_number_that_is_not_that_money_never_fills_a_money_box() {
        // A rate is never the amount of a sale.
        for text in [
            "bagh ka maal dosri dukan mein 20 peti 750 rate se becha",
            "safar ka 30 peti becha 800 bhao",
            "safar ka 30 peti 750 rate 15000 mein becha",
        ] {
            let said = parse(text, DraftAction::TripOtherSale, &no_partner);
            assert!(said.money.is_empty(), "{text}: {:?}", said.money);
        }
        // Days, months, workers and dates are no amounts.
        for text in [
            "shahpur bagh ki qist 2 mahine baad",
            "shahpur bagh ki qist 15 tarikh",
            "bagh ka kharcha 2 mazdoor",
            "bagh ki qist 12-10",
        ] {
            let said = parse(text, DraftAction::GardenInstallment, &no_partner);
            assert!(said.money.is_empty(), "{text}: {:?}", said.money);
        }
        let land = parse(
            "naya bagh shahpur 12 killa banao",
            DraftAction::GardenNew,
            &no_partner,
        );
        assert!(land.money.is_empty() && land.rent.is_none());
        assert_eq!(land.names, vec!["shahpur"]);
        let given = parse(
            "naya bagh shahpur banao, 30000 de diye",
            DraftAction::GardenNew,
            &no_partner,
        );
        assert!(given.money.is_empty() && given.rent.is_none());
        // Urdu digits are numbers.
        let urdu = parse("قسط ۵۰۰۰", DraftAction::GardenInstallment, &no_partner);
        assert_eq!(urdu.money, vec!["5000"]);
    }

    #[test]
    fn a_price_of_one_pack_is_never_the_count() {
        for (text, qty, rate) in [
            (
                "safar mein malta 1200 ki peti, 80 peti",
                Some("80"),
                Some("1200"),
            ),
            (
                "safar mein malta rate 1200 per peti 80 peti",
                Some("80"),
                Some("1200"),
            ),
            (
                "safar mein mazdoori 10 rupay per peti, 80 peti malta rate 1200",
                Some("80"),
                Some("1200"),
            ),
            ("safar mein 1200 ke malta 80 peti", Some("80"), None),
            ("safar mein naye rate pe 80 peti malta", Some("80"), None),
            ("safar mein usi rate pe 80 peti malta", Some("80"), None),
            (
                "safar mein malta 80 peti, rate 1200",
                Some("80"),
                Some("1200"),
            ),
            (
                "safar mein malta 80 peti,rate 1200",
                Some("80"),
                Some("1200"),
            ),
            ("safar mein malta rate 1200 peti", None, Some("1200")),
        ] {
            let said = parse(text, DraftAction::TripPurchase, &no_partner);
            assert_eq!(said.lines.len(), 1, "{text}: {:?}", said.lines);
            assert_eq!(said.lines[0].qty.as_deref(), qty, "{text}");
            assert_eq!(said.lines[0].rate.as_deref(), rate, "{text}");
        }
        // A price said before the fruit is no count, also with no other number.
        let price = parse(
            "safar mein khareedari 1200 ke malta",
            DraftAction::TripPurchase,
            &no_partner,
        );
        assert!(price.lines.iter().all(|l| l.qty.is_none()), "{price:?}");
        let said = parse(
            "safar ka maal dosri dukan mein 750 ki peti becha, 20 peti",
            DraftAction::TripOtherSale,
            &no_partner,
        );
        assert_eq!(said.qty.as_deref(), Some("20"));
        assert!(said.money.is_empty(), "{:?}", said.money);
    }

    #[test]
    fn an_old_rate_rupees_and_cost_words_are_never_a_count() {
        for text in [
            "safar mein usi rate 80 peti malta khareedi",
            "safar mein wahi rate 80 peti malta khareedi",
            "safar mein pichle rate 80 peti malta",
            "safar mein same rate 80 peti malta",
            "سفر میں اسی ریٹ 80 پیٹی مالٹا خریدی",
            "safar mein wahi wala rate 80 peti malta",
            "safar mein pichle safar wale rate 80 peti malta",
        ] {
            let lines = parse(text, DraftAction::TripPurchase, &no_partner).lines;
            assert_eq!(lines[0].qty.as_deref(), Some("80"), "{text}: {lines:?}");
            assert_eq!(lines[0].rate, None, "{text}");
        }
        for text in [
            "safar mein 1200 rupay malta khareeda",
            "safar mein rs 1200 malta khareeda",
            "سفر میں 1200 روپے مالٹا خریدا",
            "safar mein Rs.1200 malta khareeda",
            "safar mein 1200/- malta khareeda",
        ] {
            let lines = parse(text, DraftAction::TripPurchase, &no_partner).lines;
            assert!(lines.iter().all(|l| l.qty.is_none()), "{text}: {lines:?}");
        }
        let lines = parse(
            "safar mein khareedari malta 1200 kiraya 300 mazdoori",
            DraftAction::TripPurchase,
            &no_partner,
        )
        .lines;
        assert!(lines.iter().all(|l| l.qty.is_none()), "{lines:?}");
        let lines = parse(
            "safar 80 peti malta, 1200 kiraya 300 mazdoori",
            DraftAction::TripPurchase,
            &no_partner,
        )
        .lines;
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0].qty.as_deref(), Some("80"));
        assert_eq!(
            (lines[0].freight.as_deref(), lines[0].labour.as_deref()),
            (Some("1200"), Some("300"))
        );
        for (text, name) in [
            ("shah ji ne qist 5000 di", "shah"),
            ("shah sahab ne qist 5000 di", "shah"),
            ("شاہ صاحب نے قسط 5000 دی", "شاہ"),
        ] {
            assert!(says_paid_by(text, name), "{text}");
        }
        assert!(!says_paid_by("shah pur ki qist 5000", "shah"));
        for text in [
            "safar mein malta 80 rate 1200 kiraya alag",
            "safar mein malta 80 rate 1200 mazdoori alag",
            "safar mein malta 80 rate 1200 kiraya samet",
        ] {
            let lines = parse(text, DraftAction::TripPurchase, &no_partner).lines;
            assert_eq!(lines[0].rate.as_deref(), Some("1200"), "{text}: {lines:?}");
            assert_eq!(
                (lines[0].freight.as_deref(), lines[0].labour.as_deref()),
                (None, None),
                "{text}"
            );
        }
        for text in [
            "safar mein malta 80 rate 1200 kiraya",
            "safar mein malta 80 rate 1200 kiraya ke sath",
        ] {
            let lines = parse(text, DraftAction::TripPurchase, &no_partner).lines;
            assert!(
                lines
                    .iter()
                    .all(|l| l.freight.is_none() && l.rate.as_deref() != Some("80")),
                "{text}: {lines:?}"
            );
        }
        assert!(says_money_came("shah ji ki qist 5000 mili"));
    }

    #[test]
    fn two_counts_or_two_rates_are_asked() {
        for (text, action) in [
            (
                "safar ke 80 peti mein se 5 peti kharab",
                DraftAction::TripWriteOff,
            ),
            (
                "bagh ka maal 20 peti mein se 5 peti dosri dukan mein becha 3000",
                DraftAction::GardenOtherSale,
            ),
        ] {
            assert_eq!(parse(text, action, &no_partner).qty, None, "{text}");
        }
        let two = parse(
            "safar 80 peti malta 1200 rate 40 peti kela 900 rate",
            DraftAction::TripPurchase,
            &no_partner,
        );
        assert!(
            two.lines
                .iter()
                .all(|l| l.qty.is_none() && l.rate.is_none()),
            "{:?}",
            two.lines
        );
        // A comma with no space still ends the part, and a thousands comma does not.
        for text in [
            "safar 80 peti malta rate 1200,40 peti kela rate 900",
            "safar 80 peti malta rate 1,200,40 peti kela rate 900",
            "safar 80 peti malta rate 1200,kela 40 peti rate 900",
        ] {
            let lines = parse(text, DraftAction::TripPurchase, &no_partner).lines;
            assert_eq!(lines.len(), 2, "{text}: {lines:?}");
            assert_eq!(lines[0].rate.as_deref(), Some("1200"), "{text}");
            assert_eq!(lines[1].qty.as_deref(), Some("40"), "{text}");
            assert_eq!(lines[1].rate.as_deref(), Some("900"), "{text}");
        }
        let weight = parse(
            "safar mein malta 80 peti rate 50 kilo",
            DraftAction::TripPurchase,
            &no_partner,
        );
        assert_eq!(weight.lines[0].weight, None);
        assert_eq!(weight.lines[0].rate, None);
        let off = parse(
            "safar ka 5 hazar ka maal kharab",
            DraftAction::TripWriteOff,
            &no_partner,
        );
        assert_eq!(off.qty, None);
        let off = parse("safar ke 5 kharab", DraftAction::TripWriteOff, &no_partner);
        assert_eq!(off.qty.as_deref(), Some("5"));
    }

    #[test]
    fn paid_money_and_share_sizes_are_never_the_rent() {
        let partner_of = |word: &str| matches!(word, "ali" | "bilal").then(|| word.to_owned());
        for text in [
            "naya bagh shahpur banao, 30000 nakad diye",
            "naya bagh shahpur banao, 30000 pehle diye",
            "naya bagh shahpur, 60 ali 40 bilal",
            "naya bagh shahpur zaid 60",
        ] {
            let said = parse(text, DraftAction::GardenNew, &partner_of);
            assert!(said.money.is_empty(), "{text}: {:?}", said.money);
            assert_eq!(said.rent, None, "{text}");
        }
        let said = parse(
            "naya bagh shahpur 50000 ka 20000 de diye",
            DraftAction::GardenNew,
            &no_partner,
        );
        assert_eq!(said.money, ["50000"]);
    }

    #[test]
    fn an_entry_takes_the_source_said_for_a_partner() {
        let partner_of = |word: &str| (word == "ali").then(|| "s1".to_owned());
        let said = parse(
            "shahpur bagh ki qist 5000 ali jeb se",
            DraftAction::GardenInstallment,
            &partner_of,
        );
        assert_eq!(said.partners[0].source, Some("pocket"));
        assert_eq!(said.names, ["shahpur"]);
        assert_eq!(said.money, ["5000"]);
    }

    #[test]
    fn a_rent_word_between_two_numbers_is_given_only_when_clear() {
        for (text, rent, paid) in [
            (
                "نیا باغ شاہ پور 50000 کا ٹھیکہ 30000 دیے",
                Some("50000"),
                None,
            ),
            ("naya bagh shahpur 80000 theka 2 saal", Some("80000"), None),
            (
                "naya bagh shahpur theka 50000 qist 30000",
                Some("50000"),
                Some("30000"),
            ),
            ("naya bagh shahpur 30000 theka 50000", None, None),
        ] {
            let said = parse(text, DraftAction::GardenNew, &no_partner);
            assert_eq!(said.rent.as_deref(), rent, "{text}");
            assert_eq!(said.paid_now.as_deref(), paid, "{text}");
        }
        let two = parse(
            "naya bagh shahpur 30000 theka 50000",
            DraftAction::GardenNew,
            &no_partner,
        );
        assert_eq!(two.money.len(), 2, "two bare numbers: the card asks");
    }

    #[test]
    fn shares_said_as_a_list_are_asked_not_matched_by_place() {
        let partner_of = |word: &str| matches!(word, "الف" | "ب" | "ج").then(|| word.to_owned());
        for text in [
            "الف ب ج 40 30 30",
            "الف دکان سے، ب جیب سے، 60 40",
            "60 الف 40 ب",
        ] {
            let said = parse(text, DraftAction::TripNew, &partner_of);
            assert!(
                said.partners.iter().all(|p| p.share.is_none()),
                "{text}: {:?}",
                said.partners.iter().map(|p| &p.share).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn a_fruit_is_never_read_as_a_command_or_as_the_shares() {
        assert_eq!(
            action("bagh se maal aaya 20 peti banana"),
            Some(DraftAction::GardenArrival)
        );
        let mango = parse(
            "bagh se maal aaya 50 peti aam",
            DraftAction::GardenArrival,
            &no_partner,
        );
        assert_eq!(mango.lines[0].names, vec!["aam"]);
        let said = parse(
            "naya safar lahore aam hisse",
            DraftAction::TripNew,
            &no_partner,
        );
        assert_eq!(said.shares, Some("default"));
        assert_eq!(said.names, vec!["lahore"]);
    }

    #[test]
    fn the_shares_are_read_with_their_partner_and_source() {
        let partner_of = |word: &str| match word {
            "الف" => Some("s1".to_owned()),
            "ب" => Some("s2".to_owned()),
            _ => None,
        };
        let got = parse(
            "الف 60 فیصد دکان سے، ب 40 اپنی جیب سے",
            DraftAction::GardenNew,
            &partner_of,
        );
        assert_eq!(
            got.partners,
            vec![
                PartnerWords {
                    key: "s1".into(),
                    share: Some("60".into()),
                    source: Some("shop"),
                },
                PartnerWords {
                    key: "s2".into(),
                    share: Some("40".into()),
                    source: Some("pocket"),
                },
            ]
        );
        assert!(got.money.is_empty(), "{:?}", got.money);
    }
}
