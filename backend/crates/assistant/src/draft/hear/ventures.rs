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
