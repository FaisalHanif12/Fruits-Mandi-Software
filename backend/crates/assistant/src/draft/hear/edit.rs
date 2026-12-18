//! What the app understands of an edit request without the model (PRD FR-7.95, plan 113 Sections
//! 4.2, 5.1 and 24). Pure: it reads words, never the books.
//!
//! Words are an edit only when they point at something that is already saved: the entry's number
//! ("wasooli 14 ki raqam 9000"), "... wali ..." ("akram ki aaj wali wasooli 9000 kar do"), "... ki
//! raqam ..." or an edit word. A cancel or a delete is never an edit (rule W1), and a question is
//! never one.
//!
//! No number is ever made up: the new value is the one number left after the words that name the
//! entry are set aside. Two left, or a decimal, is no value, and the card keeps the saved one
//! (rule W7).
//!
//! Example: "akram ki 10000 wali wasooli 9000 kar do" is a وصولی, saved amount 10000, party words
//! `akram`, new value `9000`.

use std::collections::HashSet;
use std::sync::OnceLock;

use mandi_services::domain::figures::{self, NumberUnit};

use super::{
    Token, advance_words, any, balance_words, capital_words, command_words, expense_words,
    filler_words, has_digit, is_code, is_date_like, is_phone, joins_hundreds, key, number_end,
    out_words, partner_words, payment_words, percent_text, receipt_words, return_words, set,
    shop_words, tokens, trailing_command, unit_words, western_digits,
};
use crate::draft::DraftAction;

/// The day the words give for the entry they mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Day {
    /// "aaj".
    Today,
    /// "kal": in an edit it is yesterday.
    Yesterday,
    /// A typed date. Without a year it is a date of this year.
    On {
        /// The day of the month.
        day: u32,
        /// The month.
        month: u32,
        /// The year, when typed.
        year: Option<i32>,
    },
}

/// What the words say must change.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Said {
    /// The new amount (or the new value of a rule), as the digits of the Owner's one number.
    pub value: Option<String>,
    /// The value was said as a percent, so a rule's method becomes percent too.
    pub percent: bool,
    /// Named boxes: the key of the box and the words for it.
    pub boxes: Vec<(&'static str, String)>,
    /// The words ask for another date. Dates never change (PRD FR-7.96).
    pub date_change: bool,
}

/// What kind of saved thing the words mean.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A voucher or a پھل entry, of one of these kinds.
    Entries(Vec<DraftAction>),
    /// A record of the انڈکس that is an account.
    Account,
    /// A record of one list.
    List(DraftAction),
    /// A commission rule.
    Rule,
}

/// A clear edit request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditRequest {
    /// What it means.
    pub target: Target,
    /// The entry's number in its series.
    pub number: Option<i64>,
    /// The entry's day.
    pub day: Option<Day>,
    /// The amount the entry has now ("10000 wali").
    pub old_amount: Option<i64>,
    /// The words of the party, head, partner or record.
    pub words: Vec<String>,
    /// What must change.
    pub said: Said,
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
        "kisne",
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
        "dikhaen",
        "batao",
        "bataen",
        "bataye",
        "show",
        "tell",
        "کتنا",
        "کتنی",
        "کتنے",
        "کب",
        "کیا",
        "کون",
        "کس",
        "کیوں",
        "کیسے",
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
// "bijli wala kharcha 3500 likho" writes a new one.
words!(
    write_words,
    [
        "likho",
        "likh",
        "likhein",
        "darj",
        "dalo",
        "daalo",
        "lagao",
        "لکھو",
        "لکھیں",
        "درج"
    ]
);
words!(
    wali_words,
    ["wali", "waali", "wala", "wale", "والی", "والا", "والے"]
);
words!(number_words, ["number", "nambar", "numbar", "num", "نمبر"]);
words!(
    link_words,
    [
        "ki", "ka", "ke", "ko", "mein", "mai", "me", "کی", "کا", "کے", "کو", "میں"
    ]
);
words!(possessives, ["ki", "ka", "ke", "کی", "کا", "کے"]);
// "kharche ko 3500 kar do": the closing that sets the value of one that exists.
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
// "ans ki wasooli mein 2000 aur jor do": the words that add to an entry.
words!(
    adding_words,
    ["jor", "jod", "jodo", "jorna", "add", "جوڑ", "جوڑو"]
);
// The entry before the last one, said before the kind: "ans ki pichli wasooli 5000 kar do".
words!(
    earlier_words,
    [
        "pichli",
        "pichla",
        "pichle",
        "pehli",
        "pehla",
        "aakhri",
        "akhri",
        "last",
        "previous",
        "purani",
        "purana",
        "پچھلی",
        "پچھلا",
        "پچھلے",
        "آخری",
        "پرانی",
        "پرانا"
    ]
);
// A word that says an entry is wrong: it asks to change one, never to write a new one.
words!(wrong_words, ["galat", "ghalat", "غلط"]);
// Words of "make it right" that are also plain words: they ask for a change only with "kar do".
words!(
    soft_edit_words,
    [
        "theek", "thik", "durust", "sahi", "correct", "ٹھیک", "درست", "صحیح"
    ]
);
words!(percent_words, ["percent", "pct", "fisad", "feesad", "فیصد"]);
// "kela item ka english naam ...": the name box of a list record.
words!(naam_words, ["naam", "nam", "name", "نام"]);
words!(english_words, ["english", "angrezi", "inglish", "انگریزی"]);
words!(urdu_words, ["urdu", "اردو"]);
words!(today_words, ["aaj", "aj", "today", "آج"]);
words!(yesterday_words, ["kal", "yesterday", "کل"]);
// A day said by a distance, a week day or a month name: the app does not work it out.
words!(
    unreadable_day_words,
    [
        "parson",
        "parso",
        "pehle",
        "pehlay",
        "pehly",
        "ago",
        "last",
        "pichle",
        "pichlay",
        "pichli",
        "guzishta",
        "somwar",
        "mangal",
        "budh",
        "jumerat",
        "jumma",
        "juma",
        "itwar",
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
        "پرسوں",
        "پہلے",
        "پچھلے",
        "پچھلی",
        "گزشتہ",
        "منگل",
        "بدھ",
        "جمعرات",
        "جمعہ",
        "اتوار"
    ]
);
/// The month a name gives: "december", "dec", "دسمبر". "mar" and "may" are no month names (they are
/// ordinary words).
fn month_of(word_key: &str) -> Option<u32> {
    static MONTHS: OnceLock<Vec<(String, u32)>> = OnceLock::new();
    MONTHS
        .get_or_init(|| {
            let names: [(&[&str], u32); 12] = [
                (&["january", "jan", "janwari", "جنوری"], 1),
                (&["february", "feb", "farwari", "فروری"], 2),
                (&["march", "مارچ"], 3),
                (&["april", "apr", "اپریل"], 4),
                (&["مئی"], 5),
                (&["june", "jun", "جون"], 6),
                (&["july", "jul", "جولائی"], 7),
                (&["august", "aug", "اگست"], 8),
                (&["september", "sept", "sep", "ستمبر"], 9),
                (&["october", "oct", "اکتوبر"], 10),
                (&["november", "nov", "نومبر"], 11),
                (&["december", "dec", "دسمبر"], 12),
            ];
            names
                .iter()
                .flat_map(|(words, month)| words.iter().map(|w| (key(w), *month)))
                .collect()
        })
        .iter()
        .find(|(name, _)| name == word_key)
        .map(|(_, month)| *month)
}

/// A day number of one or two digits.
fn day_number(toks: &[Token], at: usize) -> Option<u32> {
    let t = toks.get(at)?;
    (t.raw.len() <= 2 && t.raw.bytes().all(|b| b.is_ascii_digit()))
        .then(|| t.raw.parse().ok())
        .flatten()
        .filter(|n| (1..=31).contains(n))
}

// Beside a day these make it a range or a start: "1 se 15 october", "15 october se".
words!(range_words, ["se", "tak", "to", "till", "from", "سے", "تک"]);

/// A day said with a month name: "15 december", "december 15", "15 dec 2026". Gives the places of
/// its words and the day. The day is `None` for a month with no day number, two months, or a range.
fn month_day(toks: &[Token]) -> Option<(Vec<usize>, Option<Day>)> {
    let months: Vec<(usize, u32)> = toks
        .iter()
        .enumerate()
        .filter_map(|(i, t)| month_of(&t.key).map(|m| (i, m)))
        .collect();
    let (at, month) = *months.first()?;
    if months.len() > 1 {
        return Some((months.iter().map(|(i, _)| *i).collect(), None));
    }
    let year_at = |i: usize| {
        toks.get(i)
            .filter(|t| t.raw.len() == 4)
            .and_then(|t| t.raw.parse::<i32>().ok())
            .filter(|y| (2000..=2100).contains(y))
            .map(|y| (i, y))
    };
    let before = at
        .checked_sub(1)
        .and_then(|i| day_number(toks, i).map(|d| (i, d)));
    let after = day_number(toks, at.saturating_add(1)).map(|d| (at.saturating_add(1), d));
    let (mut places, day, last) = match (before, after) {
        (Some((i, d)), _) => (vec![i, at], Some(d), at),
        (None, Some((i, d))) => (vec![at, i], Some(d), i),
        (None, None) => return Some((vec![at], None)),
    };
    let year = year_at(last.saturating_add(1));
    if let Some((i, _)) = year {
        places.push(i);
    }
    // A range ("1 se 15 october") or a start ("15 october se") is no one day.
    let first = places.iter().copied().min().unwrap_or(at);
    let end = places.iter().copied().max().unwrap_or(at);
    let ranged_before = first.checked_sub(2).is_some_and(|i| {
        day_number(toks, i).is_some() && is_in(toks, i.saturating_add(1), range_words())
    });
    let ranged = ranged_before || is_in(toks, end.saturating_add(1), range_words());
    let day = day.filter(|_| !ranged).map(|day| Day::On {
        day,
        month,
        year: year.map(|(_, y)| y),
    });
    Some((places, day))
}

// Beside "05-10" these make it a day.
words!(
    person_marks,
    ["ke", "ko", "se", "ne", "کے", "کو", "سے", "نے"]
);
words!(day_marks, ["ko", "wali", "کو", "والی"]);

/// True when the date-like word at `at` is meant as a day: it has a year, or a day word or a date
/// label stands beside it.
fn stands_as_a_day(toks: &[Token], at: usize) -> bool {
    let year = toks
        .get(at)
        .is_some_and(|t| t.raw.split(['-', '/']).count() == 3);
    let before = at.checked_sub(1).and_then(|i| toks.get(i));
    let after = toks.get(at.saturating_add(1));
    year || before.is_some_and(|t| date_labels().contains(&t.key))
        || after.is_some_and(|t| day_marks().contains(&t.key) || date_labels().contains(&t.key))
}

// After کل these show yesterday.
words!(time_words, ["کو", "ہی", "شام", "صبح", "رات", "دوپہر"]);
// After a leading کل these show "total".
words!(
    total_words,
    [
        "رقم",
        "ملا",
        "بقایا",
        "حساب",
        "پیسے",
        "وصولی",
        "ادائیگی",
        "خرچ",
        "خرچہ",
        "مال",
        "پیشگی",
        "ادھار",
        "کمیشن",
        "بکری",
        "جمع",
        "بنام"
    ]
);
words!(
    date_labels,
    ["tarikh", "tareekh", "tareeq", "date", "تاریخ"]
);
words!(
    instead_words,
    [
        "jagah",
        "jaga",
        "bajaye",
        "bjaye",
        "nahi",
        "nahin",
        "بجائے",
        "جگہ",
        "نہیں"
    ]
);
// "5000 nahi 6000 wasooli" with no word of an edit is a self-correction of a new entry.
words!(plain_no_words, ["nahi", "nahin", "نہیں"]);
// "10000 nahi 12000 thi": the words that say what it was, right after the amount it was.
words!(
    fact_words,
    [
        "thi", "tha", "the", "thee", "thay", "hai", "hain", "تھی", "تھا", "تھے", "ہے", "ہیں"
    ]
);
// Words of the sentence that name nothing.
words!(
    sentence_words,
    [
        "wo",
        "woh",
        "jo",
        "asal",
        "asli",
        "darasal",
        "اصل",
        "دراصل",
        "usko",
        "isko",
        "uski",
        "iski",
        "uska",
        "iska",
        "karni",
        "karna",
        "karein",
        "karain",
        "thi",
        "tha",
        "thay",
        "hui",
        "hua",
        "huwa",
        "gayi",
        "gaya",
        "gai",
        "likhi",
        "likha",
        "sirf",
        "bas",
        "ho",
        "hoga",
        "hogi",
        "honi",
        "chahiye",
        "chahye",
        "entry",
        "andraj",
        "voucher",
        "ghalat",
        "galat",
        "غلط",
        "وہ",
        "جو",
        "تھی",
        "تھا",
        "ہو",
        "گئی",
        "گیا",
        "اندراج",
        "کرنی",
        "کرنا",
        "چاہیے"
    ]
);
words!(amount_names, ["raqam", "rakam", "amount", "رقم"]);
words!(
    general_kind,
    [
        "journal", "jarnal", "jaizal", "jernal", "general", "جنرل", "جرنل"
    ]
);
words!(
    lent_kind,
    ["udhar", "udhaar", "qarz", "qarza", "loan", "ادھار", "قرض"]
);
words!(fruit_kind, ["phal", "fruit", "پھل"]);
words!(alag_kind, ["alag", "الگ"]);
words!(
    khata_noun,
    [
        "khata",
        "khaata",
        "khatay",
        "account",
        "ledger",
        "کھاتہ",
        "کھاتا",
        "کھاتے"
    ]
);
words!(
    rule_kind,
    ["rule", "rules", "usool", "usul", "qaida", "اصول", "قاعدہ"]
);
words!(
    charge_names,
    [
        "commission",
        "kamishan",
        "comission",
        "laga",
        "mazdoori",
        "munshiana",
        "کمیشن",
        "لاگا",
        "مزدوری",
        "منشیانہ"
    ]
);
words!(item_noun, ["item", "jins", "جنس", "آئٹم"]);
words!(packing_noun, ["packing", "پیکنگ"]);
words!(city_noun, ["city", "shehar", "shahar", "شہر"]);
words!(store_noun, ["store", "godam", "گودام", "سٹور"]);
words!(head_noun, ["head", "mad", "مد", "ہیڈ"]);
words!(adda_noun, ["adda", "اڈا", "اڈہ"]);
words!(marka_noun, ["marka", "مارکہ"]);
words!(staff_noun, ["staff", "mulazim", "ملازم", "عملہ"]);
words!(narration_noun, ["ibarat", "عبارت"]);

/// The words that name a box, and the box.
fn box_of_label(word: &str) -> Option<&'static str> {
    static LABELS: OnceLock<Vec<(&'static str, HashSet<String>)>> = OnceLock::new();
    LABELS
        .get_or_init(|| {
            vec![
                (
                    "narration",
                    set(&["tafseel", "tafsil", "narration", "detail", "تفصیل"]),
                ),
                ("reason", set(&["wajah", "wajh", "reason", "وجہ"])),
                ("phone1", set(&["phone", "fon", "mobile", "فون", "موبائل"])),
                ("address", set(&["pata", "address", "پتہ", "پتا"])),
                ("credit_limit", set(&["limit", "had", "حد", "لمٹ"])),
                ("note", set(&["note", "نوٹ"])),
                ("tag", set(&["tag", "lahqa", "ٹیگ", "لاحقہ"])),
                ("rate", set(&["rate", "bhao", "bhaao", "ریٹ", "بھاؤ"])),
                (
                    "qty",
                    set(&["tadad", "qty", "quantity", "nag", "تعداد", "نگ"]),
                ),
                ("weight", set(&["wazan", "weight", "وزن"])),
                ("deduction", set(&["katoti", "deduction", "کٹوتی"])),
            ]
        })
        .iter()
        .find(|(_, words)| words.contains(word))
        .map(|(key, _)| *key)
}

/// A box of a number: its words are one number.
fn is_number_box(key: &str) -> bool {
    matches!(
        key,
        "credit_limit" | "rate" | "qty" | "weight" | "deduction"
    )
}

fn type_words() -> [&'static HashSet<String>; 8] {
    [
        receipt_words(),
        payment_words(),
        advance_words(),
        expense_words(),
        capital_words(),
        general_kind(),
        lent_kind(),
        fruit_kind(),
    ]
}

fn is_type_word(word: &str) -> bool {
    type_words().iter().any(|set| set.contains(word))
}

/// The kinds of entry the words name, or `None` for no kind or two of them.
fn kinds_of(toks: &[Token]) -> Option<Vec<DraftAction>> {
    let back = any(return_words(), toks);
    let mut found: Vec<Vec<DraftAction>> = Vec::new();
    if any(receipt_words(), toks) {
        found.push(vec![DraftAction::Receipt]);
    }
    if any(payment_words(), toks) {
        found.push(vec![DraftAction::Payment]);
    }
    if any(advance_words(), toks) {
        found.push(vec![DraftAction::Advance]);
    }
    if any(expense_words(), toks) {
        found.push(if any(partner_words(), toks) {
            vec![if back {
                DraftAction::PersonalReturn
            } else {
                DraftAction::PersonalExpense
            }]
        } else if any(shop_words(), toks) {
            vec![DraftAction::ShopExpense]
        } else {
            vec![DraftAction::ShopExpense, DraftAction::PersonalExpense]
        });
    }
    if any(capital_words(), toks) {
        found.push(if any(out_words(), toks) {
            vec![DraftAction::CapitalOut]
        } else {
            vec![DraftAction::CapitalIn, DraftAction::CapitalOut]
        });
    }
    if any(general_kind(), toks) {
        found.push(vec![DraftAction::General]);
    }
    if any(lent_kind(), toks) {
        found.push(vec![if back {
            DraftAction::MoneyLentReturn
        } else {
            DraftAction::MoneyLent
        }]);
    }
    if any(fruit_kind(), toks) {
        found.push(vec![DraftAction::Fruit]);
    }
    if any(alag_kind(), toks) && any(khata_noun(), toks) {
        found.push(vec![DraftAction::KhataOut, DraftAction::KhataIn]);
    }
    if found.len() == 1 { found.pop() } else { None }
}

fn list_of(toks: &[Token]) -> Option<DraftAction> {
    [
        (item_noun(), DraftAction::Item),
        (packing_noun(), DraftAction::Packing),
        (city_noun(), DraftAction::City),
        (store_noun(), DraftAction::Store),
        (head_noun(), DraftAction::ExpenseHead),
        (adda_noun(), DraftAction::Adda),
        (marka_noun(), DraftAction::Marka),
        (staff_noun(), DraftAction::Staff),
        (narration_noun(), DraftAction::Narration),
    ]
    .into_iter()
    .find(|(set, _)| any(set, toks))
    .map(|(_, action)| action)
}

fn at(toks: &[Token], index: usize) -> Option<&Token> {
    toks.get(index)
}

fn is_in(toks: &[Token], index: usize, set: &HashSet<String>) -> bool {
    toks.get(index).is_some_and(|t| set.contains(&t.key))
}

/// A word with a digit that is not a phone, a code or a date: a number, perhaps with its unit
/// stuck to it.
fn is_amount_token(t: &Token) -> bool {
    has_digit(&t.raw) && !is_phone(&t.raw) && !is_code(&t.raw) && !is_date_like(&t.raw)
}

/// Where the number at `from` ends, with its unit words.
fn end_of_number(toks: &[Token], from: usize) -> usize {
    number_end(
        |i| is_in(toks, i, unit_words()),
        |i| at(toks, i).is_some_and(is_amount_token),
        |i| {
            let word = |j: Option<usize>| j.and_then(|j| toks.get(j));
            joins_hundreds(
                word(i.checked_sub(2)).map(|t| t.raw.as_str()),
                word(i.checked_sub(1)).map(|t| t.key.as_str()),
                toks.get(i).map_or("", |t| t.raw.as_str()),
                toks.get(i.saturating_add(1)).map(|t| t.key.as_str()),
            )
        },
        from,
    )
}

fn joined(toks: &[Token], from: usize, to: usize) -> String {
    toks.iter()
        .skip(from)
        .take(to.saturating_sub(from))
        .map(|t| t.raw.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The one plain number of a text, as the number reader reads it.
fn one_number(text: &str) -> Option<i64> {
    let mut found = figures::question_numbers(text)
        .into_iter()
        .filter(|n| matches!(n.unit, NumberUnit::Plain | NumberUnit::Amount));
    let first = found.next()?;
    found.next().is_none().then_some(first.number)
}

fn date_of(raw: &str) -> Option<Day> {
    let mut parts = raw.split(['-', '/']);
    let day = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok()?;
    let year = match parts.next() {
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

/// No decimal at all, or one that is exactly the number that was read ("2.5" of "2.5 percent").
fn is_the_only_decimal(decimals: &[&str], read: &str) -> bool {
    match decimals {
        [] => true,
        [one] => read
            .strip_prefix(one)
            .is_some_and(|after| !after.starts_with(|c: char| c.is_ascii_digit() || c == '.')),
        _ => false,
    }
}

/// "ki jagah", "jagah", "nahi" at `at_word`: the number before it is the one to be replaced.
fn is_instead(toks: &[Token], at_word: usize) -> bool {
    is_in(toks, at_word, instead_words())
        || ((is_in(toks, at_word, possessives()) || is_in(toks, at_word, link_words()))
            && is_in(toks, at_word.saturating_add(1), instead_words()))
}

/// The day the words give for a new entry: `None` when they name no day, `Some(None)` when they
/// name one the app cannot read ("5 tareekh", "parson", two dates).
///
/// Example: `day_of_words("kal akram se 5000 aaye")` is `Some(Some(Day::Yesterday))`.
#[must_use]
pub fn day_of_words(input: &str) -> Option<Option<Day>> {
    let toks = tokens(&western_digits(input));
    let dates: Vec<(usize, &Token)> = toks
        .iter()
        .enumerate()
        .filter(|(_, t)| is_date_like(&t.raw))
        .collect();
    match dates.as_slice() {
        [] => {}
        // "05-10" is a day only beside a day word: "2-3 baar", "1/2 peti" and "5-6 log" are not.
        [(at, one)] if stands_as_a_day(&toks, *at) => return Some(date_of(&one.raw)),
        _ => return Some(None),
    }
    if let Some((_, day)) = month_day(&toks) {
        return Some(day);
    }
    // کل is "yesterday" or "total". It is yesterday when a time word follows it, or when it opens
    // the message and no money word follows.
    let total = toks.iter().enumerate().any(|(at, token)| {
        token.raw == "کل"
            && !toks.get(at.saturating_add(1)).is_some_and(|next| {
                time_words().contains(&next.key)
                    || (at == 0 && !has_digit(&next.raw) && !total_words().contains(&next.key))
            })
    });
    // "5 ko" is a day of the month with no month.
    let day_only = toks.windows(2).any(|pair| match pair {
        [first, next] => {
            matches!(first.raw.parse::<u8>(), Ok(1..=31))
                && matches!(next.raw.as_str(), "ko" | "کو")
        }
        _ => false,
    });
    // "pichle baqaye se kaat lo": the balance before is no day.
    let unreadable = toks.iter().enumerate().any(|(at, token)| {
        unreadable_day_words().contains(&token.key)
            && !(matches!(token.key.as_str(), "pichle" | "pichlay" | "pichli")
                && toks
                    .get(at.saturating_add(1))
                    .is_some_and(|next| balance_words().contains(&next.key)))
    });
    if total || day_only || unreadable {
        Some(None)
    } else if any(yesterday_words(), &toks) {
        Some(Some(Day::Yesterday))
    } else if any(today_words(), &toks) {
        Some(Some(Day::Today))
    } else {
        any(date_labels(), &toks).then_some(None)
    }
}

/// True when the words ask to cancel or delete.
#[must_use]
pub fn asks_to_cancel(input: &str) -> bool {
    any(cancel_words(), &tokens(input))
}

/// The words without their dates, so a day's digits are never read as an amount or a number.
#[must_use]
pub fn without_dates(input: &str) -> String {
    let western = western_digits(input);
    western
        .split_whitespace()
        .filter(|word| !is_date_like(word.trim_end_matches(['.', ',', '۔'])))
        .collect::<Vec<_>>()
        .join(" ")
}

/// True when the words ask to change an entry that exists: "badal do", "galat hai", "theek karo". A
/// request that says so never opens a new entry card (plan 113 Section 6: an edit saved as a new
/// entry would post the money twice).
///
/// Example: `says_edit("akram se 5000 wasooli, 6000 kar do galat tha")` is true;
/// `says_edit("theek hai, akram se 5000 wasooli likho")` is false.
#[must_use]
pub fn says_edit(input: &str) -> bool {
    let toks = tokens(&western_digits(input));
    let words = toks.iter().enumerate().any(|(i, t)| {
        let strong = (edit_words().contains(&t.key) && !soft_edit_words().contains(&t.key))
            || wrong_words().contains(&t.key);
        let soft = soft_edit_words().contains(&t.key)
            && (i.saturating_add(1)..=i.saturating_add(2)).any(|j| is_in(&toks, j, set_words()));
        strong || soft
    });
    words || sets_an_entry(&toks) || super::adds_into_an_entry(input)
}

words!(entry_nouns, ["entry", "entries", "indraj", "اندراج"]);

/// Where an amount closed with "kar do" stands, and how the kind of entry is said before it:
/// `Ko` for "<kind> [entry] ko N kar do", `Ka` for "<owner> ka <kind> N kar do" with the place of the
/// word that names the kind.
enum SetShape {
    Ko,
    Ka { kind: usize, number: usize },
}

fn set_shape(toks: &[Token]) -> Option<SetShape> {
    let kind_at = |at: usize| {
        toks.get(at)
            .is_some_and(|t| is_type_word(&t.key) || khata_noun().contains(&t.key))
    };
    toks.iter().enumerate().find_map(|(i, t)| {
        if !is_amount_token(t) || !is_in(toks, end_of_number(toks, i), set_words()) {
            return None;
        }
        let before = i.checked_sub(1)?;
        if is_in(toks, before, ko_words()) {
            // "<kind> [entry] ko N kar do": a kind of entry stands within three words before "ko".
            return (before.saturating_sub(3)..before)
                .any(|j| kind_at(j) || is_in(toks, j, entry_nouns()))
                .then_some(SetShape::Ko);
        }
        // "<owner> ka <kind> N kar do": the kind stands right before the amount, after "ka". The old
        // amount may stand between them ("faisal ki 17000 peshgi 18000 kar do").
        let owned = (1..=before).any(|from| {
            is_in(toks, from.saturating_sub(1), possessives())
                && (from == before
                    // "ans ki pichli wasooli 5000 kar do": the one before it.
                    || (from.saturating_add(1) == before && is_in(toks, from, earlier_words()))
                    || (toks.get(from).is_some_and(is_amount_token)
                        && end_of_number(toks, from) == before))
        });
        // "pichli wasooli 18000 kar do": the earlier word stands right before the kind.
        let earlier = before
            .checked_sub(1)
            .is_some_and(|b| is_in(toks, b, earlier_words()));
        ((kind_at(before) || is_in(toks, before, entry_nouns())) && (owned || earlier)).then_some(
            SetShape::Ka {
                kind: before,
                number: i,
            },
        )
    })
}

/// "wasooli ko 3000 kar do", "general entry ko 900 kar do", "family khata ki entry ko 12000 kar do",
/// "partner A ka sarmaya 120000 kar do": the kind of an entry that exists and an amount closed with
/// "kar do". It changes an entry that is saved, so it is never a new card (plan 114 E6). A name
/// before "se" or "ko" and then the amount ("rahim ko 5000 kar do") is no such shape. An expense said
/// with "ka" ("bijli ka kharcha 1200 kar do") is two-way: see [`two_way_expense`].
fn sets_an_entry(toks: &[Token]) -> bool {
    match set_shape(toks) {
        Some(SetShape::Ko) => true,
        Some(SetShape::Ka { kind, .. }) => !is_in(toks, kind, expense_words()),
        None => false,
    }
}

/// True for "wo 10k nahi 9k thi": one amount, "nahi", and the amount it should be, with no kind of
/// entry and no name in the words. Said right after a save, it corrects that entry (RU-E27).
///
/// Example: `corrects_an_amount("wo 10k nahi 9k thi")` is true; `corrects_an_amount("haroon se 5000
/// nahi 6000 wasooli")` is false (it names a kind).
#[must_use]
pub fn corrects_an_amount(input: &str) -> bool {
    let toks = tokens(&western_digits(input));
    let amounts: Vec<usize> = toks
        .iter()
        .enumerate()
        .filter(|(_, t)| is_amount_token(t))
        .map(|(i, _)| i)
        .collect();
    let [first, second] = amounts.as_slice() else {
        return false;
    };
    is_in(&toks, end_of_number(&toks, *first), plain_no_words())
        && end_of_number(&toks, *first).saturating_add(1) <= *second
        && !toks.iter().any(|t| is_type_word(&t.key))
        && name_words(&toks, &vec![false; toks.len()]).iter().all(|w| {
            matches!(
                w.as_str(),
                "wo" | "woh" | "thi" | "tha" | "the" | "hai" | "ye" | "yeh"
            )
        })
}

/// "ehsan ki payment 1 lakh kar do": the kind of a money entry, its owner and an amount closed with
/// "kar do", and nothing that names one entry (no "ko", no "aaj", no "pichli", no number). With a
/// saved entry of his it changes that one; with none it is a new line (lead, 13-12-2026). `None`
/// for any other words.
#[must_use]
pub fn loose_set(input: &str) -> Option<EditRequest> {
    let toks = tokens(&western_digits(input));
    if !matches!(set_shape(&toks), Some(SetShape::Ka { .. }))
        || any(earlier_words(), &toks)
        || any(today_words(), &toks)
        || any(yesterday_words(), &toks)
        || any(wali_words(), &toks)
        || any(edit_words(), &toks)
        || toks.iter().any(|t| is_date_like(&t.raw))
    {
        return None;
    }
    let request = hear_edit(input)?;
    let money = matches!(&request.target, Target::Entries(kinds) if kinds.iter().all(|kind| {
        matches!(kind, DraftAction::Receipt | DraftAction::Payment | DraftAction::Advance)
    }));
    (money
        && request.number.is_none()
        && request.day.is_none()
        && request.old_amount.is_none()
        && !request.words.is_empty()
        && request.said.value.is_some())
    .then_some(request)
}

/// "bijli ka kharcha 1200 kar do": a new expense of 1200, or the saved one set to 1200. It is neither
/// by itself, so the words are read as "bijli ka kharcha ko 1200 kar do": the request that looks for
/// the saved expense. `None` for any other words. The caller opens the saved expense when it finds
/// one, and takes the words for a new expense when it finds none (plan 114 E6).
#[must_use]
pub fn two_way_expense(input: &str) -> Option<EditRequest> {
    let toks = tokens(&western_digits(input));
    let Some(SetShape::Ka { kind, number }) = set_shape(&toks) else {
        return None;
    };
    if !is_in(&toks, kind, expense_words()) {
        return None;
    }
    let mut words: Vec<&str> = toks.iter().map(|t| t.raw.as_str()).collect();
    words.insert(number, "ko");
    hear_edit(&words.join(" "))
}

/// [`two_way_expense`] for a line of a list whose header says خرچہ, so the line names no kind:
/// under "kharche:", "bijli ka 1200 kar do" is "bijli ka kharcha 1200 kar do".
#[must_use]
pub fn two_way_expense_line(input: &str) -> Option<EditRequest> {
    two_way_expense(input).or_else(|| {
        let toks = tokens(&western_digits(input));
        let (number, _) = toks.iter().enumerate().find(|(i, t)| {
            is_amount_token(t)
                && is_in(&toks, end_of_number(&toks, *i), set_words())
                && i.checked_sub(1)
                    .is_some_and(|b| is_in(&toks, b, possessives()))
        })?;
        let mut words: Vec<&str> = toks.iter().map(|t| t.raw.as_str()).collect();
        words.insert(number, "kharcha");
        two_way_expense(&words.join(" "))
    })
}

/// The words without the day they say ("5 October", "05-10-2026", "kal"), so the day is no name and
/// no amount of a new entry. `day_of_words` reads the day itself.
#[must_use]
pub fn without_day_words(input: &str) -> String {
    let western = western_digits(input);
    let toks = tokens(&western);
    let mut drop = vec![false; toks.len()];
    for (i, t) in toks.iter().enumerate() {
        if is_date_like(&t.raw)
            && let Some(slot) = drop.get_mut(i)
        {
            *slot = true;
        }
    }
    if let Some((places, _)) = month_day(&toks) {
        for i in places {
            if let Some(slot) = drop.get_mut(i) {
                *slot = true;
            }
        }
    }
    let said = day_of_words(input);
    for (i, t) in toks.iter().enumerate() {
        let word = (matches!(said, Some(Some(Day::Today))) && today_words().contains(&t.key))
            || (matches!(said, Some(Some(Day::Yesterday))) && yesterday_words().contains(&t.key));
        if word && let Some(slot) = drop.get_mut(i) {
            *slot = true;
        }
    }
    toks.iter()
        .zip(drop)
        .filter(|(_, dropped)| !dropped)
        .map(|(t, _)| t.raw.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The numbers a word of a date holds, as the number reader reads them, or `None` when the word is
/// no date of the calendar: "05-10-2026" is 5, 10 and 2026, "10-1200" is no date, "2026-10-10" is
/// 2026, 10 and 10, "10.10.2026" is the year only (the reader takes "10.10" for a decimal), and a day
/// or a year read beside a month word is the number itself.
fn date_values(raw: &str) -> Option<Vec<i64>> {
    let split = |seps: &[char]| -> Option<Vec<i64>> {
        raw.split(seps)
            .map(|part| {
                (!part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
                    .then(|| part.parse::<i64>().ok())
                    .flatten()
            })
            .collect()
    };
    let day = |n: &i64| (1..=31).contains(n);
    let month = |n: &i64| (1..=12).contains(n);
    let year = |n: &i64| (2000..=2100).contains(n);
    if is_date_like(raw) {
        let v = split(&['-', '/'])?;
        let ok = match v.as_slice() {
            [d, m] => day(d) && month(m),
            [d, m, y] => day(d) && month(m) && (*y < 100 || year(y)),
            _ => false,
        };
        return ok.then_some(v);
    }
    if raw.split('-').next().is_some_and(|p| p.len() == 4)
        && let Some(v) = split(&['-'])
        && let [y, m, d] = v.as_slice()
        && year(y)
        && month(m)
        && day(d)
    {
        return Some(v);
    }
    if let Some(v) = split(&['.'])
        && let [d, m, y] = v.as_slice()
        && day(d)
        && month(m)
        && year(y)
    {
        return Some(vec![*y]);
    }
    split(&[]).filter(|v| v.len() == 1)
}

/// The places (from 0, among the numbers of his message) of the digits of a date he said:
/// "05-10-2026" is three numbers, "5 oct 2025" two, "31 november 2026" two, "2026-10-10" three,
/// "10.10.2026" one. They are the day, the month and the year of a date, never an amount. Only the
/// parts he really said: "5 October" holds no year, so a "2026" beside it stays a number of his own,
/// and a year beside a month word with no day ("nov 2050") is no date part at all.
///
/// A place is given only when the number there is the one the date part says, and only when the
/// numbers of the words add up to the numbers of the message, so a number of his is never taken for
/// a part of a date by a wrong count.
#[must_use]
pub fn date_number_places(input: &str, numbers: &[figures::QuestionNumber]) -> Vec<usize> {
    let toks = tokens(&western_digits(input));
    // The numbers each word holds, added up: the place of the first number of a word.
    let counts: Vec<usize> = toks
        .iter()
        .map(|t| figures::question_numbers(&t.raw).len())
        .collect();
    if counts.iter().sum::<usize>() != numbers.len() {
        return Vec::new();
    }
    let mut dates: Vec<usize> = (0..toks.len())
        .filter(|&at| {
            toks.get(at).is_some_and(|t| is_date_like(&t.raw)) && stands_as_a_day(&toks, at)
        })
        .collect();
    if let Some((places, _)) = month_day(&toks) {
        dates.extend(places);
    }
    // A date written out in full whatever the words beside it: "2026-10-10", "10.10.2026".
    dates.extend((0..toks.len()).filter(|&at| {
        toks.get(at).is_some_and(|t| {
            !is_date_like(&t.raw) && t.raw.contains(['-', '.']) && date_values(&t.raw).is_some()
        })
    }));
    dates.sort_unstable();
    dates.dedup();
    let mut found = Vec::new();
    for at in dates {
        let Some(values) = toks.get(at).and_then(|t| date_values(&t.raw)) else {
            continue;
        };
        if counts.get(at) != Some(&values.len()) {
            continue;
        }
        let first: usize = counts.iter().take(at).sum();
        let same = values.iter().enumerate().all(|(k, value)| {
            numbers
                .get(first.saturating_add(k))
                .is_some_and(|q| q.number == *value)
        });
        if same {
            found.extend((0..values.len()).map(|k| first.saturating_add(k)));
        }
    }
    found
}

/// True when the words ask for another date: "tarikh ... kar do", never "tarikh X wali".
#[must_use]
pub fn says_date_change(input: &str) -> bool {
    date_change(&tokens(&western_digits(input)))
}

fn date_change(toks: &[Token]) -> bool {
    toks.iter().enumerate().any(|(i, t)| {
        if !date_labels().contains(&t.key) {
            return false;
        }
        let near = i.saturating_add(1)..i.saturating_add(5);
        let names_entry = near.clone().any(|j| is_in(toks, j, wali_words()));
        let has_value = near.clone().any(|j| {
            at(toks, j).is_some_and(|t| {
                has_digit(&t.raw)
                    || edit_words().contains(&t.key)
                    || today_words().contains(&t.key)
                    || yesterday_words().contains(&t.key)
            })
        });
        let asks = any(edit_words(), toks) || any(command_words(), toks);
        !names_entry && has_value && asks
    })
}

/// The words that are left to name the party, the head, the partner or the record.
fn name_words(toks: &[Token], used: &[bool]) -> Vec<String> {
    toks.iter()
        .enumerate()
        .filter(|(i, _)| !used.get(*i).copied().unwrap_or(false))
        .map(|(_, t)| t)
        .filter(|t| {
            let k = &t.key;
            !(has_digit(&t.raw)
                || is_type_word(k)
                || edit_words().contains(k)
                || command_words().contains(k)
                || set_words().contains(k)
                || fact_words().contains(k)
                || trailing_command().contains(k)
                || filler_words().contains(k)
                || link_words().contains(k)
                || wali_words().contains(k)
                || number_words().contains(k)
                || unit_words().contains(k)
                || today_words().contains(k)
                || yesterday_words().contains(k)
                || date_labels().contains(k)
                || instead_words().contains(k)
                || sentence_words().contains(k)
                || amount_names().contains(k)
                || shop_words().contains(k)
                || partner_words().contains(k)
                || return_words().contains(k)
                || out_words().contains(k)
                || khata_noun().contains(k)
                || alag_kind().contains(k)
                || rule_kind().contains(k)
                || percent_words().contains(k)
                || box_of_label(k).is_some())
        })
        .map(|t| t.raw.clone())
        .collect()
}

/// The named boxes the words fill: "tafseel bijli ka bill likho", "phone 0300-1234567 kar do". The
/// tokens they use are marked, so their words and numbers are not read again.
fn labelled(toks: &[Token], used: &mut [bool]) -> Vec<(&'static str, String)> {
    let mut found = Vec::new();
    let mark = |used: &mut [bool], from: usize, to: usize| {
        for slot in used.iter_mut().take(to).skip(from) {
            *slot = true;
        }
    };
    for (i, t) in toks.iter().enumerate() {
        let Some(key) = box_of_label(&t.key) else {
            continue;
        };
        if used.get(i).copied().unwrap_or(false) {
            continue;
        }
        let mut from = i.saturating_add(1);
        if is_in(toks, from, link_words()) {
            from = from.saturating_add(1);
        }
        if key == "phone1" {
            if let Some(j) =
                (from..toks.len()).find(|j| at(toks, *j).is_some_and(|t| is_phone(&t.raw)))
            {
                found.push((key, joined(toks, j, j.saturating_add(1))));
                mark(used, j, j.saturating_add(1));
            }
        } else if is_number_box(key) {
            if at(toks, from).is_some_and(is_amount_token) {
                let to = end_of_number(toks, from);
                found.push((key, joined(toks, from, to)));
                mark(used, from, to);
            }
        } else {
            // Words: everything after the label, without the closing command.
            let mut to = toks.len();
            while to > from
                && at(toks, to.saturating_sub(1)).is_some_and(|t| {
                    trailing_command().contains(&t.key)
                        || command_words().contains(&t.key)
                        || edit_words().contains(&t.key)
                })
            {
                to = to.saturating_sub(1);
            }
            if to > from {
                found.push((key, joined(toks, from, to)));
                mark(used, from, to);
            }
        }
        mark(used, i, i.saturating_add(1));
    }
    found
}

/// The new name of a list record, in the script the words say: "kela item ka english naam
/// Banana Special kar do" gives the English name box and the words `Banana Special`. A name in the
/// other script than the box says is not read.
fn new_name(toks: &[Token], used: &mut [bool]) -> Option<(&'static str, String)> {
    let at_naam = toks.iter().position(|t| naam_words().contains(&t.key))?;
    let from = at_naam.saturating_add(1);
    let mut to = toks.len();
    while to > from
        && at(toks, to.saturating_sub(1)).is_some_and(|t| {
            set_words().contains(&t.key)
                || trailing_command().contains(&t.key)
                || command_words().contains(&t.key)
                || edit_words().contains(&t.key)
        })
    {
        to = to.saturating_sub(1);
    }
    if to <= from {
        return None;
    }
    let value = joined(toks, from, to);
    let before = at_naam.checked_sub(1);
    let said_english = before.is_some_and(|b| is_in(toks, b, english_words()));
    let said_urdu = before.is_some_and(|b| is_in(toks, b, urdu_words()));
    let urdu_letters = value
        .chars()
        .any(|c| ('\u{0600}'..='\u{06FF}').contains(&c));
    let key = if said_english || (!said_urdu && !urdu_letters) {
        "name_en"
    } else {
        "name_ur"
    };
    // The words are the name's, read or not: they never name the record to find.
    for slot in used.iter_mut().take(to).skip(from) {
        *slot = true;
    }
    for i in [Some(at_naam), before.filter(|_| said_english || said_urdu)]
        .into_iter()
        .flatten()
    {
        if let Some(slot) = used.get_mut(i) {
            *slot = true;
        }
    }
    if (key == "name_en") == urdu_letters {
        return None;
    }
    Some((key, value))
}

/// The edit the words ask for, or `None` when they are no clear edit.
///
/// Example: `hear_edit("wasooli 14 ki raqam 9000")` is entry 14 with the value `9000`;
/// `hear_edit("akram se 5000 wasooli")` is `None` (a new entry).
#[must_use]
pub fn hear_edit(input: &str) -> Option<EditRequest> {
    let western = western_digits(input);
    let typed = western.trim();
    if typed.is_empty() || typed.contains('?') || typed.contains('؟') {
        return None;
    }
    let toks = tokens(typed);
    if toks.is_empty()
        || any(cancel_words(), &toks)
        || any(ask_words(), &toks)
        || any(new_words(), &toks)
    {
        return None;
    }
    let mut used = vec![false; toks.len()];
    // "ans ki pichli wasooli 5000 kar do": the word that points at an earlier entry is no name.
    for (i, t) in toks.iter().enumerate() {
        if (earlier_words().contains(&t.key) || adding_words().contains(&t.key))
            && let Some(slot) = used.get_mut(i)
        {
            *slot = true;
        }
    }
    let edit_word = any(edit_words(), &toks);
    let kinds = kinds_of(&toks);
    // The place of the type word: what stands before "wali" and after the number depend on it.
    let type_at = toks.iter().position(|t| is_type_word(&t.key));
    // "bijli ke kharche ko 3500 kar do": a kind of entry, "ko", and the closing that sets it.
    let closes_with_set = any(set_words(), &toks);
    let ko_set = closes_with_set
        && toks
            .iter()
            .enumerate()
            .any(|(i, t)| is_type_word(&t.key) && is_in(&toks, i.saturating_add(1), ko_words()));
    // "rahim ke kele ka commission rule 6 percent kar do" and "kela item ka english naam X kar do".
    let rule_set = closes_with_set && any(possessives(), &toks);
    let list_set = rule_set && any(naam_words(), &toks);
    let target = match kinds {
        Some(kinds) => Target::Entries(kinds),
        None if any(rule_kind(), &toks) && (edit_word || rule_set) => Target::Rule,
        None if (edit_word || list_set) && list_of(&toks).is_some() => {
            Target::List(list_of(&toks)?)
        }
        None => {
            let labelled_account = toks.iter().any(|t| {
                matches!(
                    box_of_label(&t.key),
                    Some("phone1" | "address" | "credit_limit" | "note" | "tag")
                )
            }) && any(possessives(), &toks)
                && any(command_words(), &toks);
            if !((edit_word && any(khata_noun(), &toks)) || labelled_account) {
                return None;
            }
            Target::Account
        }
    };
    if matches!(target, Target::Rule) {
        // A charge's name is not a party.
        for (i, t) in toks.iter().enumerate() {
            if charge_names().contains(&t.key)
                && let Some(slot) = used.get_mut(i)
            {
                *slot = true;
            }
        }
    }
    if let Target::List(_) = target {
        for (i, t) in toks.iter().enumerate() {
            let is_noun = [
                item_noun(),
                packing_noun(),
                city_noun(),
                store_noun(),
                head_noun(),
                adda_noun(),
                marka_noun(),
                staff_noun(),
                narration_noun(),
            ]
            .iter()
            .any(|set| set.contains(&t.key));
            if is_noun && let Some(slot) = used.get_mut(i) {
                *slot = true;
            }
        }
    }

    // The entry's number: "wasooli 14 ki ...", "wasooli number 14", "14 number wasooli".
    let mut number = None;
    let mut number_said = false;
    for (i, t) in toks.iter().enumerate() {
        if !(is_amount_token(t) && t.raw.chars().all(|c| c.is_ascii_digit())) {
            continue;
        }
        let before = i.checked_sub(1);
        let by_word = before.is_some_and(|b| is_in(&toks, b, number_words()))
            || is_in(&toks, i.saturating_add(1), number_words());
        let after_type = before.is_some_and(|b| Some(b) == type_at)
            && !is_instead(&toks, i.saturating_add(1))
            && (is_in(&toks, i.saturating_add(1), link_words())
                || is_in(&toks, i.saturating_add(1), wali_words()));
        // "wasooli 5000 ki" alone could be a new one: something else must be said too.
        let more = edit_word
            || toks.iter().enumerate().any(|(j, o)| {
                j != i
                    && (is_amount_token(o)
                        || is_date_like(&o.raw)
                        || box_of_label(&o.key).is_some())
            })
            || any(amount_names(), &toks)
            || any(date_labels(), &toks);
        if (by_word || (after_type && more)) && number.is_none() {
            number = t.raw.parse().ok();
            number_said = number.is_some();
            if let Some(slot) = used.get_mut(i) {
                *slot = true;
            }
        }
    }

    // "... wali wasooli": the wali stands before the kind, not after "dukan" or "zati", and not
    // before "ke", "ko", "se" or "ne": "chai wale ke haath" is a person.
    let wali = toks.iter().enumerate().any(|(i, t)| {
        wali_words().contains(&t.key)
            && type_at.is_some_and(|k| i < k)
            && !is_in(&toks, i.saturating_add(1), person_marks())
            && i.checked_sub(1).is_some_and(|b| {
                !(is_in(&toks, b, shop_words()) || is_in(&toks, b, partner_words()))
            })
    }) && (edit_word || !any(write_words(), &toks));
    // "... ki raqam 9000": the amount of one that exists.
    let of_entry = toks.iter().enumerate().any(|(i, t)| {
        (amount_names().contains(&t.key)
            || matches!(
                box_of_label(&t.key),
                Some("narration" | "reason" | "rate" | "qty")
            ))
            && i.checked_sub(1)
                .is_some_and(|b| is_in(&toks, b, possessives()))
            && i.checked_sub(2).is_some_and(|b| {
                at(&toks, b).is_some_and(|t| is_type_word(&t.key) || has_digit(&t.raw))
            })
    });
    // "10000 ki jagah 9000" also changes an entry that exists.
    let replaces = toks.iter().enumerate().any(|(i, t)| {
        is_amount_token(t)
            && is_instead(&toks, end_of_number(&toks, i))
            && toks
                .iter()
                .enumerate()
                .any(|(j, o)| j != i && is_amount_token(o))
    });
    // "ans ki wasooli 9000 kar do" and "ans ki wasooli mein 2000 aur jor do": the kind of money entry
    // of an owner, and the new amount or what is added. An expense said so stays two-way (E6).
    let adds = super::adds_into_an_entry(typed);
    let amounts = toks.iter().filter(|t| is_amount_token(t)).count();
    let one_amount = amounts == 1;
    let money_kind = matches!(&target, Target::Entries(kinds) if kinds.iter().all(|kind| {
        matches!(kind, DraftAction::Receipt | DraftAction::Payment | DraftAction::Advance)
    }));
    // "10000 nahi 12000 thi": what it was, and what it is. Said of a saved entry, never a new one.
    let fact_correction = toks.iter().enumerate().any(|(i, t)| {
        let to = end_of_number(&toks, i);
        is_amount_token(t)
            && is_in(&toks, to, plain_no_words())
            && toks.iter().enumerate().skip(to).any(|(j, o)| {
                is_amount_token(o) && is_in(&toks, end_of_number(&toks, j), fact_words())
            })
    });
    // "arshad ki 17000 peshgi 18000 kar do": the amount before the kind is the one it has now,
    // the one closed with "kar do" the one it must be. No other shape of two amounts is read so.
    let replaced_at = match set_shape(&toks) {
        Some(SetShape::Ka { kind, .. }) if money_kind && amounts == 2 => (1..kind).find(|&from| {
            toks.get(from).is_some_and(is_amount_token)
                && end_of_number(&toks, from) == kind
                && is_in(&toks, from.saturating_sub(1), possessives())
        }),
        _ => None,
    };
    let date_changes = date_change(&toks);
    let known = number_said
        || replaced_at.is_some()
        || of_entry
        || edit_word
        || replaces
        || fact_correction
        || date_changes
        || ko_set
        || (money_kind && one_amount && sets_an_entry(&toks))
        || adds;
    if matches!(target, Target::Entries(_)) && !(known || wali) {
        return None;
    }
    // "aaj wali wasooli" alone asks for nothing to change: it is not an edit.
    let wali_only = !known;

    let mut day = None;
    let mut old_amount = None;
    if let Some(from) = replaced_at {
        let to = end_of_number(&toks, from);
        old_amount = one_number(&joined(&toks, from, to));
        for slot in used.iter_mut().take(to).skip(from) {
            *slot = true;
        }
    }
    let mut self_corrected = false;
    for (i, t) in toks.iter().enumerate() {
        if today_words().contains(&t.key) {
            day = Some(Day::Today);
        } else if yesterday_words().contains(&t.key) {
            day = Some(Day::Yesterday);
        } else if is_date_like(&t.raw) {
            day = date_of(&t.raw);
        }
        if used.get(i).copied().unwrap_or(false) || !is_amount_token(t) {
            continue;
        }
        let to = end_of_number(&toks, i);
        // "10000 wali", "10000 ki jagah", "10000 nahi": the amount it has now.
        let self_correction = is_in(&toks, to, plain_no_words())
            && !edit_word
            && !closes_with_set
            && !fact_correction;
        self_corrected |= self_correction;
        let is_old = is_in(&toks, to, wali_words()) || (is_instead(&toks, to) && !self_correction);
        if is_old && old_amount.is_none() {
            old_amount = one_number(&joined(&toks, i, to));
            for slot in used.iter_mut().take(to).skip(i) {
                *slot = true;
            }
        }
    }

    let date_change = date_change(&toks);
    if date_change {
        // The date typed is the new one asked for, not the day of the entry.
        day = None;
    }
    let mut boxes = Vec::new();
    if matches!(target, Target::List(_))
        && let Some(name) = new_name(&toks, &mut used)
    {
        boxes.push(name);
    }
    boxes.extend(labelled(&toks, &mut used));

    // What is left over is the new value: one number, never a guess.
    let rest: Vec<&Token> = toks
        .iter()
        .enumerate()
        .filter(|(i, t)| {
            !used.get(*i).copied().unwrap_or(false)
                && !is_date_like(&t.raw)
                && !is_phone(&t.raw)
                && !is_code(&t.raw)
        })
        .map(|(_, t)| t)
        .collect();
    let rest_text = rest
        .iter()
        .map(|t| t.raw.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let decimals: Vec<&str> = rest
        .iter()
        .map(|t| t.raw.trim_end_matches(['.', '%']))
        .filter(|raw| has_digit(raw) && raw.contains('.'))
        .collect();
    let mut percent = false;
    // What is added is never a new value: the Owner types the amount that comes out (no sums here).
    let value = if date_change || adds {
        None
    } else if matches!(target, Target::Rule) {
        let mut found = figures::question_numbers(&rest_text).into_iter();
        match (found.next(), found.next()) {
            // A decimal must be the percent itself, and the only one: "7 se 6.5" never becomes 7,
            // and "12.5% se 2.5" never becomes 12.5.
            (Some(n), None) if is_the_only_decimal(&decimals, &n.text) => match n.unit {
                NumberUnit::Percent => {
                    let text = n.bps.map(percent_text);
                    percent = text.is_some();
                    text
                }
                NumberUnit::Plain | NumberUnit::Amount if decimals.is_empty() => {
                    Some(n.number.to_string())
                }
                _ => None,
            },
            _ => None,
        }
    } else if !decimals.is_empty() {
        // "9000.50" is not read: no value rather than the wrong one.
        None
    } else {
        one_number(&rest_text).map(|n| n.to_string())
    };

    if matches!(target, Target::Entries(_))
        && wali_only
        && value.is_none()
        && boxes.is_empty()
        && !date_change
    {
        return None;
    }

    // "haroon se 5000 nahi 6000 wasooli": he corrected himself, a new entry says it. No word of an
    // edit stands in it.
    if self_corrected && old_amount.is_none() && value.is_none() && boxes.is_empty() {
        return None;
    }

    Some(EditRequest {
        target,
        number,
        day,
        old_amount,
        words: name_words(&toks, &used),
        said: Said {
            value,
            percent,
            boxes,
            date_change,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(request: &EditRequest) -> &[DraftAction] {
        match &request.target {
            Target::Entries(kinds) => kinds,
            other => panic!("not an entry: {other:?}"),
        }
    }

    #[test]
    fn a_kar_do_line_with_no_ko_changes_one_that_exists() {
        for (text, name, value, day) in [
            (
                "ans ki wasooli 9000 kar do",
                Some("ans"),
                Some("9000"),
                None,
            ),
            (
                "ans ki pichli wasooli 5000 kar do",
                Some("ans"),
                Some("5000"),
                None,
            ),
            ("pichli wasooli 18000 kar do", None, Some("18000"), None),
            (
                "mani ki aaj ki payment 7000 kar do",
                Some("mani"),
                Some("7000"),
                Some(Day::Today),
            ),
            (
                "ehsan ki payment 1 lakh kar do",
                Some("ehsan"),
                Some("100000"),
                None,
            ),
        ] {
            let r = hear_edit(text).unwrap_or_else(|| panic!("{text}"));
            assert!(matches!(r.target, Target::Entries(_)), "{text}: {r:?}");
            assert_eq!(r.words.first().map(String::as_str), name, "{text}: {r:?}");
            assert_eq!(r.said.value.as_deref(), value, "{text}: {r:?}");
            assert_eq!(r.day, day, "{text}: {r:?}");
        }
        // What is added is never a new value.
        let r = hear_edit("ans ki wasooli mein 2000 aur jor do").unwrap();
        assert_eq!(r.said.value, None, "{r:?}");
        assert_eq!(r.words, ["ans"], "{r:?}");
        // An expense stays the two-way line.
        assert!(hear_edit("bijli ka kharcha 1200 kar do").is_none());
    }

    #[test]
    fn one_amount_nahi_the_other_corrects_an_amount() {
        for text in [
            "wo 10k nahi 9k thi",
            "wo 10000 nahi 9000 thi",
            "10000 nahi 9000",
        ] {
            assert!(corrects_an_amount(text), "{text}");
        }
        for text in [
            "haroon se 5000 nahi 6000 wasooli",
            "wasooli 10000 nahi 9000",
            "haroon 5000 nahi 6000 thi",
            "10000 nahi",
            "wo 10k thi",
        ] {
            assert!(!corrects_an_amount(text), "{text}");
        }
    }

    #[test]
    fn a_number_nahi_the_other_thi_changes_one_that_is_saved() {
        for (text, name) in [
            ("haroon ki aaj ki wasooli 10000 nahi 12000 thi", "haroon"),
            ("ہارون کی وصولی 10000 نہیں 12000 تھی", "ہارون"),
            ("ہارون کی آج کی وصولی 10000 نہیں 12000 ہے", "ہارون"),
        ] {
            let r = hear_edit(text).unwrap_or_else(|| panic!("{text}"));
            assert!(matches!(r.target, Target::Entries(_)), "{text}: {r:?}");
            assert_eq!(r.old_amount, Some(10000), "{text}: {r:?}");
            assert_eq!(r.said.value.as_deref(), Some("12000"), "{text}: {r:?}");
            assert_eq!(r.words, [name], "{text}: {r:?}");
        }
        // Said while writing a new one, it stays the new entry.
        assert!(hear_edit("haroon se 5000 nahi 6000 wasooli").is_none());
        assert!(hear_edit("ہارون سے 5000 نہیں 6000 وصولی").is_none());
    }

    #[test]
    fn the_urdu_kar_do_and_a_date_change_are_edits() {
        for text in [
            "ہارون کی آج کی وصولی 15 ہزار کر دیں",
            "ہارون کی آج کی وصولی 15 ہزار کر دو",
        ] {
            let r = hear_edit(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(r.words, ["ہارون"], "{text}: {r:?}");
            assert_eq!(r.said.value.as_deref(), Some("15000"), "{text}: {r:?}");
            assert_eq!(r.day, Some(Day::Today), "{text}: {r:?}");
        }
        for text in [
            "haroon ki wasooli ki tareekh kal kar do",
            "haroon ki wasooli ki date 12 kar do",
            "ہارون کی وصولی کی تاریخ کل کر دو",
        ] {
            let r = hear_edit(text).unwrap_or_else(|| panic!("{text}"));
            assert!(r.said.date_change, "{text}: {r:?}");
            assert_eq!(r.number, None, "{text}: {r:?}");
            assert_eq!(r.said.value, None, "{text}: {r:?}");
            assert_eq!(r.words.len(), 1, "{text}: {r:?}");
        }
    }

    #[test]
    fn a_spelling_of_the_kind_or_money_still_to_give_is_a_write() {
        use crate::draft::prepare::is_a_write;
        for text in [
            "ans sy das hazar wasol kiye",
            "ehsan ko peshgi deni hai",
            "ans se wasooli leni hai",
        ] {
            assert!(is_a_write(text), "{text}");
        }
        assert!(!is_a_write("ehsan ki peshgi kitni deni hai?"));
        assert!(!is_a_write("ehsan ka bakaya"));
    }

    #[test]
    fn a_loose_line_names_no_one_entry() {
        assert!(loose_set("ehsan ki payment 1 lakh kar do").is_some());
        assert!(loose_set("noman ki wasooli 500 kar do").is_some());
        for text in [
            "mani ki aaj ki payment 7000 kar do",
            "ans ki pichli wasooli 5000 kar do",
            "pichli wasooli 18000 kar do",
            "ans ki wasooli ko 9000 kar do",
            "wasooli 14 ki raqam 9000",
            "bijli ka kharcha 1200 kar do",
        ] {
            assert!(loose_set(text).is_none(), "{text}");
        }
    }

    #[test]
    fn kar_do_sets_the_value_of_one_that_exists() {
        let r = hear_edit("bijli ke kharche ko 3500 kar do").unwrap();
        assert_eq!(
            entries(&r),
            [DraftAction::ShopExpense, DraftAction::PersonalExpense]
        );
        assert_eq!(
            (r.words.as_slice(), r.said.value.as_deref()),
            (&["bijli".to_owned()][..], Some("3500"))
        );
        // No "ko" after the kind: a new one.
        assert!(hear_edit("bijli ka kharcha 1200 kar do").is_none());
        let r = hear_edit("rahim ke kele ka commission rule 6 percent kar do").unwrap();
        assert!(matches!(r.target, Target::Rule), "{r:?}");
        assert_eq!(r.words, ["rahim", "kele"]);
        assert_eq!((r.said.value.as_deref(), r.said.percent), (Some("6"), true));
        let r = hear_edit("kela item ka english naam Banana Special kar do").unwrap();
        assert!(matches!(r.target, Target::List(DraftAction::Item)), "{r:?}");
        assert_eq!(r.words, ["kela"]);
        assert_eq!(r.said.boxes, [("name_en", "Banana Special".to_owned())]);
    }

    #[test]
    fn words_of_a_change_are_told_from_plain_words() {
        for text in [
            "akram se 5000 wasooli, 6000 kar do galat tha",
            "wasooli badal do",
            "wasooli theek karo 6000",
            "یہ اندراج غلط ہے",
            // The kind of a saved entry and an amount closed with "kar do" (plan 114 E6).
            "akram ki wasooli ko 3000 kar do",
            "general entry ko 900 kar do",
            "family khata ki entry ko 12000 kar do",
            "partner A ka sarmaya 120000 kar do",
            "wasooli ko 5 hazar kar do",
        ] {
            assert!(says_edit(text), "{text}");
        }
        for text in [
            "akram se 5000 wasooli",
            "theek hai, akram se 5000 wasooli likho",
            "sahi hai",
            // A name and an amount is a new entry, and so is a kind after the amount.
            "rahim ko 5000 kar do",
            "rahim ko adaigi 2000 kar do",
            "akram se 5000 wasooli kar do",
            "partner A ne 100000 sarmaya jama karo",
            "haroon ki wasooli 10k add krdo",
        ] {
            assert!(!says_edit(text), "{text}");
        }
    }

    #[test]
    fn a_day_with_a_month_name_is_read_or_left_alone() {
        let on = |day, month, year| Some(Some(Day::On { day, month, year }));
        assert_eq!(
            day_of_words("5 October ko akram se 5000 aaye"),
            on(5, 10, None)
        );
        assert_eq!(
            day_of_words("akram se 5000 aaye october 5 ko"),
            on(5, 10, None)
        );
        assert_eq!(day_of_words("15 dec 2025 ko"), on(15, 12, Some(2025)));
        assert_eq!(
            day_of_words("3 نومبر کو فیصل سے 1000 وصولی"),
            on(3, 11, None)
        );
        assert_eq!(
            day_of_words("akram se 5 october ko 5000 aaye"),
            on(5, 10, None)
        );
        // A range, a start, a month alone and two months are no one day.
        for text in [
            "1 se 15 october tak",
            "15 october se",
            "october mein 5000 aaye",
            "5 october se 8 november tak",
        ] {
            assert_eq!(day_of_words(text), Some(None), "{text}");
        }
        assert_eq!(day_of_words("akram se 5000 aaye"), None);
        // "mar" and "may" are plain words.
        assert_eq!(day_of_words("may 5 log aaye"), None);
        assert_eq!(
            without_day_words("5 October ko akram se 5000 aaye"),
            "ko akram se 5000 aaye"
        );
    }

    /// The places of the numbers a date holds: the day, the month and the year he said, and no
    /// other number (money review, S1).
    #[test]
    fn a_date_he_said_holds_its_own_numbers_by_place() {
        let places = |text: &str| date_number_places(text, &figures::question_numbers(text));
        for (text, expect) in [
            ("05-10-2026 ko akram se 5000 aaye", vec![0, 1, 2]),
            ("5 oct 2025 ko akram se 5000 aaye", vec![0, 1]),
            ("akram se 5000 aaye october 5 2026 ko", vec![1, 2]),
            // A year beside a month word with no day is no date part: it stays a number of his.
            ("oct 2025 ka kiraya 12000", vec![]),
            ("akram se 5000 aaye aur nov 2050 bijli bill diya", vec![]),
            ("aur 2000 dec ka kiraya", vec![]),
            // Other ways a date is written: the numbers the reader reads are the date's.
            ("2026-10-10 ko akram se 5000 aaye", vec![0, 1, 2]),
            ("10.10.2026 ko akram se 5000 aaye", vec![0]),
            // A word that looks like a date and is none.
            ("10-1200 wali peti 5000", vec![]),
            // The commas of the message do not move a place.
            (
                "akram ko 25 hazar, 500 kiraya diya 5 oct 2025 ko",
                vec![2, 3],
            ),
            ("12-12-2026 ko 12 hazar diye", vec![0, 1, 2]),
            // The year is a number of his own when he said none: only the day is the date's.
            ("5 October ko akram se 5000 aaye, 2026 mazdoori", vec![0]),
            // A day the calendar has not is still a date he said.
            ("31 november 2026 ko akram se 5000 aaye", vec![0, 1]),
            // The amount said first, the date after it.
            ("akram se 2026 aaye 5 oct 2025", vec![1, 2]),
            ("5 اکتوبر 2025 کو اکرم سے 5000 آئے", vec![0, 1]),
            // No date: no place. "2-3 baar" and "1/2 peti" are no days.
            ("akram se 5000 aaye", vec![]),
            ("2-3 baar 5000 diye", vec![]),
            ("1/2 peti 5000 ki", vec![]),
        ] {
            assert_eq!(places(text), expect, "{text}");
        }
        // A wrong count never hides a number of his: the number must be the one the date says.
        let numbers = figures::question_numbers("akram se 5000 aaye 5 oct 2025");
        assert_eq!(
            date_number_places("5 oct 2025 ko akram se 5000 aaye", &numbers),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn the_number_the_old_amount_and_the_new_one_are_told_apart() {
        let r = hear_edit("wasooli 14 ki raqam 9000").unwrap();
        assert_eq!(entries(&r), [DraftAction::Receipt]);
        assert_eq!(
            (r.number, r.said.value.as_deref()),
            (Some(14), Some("9000"))
        );
        assert!(r.words.is_empty(), "{:?}", r.words);

        let r = hear_edit("akram ki aaj wali wasooli 9000 kar do").unwrap();
        assert_eq!(r.day, Some(Day::Today));
        assert_eq!((r.number, r.said.value.as_deref()), (None, Some("9000")));
        assert_eq!(r.words, ["akram"]);

        let r = hear_edit("bijli wala kharcha 3500").unwrap();
        assert_eq!(
            entries(&r),
            [DraftAction::ShopExpense, DraftAction::PersonalExpense]
        );
        assert_eq!(r.words, ["bijli"]);
        assert_eq!(r.said.value.as_deref(), Some("3500"));

        let r = hear_edit("akram ki 10000 wali wasooli 9000 kar do").unwrap();
        assert_eq!(
            (r.old_amount, r.said.value.as_deref()),
            (Some(10_000), Some("9000"))
        );

        let r = hear_edit("10-10-2026 wali wasooli 9000").unwrap();
        assert_eq!(
            r.day,
            Some(Day::On {
                day: 10,
                month: 10,
                year: Some(2026)
            })
        );
        assert_eq!(r.said.value.as_deref(), Some("9000"));
    }

    #[test]
    fn new_entries_questions_and_cancels_are_not_edits() {
        for text in [
            "akram se 5000 wasooli",
            "wasooli 5000 ki likho akram se",
            "wasooli 14 9000 10000",
            "bijli wala kharcha 3500 likho",
            "dukan wala kharcha 500",
            "naya udhar wala banao",
            "aaj wali wasooli kitni hui",
            "wasooli 14 cancel karo",
            "kharcha add karo",
            "akram ka khata",
            "aaj wali wasooli",
        ] {
            assert_eq!(hear_edit(text), None, "{text}");
        }
    }

    #[test]
    fn a_decimal_or_two_numbers_give_no_value() {
        let r = hear_edit("wasooli 14 ki raqam 9000.50 kar do").unwrap();
        assert_eq!(r.said.value, None);
        let r = hear_edit("wasooli 14 mein 9000 8000 kar do").unwrap();
        assert_eq!((r.number, r.said.value), (Some(14), None));
    }

    #[test]
    fn dates_never_change_and_a_label_fills_its_box() {
        assert!(
            hear_edit("wasooli 14 ki tarikh 9-10 kar do")
                .unwrap()
                .said
                .date_change
        );
        let r = hear_edit("wasooli 14 ki tafseel mandi wala bill likho").unwrap();
        assert_eq!(r.said.boxes, [("narration", "mandi wala bill".to_owned())]);
        let r = hear_edit("akram ka phone 0300-1234567 kar do").unwrap();
        assert_eq!(r.target, Target::Account);
        assert_eq!(r.said.boxes, [("phone1", "0300-1234567".to_owned())]);
        assert_eq!(r.words, ["akram"]);
    }

    #[test]
    fn the_words_of_a_rule() {
        let r = hear_edit("commission ka rule badlo 2.5% kar do").unwrap();
        assert_eq!(r.target, Target::Rule);
        assert_eq!(r.said.value.as_deref(), Some("2.5"));
    }

    #[test]
    fn the_amount_to_be_replaced_is_never_the_entry_number() {
        for (said, old, new) in [
            ("wasooli 500 ki jagah 450 kar do", 500, "450"),
            (
                "akram ki wasooli 10000 ki jagah 9000 kar do",
                10_000,
                "9000",
            ),
            ("wasooli 500 ki jagah 450", 500, "450"),
        ] {
            let request = hear_edit(said).expect(said);
            assert_eq!(request.number, None, "{said}");
            assert_eq!(request.old_amount, Some(old), "{said}");
            assert_eq!(request.said.value.as_deref(), Some(new), "{said}");
        }
    }

    #[test]
    fn a_rule_percent_keeps_its_unit_and_a_decimal_is_never_swapped() {
        let request = hear_edit("mazdoori ka rule badlo 6% kar do").expect("a rule edit");
        assert_eq!(request.said.value.as_deref(), Some("6"));
        assert!(request.said.percent);
        let request = hear_edit("commission ka rule badlo 7 se 6.5 kar do").expect("a rule edit");
        assert_eq!(request.said.value, None);
        for said in [
            "commission ka rule badlo 12.5% se 2.5 kar do",
            "commission ka rule badlo 6% se 2.5 kar do",
        ] {
            let request = hear_edit(said).expect(said);
            assert_eq!(request.said.value, None, "{said}");
        }
        let request = hear_edit("commission ka rule badlo 2.5 percent kar do").expect("a rule");
        assert_eq!(request.said.value.as_deref(), Some("2.5"));
        let request = hear_edit("commission ka rule badlo 2.5% kar do").expect("a rule edit");
        assert_eq!(request.said.value.as_deref(), Some("2.5"));
        assert!(request.said.percent);
    }

    #[test]
    fn a_date_leaves_no_numbers_behind() {
        assert_eq!(
            without_dates("10-10-2026 wali wasooli 9000"),
            "wali wasooli 9000"
        );
    }
}
